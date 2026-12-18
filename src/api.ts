import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import type {
  Book,
  Bookmark,
  ChapterContent,
  Collection,
  CollectionKind,
  MetadataUpdate,
  ReaderDoc,
  Status,
} from "./types";

/** Root URL of the local `rbook` protocol (platform-specific form). */
export const RBOOK = convertFileSrc("x", "rbook").replace(/x$/, "");

export const coverUrl = (b: Pick<Book, "id" | "coverVersion">) => `${RBOOK}cover/${b.id}?v=${b.coverVersion}`;
export const collectionCoverUrl = (c: Pick<Collection, "id" | "coverVersion">) =>
  `${RBOOK}ccover/${c.id}?v=${c.coverVersion}`;
export const fileUrl = (id: number) => `${RBOOK}file/${id}`;

export const api = {
  getLibrary: () => invoke<{ books: Book[]; collections: Collection[] }>("get_library"),
  getBook: (id: number) => invoke<Book>("get_book", { id }),
  getSettings: () => invoke<Record<string, string>>("get_settings"),
  setSetting: (key: string, value: string) => invoke<void>("set_setting", { key, value }),
  importPaths: (paths: string[]) => invoke<void>("import_paths", { paths }),
  supportedExtensions: () => invoke<string[]>("supported_extensions"),
  updateMetadata: (id: number, meta: MetadataUpdate) => invoke<Book>("update_metadata", { id, meta }),
  setStatus: (ids: number[], status: Status) => invoke<void>("set_status", { ids, status }),
  setFavorite: (ids: number[], favorite: boolean) => invoke<void>("set_favorite", { ids, favorite }),
  removeBooks: (ids: number[], deleteManagedCopies: boolean) =>
    invoke<number>("remove_books", { ids, deleteManagedCopies }),
  setBookCoverFromFile: (id: number, path: string) => invoke<void>("set_book_cover_from_file", { id, path }),
  removeBookCover: (id: number) => invoke<void>("remove_book_cover", { id }),
  applyPdfEnrichment: (
    id: number,
    title: string | null,
    author: string | null,
    pageCount: number | null,
    coverBase64: string | null,
  ) => invoke<void>("apply_pdf_enrichment", { id, title, author, pageCount, coverBase64 }),
  revealBook: (id: number) => invoke<void>("reveal_book", { id }),
  createCollection: (name: string, kind: CollectionKind, description: string, bookIds: number[] = []) =>
    invoke<number>("create_collection", { name, kind, description, bookIds }),
  updateCollection: (id: number, name: string, description: string) =>
    invoke<void>("update_collection", { id, name, description }),
  deleteCollection: (id: number) => invoke<void>("delete_collection", { id }),
  addToCollection: (id: number, bookIds: number[]) => invoke<void>("add_to_collection", { id, bookIds }),
  removeFromCollection: (id: number, bookId: number) => invoke<void>("remove_from_collection", { id, bookId }),
  reorderCollection: (id: number, bookIds: number[]) => invoke<void>("reorder_collection", { id, bookIds }),
  setSeriesNumber: (id: number, bookId: number, number: number | null) =>
    invoke<void>("set_series_number", { id, bookId, number }),
  setCollectionCoverFromFile: (id: number, path: string) =>
    invoke<void>("set_collection_cover_from_file", { id, path }),
  removeCollectionCover: (id: number) => invoke<void>("remove_collection_cover", { id }),
  openBook: (id: number) => invoke<{ book: Book; doc: ReaderDoc }>("open_book", { id }),
  getChapter: (id: number, index: number) => invoke<ChapterContent>("get_chapter", { id, index }),
  saveProgress: (id: number, position: string, progress: number) =>
    invoke<void>("save_progress", { id, position, progress }),
  listBookmarks: (id: number) => invoke<Bookmark[]>("list_bookmarks", { id }),
  addBookmark: (id: number, position: string, label: string) =>
    invoke<Bookmark[]>("add_bookmark", { id, position, label }),
  deleteBookmark: (bookId: number, bookmarkId: number) =>
    invoke<Bookmark[]>("delete_bookmark", { bookId, bookmarkId }),
};

export function errorMessage(e: unknown): string {
  if (typeof e === "string") return e;
  if (e instanceof Error) return e.message;
  try {
    return JSON.stringify(e);
  } catch {
    return String(e);
  }
}

export const FORMAT_LABEL: Record<string, string> = {
  pdf: "PDF",
  epub: "EPUB",
  mobi: "MOBI",
  azw: "AZW",
  azw3: "AZW3",
  fb2: "FB2",
  txt: "TXT",
  rtf: "RTF",
  html: "HTML",
  md: "Markdown",
};

export const IMPORT_EXTENSIONS = [
  "pdf", "epub", "mobi", "prc", "azw", "azw3", "kf8", "fb2", "txt", "text", "rtf", "html", "htm", "xhtml", "md", "markdown",
];
