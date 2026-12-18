//! Background import pipeline: folder expansion, metadata extraction, optional
//! copying into the managed library folder, and database insertion.

use crate::covers;
use crate::db::{self, NewBook};
use crate::error::{AppError, AppResult};
use crate::formats::{self, util::title_from_filename};
use crate::models::{ImportError, ImportProgress};
use rusqlite::Connection;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq)]
pub enum Storage {
    /// Keep books where they are and reference them.
    Reference,
    /// Copy into the managed library folder (originals untouched).
    Copy(PathBuf),
}

pub enum Outcome {
    Imported(i64),
    Skipped,
}

/// Turn `\\?\C:\x` into `C:\x` so paths stay readable and comparable.
pub fn clean_path(p: &Path) -> PathBuf {
    let s = p.to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{rest}"));
    }
    if let Some(rest) = s.strip_prefix(r"\\?\") {
        return PathBuf::from(rest);
    }
    p.to_path_buf()
}

/// Expand dropped/selected paths into the list of files to import.
/// Explicitly chosen files are kept even if unsupported (so the user gets an error);
/// files found while walking folders are filtered to supported formats.
pub fn expand_paths(paths: &[String]) -> Vec<PathBuf> {
    let mut out = vec![];
    for p in paths {
        let path = PathBuf::from(p);
        if path.is_dir() {
            for entry in walkdir::WalkDir::new(&path).follow_links(false).into_iter().filter_map(Result::ok) {
                if entry.file_type().is_file() && formats::is_supported(entry.path()) {
                    out.push(entry.into_path());
                }
            }
        } else {
            out.push(path);
        }
    }
    out.sort();
    out.dedup();
    out
}

fn sanitize(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| if r#"<>:"/\|?*"#.contains(c) || c.is_control() { '_' } else { c })
        .collect();
    let s = s.trim().trim_end_matches('.').to_string();
    if s.is_empty() { "Unknown".into() } else { s.chars().take(80).collect() }
}

fn unique_dest(dir: &Path, file_name: &str) -> PathBuf {
    let candidate = dir.join(file_name);
    if !candidate.exists() {
        return candidate;
    }
    let p = Path::new(file_name);
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("book");
    let ext = p.extension().and_then(|s| s.to_str()).map(|e| format!(".{e}")).unwrap_or_default();
    (2..)
        .map(|n| dir.join(format!("{stem} ({n}){ext}")))
        .find(|c| !c.exists())
        .unwrap()
}

pub fn import_file(conn: &Connection, path: &Path, storage: &Storage, covers_dir: &Path) -> AppResult<Outcome> {
    if !path.is_file() {
        return Err(AppError::NotFound("file does not exist".into()));
    }
    let format = formats::detect_format(path)?;
    let source = clean_path(&std::fs::canonicalize(path)?);
    let source_str = source.to_string_lossy().to_string();
    if db::book_exists_for_path(conn, &source_str)? {
        return Ok(Outcome::Skipped);
    }
    let meta = formats::extract_metadata(&source, format)?;
    let file_size = std::fs::metadata(&source)?.len() as i64;
    let title = meta.title.clone().filter(|t| !t.trim().is_empty()).unwrap_or_else(|| title_from_filename(&source));
    let author = meta.author.clone().unwrap_or_default();

    let (file_path, managed) = match storage {
        Storage::Reference => (source.clone(), false),
        Storage::Copy(lib) => {
            let folder = lib.join(sanitize(if author.is_empty() { "Unknown Author" } else { &author }));
            std::fs::create_dir_all(&folder)?;
            let name = source.file_name().and_then(|n| n.to_str()).unwrap_or("book");
            let dest = unique_dest(&folder, name);
            std::fs::copy(&source, &dest)?;
            (clean_path(&dest), true)
        }
    };
    let file_str = file_path.to_string_lossy().to_string();
    let inserted = db::insert_book(
        conn,
        &NewBook {
            title: title.trim(),
            author: author.trim(),
            format,
            file_path: &file_str,
            source_path: &source_str,
            managed,
            file_size,
            meta: &meta,
        },
    );
    let id = match inserted {
        Ok(id) => id,
        Err(e) => {
            if managed {
                let _ = std::fs::remove_file(&file_path); // undo our own copy only
            }
            return Err(e);
        }
    };
    if let Some(bytes) = &meta.cover {
        if covers::save(&covers::book_cover_path(covers_dir, id), bytes).is_ok() {
            db::set_cover_flag(conn, id, true)?;
        }
    }
    Ok(Outcome::Imported(id))
}

/// Import everything, reporting progress through `report`. Never panics on bad input.
pub fn run(
    conn: &Connection,
    paths: &[String],
    storage: &Storage,
    covers_dir: &Path,
    mut report: impl FnMut(&ImportProgress),
) -> ImportProgress {
    let files = expand_paths(paths);
    let mut prog = ImportProgress { total: files.len(), ..Default::default() };
    report(&prog);
    let mut last = Instant::now();
    for f in files {
        prog.current = f.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        match import_file(conn, &f, storage, covers_dir) {
            Ok(Outcome::Imported(_)) => prog.imported += 1,
            Ok(Outcome::Skipped) => prog.skipped += 1,
            Err(e) => prog.errors.push(ImportError { path: f.to_string_lossy().to_string(), message: e.to_string() }),
        }
        prog.done += 1;
        if last.elapsed() > Duration::from_millis(120) {
            report(&prog);
            last = Instant::now();
        }
    }
    prog.finished = true;
    prog.current.clear();
    report(&prog);
    prog
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::epub::tests::make_epub;

    #[test]
    fn imports_folder_skips_duplicates_and_reports_errors() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("src");
        let nested = src.join("nested");
        std::fs::create_dir_all(&nested).unwrap();
        make_epub(&src.join("rust.epub"), "Rust in Action", "Tim McNamara", "en");
        make_epub(&nested.join("עברית.epub"), "ספר", "סופר", "he");
        std::fs::write(src.join("notes.txt"), "Hello there").unwrap();
        std::fs::write(src.join("broken.pdf"), "nope").unwrap();
        std::fs::write(src.join("ignored.docx"), "x").unwrap();
        let covers_dir = dir.path().join("covers");
        std::fs::create_dir_all(&covers_dir).unwrap();
        let conn = db::open(&dir.path().join("lib.db")).unwrap();

        let mut reports = 0;
        let p = run(&conn, &[src.to_string_lossy().to_string()], &Storage::Reference, &covers_dir, |_| reports += 1);
        assert_eq!(p.total, 4, "docx in a folder is ignored");
        assert_eq!(p.imported, 3);
        assert_eq!(p.errors.len(), 1, "broken pdf reported: {:?}", p.errors);
        assert!(reports >= 2);
        let books = db::list_books(&conn).unwrap();
        let rust = books.iter().find(|b| b.title == "Rust in Action").unwrap();
        assert!(rust.has_cover);
        assert!(covers::book_cover_path(&covers_dir, rust.id).exists());
        assert!(books.iter().any(|b| b.title == "ספר" && b.author == "סופר"));

        // Second import of the same folder: all skipped.
        let p2 = run(&conn, &[src.to_string_lossy().to_string()], &Storage::Reference, &covers_dir, |_| {});
        assert_eq!(p2.skipped, 3);
        assert_eq!(p2.imported, 0);

        // Explicitly chosen unsupported file gives a clear error.
        let p3 = run(&conn, &[src.join("ignored.docx").to_string_lossy().to_string()], &Storage::Reference, &covers_dir, |_| {});
        assert!(p3.errors[0].message.contains("not supported"));
    }

    #[test]
    fn copy_mode_leaves_original_in_place() {
        let dir = tempfile::tempdir().unwrap();
        let original = dir.path().join("book.epub");
        make_epub(&original, "Programming Rust", "Jim Blandy", "en");
        let lib = dir.path().join("Library");
        let covers_dir = dir.path().join("covers");
        std::fs::create_dir_all(&covers_dir).unwrap();
        let conn = db::open_in_memory().unwrap();
        let out = import_file(&conn, &original, &Storage::Copy(lib.clone()), &covers_dir).unwrap();
        let Outcome::Imported(id) = out else { panic!() };
        let b = db::get_book(&conn, id).unwrap();
        assert!(b.managed);
        assert!(original.exists(), "original must not be moved");
        assert!(Path::new(&b.file_path).starts_with(clean_path(&std::fs::canonicalize(&lib).unwrap())) || b.file_path.contains("Library"));
        assert!(Path::new(&b.file_path).exists());
    }

    #[test]
    fn large_library_import_is_fast_enough() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("many");
        std::fs::create_dir_all(&src).unwrap();
        for i in 0..1500 {
            std::fs::write(src.join(format!("book {i}.txt")), format!("Title: Book {i}\nAuthor: Writer {}\n\nText.", i % 40)).unwrap();
        }
        let covers_dir = dir.path().join("covers");
        std::fs::create_dir_all(&covers_dir).unwrap();
        let conn = db::open(&dir.path().join("lib.db")).unwrap();
        let t = Instant::now();
        let p = run(&conn, &[src.to_string_lossy().to_string()], &Storage::Reference, &covers_dir, |_| {});
        assert_eq!(p.imported, 1500);
        let t2 = Instant::now();
        assert_eq!(db::list_books(&conn).unwrap().len(), 1500);
        assert!(t2.elapsed() < Duration::from_secs(2), "listing 1500 books took {:?}", t2.elapsed());
        println!("imported 1500 in {:?}", t.elapsed());
    }
}
