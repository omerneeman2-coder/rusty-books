use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Book {
    pub id: i64,
    pub title: String,
    pub author: String,
    pub format: String,
    pub file_path: String,
    pub source_path: String,
    pub managed: bool,
    pub file_size: i64,
    pub description: String,
    pub publisher: String,
    pub published: String,
    pub language: String,
    pub isbn: String,
    pub has_cover: bool,
    pub cover_version: i64,
    pub status: String,
    pub favorite: bool,
    pub progress: f64,
    pub position: Option<String>,
    pub added_at: i64,
    pub last_opened_at: Option<i64>,
    pub finished_at: Option<i64>,
    pub page_count: Option<i64>,
    pub needs_enrich: bool,
    pub collection_ids: Vec<i64>,
}

/// Fields the user can edit by hand.
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct MetadataUpdate {
    pub title: String,
    pub author: String,
    pub description: String,
    pub publisher: String,
    pub published: String,
    pub language: String,
    pub isbn: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CollectionEntry {
    pub book_id: i64,
    pub position: i64,
    pub series_number: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Collection {
    pub id: i64,
    pub name: String,
    /// "series" (ordered, numbered) or "collection" (general category)
    pub kind: String,
    pub description: String,
    pub has_cover: bool,
    pub cover_version: i64,
    pub created_at: i64,
    pub entries: Vec<CollectionEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Bookmark {
    pub id: i64,
    pub book_id: i64,
    pub position: String,
    pub label: String,
    pub created_at: i64,
}

/// Metadata extracted from a book file at import time.
#[derive(Debug, Default, Clone)]
pub struct ExtractedMeta {
    pub title: Option<String>,
    pub author: Option<String>,
    pub description: Option<String>,
    pub publisher: Option<String>,
    pub published: Option<String>,
    pub language: Option<String>,
    pub isbn: Option<String>,
    pub cover: Option<Vec<u8>>,
    pub page_count: Option<i64>,
    /// True when the frontend should finish extraction (PDF covers / info).
    pub needs_enrich: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportError {
    pub path: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ImportProgress {
    pub total: usize,
    pub done: usize,
    pub imported: usize,
    pub skipped: usize,
    pub current: String,
    pub errors: Vec<ImportError>,
    pub finished: bool,
}
