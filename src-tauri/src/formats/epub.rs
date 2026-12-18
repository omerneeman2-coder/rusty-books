//! EPUB 2/3 parsing: metadata, cover, spine and table of contents.

use super::util::{decode_text, is_rtl_language, strip_tags};
use super::{ChapterInfo, ReaderDoc, TocEntry};
use crate::error::{AppError, AppResult};
use crate::models::ExtractedMeta;
use roxmltree::{Document, Node, ParsingOptions};
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

type Archive = zip::ZipArchive<BufReader<File>>;

pub fn open_archive(path: &Path) -> AppResult<Archive> {
    let f = File::open(path)?;
    Ok(zip::ZipArchive::new(BufReader::new(f))?)
}

/// Read one entry; tolerates percent-encoded and case-mismatched names.
pub fn read_entry(zip: &mut Archive, name: &str) -> AppResult<Vec<u8>> {
    const MAX: u64 = 256 * 1024 * 1024;
    let idx = zip.index_for_name(name).or_else(|| {
        let lower = name.to_lowercase();
        (0..zip.len()).find(|&i| zip.name_for_index(i).map(|n| n.to_lowercase() == lower).unwrap_or(false))
    });
    let idx = idx.ok_or_else(|| AppError::NotFound(format!("'{name}' in EPUB")))?;
    let mut f = zip.by_index(idx)?;
    if f.size() > MAX {
        return Err(AppError::Parse(format!("entry {name} is too large")));
    }
    let mut buf = Vec::with_capacity(f.size() as usize);
    f.read_to_end(&mut buf)?;
    Ok(buf)
}

fn parse_xml(text: &str) -> AppResult<Document<'_>> {
    let opts = ParsingOptions { allow_dtd: true, nodes_limit: u32::MAX };
    Ok(Document::parse_with_options(text, opts)?)
}

/// XHTML often uses HTML entities that are illegal in plain XML.
fn xml_safe(s: &str) -> String {
    s.replace("&nbsp;", "&#160;")
        .replace("&mdash;", "&#8212;")
        .replace("&ndash;", "&#8211;")
        .replace("&hellip;", "&#8230;")
        .replace("&rsquo;", "&#8217;")
        .replace("&lsquo;", "&#8216;")
        .replace("&rdquo;", "&#8221;")
        .replace("&ldquo;", "&#8220;")
        .replace("&copy;", "&#169;")
}

fn local<'a>(n: &Node<'a, '_>) -> &'a str {
    n.tag_name().name()
}

fn attr<'a>(n: &Node<'a, '_>, name: &str) -> Option<&'a str> {
    n.attributes().find(|a| a.name() == name).map(|a| a.value())
}

/// Resolve `href` relative to the directory `base` inside the archive.
pub fn resolve(base: &str, href: &str) -> String {
    let href = href.split('#').next().unwrap_or("");
    let href = percent_encoding::percent_decode_str(href).decode_utf8_lossy().into_owned();
    let mut parts: Vec<&str> = if href.starts_with('/') { vec![] } else { base.split('/').filter(|p| !p.is_empty()).collect() };
    for seg in href.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            s => parts.push(s),
        }
    }
    parts.join("/")
}

fn dir_of(path: &str) -> String {
    match path.rfind('/') {
        Some(i) => path[..i + 1].to_string(),
        None => String::new(),
    }
}

struct ManifestItem {
    href: String,
    media_type: String,
    properties: String,
}

struct Package {
    opf_dir: String,
    meta: ExtractedMeta,
    manifest: HashMap<String, ManifestItem>,
    spine: Vec<String>,
    toc_id: Option<String>,
    cover_id: Option<String>,
    rtl: bool,
}

fn read_package(zip: &mut Archive) -> AppResult<Package> {
    let container = decode_text(&read_entry(zip, "META-INF/container.xml")?);
    let doc = parse_xml(&container)?;
    let opf_path = doc
        .descendants()
        .find(|n| local(n) == "rootfile")
        .and_then(|n| attr(&n, "full-path"))
        .ok_or_else(|| AppError::Parse("EPUB has no rootfile".into()))?
        .to_string();
    let opf_text = decode_text(&read_entry(zip, &opf_path)?);
    let opf = parse_xml(&opf_text)?;
    let opf_dir = dir_of(&opf_path);

    let mut meta = ExtractedMeta::default();
    let mut cover_id = None;
    let mut authors: Vec<String> = vec![];
    if let Some(md) = opf.descendants().find(|n| local(n) == "metadata") {
        for n in md.descendants().filter(|n| n.is_element()) {
            let text = n.text().map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
            match local(&n) {
                "title" if meta.title.is_none() => meta.title = text,
                "creator" => {
                    // EPUB2 opf:role / EPUB3 refines; keep authors, skip obvious non-authors.
                    let role = attr(&n, "role").unwrap_or("aut");
                    if let (Some(t), true) = (text, role == "aut" || role.is_empty()) {
                        if !authors.contains(&t) {
                            authors.push(t);
                        }
                    }
                }
                "description" if meta.description.is_none() => meta.description = text.map(|t| strip_tags(&t)),
                "publisher" if meta.publisher.is_none() => meta.publisher = text,
                "date" if meta.published.is_none() => meta.published = text,
                "language" if meta.language.is_none() => meta.language = text,
                "identifier" => {
                    if let Some(t) = text {
                        let digits: String = t.chars().filter(|c| c.is_ascii_digit() || *c == 'X').collect();
                        let scheme = attr(&n, "scheme").unwrap_or("").to_lowercase();
                        if meta.isbn.is_none() && (scheme == "isbn" || t.to_lowercase().contains("isbn") || (digits.len() == 13 && digits.starts_with("97")) || digits.len() == 10 && !t.contains('-') && t.len() == 10) {
                            meta.isbn = Some(digits);
                        }
                    }
                }
                "meta" => {
                    if attr(&n, "name") == Some("cover") {
                        cover_id = attr(&n, "content").map(String::from);
                    }
                }
                _ => {}
            }
        }
    }
    if !authors.is_empty() {
        meta.author = Some(authors.join(", "));
    }

    let mut manifest = HashMap::new();
    for n in opf.descendants().filter(|n| local(n) == "item") {
        if let (Some(id), Some(href)) = (attr(&n, "id"), attr(&n, "href")) {
            manifest.insert(
                id.to_string(),
                ManifestItem {
                    href: resolve(&opf_dir, href),
                    media_type: attr(&n, "media-type").unwrap_or("").to_string(),
                    properties: attr(&n, "properties").unwrap_or("").to_string(),
                },
            );
        }
    }
    let spine_node = opf.descendants().find(|n| local(n) == "spine");
    let toc_id = spine_node.and_then(|s| attr(&s, "toc")).map(String::from);
    let ppd_rtl = spine_node.and_then(|s| attr(&s, "page-progression-direction")) == Some("rtl");
    let spine: Vec<String> = opf
        .descendants()
        .filter(|n| local(n) == "itemref")
        .filter_map(|n| attr(&n, "idref").map(String::from))
        .filter(|id| manifest.contains_key(id))
        .collect();
    let rtl = ppd_rtl || meta.language.as_deref().map(is_rtl_language).unwrap_or(false);
    Ok(Package { opf_dir, meta, manifest, spine, toc_id, cover_id, rtl })
}

fn find_cover_bytes(zip: &mut Archive, pkg: &Package) -> Option<Vec<u8>> {
    let is_img = |m: &ManifestItem| m.media_type.starts_with("image/");
    let candidate = pkg
        .manifest
        .values()
        .find(|m| m.properties.split_whitespace().any(|p| p == "cover-image"))
        .or_else(|| pkg.cover_id.as_ref().and_then(|id| pkg.manifest.get(id)).filter(|m| is_img(m)))
        .or_else(|| {
            pkg.manifest
                .iter()
                .find(|(id, m)| is_img(m) && (id.to_lowercase().contains("cover") || m.href.to_lowercase().contains("cover")))
                .map(|(_, m)| m)
        })
        .map(|m| m.href.clone());
    if let Some(href) = candidate {
        if let Ok(b) = read_entry(zip, &href) {
            return Some(b);
        }
    }
    // Fall back to the first image referenced by the first spine document.
    let first = pkg.spine.first().and_then(|id| pkg.manifest.get(id))?;
    let html = decode_text(&read_entry(zip, &first.href).ok()?);
    let re = regex::Regex::new(r#"(?i)(?:src|xlink:href|href)\s*=\s*["']([^"']+\.(?:jpe?g|png|gif|webp))["']"#).ok()?;
    let src = re.captures(&html)?.get(1)?.as_str().to_string();
    read_entry(zip, &resolve(&dir_of(&first.href), &src)).ok()
}

pub fn extract_metadata(path: &Path) -> AppResult<ExtractedMeta> {
    let mut zip = open_archive(path)?;
    let pkg = read_package(&mut zip)?;
    let cover = find_cover_bytes(&mut zip, &pkg);
    let mut meta = pkg.meta.clone();
    meta.cover = cover;
    Ok(meta)
}

pub fn load(path: &Path) -> AppResult<ReaderDoc> {
    let mut zip = open_archive(path)?;
    let pkg = read_package(&mut zip)?;
    if pkg.spine.is_empty() {
        return Err(AppError::Parse("EPUB has no readable content".into()));
    }
    let chapters: Vec<ChapterInfo> = pkg
        .spine
        .iter()
        .map(|id| ChapterInfo { title: None, href: pkg.manifest[id].href.clone() })
        .collect();
    let index: HashMap<String, usize> = chapters.iter().enumerate().map(|(i, c)| (c.href.clone(), i)).collect();

    // Prefer the EPUB3 navigation document, then the NCX.
    let mut toc = vec![];
    if let Some(nav) = pkg.manifest.values().find(|m| m.properties.split_whitespace().any(|p| p == "nav")) {
        if let Ok(bytes) = read_entry(&mut zip, &nav.href) {
            toc = parse_nav(&decode_text(&bytes), &dir_of(&nav.href), &index);
        }
    }
    if toc.is_empty() {
        let ncx = pkg
            .toc_id
            .as_ref()
            .and_then(|id| pkg.manifest.get(id))
            .or_else(|| pkg.manifest.values().find(|m| m.media_type == "application/x-dtbncx+xml"));
        if let Some(ncx) = ncx {
            if let Ok(bytes) = read_entry(&mut zip, &ncx.href) {
                toc = parse_ncx(&decode_text(&bytes), &dir_of(&ncx.href), &index);
            }
        }
    }
    let _ = &pkg.opf_dir;
    Ok(ReaderDoc {
        kind: "reflow".into(),
        chapters,
        toc,
        dir: if pkg.rtl { "rtl".into() } else { "ltr".into() },
        language: pkg.meta.language.clone().unwrap_or_default(),
        html: vec![],
        epub: true,
        local_base: false,
    })
}

fn toc_target(base: &str, href: &str, index: &HashMap<String, usize>) -> Option<(usize, Option<String>)> {
    let path = resolve(base, href);
    let anchor = href.split_once('#').map(|(_, a)| a.to_string()).filter(|a| !a.is_empty());
    index.get(&path).map(|&i| (i, anchor))
}

fn parse_nav(text: &str, base: &str, index: &HashMap<String, usize>) -> Vec<TocEntry> {
    let text = xml_safe(text);
    let Ok(doc) = parse_xml(&text) else { return vec![] };
    let navs: Vec<Node> = doc.descendants().filter(|n| local(n) == "nav").collect();
    let nav = navs
        .iter()
        .find(|n| n.attributes().any(|a| a.name() == "type" && a.value().split_whitespace().any(|v| v == "toc")))
        .or(navs.first());
    let Some(nav) = nav else { return vec![] };
    let Some(ol) = nav.children().find(|n| local(n) == "ol") else { return vec![] };
    fn walk(ol: Node, base: &str, index: &HashMap<String, usize>) -> Vec<TocEntry> {
        let mut out = vec![];
        for li in ol.children().filter(|n| local(n) == "li") {
            let link = li.children().find(|n| local(n) == "a" || local(n) == "span");
            let label = link
                .map(|a| a.descendants().filter(|t| t.is_text()).filter_map(|t| t.text()).collect::<String>())
                .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
                .unwrap_or_default();
            let children = li.children().find(|n| local(n) == "ol").map(|o| walk(o, base, index)).unwrap_or_default();
            let target = link.and_then(|a| attr(&a, "href")).and_then(|h| toc_target(base, h, index));
            match target {
                Some((chapter, anchor)) => out.push(TocEntry { label, chapter, anchor, children }),
                None if !children.is_empty() => {
                    let first = &children[0];
                    out.push(TocEntry { label, chapter: first.chapter, anchor: first.anchor.clone(), children })
                }
                None => {}
            }
        }
        out
    }
    walk(ol, base, index)
}

fn parse_ncx(text: &str, base: &str, index: &HashMap<String, usize>) -> Vec<TocEntry> {
    let text = xml_safe(text);
    let Ok(doc) = parse_xml(&text) else { return vec![] };
    let Some(map) = doc.descendants().find(|n| local(n) == "navMap") else { return vec![] };
    fn walk(parent: Node, base: &str, index: &HashMap<String, usize>) -> Vec<TocEntry> {
        let mut out = vec![];
        for np in parent.children().filter(|n| local(n) == "navPoint") {
            let label = np
                .children()
                .find(|n| local(n) == "navLabel")
                .and_then(|l| l.descendants().find(|n| local(n) == "text"))
                .and_then(|t| t.text())
                .map(|s| s.trim().to_string())
                .unwrap_or_default();
            let src = np.children().find(|n| local(n) == "content").and_then(|c| attr(&c, "src"));
            let children = walk(np, base, index);
            if let Some((chapter, anchor)) = src.and_then(|s| toc_target(base, s, index)) {
                out.push(TocEntry { label, chapter, anchor, children });
            } else if !children.is_empty() {
                let (c, a) = (children[0].chapter, children[0].anchor.clone());
                out.push(TocEntry { label, chapter: c, anchor: a, children });
            }
        }
        out
    }
    walk(map, base, index)
}

/// Raw bytes of a resource inside the EPUB (images, CSS, fonts, chapters).
pub fn read_resource(path: &Path, inner: &str) -> AppResult<Vec<u8>> {
    let mut zip = open_archive(path)?;
    read_entry(&mut zip, inner)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::io::Write;

    /// Build a small but realistic EPUB3 file (with NCX fallback and a cover).
    pub fn make_epub(path: &Path, title: &str, author: &str, lang: &str) {
        let f = File::create(path).unwrap();
        let mut z = zip::ZipWriter::new(f);
        let stored = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        let opts = zip::write::SimpleFileOptions::default();
        z.start_file("mimetype", stored).unwrap();
        z.write_all(b"application/epub+zip").unwrap();
        z.start_file("META-INF/container.xml", opts).unwrap();
        z.write_all(br#"<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#).unwrap();
        let opf = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id">
<metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
<dc:identifier id="id">urn:isbn:9781718503106</dc:identifier>
<dc:title>{title}</dc:title><dc:creator>{author}</dc:creator><dc:language>{lang}</dc:language>
<dc:publisher>No Starch</dc:publisher><dc:description>&lt;p&gt;A &lt;b&gt;great&lt;/b&gt; book.&lt;/p&gt;</dc:description>
<meta name="cover" content="cover-img"/>
</metadata>
<manifest>
<item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>
<item id="ncx" href="toc.ncx" media-type="application/x-dtbncx+xml"/>
<item id="cover-img" href="images/cover.png" media-type="image/png"/>
<item id="c1" href="text/ch%201.xhtml" media-type="application/xhtml+xml"/>
<item id="c2" href="text/ch2.xhtml" media-type="application/xhtml+xml"/>
</manifest>
<spine toc="ncx"><itemref idref="c1"/><itemref idref="c2"/></spine>
</package>"#
        );
        z.start_file("OEBPS/content.opf", opts).unwrap();
        z.write_all(opf.as_bytes()).unwrap();
        z.start_file("OEBPS/nav.xhtml", opts).unwrap();
        z.write_all(br#"<?xml version="1.0" encoding="UTF-8"?><!DOCTYPE html><html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"><body><nav epub:type="toc"><ol><li><a href="text/ch%201.xhtml">Chapter&nbsp;One</a></li><li><a href="text/ch2.xhtml#s2">Chapter Two</a><ol><li><a href="text/ch2.xhtml#deep">Deep</a></li></ol></li></ol></nav></body></html>"#).unwrap();
        z.start_file("OEBPS/toc.ncx", opts).unwrap();
        z.write_all(br#"<?xml version="1.0"?><ncx xmlns="http://www.daisy.org/z3986/2005/ncx/"><navMap><navPoint id="n1"><navLabel><text>One</text></navLabel><content src="text/ch%201.xhtml"/></navPoint></navMap></ncx>"#).unwrap();
        let mut png = vec![];
        image::DynamicImage::new_rgb8(40, 60).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        z.start_file("OEBPS/images/cover.png", opts).unwrap();
        z.write_all(&png).unwrap();
        z.start_file("OEBPS/text/ch 1.xhtml", opts).unwrap();
        z.write_all(br#"<?xml version="1.0" encoding="UTF-8"?><html xmlns="http://www.w3.org/1999/xhtml"><head><title>c1</title><link rel="stylesheet" href="../style.css"/></head><body class="calibre"><h1>Chapter One</h1><p>Hello <a id="a"/>world.</p><img src="../images/cover.png"/></body></html>"#).unwrap();
        z.start_file("OEBPS/text/ch2.xhtml", opts).unwrap();
        z.write_all(br#"<html><body><h1 id="s2">Chapter Two</h1><p id="deep">Deep text.</p><script>alert(1)</script></body></html>"#).unwrap();
        z.finish().unwrap();
    }

    #[test]
    fn epub_metadata_cover_toc() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("book.epub");
        make_epub(&p, "The Rust Programming Language", "Steve Klabnik", "en");
        let m = extract_metadata(&p).unwrap();
        assert_eq!(m.title.as_deref(), Some("The Rust Programming Language"));
        assert_eq!(m.author.as_deref(), Some("Steve Klabnik"));
        assert_eq!(m.description.as_deref(), Some("A great book."));
        assert_eq!(m.isbn.as_deref(), Some("9781718503106"));
        assert!(m.cover.is_some());
        let doc = load(&p).unwrap();
        assert_eq!(doc.chapters.len(), 2);
        assert_eq!(doc.chapters[0].href, "OEBPS/text/ch 1.xhtml");
        assert_eq!(doc.toc.len(), 2);
        assert_eq!(doc.toc[0].label, "Chapter One");
        assert_eq!(doc.toc[1].anchor.as_deref(), Some("s2"));
        assert_eq!(doc.toc[1].children[0].anchor.as_deref(), Some("deep"));
        assert_eq!(doc.dir, "ltr");
    }

    #[test]
    fn hebrew_epub_is_rtl() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("ספר.epub");
        make_epub(&p, "הנסיך הקטן", "אנטואן דה סנט-אכזופרי", "he");
        let m = extract_metadata(&p).unwrap();
        assert_eq!(m.title.as_deref(), Some("הנסיך הקטן"));
        assert_eq!(load(&p).unwrap().dir, "rtl");
    }

    #[test]
    fn resolve_paths() {
        assert_eq!(resolve("OEBPS/text/", "../images/a%20b.png#x"), "OEBPS/images/a b.png");
        assert_eq!(resolve("", "/abs/x.css"), "abs/x.css");
    }
}
