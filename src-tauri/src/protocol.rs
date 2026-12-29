//! `rbook://` protocol: serves covers, book files and resources inside books
//! to the webview, straight from local disk.

use crate::covers;
use crate::db;
use crate::formats::epub;
use crate::state::AppState;
use std::path::{Path, PathBuf};
use tauri::http::{header, Request, Response, StatusCode};
use tauri::{AppHandle, Manager};

fn mime_for(path: &str) -> &'static str {
    let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "bmp" => "image/bmp",
        "css" => "text/css; charset=utf-8",
        "xhtml" | "xht" => "application/xhtml+xml",
        "html" | "htm" => "text/html; charset=utf-8",
        "xml" | "opf" | "ncx" => "application/xml",
        "otf" => "font/otf",
        "ttf" => "font/ttf",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "pdf" => "application/pdf",
        "mp3" => "audio/mpeg",
        "mp4" => "video/mp4",
        _ => "application/octet-stream",
    }
}

fn respond(status: StatusCode, mime: &str, body: Vec<u8>, cache: bool) -> Response<Vec<u8>> {
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, mime)
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .header(header::CACHE_CONTROL, if cache { "max-age=31536000, immutable" } else { "no-cache" })
        .body(body)
        .unwrap_or_else(|_| Response::new(vec![]))
}

fn not_found() -> Response<Vec<u8>> {
    respond(StatusCode::NOT_FOUND, "text/plain", b"not found".to_vec(), false)
}

fn book_path(state: &AppState, id: i64) -> Option<PathBuf> {
    let conn = state.conn().ok()?;
    db::get_book(&conn, id).ok().map(|b| PathBuf::from(b.file_path))
}

/// Folder that an HTML/Markdown book's relative images and stylesheets live in. In copy mode
/// only the book file itself is copied, so look next to the original file, falling back to
/// the copy's folder when the original is gone.
fn book_resource_dir(state: &AppState, id: i64) -> Option<PathBuf> {
    let conn = state.conn().ok()?;
    let b = db::get_book(&conn, id).ok()?;
    [b.source_path, b.file_path]
        .iter()
        .filter_map(|p| Path::new(p).parent().map(Path::to_path_buf))
        .find(|d| d.is_dir())
}

pub fn handle(app: &AppHandle, req: &Request<Vec<u8>>) -> Response<Vec<u8>> {
    let state = app.state::<AppState>();
    let raw = req.uri().path().trim_start_matches('/');
    let decoded = percent_encoding::percent_decode_str(raw).decode_utf8_lossy().into_owned();
    let mut parts = decoded.splitn(3, '/');
    let kind = parts.next().unwrap_or("");
    let Some(id) = parts.next().and_then(|s| s.parse::<i64>().ok()) else { return not_found() };
    let rest = parts.next().unwrap_or("");

    match kind {
        "cover" => match std::fs::read(covers::book_cover_path(&state.covers_dir, id)) {
            Ok(b) => respond(StatusCode::OK, "image/jpeg", b, true),
            Err(_) => not_found(),
        },
        "ccover" => match std::fs::read(covers::collection_cover_path(&state.covers_dir, id)) {
            Ok(b) => respond(StatusCode::OK, "image/jpeg", b, true),
            Err(_) => not_found(),
        },
        "file" => {
            let Some(p) = book_path(&state, id) else { return not_found() };
            match std::fs::read(&p) {
                Ok(b) => respond(StatusCode::OK, mime_for(&p.to_string_lossy()), b, false),
                Err(_) => not_found(),
            }
        }
        "epub" => {
            let Some(p) = book_path(&state, id) else { return not_found() };
            match epub::read_resource(&p, rest) {
                Ok(b) => respond(StatusCode::OK, mime_for(rest), b, true),
                Err(_) => not_found(),
            }
        }
        "local" => {
            // Files next to an HTML/Markdown book (images, stylesheets). Must stay inside its folder.
            let Some(dir) = book_resource_dir(&state, id) else { return not_found() };
            match safe_join(&dir, rest) {
                Some(target) => match std::fs::read(&target) {
                    Ok(b) => respond(StatusCode::OK, mime_for(rest), b, false),
                    Err(_) => not_found(),
                },
                None => respond(StatusCode::FORBIDDEN, "text/plain", vec![], false),
            }
        }
        _ => not_found(),
    }
}

fn safe_join(dir: &Path, rel: &str) -> Option<PathBuf> {
    let base = std::fs::canonicalize(dir).ok()?;
    let target = std::fs::canonicalize(base.join(rel.split(['?', '#']).next().unwrap_or(""))).ok()?;
    target.starts_with(&base).then_some(target)
}

#[cfg(test)]
mod tests {
    #[test]
    fn traversal_blocked() {
        let dir = tempfile::tempdir().unwrap();
        let inner = dir.path().join("books");
        std::fs::create_dir_all(&inner).unwrap();
        std::fs::write(inner.join("img.png"), b"x").unwrap();
        std::fs::write(dir.path().join("secret.txt"), b"x").unwrap();
        assert!(super::safe_join(&inner, "img.png").is_some());
        assert!(super::safe_join(&inner, "../secret.txt").is_none());
    }
}
