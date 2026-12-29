//! Format detection, metadata extraction and the unified reader document model.
//!
//! PDF is rendered by the bundled PDF engine in the frontend. Every other format
//! is turned into a list of HTML chapters ("reflowable" documents).

pub mod epub;
pub mod fb2;
pub mod mobi;
pub mod text;
pub mod util;

use crate::error::{AppError, AppResult};
use crate::models::ExtractedMeta;
use serde::Serialize;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;

pub const SUPPORTED_EXTENSIONS: &[&str] = &[
    "pdf", "epub", "mobi", "prc", "azw", "azw3", "kf8", "fb2", "txt", "text", "rtf", "html", "htm", "xhtml", "md",
    "markdown",
];

/// Canonical format name for a file, or an "unsupported" error.
pub fn detect_format(path: &Path) -> AppResult<&'static str> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    Ok(match ext.as_str() {
        "pdf" => "pdf",
        "epub" => "epub",
        "mobi" | "prc" => "mobi",
        "azw" => "azw",
        "azw3" | "kf8" => "azw3",
        "fb2" => "fb2",
        "txt" | "text" => "txt",
        "rtf" => "rtf",
        "html" | "htm" | "xhtml" => "html",
        "md" | "markdown" => "md",
        "" => return Err(AppError::Unsupported("file has no extension".into())),
        other => return Err(AppError::Unsupported(format!(".{other} files are not supported"))),
    })
}

pub fn is_supported(path: &Path) -> bool {
    detect_format(path).is_ok()
}

/// Run a parser, converting panics in third-party code into ordinary errors
/// so a corrupted file can never take the application down.
fn guarded<T>(f: impl FnOnce() -> AppResult<T>) -> AppResult<T> {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(r) => r,
        Err(_) => Err(AppError::Parse("the file appears to be corrupted".into())),
    }
}

pub fn extract_metadata(path: &Path, format: &str) -> AppResult<ExtractedMeta> {
    guarded(|| match format {
        "pdf" => {
            check_pdf(path)?;
            Ok(ExtractedMeta { needs_enrich: true, ..Default::default() })
        }
        "epub" => epub::extract_metadata(path),
        "mobi" | "azw" | "azw3" => mobi::extract_metadata(path),
        "fb2" => fb2::extract_metadata(path),
        "txt" => text::txt_metadata(path),
        "md" => text::md_metadata(path),
        "html" => text::html_metadata(path),
        "rtf" => text::rtf_metadata(path),
        other => Err(AppError::Unsupported(other.into())),
    })
}

fn check_pdf(path: &Path) -> AppResult<()> {
    use std::io::Read;
    let mut head = [0u8; 1024];
    let n = std::fs::File::open(path)?.read(&mut head)?;
    if !head[..n].windows(5).any(|w| w == b"%PDF-") {
        return Err(AppError::Parse("not a valid PDF file".into()));
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChapterInfo {
    pub title: Option<String>,
    /// For EPUB, the chapter's path inside the archive.
    pub href: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TocEntry {
    pub label: String,
    pub chapter: usize,
    pub anchor: Option<String>,
    pub children: Vec<TocEntry>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReaderDoc {
    /// "pdf" or "reflow"
    pub kind: String,
    pub chapters: Vec<ChapterInfo>,
    pub toc: Vec<TocEntry>,
    /// "ltr" or "rtl"
    pub dir: String,
    pub language: String,
    /// Converted chapter HTML (non-EPUB reflowable formats).
    #[serde(skip)]
    pub html: Vec<String>,
    #[serde(skip)]
    pub epub: bool,
    /// Relative links/images resolve against the book file's own folder.
    #[serde(skip)]
    pub local_base: bool,
}

impl ReaderDoc {
    pub fn pdf() -> Self {
        ReaderDoc {
            kind: "pdf".into(),
            chapters: vec![],
            toc: vec![],
            dir: "ltr".into(),
            language: String::new(),
            html: vec![],
            epub: false,
            local_base: false,
        }
    }

    pub fn from_html_chapters(chapters: Vec<(Option<String>, String)>, rtl: bool, language: String) -> Self {
        let infos: Vec<ChapterInfo> = chapters
            .iter()
            .map(|(t, h)| ChapterInfo { title: t.clone().or_else(|| util::first_heading(h)), href: String::new() })
            .collect();
        let toc = infos
            .iter()
            .enumerate()
            .filter_map(|(i, c)| c.title.clone().map(|label| TocEntry { label, chapter: i, anchor: None, children: vec![] }))
            .collect();
        ReaderDoc {
            kind: "reflow".into(),
            chapters: infos,
            toc,
            dir: if rtl { "rtl".into() } else { "ltr".into() },
            language,
            html: chapters.into_iter().map(|(_, h)| h).collect(),
            epub: false,
            local_base: false,
        }
    }
}

pub fn load_document(path: &Path, format: &str) -> AppResult<ReaderDoc> {
    if !path.exists() {
        return Err(AppError::NotFound(format!(
            "the book file is missing: {}. It may have been moved or deleted.",
            path.display()
        )));
    }
    guarded(|| match format {
        "pdf" => {
            check_pdf(path)?;
            Ok(ReaderDoc::pdf())
        }
        "epub" => epub::load(path),
        "mobi" | "azw" | "azw3" => mobi::load(path),
        "fb2" => fb2::load(path),
        "txt" => text::txt_load(path),
        "md" => text::md_load(path),
        "html" => text::html_load(path),
        "rtf" => text::rtf_load(path),
        other => Err(AppError::Unsupported(other.into())),
    })
}

/// Chapter content ready for the reader frame: book styles for <head> and the body markup.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChapterContent {
    pub head: String,
    pub body: String,
    pub body_class: String,
    /// Path (below the book protocol root) that relative URLs resolve against.
    pub base: Option<String>,
}

fn enc_path(p: &str) -> String {
    const SET: &percent_encoding::AsciiSet = &percent_encoding::NON_ALPHANUMERIC.remove(b'/').remove(b'-').remove(b'_').remove(b'.').remove(b'~');
    percent_encoding::utf8_percent_encode(p, SET).to_string()
}

pub fn chapter_content(book_id: i64, book_path: &Path, doc: &ReaderDoc, index: usize) -> AppResult<ChapterContent> {
    let info = doc.chapters.get(index).ok_or_else(|| AppError::NotFound(format!("chapter {index}")))?;
    if doc.epub {
        let bytes = guarded(|| epub::read_resource(book_path, &info.href))?;
        let raw = util::decode_text(&bytes);
        // Guarded too: a panic here would leave the reader waiting forever for this chapter.
        let (head, body, class) = guarded(|| Ok(split_document(&raw)))?;
        let dir = match info.href.rfind('/') {
            Some(i) => &info.href[..i + 1],
            None => "",
        };
        return Ok(ChapterContent { head, body, body_class: class, base: Some(format!("epub/{book_id}/{}", enc_path(dir))) });
    }
    let html = doc.html.get(index).cloned().unwrap_or_default();
    Ok(ChapterContent {
        head: String::new(),
        body: html,
        body_class: String::new(),
        base: if doc.local_base { Some(format!("local/{book_id}/")) } else { None },
    })
}

/// Separate an (X)HTML chapter into stylesheet links/styles, body markup and body class.
pub fn split_document(raw: &str) -> (String, String, String) {
    let cleaned = util::expand_self_closing(&util::strip_scripts(raw));
    let lower = cleaned.to_ascii_lowercase();
    let mut head = String::new();
    // `he > hs` skips a malformed file with a stray </head> before <head>, which would panic.
    if let (Some(hs), Some(he)) = (lower.find("<head"), lower.find("</head>")) {
        if he > hs {
            let head_src = &cleaned[hs..he];
            let re = regex::Regex::new(r"(?is)<link\b[^>]*>|<style\b[^>]*>.*?</style>").unwrap();
            for m in re.find_iter(head_src) {
                let tag = m.as_str();
                if tag.to_lowercase().starts_with("<link") && !tag.to_lowercase().contains("stylesheet") {
                    continue;
                }
                head.push_str(tag);
            }
        }
    }
    let (body, class) = match lower.find("<body") {
        Some(bs) => {
            let open_end = lower[bs..].find('>').map(|i| bs + i + 1).unwrap_or(bs);
            let open_tag = &cleaned[bs..open_end];
            let class = regex::Regex::new(r#"(?i)class\s*=\s*["']([^"']*)["']"#)
                .unwrap()
                .captures(open_tag)
                .map(|c| c[1].to_string())
                .unwrap_or_default();
            let end = lower.rfind("</body>").filter(|&e| e >= open_end).unwrap_or(cleaned.len());
            (cleaned[open_end..end].to_string(), class)
        }
        None => {
            // Not a full document; strip any XML prolog.
            let body = regex::Regex::new(r"(?is)<\?xml[^>]*\?>|<!DOCTYPE[^>]*>").unwrap().replace_all(&cleaned, "").into_owned();
            (body, String::new())
        }
    };
    (head, body, class)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_formats_and_rejects_unknown() {
        assert_eq!(detect_format(Path::new("a.EPUB")).unwrap(), "epub");
        assert_eq!(detect_format(Path::new("a.azw3")).unwrap(), "azw3");
        assert_eq!(detect_format(Path::new("ספר.pdf")).unwrap(), "pdf");
        assert!(matches!(detect_format(Path::new("a.docx")), Err(AppError::Unsupported(_))));
        assert!(detect_format(Path::new("noext")).is_err());
    }

    #[test]
    fn corrupted_files_give_errors_not_crashes() {
        let dir = tempfile::tempdir().unwrap();
        for (name, fmt) in [("bad.epub", "epub"), ("bad.pdf", "pdf"), ("bad.mobi", "mobi"), ("bad.azw3", "azw3"), ("bad.fb2", "fb2")] {
            let p = dir.path().join(name);
            std::fs::write(&p, b"\x00\x01garbage data that is not a book").unwrap();
            assert!(extract_metadata(&p, fmt).is_err(), "{name} should fail cleanly");
        }
        // Truncated EPUB (valid zip header, cut short)
        let p = dir.path().join("trunc.epub");
        epub::tests::make_epub(&p, "T", "A", "en");
        let bytes = std::fs::read(&p).unwrap();
        std::fs::write(&p, &bytes[..bytes.len() / 2]).unwrap();
        assert!(extract_metadata(&p, "epub").is_err());
        assert!(load_document(&dir.path().join("missing.epub"), "epub").is_err());
    }

    #[test]
    fn epub_chapter_content() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("b.epub");
        epub::tests::make_epub(&p, "T", "A", "en");
        let doc = load_document(&p, "epub").unwrap();
        let c = chapter_content(7, &p, &doc, 0).unwrap();
        assert!(c.head.contains("style.css"));
        assert!(c.body.contains("<h1>Chapter One</h1>"));
        assert!(c.body.contains(r#"<a id="a"></a>"#));
        assert_eq!(c.body_class, "calibre");
        assert_eq!(c.base.as_deref(), Some("epub/7/OEBPS/text/"));
        let c2 = chapter_content(7, &p, &doc, 1).unwrap();
        assert!(!c2.body.contains("alert"));
        assert!(chapter_content(7, &p, &doc, 9).is_err());
    }

    #[test]
    fn split_document_keeps_offsets_with_non_ascii_letters() {
        // 'İ' becomes longer when lowercased with Unicode rules; that used to shift every offset.
        let raw = "<html><head><title>İİİ İSTANBUL</title></head><body class=\"c\"><p>שלום Merhaba</p></body></html>";
        let (_, body, class) = split_document(raw);
        assert_eq!(body, "<p>שלום Merhaba</p>");
        assert_eq!(class, "c");
    }

    #[test]
    fn minimal_pdf_is_accepted() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a.pdf");
        std::fs::write(&p, b"%PDF-1.4\n%...\n").unwrap();
        let m = extract_metadata(&p, "pdf").unwrap();
        assert!(m.needs_enrich);
        assert_eq!(load_document(&p, "pdf").unwrap().kind, "pdf");
    }
}
