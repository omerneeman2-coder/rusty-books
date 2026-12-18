export type Status = "unread" | "reading" | "finished";

export interface Book {
  id: number;
  title: string;
  author: string;
  format: string;
  filePath: string;
  sourcePath: string;
  managed: boolean;
  fileSize: number;
  description: string;
  publisher: string;
  published: string;
  language: string;
  isbn: string;
  hasCover: boolean;
  coverVersion: number;
  status: Status;
  favorite: boolean;
  progress: number;
  position: string | null;
  addedAt: number;
  lastOpenedAt: number | null;
  finishedAt: number | null;
  pageCount: number | null;
  needsEnrich: boolean;
  collectionIds: number[];
}

export interface CollectionEntry {
  bookId: number;
  position: number;
  seriesNumber: number | null;
}

export type CollectionKind = "series" | "collection";

export interface Collection {
  id: number;
  name: string;
  kind: CollectionKind;
  description: string;
  hasCover: boolean;
  coverVersion: number;
  createdAt: number;
  entries: CollectionEntry[];
}

export interface Bookmark {
  id: number;
  bookId: number;
  position: string;
  label: string;
  createdAt: number;
}

export interface MetadataUpdate {
  title: string;
  author: string;
  description: string;
  publisher: string;
  published: string;
  language: string;
  isbn: string;
}

export interface ImportProgress {
  total: number;
  done: number;
  imported: number;
  skipped: number;
  current: string;
  errors: { path: string; message: string }[];
  finished: boolean;
}

export interface TocEntry {
  label: string;
  chapter: number;
  anchor: string | null;
  children: TocEntry[];
}

export interface ReaderDoc {
  kind: "pdf" | "reflow";
  chapters: { title: string | null; href: string }[];
  toc: TocEntry[];
  dir: "ltr" | "rtl";
  language: string;
}

export interface ChapterContent {
  head: string;
  body: string;
  bodyClass: string;
  base: string | null;
}

export type View =
  | { type: "library"; section: LibrarySection }
  | { type: "collections"; kind: CollectionKind }
  | { type: "collection"; id: number }
  | { type: "authors" }
  | { type: "author"; name: string };

export type LibrarySection = "all" | "recent" | "reading" | "finished" | "favorites";

export type Layout = "grid" | "compact" | "detailed";
export type SortKey = "title" | "author" | "added" | "progress" | "opened";
