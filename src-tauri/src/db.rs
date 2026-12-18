//! SQLite persistence: schema, migrations and all queries.

use crate::error::{AppError, AppResult};
use crate::models::*;
use rusqlite::{params, Connection, OptionalExtension, Row};
use std::collections::HashMap;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

const MIGRATIONS: &[&str] = &[
    // v1
    r#"
    CREATE TABLE books (
        id             INTEGER PRIMARY KEY AUTOINCREMENT,
        title          TEXT NOT NULL,
        author         TEXT NOT NULL DEFAULT '',
        format         TEXT NOT NULL,
        file_path      TEXT NOT NULL UNIQUE,
        source_path    TEXT NOT NULL,
        managed        INTEGER NOT NULL DEFAULT 0,
        file_size      INTEGER NOT NULL DEFAULT 0,
        description    TEXT NOT NULL DEFAULT '',
        publisher      TEXT NOT NULL DEFAULT '',
        published      TEXT NOT NULL DEFAULT '',
        language       TEXT NOT NULL DEFAULT '',
        isbn           TEXT NOT NULL DEFAULT '',
        has_cover      INTEGER NOT NULL DEFAULT 0,
        cover_version  INTEGER NOT NULL DEFAULT 0,
        status         TEXT NOT NULL DEFAULT 'unread',
        favorite       INTEGER NOT NULL DEFAULT 0,
        progress       REAL NOT NULL DEFAULT 0,
        position       TEXT,
        added_at       INTEGER NOT NULL,
        last_opened_at INTEGER,
        finished_at    INTEGER,
        page_count     INTEGER,
        needs_enrich   INTEGER NOT NULL DEFAULT 0
    );
    CREATE INDEX idx_books_source ON books(source_path);
    CREATE INDEX idx_books_author ON books(author);
    CREATE TABLE collections (
        id            INTEGER PRIMARY KEY AUTOINCREMENT,
        name          TEXT NOT NULL,
        kind          TEXT NOT NULL CHECK (kind IN ('series','collection')),
        description   TEXT NOT NULL DEFAULT '',
        has_cover     INTEGER NOT NULL DEFAULT 0,
        cover_version INTEGER NOT NULL DEFAULT 0,
        created_at    INTEGER NOT NULL
    );
    CREATE TABLE collection_books (
        collection_id INTEGER NOT NULL REFERENCES collections(id) ON DELETE CASCADE,
        book_id       INTEGER NOT NULL REFERENCES books(id) ON DELETE CASCADE,
        position      INTEGER NOT NULL DEFAULT 0,
        series_number REAL,
        PRIMARY KEY (collection_id, book_id)
    );
    CREATE INDEX idx_cb_book ON collection_books(book_id);
    CREATE TABLE bookmarks (
        id         INTEGER PRIMARY KEY AUTOINCREMENT,
        book_id    INTEGER NOT NULL REFERENCES books(id) ON DELETE CASCADE,
        position   TEXT NOT NULL,
        label      TEXT NOT NULL DEFAULT '',
        created_at INTEGER NOT NULL
    );
    CREATE INDEX idx_bookmarks_book ON bookmarks(book_id);
    CREATE TABLE settings (
        key   TEXT PRIMARY KEY,
        value TEXT NOT NULL
    );
    "#,
];

/// Open (or create) the database and bring the schema up to date.
pub fn open(path: &Path) -> AppResult<Connection> {
    let mut conn = Connection::open(path)?;
    configure(&conn)?;
    migrate(&mut conn)?;
    Ok(conn)
}

pub fn open_in_memory() -> AppResult<Connection> {
    let mut conn = Connection::open_in_memory()?;
    configure(&conn)?;
    migrate(&mut conn)?;
    Ok(conn)
}

fn configure(conn: &Connection) -> AppResult<()> {
    conn.busy_timeout(std::time::Duration::from_secs(10))?;
    // WAL keeps readers and the background importer from blocking each other
    // and is resilient to crashes mid-write.
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    Ok(())
}

fn migrate(conn: &mut Connection) -> AppResult<()> {
    let version: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    for (i, sql) in MIGRATIONS.iter().enumerate() {
        let target = (i + 1) as i64;
        if version < target {
            let tx = conn.transaction()?;
            tx.execute_batch(sql)?;
            tx.pragma_update(None, "user_version", target)?;
            tx.commit()?;
        }
    }
    Ok(())
}

// ───────────────────────────── books ─────────────────────────────

const BOOK_COLS: &str = "id, title, author, format, file_path, source_path, managed, file_size, \
    description, publisher, published, language, isbn, has_cover, cover_version, status, favorite, \
    progress, position, added_at, last_opened_at, finished_at, page_count, needs_enrich";

fn row_to_book(r: &Row) -> rusqlite::Result<Book> {
    Ok(Book {
        id: r.get(0)?,
        title: r.get(1)?,
        author: r.get(2)?,
        format: r.get(3)?,
        file_path: r.get(4)?,
        source_path: r.get(5)?,
        managed: r.get::<_, i64>(6)? != 0,
        file_size: r.get(7)?,
        description: r.get(8)?,
        publisher: r.get(9)?,
        published: r.get(10)?,
        language: r.get(11)?,
        isbn: r.get(12)?,
        has_cover: r.get::<_, i64>(13)? != 0,
        cover_version: r.get(14)?,
        status: r.get(15)?,
        favorite: r.get::<_, i64>(16)? != 0,
        progress: r.get(17)?,
        position: r.get(18)?,
        added_at: r.get(19)?,
        last_opened_at: r.get(20)?,
        finished_at: r.get(21)?,
        page_count: r.get(22)?,
        needs_enrich: r.get::<_, i64>(23)? != 0,
        collection_ids: vec![],
    })
}

pub struct NewBook<'a> {
    pub title: &'a str,
    pub author: &'a str,
    pub format: &'a str,
    pub file_path: &'a str,
    pub source_path: &'a str,
    pub managed: bool,
    pub file_size: i64,
    pub meta: &'a ExtractedMeta,
}

pub fn insert_book(conn: &Connection, b: &NewBook) -> AppResult<i64> {
    let m = b.meta;
    conn.execute(
        "INSERT INTO books (title, author, format, file_path, source_path, managed, file_size, \
         description, publisher, published, language, isbn, added_at, page_count, needs_enrich) \
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15)",
        params![
            b.title,
            b.author,
            b.format,
            b.file_path,
            b.source_path,
            b.managed as i64,
            b.file_size,
            m.description.as_deref().unwrap_or(""),
            m.publisher.as_deref().unwrap_or(""),
            m.published.as_deref().unwrap_or(""),
            m.language.as_deref().unwrap_or(""),
            m.isbn.as_deref().unwrap_or(""),
            now(),
            m.page_count,
            m.needs_enrich as i64,
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

/// True if a file (by original location or managed copy) is already in the library.
pub fn book_exists_for_path(conn: &Connection, path: &str) -> AppResult<bool> {
    let n: i64 = conn.query_row(
        "SELECT COUNT(*) FROM books WHERE source_path = ?1 COLLATE NOCASE OR file_path = ?1 COLLATE NOCASE",
        [path],
        |r| r.get(0),
    )?;
    Ok(n > 0)
}

pub fn list_books(conn: &Connection) -> AppResult<Vec<Book>> {
    let mut stmt = conn.prepare(&format!("SELECT {BOOK_COLS} FROM books ORDER BY id"))?;
    let mut books: Vec<Book> = stmt
        .query_map([], row_to_book)?
        .collect::<rusqlite::Result<_>>()?;
    let mut map: HashMap<i64, Vec<i64>> = HashMap::new();
    let mut stmt = conn.prepare("SELECT book_id, collection_id FROM collection_books")?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))?;
    for row in rows {
        let (b, c) = row?;
        map.entry(b).or_default().push(c);
    }
    for b in &mut books {
        if let Some(c) = map.remove(&b.id) {
            b.collection_ids = c;
        }
    }
    Ok(books)
}

pub fn get_book(conn: &Connection, id: i64) -> AppResult<Book> {
    let mut book = conn
        .query_row(&format!("SELECT {BOOK_COLS} FROM books WHERE id = ?1"), [id], row_to_book)
        .optional()?
        .ok_or_else(|| AppError::NotFound(format!("book {id}")))?;
    let mut stmt = conn.prepare("SELECT collection_id FROM collection_books WHERE book_id = ?1")?;
    book.collection_ids = stmt
        .query_map([id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(book)
}

pub fn update_metadata(conn: &Connection, id: i64, m: &MetadataUpdate) -> AppResult<()> {
    let title = m.title.trim();
    if title.is_empty() {
        return Err(AppError::Other("Title cannot be empty".into()));
    }
    let n = conn.execute(
        "UPDATE books SET title=?2, author=?3, description=?4, publisher=?5, published=?6, \
         language=?7, isbn=?8, needs_enrich=0 WHERE id=?1",
        params![
            id,
            title,
            m.author.trim(),
            m.description.trim(),
            m.publisher.trim(),
            m.published.trim(),
            m.language.trim(),
            m.isbn.trim()
        ],
    )?;
    if n == 0 {
        return Err(AppError::NotFound(format!("book {id}")));
    }
    Ok(())
}

/// Metadata found by the frontend PDF engine. Only fills fields that were derived
/// from the filename, never overwriting values the user typed.
pub fn apply_enrichment(
    conn: &Connection,
    id: i64,
    title: Option<&str>,
    author: Option<&str>,
    page_count: Option<i64>,
) -> AppResult<()> {
    let tx = conn.unchecked_transaction()?;
    let needs: i64 = tx
        .query_row("SELECT needs_enrich FROM books WHERE id=?1", [id], |r| r.get(0))
        .optional()?
        .unwrap_or(0);
    if needs != 0 {
        if let Some(t) = title.map(str::trim).filter(|t| !t.is_empty()) {
            tx.execute("UPDATE books SET title=?2 WHERE id=?1", params![id, t])?;
        }
        if let Some(a) = author.map(str::trim).filter(|a| !a.is_empty()) {
            tx.execute(
                "UPDATE books SET author=?2 WHERE id=?1 AND author=''",
                params![id, a],
            )?;
        }
    }
    tx.execute(
        "UPDATE books SET needs_enrich=0, page_count=COALESCE(?2, page_count) WHERE id=?1",
        params![id, page_count],
    )?;
    tx.commit()?;
    Ok(())
}

pub fn set_cover_flag(conn: &Connection, id: i64, has: bool) -> AppResult<()> {
    conn.execute(
        "UPDATE books SET has_cover=?2, cover_version=cover_version+1 WHERE id=?1",
        params![id, has as i64],
    )?;
    Ok(())
}

pub fn set_status(conn: &Connection, id: i64, status: &str) -> AppResult<()> {
    if !matches!(status, "unread" | "reading" | "finished") {
        return Err(AppError::Other(format!("invalid status {status}")));
    }
    let finished_at = if status == "finished" { Some(now()) } else { None };
    conn.execute(
        "UPDATE books SET status=?2, finished_at=?3, \
         progress = CASE WHEN ?2='finished' THEN 1.0 WHEN ?2='unread' THEN 0.0 ELSE progress END, \
         position = CASE WHEN ?2='unread' THEN NULL ELSE position END \
         WHERE id=?1",
        params![id, status, finished_at],
    )?;
    Ok(())
}

pub fn set_favorite(conn: &Connection, id: i64, fav: bool) -> AppResult<()> {
    conn.execute("UPDATE books SET favorite=?2 WHERE id=?1", params![id, fav as i64])?;
    Ok(())
}

pub fn mark_opened(conn: &Connection, id: i64) -> AppResult<()> {
    conn.execute(
        "UPDATE books SET last_opened_at=?2, status = CASE WHEN status='unread' THEN 'reading' ELSE status END WHERE id=?1",
        params![id, now()],
    )?;
    Ok(())
}

pub fn save_progress(conn: &Connection, id: i64, position: &str, progress: f64) -> AppResult<()> {
    let p = progress.clamp(0.0, 1.0);
    conn.execute(
        "UPDATE books SET position=?2, progress=?3, last_opened_at=?4, \
         status = CASE WHEN status='unread' THEN 'reading' ELSE status END WHERE id=?1",
        params![id, position, p, now()],
    )?;
    Ok(())
}

/// Removes books from the library; returns them so the caller can tidy up
/// covers and (optionally) managed copies. Original files are never touched.
pub fn remove_books(conn: &mut Connection, ids: &[i64]) -> AppResult<Vec<Book>> {
    let tx = conn.transaction()?;
    let mut removed = vec![];
    for &id in ids {
        if let Some(b) = tx
            .query_row(&format!("SELECT {BOOK_COLS} FROM books WHERE id=?1"), [id], row_to_book)
            .optional()?
        {
            tx.execute("DELETE FROM books WHERE id=?1", [id])?;
            removed.push(b);
        }
    }
    tx.commit()?;
    Ok(removed)
}

// ─────────────────────────── collections ───────────────────────────

pub fn list_collections(conn: &Connection) -> AppResult<Vec<Collection>> {
    let mut stmt = conn.prepare(
        "SELECT id, name, kind, description, has_cover, cover_version, created_at FROM collections ORDER BY name COLLATE NOCASE",
    )?;
    let mut cols: Vec<Collection> = stmt
        .query_map([], |r| {
            Ok(Collection {
                id: r.get(0)?,
                name: r.get(1)?,
                kind: r.get(2)?,
                description: r.get(3)?,
                has_cover: r.get::<_, i64>(4)? != 0,
                cover_version: r.get(5)?,
                created_at: r.get(6)?,
                entries: vec![],
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut stmt = conn.prepare(
        "SELECT collection_id, book_id, position, series_number FROM collection_books ORDER BY collection_id, position, book_id",
    )?;
    let mut map: HashMap<i64, Vec<CollectionEntry>> = HashMap::new();
    for row in stmt.query_map([], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            CollectionEntry { book_id: r.get(1)?, position: r.get(2)?, series_number: r.get(3)? },
        ))
    })? {
        let (cid, e) = row?;
        map.entry(cid).or_default().push(e);
    }
    for c in &mut cols {
        c.entries = map.remove(&c.id).unwrap_or_default();
    }
    Ok(cols)
}

pub fn create_collection(conn: &Connection, name: &str, kind: &str, description: &str) -> AppResult<i64> {
    let name = name.trim();
    if name.is_empty() {
        return Err(AppError::Other("Name cannot be empty".into()));
    }
    if !matches!(kind, "series" | "collection") {
        return Err(AppError::Other(format!("invalid kind {kind}")));
    }
    conn.execute(
        "INSERT INTO collections (name, kind, description, created_at) VALUES (?1,?2,?3,?4)",
        params![name, kind, description.trim(), now()],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn update_collection(conn: &Connection, id: i64, name: &str, description: &str) -> AppResult<()> {
    let name = name.trim();
    if name.is_empty() {
        return Err(AppError::Other("Name cannot be empty".into()));
    }
    conn.execute(
        "UPDATE collections SET name=?2, description=?3 WHERE id=?1",
        params![id, name, description.trim()],
    )?;
    Ok(())
}

pub fn set_collection_cover_flag(conn: &Connection, id: i64, has: bool) -> AppResult<()> {
    conn.execute(
        "UPDATE collections SET has_cover=?2, cover_version=cover_version+1 WHERE id=?1",
        params![id, has as i64],
    )?;
    Ok(())
}

/// Deletes a series/collection. Books stay in the library.
pub fn delete_collection(conn: &Connection, id: i64) -> AppResult<()> {
    conn.execute("DELETE FROM collections WHERE id=?1", [id])?;
    Ok(())
}

pub fn add_books_to_collection(conn: &Connection, cid: i64, book_ids: &[i64]) -> AppResult<()> {
    let tx = conn.unchecked_transaction()?;
    let mut next: i64 = tx.query_row(
        "SELECT COALESCE(MAX(position), -1) + 1 FROM collection_books WHERE collection_id=?1",
        [cid],
        |r| r.get(0),
    )?;
    for &b in book_ids {
        let n = tx.execute(
            "INSERT OR IGNORE INTO collection_books (collection_id, book_id, position) VALUES (?1,?2,?3)",
            params![cid, b, next],
        )?;
        next += n as i64;
    }
    tx.commit()?;
    Ok(())
}

pub fn remove_book_from_collection(conn: &Connection, cid: i64, book_id: i64) -> AppResult<()> {
    conn.execute(
        "DELETE FROM collection_books WHERE collection_id=?1 AND book_id=?2",
        params![cid, book_id],
    )?;
    Ok(())
}

pub fn reorder_collection(conn: &Connection, cid: i64, ordered: &[i64]) -> AppResult<()> {
    let tx = conn.unchecked_transaction()?;
    for (i, b) in ordered.iter().enumerate() {
        tx.execute(
            "UPDATE collection_books SET position=?3 WHERE collection_id=?1 AND book_id=?2",
            params![cid, b, i as i64],
        )?;
    }
    tx.commit()?;
    Ok(())
}

pub fn set_series_number(conn: &Connection, cid: i64, book_id: i64, num: Option<f64>) -> AppResult<()> {
    conn.execute(
        "UPDATE collection_books SET series_number=?3 WHERE collection_id=?1 AND book_id=?2",
        params![cid, book_id, num],
    )?;
    Ok(())
}

// ─────────────────────────── bookmarks ───────────────────────────

pub fn list_bookmarks(conn: &Connection, book_id: i64) -> AppResult<Vec<Bookmark>> {
    let mut stmt = conn.prepare(
        "SELECT id, book_id, position, label, created_at FROM bookmarks WHERE book_id=?1 ORDER BY created_at, id",
    )?;
    let v = stmt
        .query_map([book_id], |r| {
            Ok(Bookmark {
                id: r.get(0)?,
                book_id: r.get(1)?,
                position: r.get(2)?,
                label: r.get(3)?,
                created_at: r.get(4)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(v)
}

pub fn add_bookmark(conn: &Connection, book_id: i64, position: &str, label: &str) -> AppResult<i64> {
    conn.execute(
        "INSERT INTO bookmarks (book_id, position, label, created_at) VALUES (?1,?2,?3,?4)",
        params![book_id, position, label, now()],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn delete_bookmark(conn: &Connection, id: i64) -> AppResult<()> {
    conn.execute("DELETE FROM bookmarks WHERE id=?1", [id])?;
    Ok(())
}

// ─────────────────────────── settings ───────────────────────────

pub fn get_settings(conn: &Connection) -> AppResult<HashMap<String, String>> {
    let mut stmt = conn.prepare("SELECT key, value FROM settings")?;
    let v = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(v)
}

pub fn get_setting(conn: &Connection, key: &str) -> AppResult<Option<String>> {
    Ok(conn
        .query_row("SELECT value FROM settings WHERE key=?1", [key], |r| r.get(0))
        .optional()?)
}

pub fn set_setting(conn: &Connection, key: &str, value: &str) -> AppResult<()> {
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
        params![key, value],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn add(conn: &Connection, path: &str, title: &str) -> i64 {
        let meta = ExtractedMeta::default();
        insert_book(
            conn,
            &NewBook {
                title,
                author: "Author",
                format: "epub",
                file_path: path,
                source_path: path,
                managed: false,
                file_size: 10,
                meta: &meta,
            },
        )
        .unwrap()
    }

    #[test]
    fn books_crud_and_status() {
        let mut c = open_in_memory().unwrap();
        let id = add(&c, "C:\\b\\one.epub", "One");
        assert!(book_exists_for_path(&c, "c:\\B\\ONE.epub").unwrap());
        set_status(&c, id, "finished").unwrap();
        let b = get_book(&c, id).unwrap();
        assert_eq!(b.status, "finished");
        assert_eq!(b.progress, 1.0);
        assert!(set_status(&c, id, "bogus").is_err());
        set_favorite(&c, id, true).unwrap();
        assert!(get_book(&c, id).unwrap().favorite);
        let removed = remove_books(&mut c, &[id]).unwrap();
        assert_eq!(removed.len(), 1);
        assert!(get_book(&c, id).is_err());
    }

    #[test]
    fn metadata_edit_and_enrich_respect_user_values() {
        let c = open_in_memory().unwrap();
        let meta = ExtractedMeta { needs_enrich: true, ..Default::default() };
        let id = insert_book(
            &c,
            &NewBook {
                title: "file name",
                author: "",
                format: "pdf",
                file_path: "x.pdf",
                source_path: "x.pdf",
                managed: false,
                file_size: 1,
                meta: &meta,
            },
        )
        .unwrap();
        apply_enrichment(&c, id, Some("Real Title"), Some("Real Author"), Some(42)).unwrap();
        let b = get_book(&c, id).unwrap();
        assert_eq!((b.title.as_str(), b.author.as_str(), b.page_count), ("Real Title", "Real Author", Some(42)));
        assert!(!b.needs_enrich);
        // Once enriched, a second enrichment must not overwrite.
        update_metadata(&c, id, &MetadataUpdate { title: "Mine".into(), author: "Me".into(), ..Default::default() }).unwrap();
        apply_enrichment(&c, id, Some("Other"), Some("Other"), None).unwrap();
        let b = get_book(&c, id).unwrap();
        assert_eq!((b.title.as_str(), b.author.as_str()), ("Mine", "Me"));
        assert!(update_metadata(&c, id, &MetadataUpdate::default()).is_err());
    }

    #[test]
    fn series_membership_ordering_and_deletion_keeps_books() {
        let c = open_in_memory().unwrap();
        let a = add(&c, "a.epub", "A");
        let b = add(&c, "b.epub", "B");
        let d = add(&c, "d.epub", "D");
        let s = create_collection(&c, "Rust Programming", "series", "").unwrap();
        let g = create_collection(&c, "Favourites", "collection", "").unwrap();
        add_books_to_collection(&c, s, &[a, b, d]).unwrap();
        add_books_to_collection(&c, s, &[a]).unwrap(); // duplicate ignored
        add_books_to_collection(&c, g, &[a]).unwrap(); // one book, many collections
        reorder_collection(&c, s, &[d, a, b]).unwrap();
        set_series_number(&c, s, d, Some(1.0)).unwrap();
        let cols = list_collections(&c).unwrap();
        let series = cols.iter().find(|x| x.id == s).unwrap();
        let order: Vec<i64> = series.entries.iter().map(|e| e.book_id).collect();
        assert_eq!(order, vec![d, a, b]);
        assert_eq!(series.entries[0].series_number, Some(1.0));
        assert_eq!(get_book(&c, a).unwrap().collection_ids.len(), 2);
        remove_book_from_collection(&c, s, b).unwrap();
        delete_collection(&c, s).unwrap();
        assert_eq!(list_books(&c).unwrap().len(), 3, "deleting a series keeps its books");
        assert!(create_collection(&c, "  ", "series", "").is_err());
    }

    #[test]
    fn everything_survives_reopening_the_database() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.db");
        let (id, cid) = {
            let c = open(&path).unwrap();
            let id = add(&c, "C:\\Books\\ספר.epub", "ספר בעברית");
            save_progress(&c, id, r#"{"chapter":3,"offset":0.5}"#, 0.42).unwrap();
            add_bookmark(&c, id, r#"{"chapter":1}"#, "Intro").unwrap();
            set_setting(&c, "theme", "dark").unwrap();
            let cid = create_collection(&c, "Series", "series", "desc").unwrap();
            add_books_to_collection(&c, cid, &[id]).unwrap();
            (id, cid)
        };
        let c = open(&path).unwrap();
        let b = get_book(&c, id).unwrap();
        assert_eq!(b.title, "ספר בעברית");
        assert_eq!(b.status, "reading");
        assert!((b.progress - 0.42).abs() < 1e-9);
        assert_eq!(b.position.as_deref(), Some(r#"{"chapter":3,"offset":0.5}"#));
        assert_eq!(list_bookmarks(&c, id).unwrap()[0].label, "Intro");
        assert_eq!(get_setting(&c, "theme").unwrap().as_deref(), Some("dark"));
        assert_eq!(list_collections(&c).unwrap()[0].id, cid);
        assert_eq!(b.collection_ids, vec![cid]);
    }
}
