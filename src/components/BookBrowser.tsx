import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { api, FORMAT_LABEL, IMPORT_EXTENSIONS } from "../api";
import { useStore } from "../store";
import type { Book, Layout, SortKey, Status } from "../types";
import { BookCard, BookView } from "./BookViews";
import { Icon } from "./Icon";
import { useBookActions } from "./useBookActions";
import type { MenuItem } from "./ContextMenu";
import { MOD } from "../platform";

const collator = new Intl.Collator(undefined, { sensitivity: "base", numeric: true });

export function sortBooks(books: Book[], key: SortKey, desc: boolean): Book[] {
  const arr = [...books];
  const cmp: Record<SortKey, (a: Book, b: Book) => number> = {
    title: (a, b) => collator.compare(a.title, b.title),
    author: (a, b) => collator.compare(a.author || "\uffff", b.author || "\uffff") || collator.compare(a.title, b.title),
    added: (a, b) => b.addedAt - a.addedAt || b.id - a.id,
    progress: (a, b) => b.progress - a.progress || collator.compare(a.title, b.title),
    opened: (a, b) => (b.lastOpenedAt ?? 0) - (a.lastOpenedAt ?? 0),
  };
  arr.sort(cmp[key]);
  if (desc) arr.reverse();
  return arr;
}

export async function pickAndImport(importPaths: (p: string[]) => Promise<void>, folder: boolean) {
  const res = folder
    ? await open({ directory: true, multiple: true, title: "Import a folder of books" })
    : await open({
        multiple: true,
        title: "Import books",
        filters: [
          { name: "E-books", extensions: IMPORT_EXTENSIONS },
          { name: "All files", extensions: ["*"] },
        ],
      });
  if (!res) return;
  const paths = Array.isArray(res) ? res : [res];
  await importPaths(paths.map(String));
}

interface Filters {
  format: string;
  status: "" | Status;
  author: string;
  collection: string;
}
const NO_FILTERS: Filters = { format: "", status: "", author: "", collection: "" };

export function BookBrowser({
  title,
  subtitle,
  books,
  showRecent,
  defaultSort = "title",
  extraMenu,
  headerExtra,
  emptyState,
  storageKey,
}: {
  title: ReactNode;
  subtitle?: ReactNode;
  books: Book[];
  showRecent?: boolean;
  defaultSort?: SortKey;
  extraMenu?: (targets: number[]) => MenuItem[];
  headerExtra?: ReactNode;
  emptyState?: ReactNode;
  storageKey: string;
}) {
  const s = useStore();
  const [query, setQuery] = useState("");
  const [filters, setFilters] = useState<Filters>(NO_FILTERS);
  const [showFilters, setShowFilters] = useState(false);
  const layout = (s.settings.layout as Layout) || "grid";
  const sortKey = (s.settings[`sort:${storageKey}`] as SortKey) || defaultSort;
  const sortDesc = s.settings[`sortDesc:${storageKey}`] === "1";
  const searchRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "f") {
        e.preventDefault();
        searchRef.current?.focus();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const formats = useMemo(() => [...new Set(s.books.map((b) => b.format))].sort(), [s.books]);
  const authors = useMemo(
    () => [...new Set(s.books.map((b) => b.author).filter(Boolean))].sort(collator.compare),
    [s.books],
  );

  const visible = useMemo(() => {
    const q = query.trim().toLocaleLowerCase();
    const terms = q.split(/\s+/).filter(Boolean);
    let list = books.filter((b) => {
      if (filters.format && b.format !== filters.format) return false;
      if (filters.status && b.status !== filters.status) return false;
      if (filters.author && b.author !== filters.author) return false;
      if (filters.collection && !b.collectionIds.includes(Number(filters.collection))) return false;
      if (terms.length) {
        const hay = `${b.title} ${b.author} ${b.description} ${b.publisher} ${b.isbn}`.toLocaleLowerCase();
        return terms.every((t) => hay.includes(t));
      }
      return true;
    });
    list = sortBooks(list, sortKey, sortDesc);
    return list;
  }, [books, query, filters, sortKey, sortDesc]);

  const { selected, setSelected, onActivate, onMenu } = useBookActions(visible, extraMenu);
  useEffect(() => setSelected(new Set()), [books.length, setSelected]);

  const recent = useMemo(
    () =>
      showRecent
        ? s.books
            .filter((b) => b.lastOpenedAt)
            .sort((a, b) => (b.lastOpenedAt ?? 0) - (a.lastOpenedAt ?? 0))
            .slice(0, 12)
        : [],
    [s.books, showRecent],
  );
  const activeFilters = Object.values(filters).filter(Boolean).length;
  const searching = query.trim().length > 0 || activeFilters > 0;
  const sel = [...selected];

  return (
    <div className="page fade-in">
      <div className="page-header">
        <div>
          <h1 className="page-title">{title}</h1>
          {subtitle && <div className="page-subtitle">{subtitle}</div>}
        </div>
        <div style={{ display: "flex", gap: 8 }}>
          {headerExtra}
          <button className="btn" onClick={() => pickAndImport(s.importPaths, true)} title="Import every book in a folder">
            <Icon name="folderPlus" size={16} /> Import Folder
          </button>
          <button className="btn primary" onClick={() => pickAndImport(s.importPaths, false)}>
            <Icon name="import" size={16} /> Import Books
          </button>
        </div>
      </div>

      <div className="toolbar">
        <div className="search">
          <Icon name="search" size={15} />
          <input
            ref={searchRef}
            className="input"
            placeholder={`Search title, author, description…  (${MOD}F)`}
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={(e) => e.key === "Escape" && setQuery("")}
            dir="auto"
          />
        </div>
        <div style={{ position: "relative" }}>
          <button className={`btn ${activeFilters ? "" : "ghost"}`} onClick={() => setShowFilters((v) => !v)}>
            <Icon name="filter" size={15} /> Filter{activeFilters ? ` · ${activeFilters}` : ""}
          </button>
          {showFilters && (
            <FilterPopover
              filters={filters}
              setFilters={setFilters}
              formats={formats}
              authors={authors}
              onClose={() => setShowFilters(false)}
            />
          )}
        </div>
        {activeFilters > 0 && (
          <button className="chip" onClick={() => setFilters(NO_FILTERS)}>
            Clear filters <Icon name="x" size={12} />
          </button>
        )}
        <div className="spacer" />
        <select
          className="select"
          value={sortKey}
          onChange={(e) => s.setSetting(`sort:${storageKey}`, e.target.value)}
          title="Sort by"
        >
          <option value="title">Title</option>
          <option value="author">Author</option>
          <option value="added">Recently added</option>
          <option value="progress">Reading progress</option>
          <option value="opened">Recently opened</option>
        </select>
        <button
          className="icon-btn"
          title={sortDesc ? "Reverse order (on)" : "Reverse order"}
          onClick={() => s.setSetting(`sortDesc:${storageKey}`, sortDesc ? "0" : "1")}
          style={sortDesc ? { color: "var(--accent)" } : undefined}
        >
          <Icon name="sort" size={16} />
        </button>
        <div className="segmented" role="radiogroup" aria-label="Layout">
          {(
            [
              ["grid", "grid", "Grid"],
              ["compact", "list", "Compact list"],
              ["detailed", "rows", "Detailed list"],
            ] as const
          ).map(([k, icon, label]) => (
            <button key={k} className={layout === k ? "on" : ""} title={label} onClick={() => s.setSetting("layout", k)}>
              <Icon name={icon} size={15} />
            </button>
          ))}
        </div>
      </div>

      {recent.length > 0 && !searching && (
        <>
          <div className="section-title">Continue Reading</div>
          <div className="recent-row">
            {recent.map((b) => (
              <BookCard key={b.id} book={b} selected={false} onActivate={(_, x) => s.openReader(x.id)} onMenu={onMenu} />
            ))}
          </div>
          <div className="section-title">
            Library <span style={{ color: "var(--text-3)", fontWeight: 450, fontSize: 13 }}>{visible.length} books</span>
          </div>
        </>
      )}

      {visible.length === 0 ? (
        searching ? (
          <div className="empty">
            <div className="art">
              <Icon name="search" size={34} />
            </div>
            <h2>No matching books</h2>
            <p>Try a different search or clear the filters.</p>
          </div>
        ) : (
          emptyState
        )
      ) : (
        <BookView books={visible} selected={selected} onActivate={onActivate} onMenu={onMenu} layout={layout} />
      )}

      {sel.length > 0 && (
        <div className="selection-bar">
          <span style={{ fontWeight: 600, marginRight: 6 }}>{sel.length} selected</span>
          <button className="btn ghost" onClick={() => s.setDialog({ type: "addTo", kind: "series", bookIds: sel })}>
            <Icon name="layers" size={15} /> Series
          </button>
          <button className="btn ghost" onClick={() => s.setDialog({ type: "addTo", kind: "collection", bookIds: sel })}>
            <Icon name="folder" size={15} /> Collection
          </button>
          <button className="btn ghost" onClick={() => s.run(() => api.setStatus(sel, "finished"))}>
            <Icon name="checkCircle" size={15} /> Finished
          </button>
          <button className="btn ghost" onClick={() => s.setDialog({ type: "remove", bookIds: sel })}>
            <Icon name="trash" size={15} /> Remove
          </button>
          <button className="btn ghost" onClick={() => setSelected(new Set(visible.map((b) => b.id)))}>
            Select all
          </button>
          <button className="icon-btn" title="Clear selection" onClick={() => setSelected(new Set())}>
            <Icon name="x" size={15} />
          </button>
        </div>
      )}
    </div>
  );
}

function FilterPopover({
  filters,
  setFilters,
  formats,
  authors,
  onClose,
}: {
  filters: Filters;
  setFilters: (f: Filters) => void;
  formats: string[];
  authors: string[];
  onClose: () => void;
}) {
  const s = useStore();
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const h = (e: MouseEvent) => {
      if (ref.current && e.target instanceof Node && !ref.current.contains(e.target) && !(e.target as HTMLElement).closest?.(".btn")) onClose();
    };
    window.addEventListener("mousedown", h);
    return () => window.removeEventListener("mousedown", h);
  }, [onClose]);
  const set = (k: keyof Filters, v: string) => setFilters({ ...filters, [k]: v });
  return (
    <div className="popover" ref={ref} style={{ left: 0, right: "auto" }}>
      <label>Format</label>
      <select className="select" value={filters.format} onChange={(e) => set("format", e.target.value)}>
        <option value="">Any format</option>
        {formats.map((f) => (
          <option key={f} value={f}>
            {FORMAT_LABEL[f] ?? f}
          </option>
        ))}
      </select>
      <label>Reading status</label>
      <select className="select" value={filters.status} onChange={(e) => set("status", e.target.value)}>
        <option value="">Any status</option>
        <option value="unread">Not started</option>
        <option value="reading">Reading</option>
        <option value="finished">Finished</option>
      </select>
      <label>Author</label>
      <select className="select" value={filters.author} onChange={(e) => set("author", e.target.value)}>
        <option value="">Any author</option>
        {authors.map((a) => (
          <option key={a} value={a}>
            {a}
          </option>
        ))}
      </select>
      <label>Series or collection</label>
      <select className="select" value={filters.collection} onChange={(e) => set("collection", e.target.value)}>
        <option value="">Any</option>
        {s.collections.map((c) => (
          <option key={c.id} value={c.id}>
            {c.kind === "series" ? "Series: " : "Collection: "}
            {c.name}
          </option>
        ))}
      </select>
    </div>
  );
}
