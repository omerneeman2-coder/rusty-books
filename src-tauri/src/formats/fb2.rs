//! FictionBook 2 (.fb2) parsing and conversion to HTML chapters.

use super::util::{decode_with_label, escape_html, is_rtl_language, strip_tags, text_is_rtl};
use super::ReaderDoc;
use crate::error::{AppError, AppResult};
use crate::models::ExtractedMeta;
use base64::Engine;
use roxmltree::{Document, Node, ParsingOptions};
use std::collections::HashMap;
use std::path::Path;

fn read_text(path: &Path) -> AppResult<String> {
    let bytes = std::fs::read(path)?;
    // Honour the XML declaration's encoding (often windows-1251/1255).
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(200)]).into_owned();
    let label = regex::Regex::new(r#"encoding\s*=\s*["']([^"']+)["']"#)
        .ok()
        .and_then(|r| r.captures(&head).map(|c| c[1].to_string()));
    let text = decode_with_label(&bytes, label.as_deref());
    // roxmltree only accepts &str input; drop the declaration so its encoding is not re-checked.
    let text = match text.find("?>") {
        Some(i) if text.trim_start().starts_with("<?xml") => text[i + 2..].to_string(),
        _ => text,
    };
    Ok(text)
}

fn parse(text: &str) -> AppResult<Document<'_>> {
    Ok(Document::parse_with_options(text, ParsingOptions { allow_dtd: true, nodes_limit: u32::MAX })?)
}

fn name<'a>(n: &Node<'a, '_>) -> &'a str {
    n.tag_name().name()
}

fn child<'a, 'i>(n: Node<'a, 'i>, tag: &str) -> Option<Node<'a, 'i>> {
    n.children().find(|c| name(c) == tag)
}

fn href<'a>(n: &Node<'a, '_>) -> Option<&'a str> {
    n.attributes().find(|a| a.name() == "href").map(|a| a.value())
}

fn text_of(n: Node) -> String {
    n.descendants().filter(|t| t.is_text()).filter_map(|t| t.text()).collect::<Vec<_>>().join(" ").split_whitespace().collect::<Vec<_>>().join(" ")
}

fn binaries(doc: &Document) -> HashMap<String, (String, String)> {
    doc.root_element()
        .children()
        .filter(|n| name(n) == "binary")
        .filter_map(|n| {
            let id = n.attribute("id")?.to_string();
            let ct = n.attribute("content-type").unwrap_or("image/jpeg").to_string();
            let data: String = n.text()?.split_whitespace().collect();
            Some((id, (ct, data)))
        })
        .collect()
}

pub fn extract_metadata(path: &Path) -> AppResult<ExtractedMeta> {
    let text = read_text(path)?;
    let doc = parse(&text)?;
    let root = doc.root_element();
    let mut m = ExtractedMeta::default();
    let desc = child(root, "description").ok_or_else(|| AppError::Parse("FB2 has no description".into()))?;
    if let Some(ti) = child(desc, "title-info") {
        m.title = child(ti, "book-title").map(text_of).filter(|s| !s.is_empty());
        let authors: Vec<String> = ti
            .children()
            .filter(|n| name(n) == "author")
            .map(|a| {
                let parts: Vec<String> = ["first-name", "middle-name", "last-name"]
                    .iter()
                    .filter_map(|t| child(a, t).map(text_of))
                    .filter(|s| !s.is_empty())
                    .collect();
                if parts.is_empty() { child(a, "nickname").map(text_of).unwrap_or_default() } else { parts.join(" ") }
            })
            .filter(|s| !s.is_empty())
            .collect();
        if !authors.is_empty() {
            m.author = Some(authors.join(", "));
        }
        m.description = child(ti, "annotation").map(text_of).map(|s| strip_tags(&s)).filter(|s| !s.is_empty());
        m.language = child(ti, "lang").map(text_of).filter(|s| !s.is_empty());
        m.published = child(ti, "date").map(text_of).filter(|s| !s.is_empty());
        if let Some(cover_ref) = child(ti, "coverpage").and_then(|c| child(c, "image")).and_then(|i| href(&i)) {
            let id = cover_ref.trim_start_matches('#');
            if let Some((_, data)) = binaries(&doc).get(id) {
                m.cover = base64::engine::general_purpose::STANDARD.decode(data).ok();
            }
        }
    }
    if let Some(pi) = child(desc, "publish-info") {
        m.publisher = child(pi, "publisher").map(text_of).filter(|s| !s.is_empty());
        if m.published.is_none() {
            m.published = child(pi, "year").map(text_of).filter(|s| !s.is_empty());
        }
        m.isbn = child(pi, "isbn").map(text_of).filter(|s| !s.is_empty());
    }
    Ok(m)
}

struct Conv<'b> {
    bins: &'b HashMap<String, (String, String)>,
}

impl Conv<'_> {
    fn inline(&self, n: Node, out: &mut String) {
        for c in n.children() {
            if c.is_text() {
                out.push_str(&escape_html(c.text().unwrap_or("")));
                continue;
            }
            match name(&c) {
                "emphasis" => self.wrap("em", c, out),
                "strong" => self.wrap("strong", c, out),
                "strikethrough" => self.wrap("s", c, out),
                "sub" => self.wrap("sub", c, out),
                "sup" => self.wrap("sup", c, out),
                "code" => self.wrap("code", c, out),
                "a" => {
                    let h = href(&c).unwrap_or("");
                    out.push_str(&format!("<a href=\"{}\">", escape_html(h)));
                    self.inline(c, out);
                    out.push_str("</a>");
                }
                "image" => self.image(c, out),
                _ => self.inline(c, out),
            }
        }
    }

    fn wrap(&self, tag: &str, n: Node, out: &mut String) {
        out.push_str(&format!("<{tag}>"));
        self.inline(n, out);
        out.push_str(&format!("</{tag}>"));
    }

    fn image(&self, n: Node, out: &mut String) {
        if let Some((ct, data)) = href(&n).and_then(|h| self.bins.get(h.trim_start_matches('#'))) {
            out.push_str(&format!("<img src=\"data:{ct};base64,{data}\" alt=\"\"/>"));
        }
    }

    fn id_attr(n: &Node) -> String {
        n.attribute("id").map(|i| format!(" id=\"{}\"", escape_html(i))).unwrap_or_default()
    }

    fn block(&self, n: Node, depth: usize, out: &mut String) {
        for c in n.children().filter(|c| c.is_element()) {
            let id = Self::id_attr(&c);
            match name(&c) {
                "title" => {
                    let h = (depth + 1).clamp(1, 4);
                    out.push_str(&format!("<h{h}{id}>"));
                    let mut first = true;
                    for p in c.children().filter(|p| p.is_element()) {
                        if !first {
                            out.push_str("<br/>");
                        }
                        first = false;
                        self.inline(p, out);
                    }
                    out.push_str(&format!("</h{h}>\n"));
                }
                "p" => {
                    out.push_str(&format!("<p{id}>"));
                    self.inline(c, out);
                    out.push_str("</p>\n");
                }
                "subtitle" => {
                    out.push_str(&format!("<h5{id}>"));
                    self.inline(c, out);
                    out.push_str("</h5>\n");
                }
                "empty-line" => out.push_str("<br/>\n"),
                "image" => {
                    out.push_str("<div class=\"fb2-image\">");
                    self.image(c, out);
                    out.push_str("</div>\n");
                }
                "epigraph" | "cite" | "annotation" => {
                    out.push_str(&format!("<blockquote{id}>"));
                    self.block(c, depth, out);
                    out.push_str("</blockquote>\n");
                }
                "text-author" => {
                    out.push_str("<p class=\"text-author\"><em>");
                    self.inline(c, out);
                    out.push_str("</em></p>\n");
                }
                "poem" | "stanza" => {
                    out.push_str(&format!("<div class=\"{}\"{id}>", name(&c)));
                    self.block(c, depth, out);
                    out.push_str("</div>\n");
                }
                "v" => {
                    out.push_str("<p class=\"verse\">");
                    self.inline(c, out);
                    out.push_str("</p>\n");
                }
                "section" => {
                    out.push_str(&format!("<section{id}>"));
                    self.block(c, depth + 1, out);
                    out.push_str("</section>\n");
                }
                "table" => {
                    out.push_str("<table>");
                    for tr in c.children().filter(|r| name(r) == "tr") {
                        out.push_str("<tr>");
                        for td in tr.children().filter(|d| d.is_element()) {
                            let t = if name(&td) == "th" { "th" } else { "td" };
                            out.push_str(&format!("<{t}>"));
                            self.inline(td, out);
                            out.push_str(&format!("</{t}>"));
                        }
                        out.push_str("</tr>");
                    }
                    out.push_str("</table>\n");
                }
                _ => self.block(c, depth, out),
            }
        }
    }
}

pub fn load(path: &Path) -> AppResult<ReaderDoc> {
    let text = read_text(path)?;
    let doc = parse(&text)?;
    let root = doc.root_element();
    let bins = binaries(&doc);
    let conv = Conv { bins: &bins };
    let lang = root
        .descendants()
        .find(|n| name(n) == "lang")
        .map(text_of)
        .unwrap_or_default();
    let mut chapters_html: Vec<(Option<String>, String)> = vec![];
    for body in root.children().filter(|n| name(n) == "body") {
        let is_notes = body.attribute("name").map(|n| n == "notes" || n == "comments").unwrap_or(false);
        let mut intro = String::new();
        let sections: Vec<Node> = body.children().filter(|n| name(n) == "section").collect();
        // Content before the first section (body title, epigraph) forms its own chapter.
        for c in body.children().filter(|c| c.is_element() && name(c) != "section") {
            if name(&c) == "title" {
                intro.push_str("<h1>");
                conv.inline(c, &mut intro);
                intro.push_str("</h1>");
            } else {
                conv.block_single(c, &mut intro);
            }
        }
        if !intro.trim().is_empty() {
            chapters_html.push((None, intro));
        }
        if sections.is_empty() {
            continue;
        }
        for s in sections {
            let title = child(s, "title").map(text_of).filter(|t| !t.is_empty());
            let mut html = format!("<section{}>", Conv::id_attr(&s));
            conv.block(s, 1, &mut html);
            html.push_str("</section>");
            let title = if is_notes && title.is_none() { Some("Notes".into()) } else { title };
            chapters_html.push((title, html));
        }
    }
    if chapters_html.is_empty() {
        return Err(AppError::Parse("FB2 has no readable content".into()));
    }
    let sample: String = chapters_html.iter().take(3).map(|c| c.1.as_str()).collect();
    let rtl = is_rtl_language(&lang) || text_is_rtl(&strip_tags(&sample));
    Ok(ReaderDoc::from_html_chapters(chapters_html, rtl, lang))
}

impl Conv<'_> {
    fn block_single(&self, n: Node, out: &mut String) {
        // Re-use block() by rendering the parent's view of a single child.
        let id = Self::id_attr(&n);
        match name(&n) {
            "epigraph" | "annotation" | "cite" => {
                out.push_str(&format!("<blockquote{id}>"));
                self.block(n, 1, out);
                out.push_str("</blockquote>");
            }
            "image" => self.image(n, out),
            _ => self.block(n, 1, out),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FB2: &str = r##"<?xml version="1.0" encoding="utf-8"?>
<FictionBook xmlns="http://www.gribuser.ru/xml/fictionbook/2.0" xmlns:l="http://www.w3.org/1999/xlink">
<description><title-info><author><first-name>Lev</first-name><last-name>Tolstoy</last-name></author>
<book-title>War and Peace</book-title><annotation><p>Epic.</p></annotation><lang>en</lang>
<coverpage><image l:href="#cover.png"/></coverpage></title-info>
<publish-info><publisher>Penguin</publisher><year>1869</year><isbn>978-0140447934</isbn></publish-info></description>
<body><title><p>War and Peace</p></title>
<section id="s1"><title><p>Chapter 1</p></title><p>Well, <emphasis>Prince</emphasis>.</p><empty-line/><image l:href="#cover.png"/></section>
<section><title><p>Chapter 2</p></title><poem><stanza><v>line</v></stanza></poem></section></body>
<binary id="cover.png" content-type="image/png">iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==</binary>
</FictionBook>"##;

    #[test]
    fn fb2_metadata_and_chapters() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("wp.fb2");
        std::fs::write(&p, FB2).unwrap();
        let m = extract_metadata(&p).unwrap();
        assert_eq!(m.title.as_deref(), Some("War and Peace"));
        assert_eq!(m.author.as_deref(), Some("Lev Tolstoy"));
        assert_eq!(m.publisher.as_deref(), Some("Penguin"));
        assert_eq!(m.description.as_deref(), Some("Epic."));
        assert!(m.cover.is_some());
        let d = load(&p).unwrap();
        assert_eq!(d.chapters.len(), 3);
        assert_eq!(d.chapters[1].title.as_deref(), Some("Chapter 1"));
        assert!(d.html[1].contains("<em>Prince</em>"));
        assert!(d.html[1].contains("data:image/png;base64"));
    }

    #[test]
    fn fb2_windows1251() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("ru.fb2");
        let src = FB2.replace("utf-8", "windows-1251").replace("War and Peace", "Война и мир");
        let (bytes, _, _) = encoding_rs::WINDOWS_1251.encode(&src);
        std::fs::write(&p, &bytes).unwrap();
        assert_eq!(extract_metadata(&p).unwrap().title.as_deref(), Some("Война и мир"));
    }
}
