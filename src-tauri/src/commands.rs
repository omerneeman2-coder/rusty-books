//! Tauri commands: the API the frontend calls.

use crate::covers;
use crate::db;
use crate::error::{AppError, AppResult};
use crate::formats::{self, ChapterContent, ReaderDoc};
use crate::import;
use crate::models::*;
use crate::state::AppState;
use base64::Engine;
use serde::Serialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Library {
    books: Vec<Book>,
    collections: Vec<Collection>,
}

#[tauri::command]
pub async fn get_library(state: State<'_, AppState>) -> AppResult<Library> {
    let conn = state.conn()?;
    Ok(Library { books: db::list_books(&conn)?, collections: db::list_collections(&conn)? })
}

#[tauri::command]
pub async fn get_book(state: State<'_, AppState>, id: i64) -> AppResult<Book> {
    db::get_book(&*state.conn()?, id)
}

// ───────────── settings ─────────────

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> AppResult<HashMap<String, String>> {
    let mut s = db::get_settings(&*state.conn()?)?;
    s.entry("libraryDir".into()).or_insert_with(|| state.default_library_dir().to_string_lossy().to_string());
    s.insert("dataDir".into(), state.data_dir.to_string_lossy().to_string());
    Ok(s)
}

#[tauri::command]
pub async fn set_setting(state: State<'_, AppState>, key: String, value: String) -> AppResult<()> {
    db::set_setting(&*state.conn()?, &key, &value)
}

// ───────────── import ─────────────

#[tauri::command]
pub async fn import_paths(app: AppHandle, state: State<'_, AppState>, paths: Vec<String>) -> AppResult<()> {
    if paths.is_empty() {
        return Ok(());
    }
    if state.importing.swap(true, Ordering::SeqCst) {
        return Err(AppError::Other("An import is already running. Please wait for it to finish.".into()));
    }
    let storage = match state.storage() {
        Ok(s) => s,
        Err(e) => {
            state.importing.store(false, Ordering::SeqCst);
            return Err(e);
        }
    };
    let db_path = state.db_path.clone();
    let covers_dir = state.covers_dir.clone();
    std::thread::spawn(move || {
        let st = app.state::<AppState>();
        let result = db::open(&db_path).map(|conn| {
            import::run(&conn, &paths, &storage, &covers_dir, |p| {
                let _ = app.emit("import-progress", p);
            })
        });
        if let Err(e) = result {
            let p = ImportProgress {
                finished: true,
                errors: vec![ImportError { path: String::new(), message: e.to_string() }],
                ..Default::default()
            };
            let _ = app.emit("import-progress", &p);
        }
        st.importing.store(false, Ordering::SeqCst);
        let _ = app.emit("library-changed", ());
    });
    Ok(())
}

#[tauri::command]
pub async fn supported_extensions() -> Vec<&'static str> {
    formats::SUPPORTED_EXTENSIONS.to_vec()
}

// ───────────── book edits ─────────────

#[tauri::command]
pub async fn update_metadata(state: State<'_, AppState>, id: i64, meta: MetadataUpdate) -> AppResult<Book> {
    let conn = state.conn()?;
    db::update_metadata(&conn, id, &meta)?;
    db::get_book(&conn, id)
}

#[tauri::command]
pub async fn set_status(state: State<'_, AppState>, ids: Vec<i64>, status: String) -> AppResult<()> {
    let conn = state.conn()?;
    let tx = conn.unchecked_transaction()?;
    for id in ids {
        db::set_status(&tx, id, &status)?;
    }
    tx.commit()?;
    Ok(())
}

#[tauri::command]
pub async fn set_favorite(state: State<'_, AppState>, ids: Vec<i64>, favorite: bool) -> AppResult<()> {
    let conn = state.conn()?;
    let tx = conn.unchecked_transaction()?;
    for id in ids {
        db::set_favorite(&tx, id, favorite)?;
    }
    tx.commit()?;
    Ok(())
}

/// Removes books from the library. Original files are never deleted. Copies that
/// Rusty Books itself made in its managed folder are removed only when asked.
#[tauri::command]
pub async fn remove_books(state: State<'_, AppState>, ids: Vec<i64>, delete_managed_copies: bool) -> AppResult<usize> {
    let removed = db::remove_books(&mut *state.conn()?, &ids)?;
    for b in &removed {
        covers::remove(&covers::book_cover_path(&state.covers_dir, b.id));
        if delete_managed_copies && b.managed && b.file_path != b.source_path {
            let _ = std::fs::remove_file(&b.file_path);
        }
    }
    let mut cache = state.doc_cache.lock().unwrap_or_else(|e| e.into_inner());
    if cache.as_ref().map(|(id, _)| ids.contains(id)).unwrap_or(false) {
        *cache = None;
    }
    Ok(removed.len())
}

#[tauri::command]
pub async fn set_book_cover_from_file(state: State<'_, AppState>, id: i64, path: String) -> AppResult<()> {
    let bytes = std::fs::read(&path)?;
    covers::save(&covers::book_cover_path(&state.covers_dir, id), &bytes)?;
    db::set_cover_flag(&*state.conn()?, id, true)
}

#[tauri::command]
pub async fn remove_book_cover(state: State<'_, AppState>, id: i64) -> AppResult<()> {
    covers::remove(&covers::book_cover_path(&state.covers_dir, id));
    db::set_cover_flag(&*state.conn()?, id, false)
}

/// Results of the frontend PDF engine: first-page cover and document info.
#[tauri::command]
pub async fn apply_pdf_enrichment(
    state: State<'_, AppState>,
    id: i64,
    title: Option<String>,
    author: Option<String>,
    page_count: Option<i64>,
    cover_base64: Option<String>,
) -> AppResult<()> {
    if let Some(b64) = cover_base64 {
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(b64.trim_start_matches("data:image/jpeg;base64,").trim_start_matches("data:image/png;base64,"))
            .map_err(|e| AppError::Parse(format!("cover: {e}")))?;
        let has = { db::get_book(&*state.conn()?, id)?.has_cover };
        if !has && covers::save(&covers::book_cover_path(&state.covers_dir, id), &bytes).is_ok() {
            db::set_cover_flag(&*state.conn()?, id, true)?;
        }
    }
    db::apply_enrichment(&*state.conn()?, id, title.as_deref(), author.as_deref(), page_count)
}

#[tauri::command]
pub async fn reveal_book(state: State<'_, AppState>, id: i64) -> AppResult<()> {
    let b = db::get_book(&*state.conn()?, id)?;
    let p = PathBuf::from(&b.file_path);
    if !p.exists() {
        return Err(AppError::NotFound(format!("file is missing: {}", b.file_path)));
    }
    #[cfg(windows)]
    {
        // Explorer parses its own command line: with `.arg()` Rust wraps the whole
        // `/select,<path>` in quotes when the path has a space, and Explorer then opens
        // Documents instead. Quote only the path, which Explorer understands.
        use std::os::windows::process::CommandExt;
        std::process::Command::new("explorer").raw_arg(format!("/select,\"{}\"", p.display())).spawn()?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open").arg("-R").arg(&p).spawn()?;
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        // Linux file managers have no portable "select this file" flag, so open the folder that holds it.
        let dir = p.parent().map(|d| d.to_path_buf()).unwrap_or_else(|| p.clone());
        std::process::Command::new("xdg-open").arg(dir).spawn()?;
    }
    Ok(())
}

// ───────────── collections & series ─────────────

#[tauri::command]
pub async fn create_collection(state: State<'_, AppState>, name: String, kind: String, description: String, book_ids: Vec<i64>) -> AppResult<i64> {
    let conn = state.conn()?;
    let id = db::create_collection(&conn, &name, &kind, &description)?;
    if !book_ids.is_empty() {
        db::add_books_to_collection(&conn, id, &book_ids)?;
    }
    Ok(id)
}

#[tauri::command]
pub async fn update_collection(state: State<'_, AppState>, id: i64, name: String, description: String) -> AppResult<()> {
    db::update_collection(&*state.conn()?, id, &name, &description)
}

#[tauri::command]
pub async fn delete_collection(state: State<'_, AppState>, id: i64) -> AppResult<()> {
    db::delete_collection(&*state.conn()?, id)?;
    covers::remove(&covers::collection_cover_path(&state.covers_dir, id));
    Ok(())
}

#[tauri::command]
pub async fn add_to_collection(state: State<'_, AppState>, id: i64, book_ids: Vec<i64>) -> AppResult<()> {
    db::add_books_to_collection(&*state.conn()?, id, &book_ids)
}

#[tauri::command]
pub async fn remove_from_collection(state: State<'_, AppState>, id: i64, book_id: i64) -> AppResult<()> {
    db::remove_book_from_collection(&*state.conn()?, id, book_id)
}

#[tauri::command]
pub async fn reorder_collection(state: State<'_, AppState>, id: i64, book_ids: Vec<i64>) -> AppResult<()> {
    db::reorder_collection(&*state.conn()?, id, &book_ids)
}

#[tauri::command]
pub async fn set_series_number(state: State<'_, AppState>, id: i64, book_id: i64, number: Option<f64>) -> AppResult<()> {
    db::set_series_number(&*state.conn()?, id, book_id, number)
}

#[tauri::command]
pub async fn set_collection_cover_from_file(state: State<'_, AppState>, id: i64, path: String) -> AppResult<()> {
    let bytes = std::fs::read(&path)?;
    covers::save(&covers::collection_cover_path(&state.covers_dir, id), &bytes)?;
    db::set_collection_cover_flag(&*state.conn()?, id, true)
}

#[tauri::command]
pub async fn remove_collection_cover(state: State<'_, AppState>, id: i64) -> AppResult<()> {
    covers::remove(&covers::collection_cover_path(&state.covers_dir, id));
    db::set_collection_cover_flag(&*state.conn()?, id, false)
}

// ───────────── reading ─────────────

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenedBook {
    book: Book,
    doc: ReaderDoc,
}

fn load_doc(state: &AppState, id: i64) -> AppResult<(Book, Arc<ReaderDoc>)> {
    let book = db::get_book(&*state.conn()?, id)?;
    {
        let cache = state.doc_cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((cid, doc)) = cache.as_ref() {
            if *cid == id {
                return Ok((book, doc.clone()));
            }
        }
    }
    let doc = Arc::new(formats::load_document(&PathBuf::from(&book.file_path), &book.format)?);
    *state.doc_cache.lock().unwrap_or_else(|e| e.into_inner()) = Some((id, doc.clone()));
    Ok((book, doc))
}

#[tauri::command]
pub async fn open_book(state: State<'_, AppState>, id: i64) -> AppResult<OpenedBook> {
    // Drop any previous cache first so a reopen picks up changes on disk.
    *state.doc_cache.lock().unwrap_or_else(|e| e.into_inner()) = None;
    let (_, doc) = load_doc(&state, id)?;
    let conn = state.conn()?;
    db::mark_opened(&conn, id)?;
    Ok(OpenedBook { book: db::get_book(&conn, id)?, doc: (*doc).clone() })
}

#[tauri::command]
pub async fn get_chapter(state: State<'_, AppState>, id: i64, index: usize) -> AppResult<ChapterContent> {
    let (book, doc) = load_doc(&state, id)?;
    formats::chapter_content(id, &PathBuf::from(&book.file_path), &doc, index)
}

#[tauri::command]
pub async fn save_progress(state: State<'_, AppState>, id: i64, position: String, progress: f64) -> AppResult<()> {
    db::save_progress(&*state.conn()?, id, &position, progress)
}

#[tauri::command]
pub async fn list_bookmarks(state: State<'_, AppState>, id: i64) -> AppResult<Vec<Bookmark>> {
    db::list_bookmarks(&*state.conn()?, id)
}

#[tauri::command]
pub async fn add_bookmark(state: State<'_, AppState>, id: i64, position: String, label: String) -> AppResult<Vec<Bookmark>> {
    let conn = state.conn()?;
    db::add_bookmark(&conn, id, &position, &label)?;
    db::list_bookmarks(&conn, id)
}

#[tauri::command]
pub async fn delete_bookmark(state: State<'_, AppState>, book_id: i64, bookmark_id: i64) -> AppResult<Vec<Bookmark>> {
    let conn = state.conn()?;
    db::delete_bookmark(&conn, bookmark_id)?;
    db::list_bookmarks(&conn, book_id)
}
