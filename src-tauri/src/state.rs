use crate::db;
use crate::error::{AppError, AppResult};
use crate::formats::ReaderDoc;
use crate::import::Storage;
use rusqlite::Connection;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, MutexGuard};

pub struct AppState {
    pub db: Mutex<Connection>,
    pub db_path: PathBuf,
    pub data_dir: PathBuf,
    pub covers_dir: PathBuf,
    /// The currently open reflowable document (conversion is done once per open).
    pub doc_cache: Mutex<Option<(i64, Arc<ReaderDoc>)>>,
    pub importing: AtomicBool,
}

impl AppState {
    pub fn new(data_dir: PathBuf) -> AppResult<Self> {
        let covers_dir = data_dir.join("covers");
        std::fs::create_dir_all(&covers_dir)?;
        let db_path = data_dir.join("library.db");
        let conn = db::open(&db_path)?;
        Ok(AppState {
            db: Mutex::new(conn),
            db_path,
            data_dir,
            covers_dir,
            doc_cache: Mutex::new(None),
            importing: AtomicBool::new(false),
        })
    }

    pub fn conn(&self) -> AppResult<MutexGuard<'_, Connection>> {
        // A poisoned lock only means an earlier command panicked; SQLite state is still consistent.
        Ok(self.db.lock().unwrap_or_else(|e| e.into_inner()))
    }

    pub fn default_library_dir(&self) -> PathBuf {
        self.data_dir.join("Library")
    }

    pub fn storage(&self) -> AppResult<Storage> {
        let conn = self.conn()?;
        let mode = db::get_setting(&conn, "storageMode")?.unwrap_or_else(|| "reference".into());
        if mode == "copy" {
            let dir = db::get_setting(&conn, "libraryDir")?
                .filter(|d| !d.trim().is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(|| self.default_library_dir());
            std::fs::create_dir_all(&dir)
                .map_err(|e| AppError::Other(format!("Cannot use library folder {}: {e}", dir.display())))?;
            Ok(Storage::Copy(dir))
        } else {
            Ok(Storage::Reference)
        }
    }
}
