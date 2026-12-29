//! Plain-text family: TXT, Markdown, HTML and RTF.

use super::util::*;
use super::ReaderDoc;
use crate::error::{AppError, AppResult};
use crate::models::ExtractedMeta;
use std::path::Path;

const MAX_TEXT: u64 = 200 * 1024 * 1024;

fn read(path: &Path) -> AppResult<Vec<u8>> {
    let len = std::fs::metadata(path)?.len();
    if len > MAX_TEXT {
        return Err(AppError::Parse("file is too large to open as text".into()));
    }
    Ok(std::fs::read(path)?)
}

fn finish(chapters_html: Vec<String>, plain_sample: &str) -> ReaderDoc {
    let rtl = text_is_rtl(plain_sample);
    let chapters = chapters_html.into_iter().map(|h| (first_heading(&h), h)).collect();
    ReaderDoc::from_html_chapters(chapters, rtl, String::new())
}

// ───────────── TXT ─────────────

pub fn txt_metadata(path: &Path) -> AppResult<ExtractedMeta> {
    let text = decode_text(&read(path)?);
    let first: String = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("").chars().take(200).collect();
    // Project Gutenberg style headers.
    let mut m = ExtractedMeta::default();
    for line in text.lines().take(60) {
        if let Some(t) = line.strip_prefix("Title:") {
            m.title = Some(t.trim().to_string()).filter(|s| !s.is_empty());
        } else if let Some(a) = line.strip_prefix("Author:") {
            m.author = Some(a.trim().to_string()).filter(|s| !s.is_empty());
        } else if let Some(l) = line.strip_prefix("Language:") {
            m.language = Some(l.trim().to_string()).filter(|s| !s.is_empty());
        }
    }
    if m.title.is_none() && !first.is_empty() && first.len() < 100 {
        // Keep filename-based title; first line is often junk. Only used as description.
    }
    let desc: String = text.split_whitespace().take(60).collect::<Vec<_>>().join(" ");
    if !desc.is_empty() {
        m.description = Some(format!("{desc}…"));
    }
    Ok(m)
}

pub fn txt_load(path: &Path) -> AppResult<ReaderDoc> {
    let text = decode_text(&read(path)?);
    let html = text_to_html(&text);
    Ok(finish(split_html(&html, 80_000), &text))
}

// ───────────── Markdown ─────────────

fn md_html(text: &str) -> String {
    use pulldown_cmark::{html, Options, Parser};
    let parser = Parser::new_ext(text, Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_FOOTNOTES);
    let mut out = String::new();
    html::push_html(&mut out, parser);
    strip_scripts(&out)
}

pub fn md_metadata(path: &Path) -> AppResult<ExtractedMeta> {
    let text = decode_text(&read(path)?);
    let mut m = ExtractedMeta::default();
    // YAML front matter
    if let Some(rest) = text.strip_prefix("---") {
        if let Some(end) = rest.find("\n---") {
            for line in rest[..end].lines() {
                if let Some((k, v)) = line.split_once(':') {
                    let v = v.trim().trim_matches('"').trim_matches('\'').to_string();
                    match k.trim().to_lowercase().as_str() {
                        "title" => m.title = Some(v),
                        "author" => m.author = Some(v),
                        "description" => m.description = Some(v),
                        "lang" | "language" => m.language = Some(v),
                        _ => {}
                    }
                }
            }
        }
    }
    if m.title.is_none() {
        m.title = text.lines().find_map(|l| l.strip_prefix("# ")).map(|t| t.trim().to_string());
    }
    Ok(m)
}

pub fn md_load(path: &Path) -> AppResult<ReaderDoc> {
    let mut text = decode_text(&read(path)?);
    if let Some(rest) = text.strip_prefix("---") {
        if let Some(end) = rest.find("\n---") {
            text = rest[end + 4..].to_string();
        }
    }
    let html = md_html(&text);
    let mut doc = finish(split_html(&html, 80_000), &text);
    doc.local_base = true;
    Ok(doc)
}

// ───────────── HTML ─────────────

fn tag_content<'a>(html: &'a str, tag: &str) -> Option<&'a str> {
    let lower = html.to_ascii_lowercase();
    let s = lower.find(&format!("<{tag}"))?;
    let open_end = lower[s..].find('>')? + s + 1;
    let e = lower[open_end..].find(&format!("</{tag}"))? + open_end;
    Some(&html[open_end..e])
}

fn html_meta(html: &str, name: &str) -> Option<String> {
    let re = regex::Regex::new(&format!(
        r#"(?is)<meta\s+[^>]*name\s*=\s*["']{name}["'][^>]*content\s*=\s*["']([^"']*)["']"#
    ))
    .ok()?;
    re.captures(html).map(|c| decode_entities(&c[1])).filter(|s| !s.trim().is_empty())
}

fn read_html(path: &Path) -> AppResult<String> {
    let bytes = read(path)?;
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(2048)]).to_lowercase();
    let label = regex::Regex::new(r#"charset\s*=\s*["']?([a-z0-9_-]+)"#)
        .ok()
        .and_then(|r| r.captures(&head).map(|c| c[1].to_string()));
    Ok(decode_with_label(&bytes, label.as_deref()))
}

pub fn html_metadata(path: &Path) -> AppResult<ExtractedMeta> {
    let html = read_html(path)?;
    let lang = regex::Regex::new(r#"(?i)<html[^>]*\slang\s*=\s*["']([^"']+)["']"#)
        .ok()
        .and_then(|r| r.captures(&html).map(|c| c[1].to_string()));
    Ok(ExtractedMeta {
        title: tag_content(&html, "title").map(strip_tags).filter(|s| !s.is_empty()),
        author: html_meta(&html, "author"),
        description: html_meta(&html, "description"),
        language: lang,
        ..Default::default()
    })
}

pub fn html_load(path: &Path) -> AppResult<ReaderDoc> {
    let html = read_html(path)?;
    let styles: String = regex::Regex::new(r"(?is)<style\b[^>]*>.*?</style>")
        .unwrap()
        .find_iter(&html)
        .map(|m| m.as_str().to_string())
        .collect();
    let body = tag_content(&html, "body").unwrap_or(&html).to_string();
    let body = expand_self_closing(&strip_scripts(&body));
    let rtl = regex::Regex::new(r#"(?i)<html[^>]*\sdir\s*=\s*["']rtl"#).unwrap().is_match(&html)
        || text_is_rtl(&strip_tags(&body.chars().take(20_000).collect::<String>()));
    let parts = split_html(&body, 150_000);
    let n = parts.len();
    let chapters = parts
        .into_iter()
        .enumerate()
        .map(|(i, h)| (first_heading(&h), if i == 0 && n >= 1 { format!("{styles}{h}") } else { h }))
        .collect();
    let mut doc = ReaderDoc::from_html_chapters(chapters, rtl, String::new());
    doc.local_base = true;
    Ok(doc)
}

// ───────────── RTF ─────────────

/// A small RTF reader: extracts text and paragraphs, handles code pages
/// (e.g. \ansicpg1255 Hebrew), \'hh escapes and \uN unicode.
pub fn rtf_to_text(src: &[u8]) -> AppResult<String> {
    if !src.starts_with(b"{\\rtf") {
        return Err(AppError::Parse("not a valid RTF file".into()));
    }
    let mut out = String::new();
    let mut enc = encoding_rs::WINDOWS_1252;
    let mut pending: Vec<u8> = vec![];
    // Stack of (skip_destination, unicode_skip_count)
    let mut stack: Vec<(bool, usize)> = vec![(false, 1)];
    let mut skip_chars = 0usize;
    let mut i = 0;
    let flush = |pending: &mut Vec<u8>, out: &mut String, enc: &'static encoding_rs::Encoding| {
        if !pending.is_empty() {
            out.push_str(&enc.decode_without_bom_handling(pending).0);
            pending.clear();
        }
    };
    const SKIP_DEST: &[&str] = &[
        "fonttbl", "colortbl", "stylesheet", "info", "pict", "header", "footer", "headerl", "headerr", "footerl",
        "footerr", "object", "themedata", "colorschememapping", "latentstyles", "datastore", "xmlnstbl",
        "listtable", "listoverridetable", "rsidtbl", "generator", "filetbl", "revtbl", "fldinst", "shp",
    ];
    while i < src.len() {
        let c = src[i];
        let skipping = stack.last().map(|s| s.0).unwrap_or(false);
        match c {
            b'{' => {
                flush(&mut pending, &mut out, enc);
                let top = *stack.last().unwrap_or(&(false, 1));
                stack.push(top);
                i += 1;
            }
            b'}' => {
                flush(&mut pending, &mut out, enc);
                stack.pop();
                if stack.is_empty() {
                    break;
                }
                i += 1;
            }
            b'\\' => {
                i += 1;
                if i >= src.len() {
                    break;
                }
                let n = src[i];
                if n.is_ascii_alphabetic() {
                    let start = i;
                    while i < src.len() && src[i].is_ascii_alphabetic() {
                        i += 1;
                    }
                    let word = std::str::from_utf8(&src[start..i]).unwrap_or("");
                    let mut num: Option<i32> = None;
                    let nstart = i;
                    if i < src.len() && (src[i] == b'-' || src[i].is_ascii_digit()) {
                        i += 1;
                        while i < src.len() && src[i].is_ascii_digit() {
                            i += 1;
                        }
                        num = std::str::from_utf8(&src[nstart..i]).ok().and_then(|s| s.parse().ok());
                    }
                    if i < src.len() && src[i] == b' ' {
                        i += 1;
                    }
                    if skip_chars > 0 {
                        skip_chars -= 1;
                        continue;
                    }
                    match word {
                        "ansicpg" => {
                            if let Some(cp) = num {
                                if let Some(e) = encoding_rs::Encoding::for_label(format!("windows-{cp}").as_bytes()) {
                                    enc = e;
                                }
                            }
                        }
                        _ if SKIP_DEST.contains(&word) => {
                            if let Some(top) = stack.last_mut() {
                                top.0 = true;
                            }
                        }
                        "par" | "line" | "sect" | "page" if !skipping => {
                            flush(&mut pending, &mut out, enc);
                            out.push('\n');
                        }
                        "tab" if !skipping => {
                            flush(&mut pending, &mut out, enc);
                            out.push('\t');
                        }
                        "uc" => {
                            if let Some(top) = stack.last_mut() {
                                top.1 = num.unwrap_or(1).max(0) as usize;
                            }
                        }
                        "u" if !skipping => {
                            flush(&mut pending, &mut out, enc);
                            if let Some(v) = num {
                                let v = if v < 0 { v + 65536 } else { v } as u32;
                                if let Some(ch) = char::from_u32(v) {
                                    out.push(ch);
                                }
                            }
                            skip_chars = stack.last().map(|s| s.1).unwrap_or(1);
                        }
                        "emdash" if !skipping => out.push('—'),
                        "endash" if !skipping => out.push('–'),
                        "lquote" if !skipping => out.push('‘'),
                        "rquote" if !skipping => out.push('’'),
                        "ldblquote" if !skipping => out.push('“'),
                        "rdblquote" if !skipping => out.push('”'),
                        "bullet" if !skipping => out.push('•'),
                        _ => {}
                    }
                } else if n == b'\'' {
                    if i + 2 < src.len() {
                        let hex = std::str::from_utf8(&src[i + 1..i + 3]).unwrap_or("00");
                        i += 3;
                        if skip_chars > 0 {
                            skip_chars -= 1;
                            continue;
                        }
                        if let (Ok(b), false) = (u8::from_str_radix(hex, 16), skipping) {
                            pending.push(b);
                        }
                    } else {
                        break;
                    }
                } else if n == b'*' {
                    if let Some(top) = stack.last_mut() {
                        top.0 = true;
                    }
                    i += 1;
                } else {
                    // Escaped literal: \\ \{ \} or control symbols like \~ \-
                    if !skipping {
                        match n {
                            b'\\' | b'{' | b'}' => pending.push(n),
                            b'~' => {
                                flush(&mut pending, &mut out, enc);
                                out.push('\u{a0}');
                            }
                            b'\n' | b'\r' => {
                                flush(&mut pending, &mut out, enc);
                                out.push('\n');
                            }
                            _ => {}
                        }
                    }
                    i += 1;
                }
            }
            b'\r' | b'\n' => i += 1,
            _ => {
                if skip_chars > 0 {
                    skip_chars -= 1;
                } else if !skipping {
                    pending.push(c);
                }
                i += 1;
            }
        }
    }
    flush(&mut pending, &mut out, enc);
    Ok(out)
}

pub fn rtf_metadata(path: &Path) -> AppResult<ExtractedMeta> {
    let src = read(path)?;
    let s = String::from_utf8_lossy(&src);
    let grab = |field: &str| -> Option<String> {
        let re = regex::Regex::new(&format!(r"\{{\\{field}\s+([^{{}}\\]*)\}}")).ok()?;
        re.captures(&s).map(|c| c[1].trim().to_string()).filter(|t| !t.is_empty())
    };
    let text = rtf_to_text(&src)?;
    let desc: String = text.split_whitespace().take(60).collect::<Vec<_>>().join(" ");
    Ok(ExtractedMeta {
        title: grab("title"),
        author: grab("author"),
        description: if desc.is_empty() { None } else { Some(format!("{desc}…")) },
        ..Default::default()
    })
}

pub fn rtf_load(path: &Path) -> AppResult<ReaderDoc> {
    let text = rtf_to_text(&read(path)?)?;
    // RTF paragraphs are single newlines.
    let paragraphs = text.replace('\n', "\n\n");
    let html = text_to_html(&paragraphs);
    Ok(finish(split_html(&html, 80_000), &text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rtf_basic_and_hebrew() {
        let rtf = br"{\rtf1\ansi\ansicpg1255{\fonttbl{\f0 Arial;}}{\info{\title My Doc}{\author Dana}}\f0 Hello \b world\b0\par \'f9\'ec\'e5\'ed\par \u1488?\u1489?}";
        let t = rtf_to_text(rtf).unwrap();
        assert!(t.contains("Hello world"), "{t}");
        assert!(t.contains("שלום"), "{t}");
        assert!(t.contains("אב"), "{t}");
        assert!(!t.contains("Arial"));
        assert!(!t.contains("My Doc"));
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a.rtf");
        std::fs::write(&p, rtf).unwrap();
        let m = rtf_metadata(&p).unwrap();
        assert_eq!(m.title.as_deref(), Some("My Doc"));
        assert_eq!(m.author.as_deref(), Some("Dana"));
        assert!(rtf_load(&p).is_ok());
        assert!(rtf_to_text(b"not rtf").is_err());
    }

    #[test]
    fn txt_and_md() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a.txt");
        std::fs::write(&p, "Title: Alice\nAuthor: Lewis Carroll\n\nCHAPTER I\n\nDown the rabbit hole.").unwrap();
        let m = txt_metadata(&p).unwrap();
        assert_eq!(m.title.as_deref(), Some("Alice"));
        assert_eq!(m.author.as_deref(), Some("Lewis Carroll"));
        let d = txt_load(&p).unwrap();
        assert!(d.html.concat().contains("<h2>CHAPTER I</h2>"));
        let md = dir.path().join("b.md");
        std::fs::write(&md, "---\ntitle: Notes\nauthor: Me\n---\n# Heading\n\nSome *text*.").unwrap();
        assert_eq!(md_metadata(&md).unwrap().title.as_deref(), Some("Notes"));
        assert!(md_load(&md).unwrap().html[0].contains("<em>text</em>"));
        let heb = dir.path().join("h.txt");
        std::fs::write(&heb, "שלום עולם. זהו ספר בעברית עם הרבה מילים.").unwrap();
        assert_eq!(txt_load(&heb).unwrap().dir, "rtl");
    }

    #[test]
    fn html_doc() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a.html");
        std::fs::write(&p, r#"<html lang="en"><head><meta charset="utf-8"><title>Page</title><meta name="author" content="Ann"><style>p{color:red}</style></head><body><h1>Hi</h1><p>x<script>bad()</script></p></body></html>"#).unwrap();
        let m = html_metadata(&p).unwrap();
        assert_eq!(m.title.as_deref(), Some("Page"));
        assert_eq!(m.author.as_deref(), Some("Ann"));
        let d = html_load(&p).unwrap();
        assert!(!d.html[0].contains("bad()"));
        assert!(d.html[0].contains("color:red"));
    }
}
