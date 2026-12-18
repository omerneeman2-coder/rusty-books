//! MOBI / AZW / AZW3 (Kindle) parsing via the `mobi` crate.

use super::util::{is_rtl_language, split_html, strip_scripts, strip_tags, text_is_rtl};
use super::ReaderDoc;
use crate::error::{AppError, AppResult};
use crate::models::ExtractedMeta;
use base64::Engine;
use mobi::headers::ExthRecord;
use mobi::Mobi;
use std::path::Path;

fn open(path: &Path) -> AppResult<Mobi> {
    let m = Mobi::from_path(path).map_err(|e| AppError::Parse(format!("not a valid Kindle/MOBI file ({e})")))?;
    if m.metadata.mobi.has_drm() {
        return Err(AppError::Parse("this Kindle book is DRM-protected and cannot be opened".into()));
    }
    Ok(m)
}

fn none_if_empty(s: Option<String>) -> Option<String> {
    s.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

fn image_record(m: &Mobi, n: usize) -> Option<Vec<u8>> {
    let first = m.metadata.mobi.first_image_index as usize;
    let raw = m.raw_records();
    raw.records().get(first + n).map(|r| r.content.to_vec())
}

fn cover(m: &Mobi) -> Option<Vec<u8>> {
    let off = m.metadata.exth.get_record(ExthRecord::CoverOffset)?.first()?;
    if off.len() < 4 {
        return None;
    }
    let n = u32::from_be_bytes([off[0], off[1], off[2], off[3]]) as usize;
    image_record(m, n)
}

pub fn extract_metadata(path: &Path) -> AppResult<ExtractedMeta> {
    let m = open(path)?;
    let lang = format!("{:?}", m.language());
    Ok(ExtractedMeta {
        title: none_if_empty(Some(m.title())),
        author: none_if_empty(m.author()),
        description: none_if_empty(m.description().map(|d| strip_tags(&d))),
        publisher: none_if_empty(m.publisher()),
        published: none_if_empty(m.publish_date()),
        language: if lang == "Neutral" || lang == "Unknown" { None } else { Some(lang) },
        isbn: none_if_empty(m.isbn()),
        cover: cover(&m),
        page_count: None,
        needs_enrich: false,
    })
}

fn sniff_mime(b: &[u8]) -> &'static str {
    match b {
        [0x89, b'P', b'N', b'G', ..] => "image/png",
        [b'G', b'I', b'F', ..] => "image/gif",
        [b'B', b'M', ..] => "image/bmp",
        _ => "image/jpeg",
    }
}

pub fn load(path: &Path) -> AppResult<ReaderDoc> {
    let m = open(path)?;
    let content = m.content_as_string_lossy();
    if content.trim().is_empty() {
        return Err(AppError::Parse("this Kindle book has no readable text".into()));
    }
    let content = strip_scripts(&content);
    // Keep only the body if the file contains a full document.
    let body = match (content.find("<body"), content.rfind("</body>")) {
        (Some(s), Some(e)) if e > s => {
            let open_end = content[s..].find('>').map(|i| s + i + 1).unwrap_or(s);
            content[open_end..e].to_string()
        }
        _ => content,
    };
    // Inline the images referenced by record index (MOBI) or kindle:embed (AZW3).
    let b64 = base64::engine::general_purpose::STANDARD;
    let data_uri = |n: usize| -> Option<String> {
        let bytes = image_record(&m, n)?;
        Some(format!("data:{};base64,{}", sniff_mime(&bytes), b64.encode(&bytes)))
    };
    let recindex = regex::Regex::new(r#"(?i)recindex\s*=\s*["']?0*(\d+)["']?"#).unwrap();
    let body = recindex
        .replace_all(&body, |c: &regex::Captures| {
            let n: usize = c[1].parse().unwrap_or(0);
            match n.checked_sub(1).and_then(data_uri) {
                Some(uri) => format!("src=\"{uri}\""),
                None => String::new(),
            }
        })
        .into_owned();
    let embed = regex::Regex::new(r#"kindle:embed:([0-9A-Va-v]{4})(\?[^"']*)?"#).unwrap();
    let body = embed
        .replace_all(&body, |c: &regex::Captures| {
            let n = usize::from_str_radix(&c[1], 32).unwrap_or(0);
            n.checked_sub(1).and_then(data_uri).unwrap_or_default()
        })
        .into_owned();
    let pagebreak = regex::Regex::new(r"(?i)<mbp:pagebreak\s*/?>").unwrap();
    let mut pieces: Vec<String> = vec![];
    for part in pagebreak.split(&body) {
        if part.trim().is_empty() {
            continue;
        }
        pieces.extend(split_html(part, 120_000));
    }
    // Merge tiny pages so the reader is not chopped into many short chapters.
    let mut chapters: Vec<(Option<String>, String)> = vec![];
    for p in pieces {
        match chapters.last_mut() {
            Some(last) if last.1.len() < 3_000 => last.1.push_str(&p),
            _ => chapters.push((None, p)),
        }
    }
    let lang = format!("{:?}", m.language());
    let sample: String = chapters.iter().take(2).map(|c| c.1.as_str()).collect();
    let rtl = is_rtl_language(&lang) || lang == "Hebrew" || lang == "Arabic" || text_is_rtl(&strip_tags(&sample));
    Ok(ReaderDoc::from_html_chapters(chapters, rtl, lang))
}
