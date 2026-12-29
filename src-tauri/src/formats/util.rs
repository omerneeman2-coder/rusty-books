//! Text helpers shared by the format parsers.

use regex::Regex;
use std::sync::OnceLock;

pub fn escape_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 16);
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

fn re(cell: &'static OnceLock<Regex>, pat: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pat).expect("valid regex"))
}

/// Strip tags and decode the most common entities. Used for descriptions.
pub fn strip_tags(s: &str) -> String {
    static TAG: OnceLock<Regex> = OnceLock::new();
    static BLOCK: OnceLock<Regex> = OnceLock::new();
    let s = re(&BLOCK, r"(?i)</p>|<br\s*/?>|</div>").replace_all(s, "\n");
    let s = re(&TAG, r"<[^>]*>").replace_all(&s, "");
    let s = decode_entities(&s);
    collapse_ws(&s)
}

pub fn decode_entities(s: &str) -> String {
    static ENT: OnceLock<Regex> = OnceLock::new();
    re(&ENT, r"&(#x[0-9a-fA-F]+|#[0-9]+|[a-zA-Z]+);")
        .replace_all(s, |c: &regex::Captures| {
            let e = &c[1];
            let ch = if let Some(h) = e.strip_prefix("#x").or_else(|| e.strip_prefix("#X")) {
                u32::from_str_radix(h, 16).ok().and_then(char::from_u32)
            } else if let Some(d) = e.strip_prefix('#') {
                d.parse::<u32>().ok().and_then(char::from_u32)
            } else {
                match e {
                    "amp" => Some('&'),
                    "lt" => Some('<'),
                    "gt" => Some('>'),
                    "quot" => Some('"'),
                    "apos" => Some('\''),
                    "nbsp" => Some('\u{a0}'),
                    "mdash" => Some('—'),
                    "ndash" => Some('–'),
                    "hellip" => Some('…'),
                    "rsquo" => Some('’'),
                    "lsquo" => Some('‘'),
                    "rdquo" => Some('”'),
                    "ldquo" => Some('“'),
                    _ => None,
                }
            };
            ch.map(String::from).unwrap_or_else(|| c[0].to_string())
        })
        .into_owned()
}

/// Collapse runs of spaces but keep paragraph breaks.
pub fn collapse_ws(s: &str) -> String {
    s.split('\n')
        .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Decode a byte buffer of unknown encoding (BOM, UTF-8, then detection —
/// which handles legacy Hebrew windows-1255 / Cyrillic windows-1251 files).
pub fn decode_text(bytes: &[u8]) -> String {
    if let Some((enc, bom_len)) = encoding_rs::Encoding::for_bom(bytes) {
        return enc.decode_without_bom_handling(&bytes[bom_len..]).0.into_owned();
    }
    if let Ok(s) = std::str::from_utf8(bytes) {
        return s.to_string();
    }
    let mut det = chardetng::EncodingDetector::new(chardetng::Iso2022JpDetection::Deny);
    det.feed(bytes, true);
    let enc = det.guess(None, chardetng::Utf8Detection::Allow);
    enc.decode_without_bom_handling(bytes).0.into_owned()
}

pub fn decode_with_label(bytes: &[u8], label: Option<&str>) -> String {
    if let Some(enc) = label.and_then(|l| encoding_rs::Encoding::for_label(l.trim().as_bytes())) {
        if encoding_rs::Encoding::for_bom(bytes).is_none() {
            return enc.decode_without_bom_handling(bytes).0.into_owned();
        }
    }
    decode_text(bytes)
}

pub fn is_rtl_language(lang: &str) -> bool {
    let l = lang.trim().to_ascii_lowercase();
    let primary = l.split(['-', '_']).next().unwrap_or("");
    matches!(primary, "he" | "iw" | "ar" | "fa" | "ur" | "yi" | "ps" | "sd" | "ug" | "dv")
}

/// Heuristic: is most of the letter content Hebrew/Arabic?
pub fn text_is_rtl(s: &str) -> bool {
    let (mut rtl, mut ltr) = (0usize, 0usize);
    for c in s.chars().take(20_000) {
        match c as u32 {
            0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF => rtl += 1,
            _ if c.is_alphabetic() => ltr += 1,
            _ => {}
        }
    }
    rtl > 0 && rtl * 2 > ltr
}

/// XHTML allows `<div/>`; HTML parsers treat that as an open tag and break the
/// layout. Expand self-closing non-void elements to explicit pairs.
pub fn expand_self_closing(html: &str) -> String {
    static SC: OnceLock<Regex> = OnceLock::new();
    re(&SC, r"<([a-zA-Z][\w:.-]*)(\s[^<>]*?)?\s*/>")
        .replace_all(html, |c: &regex::Captures| {
            let tag = &c[1];
            let attrs = c.get(2).map(|m| m.as_str()).unwrap_or("");
            const VOID: &[&str] = &[
                "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param",
                "source", "track", "wbr",
            ];
            if VOID.contains(&tag.to_ascii_lowercase().as_str()) {
                format!("<{tag}{attrs}/>")
            } else {
                format!("<{tag}{attrs}></{tag}>")
            }
        })
        .into_owned()
}

pub fn strip_scripts(html: &str) -> String {
    static SCRIPT: OnceLock<Regex> = OnceLock::new();
    static ONATTR: OnceLock<Regex> = OnceLock::new();
    let s = re(&SCRIPT, r"(?is)<script\b.*?</script\s*>|<script\b[^>]*/>").replace_all(html, "");
    re(&ONATTR, r#"(?i)\son[a-z]+\s*=\s*("[^"]*"|'[^']*')"#)
        .replace_all(&s, "")
        .into_owned()
}

/// Split a large HTML document into chapters at <h1>/<h2> boundaries,
/// falling back to size-based splits so single chapters stay small.
pub fn split_html(html: &str, max_len: usize) -> Vec<String> {
    static HEAD: OnceLock<Regex> = OnceLock::new();
    let head = re(&HEAD, r"(?i)<h[12][\s>]");
    let mut cuts: Vec<usize> = head.find_iter(html).map(|m| m.start()).filter(|&i| i > 0).collect();
    cuts.insert(0, 0);
    cuts.push(html.len());
    let mut parts = vec![];
    for w in cuts.windows(2) {
        let piece = &html[w[0]..w[1]];
        if piece.trim().is_empty() {
            continue;
        }
        parts.extend(split_by_size(piece, max_len));
    }
    // Merge tiny fragments (e.g. a heading followed immediately by another heading).
    let mut merged: Vec<String> = vec![];
    for p in parts {
        match merged.last_mut() {
            Some(last) if last.len() < 400 => last.push_str(&p),
            _ => merged.push(p),
        }
    }
    if merged.is_empty() {
        merged.push(String::new());
    }
    merged
}

fn split_by_size(html: &str, max_len: usize) -> Vec<String> {
    if html.len() <= max_len {
        return vec![html.to_string()];
    }
    let mut out = vec![];
    let mut start = 0;
    while html.len() - start > max_len {
        let window_end = floor_char(html, start + max_len);
        // Prefer splitting right after a closing paragraph tag.
        let cut = html[start..window_end]
            .rfind("</p>")
            .map(|i| start + i + 4)
            .filter(|&c| c > start + max_len / 4)
            .unwrap_or_else(|| outside_tag(html, start, window_end));
        out.push(html[start..cut].to_string());
        start = cut;
    }
    if start < html.len() {
        out.push(html[start..].to_string());
    }
    out
}

/// Move a cut at `cut` so it never lands inside a tag. A cut inside `<img src="data:…">`
/// (MOBI images are inlined as data URIs) broke the image and showed its data as text.
/// Prefer cutting just before the tag; if the tag itself starts the piece (a tag longer
/// than the size limit), cut just after it instead.
fn outside_tag(html: &str, start: usize, cut: usize) -> usize {
    let piece = &html[start..cut];
    match (piece.rfind('<'), piece.rfind('>')) {
        (Some(lt), gt) if gt.map_or(true, |g| g < lt) => {
            if lt > 0 {
                start + lt
            } else {
                html[cut..].find('>').map(|i| cut + i + 1).unwrap_or(html.len())
            }
        }
        _ => cut,
    }
}

fn floor_char(s: &str, mut i: usize) -> usize {
    if i >= s.len() {
        return s.len();
    }
    while !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

/// First heading's text, used as a chapter title for converted formats.
pub fn first_heading(html: &str) -> Option<String> {
    static H: OnceLock<Regex> = OnceLock::new();
    re(&H, r"(?is)<h[1-3][^>]*>(.*?)</h[1-3]>")
        .captures(html)
        .map(|c| strip_tags(&c[1]))
        .filter(|t| !t.is_empty())
        .map(|t| t.chars().take(120).collect())
}

pub fn title_from_filename(path: &std::path::Path) -> String {
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("Untitled");
    let t = stem.replace(['_', '.'], " ");
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.is_empty() { "Untitled".into() } else { t }
}

/// Plain text → HTML paragraphs.
pub fn text_to_html(text: &str) -> String {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let has_blank_lines = text.contains("\n\n");
    let mut out = String::with_capacity(text.len() + text.len() / 8);
    let blocks: Vec<&str> = if has_blank_lines { text.split("\n\n").collect() } else { text.split('\n').collect() };
    for b in blocks {
        let b = b.trim();
        if b.is_empty() {
            continue;
        }
        let inner = escape_html(b).replace('\n', "<br/>");
        if looks_like_heading(b) {
            out.push_str(&format!("<h2>{inner}</h2>\n"));
        } else {
            out.push_str(&format!("<p>{inner}</p>\n"));
        }
    }
    out
}

fn looks_like_heading(line: &str) -> bool {
    static H: OnceLock<Regex> = OnceLock::new();
    !line.contains('\n')
        && line.chars().count() < 70
        && re(&H, r"(?i)^(chapter|part|book|prologue|epilogue|פרק|חלק|глава|часть)\b").is_match(line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn self_closing_expansion() {
        assert_eq!(expand_self_closing(r#"<div class="a"/><br/>"#), r#"<div class="a"></div><br/>"#);
        assert_eq!(expand_self_closing("<a id=\"x\" />"), "<a id=\"x\"></a>");
    }

    #[test]
    fn hebrew_detection_and_decoding() {
        assert!(text_is_rtl("שלום עולם, this is"));
        assert!(!text_is_rtl("Hello world"));
        assert!(is_rtl_language("he-IL"));
        let (bytes, _, _) = encoding_rs::WINDOWS_1255.encode("ספר טוב מאוד ומעניין, שלום לכולם וגם שבת שלום");
        assert!(decode_text(&bytes).contains("ספר"));
    }

    #[test]
    fn scripts_removed() {
        let s = strip_scripts(r#"<p onclick="x()">a</p><script>alert(1)</script>"#);
        assert_eq!(s, "<p>a</p>");
    }

    #[test]
    fn size_split_never_cuts_inside_a_tag() {
        let img = format!("<img src=\"data:image/jpeg;base64,{}\"/>", "A".repeat(5000));
        let html = format!("<p>intro</p>{img}<p>after</p>{}", "<p>lorem ipsum</p>".repeat(300));
        let parts = split_by_size(&html, 2000);
        assert_eq!(parts.concat(), html);
        assert!(parts.iter().any(|p| p.contains(&img)), "the image tag stays whole");
        let plain = "<b>x</b>".repeat(1000);
        assert_eq!(split_by_size(&plain, 500).concat(), plain);
    }

    #[test]
    fn splitting() {
        let html = "<h1>A</h1><p>x</p>".repeat(1) + &"<h2>B</h2>".to_string() + &"<p>lorem ipsum</p>".repeat(500);
        let parts = split_html(&html, 2000);
        assert!(parts.len() > 2);
        assert_eq!(parts.concat(), html);
    }
}
