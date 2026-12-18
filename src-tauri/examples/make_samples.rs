//! Generates real sample books (EPUB, PDF, FB2, TXT, MD, HTML, RTF) for manual
//! and end-to-end testing. Run: `cargo run --example make_samples -- <out-dir>`
//! All text is original filler written for testing.

use std::fs::File;
use std::io::Write;
use std::path::Path;

const PARA: &[&str] = &[
    "The lighthouse keeper counted the ships at dusk, writing each name in a ledger whose pages had gone soft with salt.",
    "Ownership is a promise: exactly one part of the program is responsible for a value, and when that part is done, the value is gone.",
    "She borrowed the map for an afternoon and returned it three years later, annotated in four colours of ink.",
    "A good type system is a conversation with a patient colleague who refuses to let you ship a mistake.",
    "Rain kept the market quiet, so the bookseller rearranged the shelves by the colour of their spines.",
    "Every loop ends eventually, if only because the person waiting for it decides to go home.",
];

fn paragraphs(seed: usize, n: usize) -> Vec<String> {
    (0..n)
        .map(|i| {
            let a = PARA[(seed + i) % PARA.len()];
            let b = PARA[(seed * 3 + i * 5 + 1) % PARA.len()];
            format!("{a} {b}")
        })
        .collect()
}

fn cover_png(title: &str, rgb: [u8; 3]) -> Vec<u8> {
    let mut img = image::RgbImage::from_pixel(600, 900, image::Rgb(rgb));
    // simple decorative bands so covers are recognisable
    for y in 0..900u32 {
        for x in 0..600u32 {
            let band = (y / 60 + title.len() as u32) % 7 == 0 || (x > 60 && x < 70);
            if band {
                img.put_pixel(x, y, image::Rgb([rgb[0].saturating_add(40), rgb[1].saturating_add(40), rgb[2].saturating_add(40)]));
            }
        }
    }
    let mut out = vec![];
    image::DynamicImage::ImageRgb8(img).write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png).unwrap();
    out
}

fn epub(path: &Path, title: &str, author: &str, lang: &str, chapters: &[(String, Vec<String>)], rgb: [u8; 3], rtl: bool) {
    let f = File::create(path).unwrap();
    let mut z = zip::ZipWriter::new(f);
    let stored = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    let o = zip::write::SimpleFileOptions::default();
    z.start_file("mimetype", stored).unwrap();
    z.write_all(b"application/epub+zip").unwrap();
    z.start_file("META-INF/container.xml", o).unwrap();
    z.write_all(br#"<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#).unwrap();
    let mut manifest = String::new();
    let mut spine = String::new();
    let mut nav = String::new();
    for (i, (ct, paras)) in chapters.iter().enumerate() {
        manifest += &format!(r#"<item id="c{i}" href="text/chapter{i}.xhtml" media-type="application/xhtml+xml"/>"#);
        spine += &format!(r#"<itemref idref="c{i}"/>"#);
        nav += &format!(r#"<li><a href="text/chapter{i}.xhtml">{ct}</a></li>"#);
        let body: String = paras.iter().map(|p| format!("<p>{p}</p>\n")).collect();
        let img = if i == 0 { r#"<div class="fig"><img src="../images/cover.png" alt="cover"/></div>"# } else { "" };
        let x = format!(
            r#"<?xml version="1.0" encoding="utf-8"?><!DOCTYPE html><html xmlns="http://www.w3.org/1999/xhtml" xml:lang="{lang}"><head><title>{ct}</title><link rel="stylesheet" type="text/css" href="../style.css"/></head><body><h1 id="top">{ct}</h1>{img}{body}<p><a href="chapter{n}.xhtml#top">Next chapter link</a></p></body></html>"#,
            n = (i + 1) % chapters.len()
        );
        z.start_file(format!("OEBPS/text/chapter{i}.xhtml"), o).unwrap();
        z.write_all(x.as_bytes()).unwrap();
    }
    let ppd = if rtl { r#" page-progression-direction="rtl""# } else { "" };
    let opf = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="uid"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:identifier id="uid">urn:uuid:{title_len}-sample</dc:identifier><dc:title>{title}</dc:title><dc:creator>{author}</dc:creator><dc:language>{lang}</dc:language><dc:publisher>Rusty Books Samples</dc:publisher><dc:date>2024-05-01</dc:date><dc:description>A sample book generated to test Rusty Books. It has {n} chapters, a cover image and a table of contents.</dc:description><meta name="cover" content="cover"/></metadata><manifest><item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/><item id="css" href="style.css" media-type="text/css"/><item id="cover" href="images/cover.png" media-type="image/png" properties="cover-image"/>{manifest}</manifest><spine{ppd}>{spine}</spine></package>"#,
        title_len = title.len(),
        n = chapters.len()
    );
    z.start_file("OEBPS/content.opf", o).unwrap();
    z.write_all(opf.as_bytes()).unwrap();
    z.start_file("OEBPS/nav.xhtml", o).unwrap();
    z.write_all(format!(r#"<?xml version="1.0" encoding="utf-8"?><html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"><head><title>Contents</title></head><body><nav epub:type="toc"><h1>Contents</h1><ol>{nav}</ol></nav></body></html>"#).as_bytes()).unwrap();
    z.start_file("OEBPS/style.css", o).unwrap();
    z.write_all(b"h1{text-align:center;margin:1em 0} .fig{text-align:center} .fig img{width:40%}").unwrap();
    z.start_file("OEBPS/images/cover.png", o).unwrap();
    z.write_all(&cover_png(title, rgb)).unwrap();
    z.finish().unwrap();
}

fn pdf_escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('(', "\\(").replace(')', "\\)")
}

/// A valid multi-page PDF with real text, an outline-free page tree and an Info dictionary.
fn pdf(path: &Path, title: &str, author: &str, pages: usize) {
    let mut objs: Vec<String> = vec![];
    // 1 catalog, 2 pages, 3 font, 4 info, then (content, page) pairs
    let first_page_obj = 5;
    let kids: Vec<String> = (0..pages).map(|i| format!("{} 0 R", first_page_obj + i * 2 + 1)).collect();
    objs.push("<< /Type /Catalog /Pages 2 0 R >>".into());
    objs.push(format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), pages));
    objs.push("<< /Type /Font /Subtype /Type1 /BaseFont /Times-Roman >>".into());
    objs.push(format!("<< /Title ({}) /Author ({}) /Producer (Rusty Books sample generator) >>", pdf_escape(title), pdf_escape(author)));
    for p in 0..pages {
        let mut text = String::new();
        if p == 0 {
            text += &format!("BT /F1 30 Tf 72 680 Td ({}) Tj ET\n", pdf_escape(title));
            text += &format!("BT /F1 16 Tf 72 640 Td (by {}) Tj ET\n", pdf_escape(author));
        } else {
            text += &format!("BT /F1 20 Tf 72 720 Td (Chapter {}) Tj ET\n", p);
            let mut y = 690;
            for para in paragraphs(p, 6) {
                for line in wrap(&para, 82) {
                    text += &format!("BT /F1 11 Tf 72 {y} Td ({}) Tj ET\n", pdf_escape(&line));
                    y -= 15;
                }
                y -= 8;
            }
        }
        text += &format!("BT /F1 9 Tf 290 40 Td ({}) Tj ET\n", p + 1);
        objs.push(format!("<< /Length {} >>\nstream\n{}endstream", text.len(), text));
        objs.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 3 0 R >> >> /Contents {} 0 R >>",
            first_page_obj + p * 2
        ));
    }
    let mut out = b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let mut offsets = vec![];
    for (i, o) in objs.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{}\nendobj\n", i + 1, o).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for off in offsets {
        out.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R /Info 4 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1).as_bytes());
    std::fs::write(path, out).unwrap();
}

fn wrap(s: &str, width: usize) -> Vec<String> {
    let mut lines = vec![];
    let mut cur = String::new();
    for w in s.split_whitespace() {
        if cur.len() + w.len() + 1 > width && !cur.is_empty() {
            lines.push(std::mem::take(&mut cur));
        }
        if !cur.is_empty() {
            cur.push(' ');
        }
        cur.push_str(w);
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| "samples".into());
    let out = Path::new(&out);
    std::fs::create_dir_all(out.join("Series")).unwrap();
    let chapters = |n: usize, seed: usize| -> Vec<(String, Vec<String>)> {
        (0..n).map(|i| (format!("Chapter {}", i + 1), paragraphs(seed + i, 14))).collect()
    };
    for (i, (t, c)) in [("Learning Rust, Part One", [150u8, 70, 45]), ("Learning Rust, Part Two", [60, 90, 140]), ("Learning Rust, Part Three", [70, 120, 90])].iter().enumerate() {
        epub(&out.join("Series").join(format!("learning-rust-{}.epub", i + 1)), t, "Ada Example", "en", &chapters(5, i * 7), *c, false);
    }
    epub(&out.join("The Lighthouse Ledger.epub"), "The Lighthouse Ledger", "Morgan Sample", "en", &chapters(8, 3), [40, 60, 80], false);
    let heb: Vec<(String, Vec<String>)> = (1..=4)
        .map(|i| {
            (
                format!("פרק {i}"),
                (0..12).map(|k| format!("זוהי פסקה מספר {k} בפרק {i}. שומר המגדלור ספר את הספינות בשעת בין הערביים, וכתב כל שם במחברת שדפיה התרככו ממלח הים.")).collect(),
            )
        })
        .collect();
    epub(&out.join("ספר לדוגמה.epub"), "ספר לדוגמה בעברית", "מחבר לדוגמה", "he", &heb, [90, 50, 80], true);
    pdf(&out.join("Field Notes on Systems.pdf"), "Field Notes on Systems", "Robin Placeholder", 24);
    pdf(&out.join("scan_0042_final.pdf"), "", "", 3);
    std::fs::write(
        out.join("A Quiet Market.fb2"),
        format!(
            r#"<?xml version="1.0" encoding="utf-8"?><FictionBook xmlns="http://www.gribuser.ru/xml/fictionbook/2.0" xmlns:l="http://www.w3.org/1999/xlink"><description><title-info><author><first-name>Sam</first-name><last-name>Fictional</last-name></author><book-title>A Quiet Market</book-title><annotation><p>A short FictionBook sample.</p></annotation><lang>en</lang></title-info></description><body><title><p>A Quiet Market</p></title>{}</body></FictionBook>"#,
            (1..=3).map(|i| format!("<section><title><p>Part {i}</p></title>{}</section>", paragraphs(i, 10).iter().map(|p| format!("<p>{p}</p>")).collect::<String>())).collect::<String>()
        ),
    )
    .unwrap();
    std::fs::write(
        out.join("notes-on-patience.txt"),
        format!("Title: Notes on Patience\nAuthor: Lee Testcase\n\nCHAPTER I\n\n{}\n\nCHAPTER II\n\n{}", paragraphs(1, 12).join("\n\n"), paragraphs(2, 12).join("\n\n")),
    )
    .unwrap();
    std::fs::write(out.join("markdown-handbook.md"), format!("---\ntitle: A Markdown Handbook\nauthor: Kim Draft\n---\n# Introduction\n\n{}\n\n## Lists\n\n- one\n- two\n\n# Second Part\n\n{}", paragraphs(3, 6).join("\n\n"), paragraphs(4, 6).join("\n\n"))).unwrap();
    std::fs::write(out.join("essay.html"), format!("<html lang=\"en\"><head><meta charset=\"utf-8\"><title>An Essay on Shelves</title><meta name=\"author\" content=\"Pat Sample\"></head><body><h1>An Essay on Shelves</h1>{}</body></html>", paragraphs(5, 10).iter().map(|p| format!("<p>{p}</p>")).collect::<String>())).unwrap();
    std::fs::write(out.join("letter.rtf"), format!("{{\\rtf1\\ansi\\ansicpg1252{{\\fonttbl{{\\f0 Georgia;}}}}{{\\info{{\\title A Letter in RTF}}{{\\author Jo Sample}}}}\\f0 {}}}", paragraphs(6, 8).iter().map(|p| format!("{p}\\par ")).collect::<String>())).unwrap();
    std::fs::write(out.join("broken.epub"), b"PK\x03\x04 this is not really an epub").unwrap();
    std::fs::write(out.join("unsupported.docx"), b"not supported").unwrap();
    println!("samples written to {}", out.display());
}
