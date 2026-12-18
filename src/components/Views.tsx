import { useMemo, useState, type MouseEvent } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { api, collectionCoverUrl } from "../api";
import { useStore } from "../store";
import type { Book, Collection, CollectionKind, LibrarySection } from "../types";
import { BookBrowser, pickAndImport, sortBooks } from "./BookBrowser";
import { BookCover, paletteFor } from "./BookCover";
import { Icon } from "./Icon";
import { useBookActions, useMenu } from "./useBookActions";

const SECTIONS: Record<LibrarySection, { title: string; filter: (b: Book) => boolean; sort: "title" | "added" | "opened" | "progress" }> = {
  all: { title: "All Books", filter: () => true, sort: "title" },
  recent: { title: "Recently Added", filter: (b) => Date.now() / 1000 - b.addedAt < 60 * 60 * 24 * 30, sort: "added" },
  reading: { title: "Currently Reading", filter: (b) => b.status === "reading", sort: "opened" },
  finished: { title: "Finished", filter: (b) => b.status === "finished", sort: "title" },
  favorites: { title: "Favorites", filter: (b) => b.favorite, sort: "title" },
};

function greeting() {
  const h = new Date().getHours();
  return h < 5 ? "Good night" : h < 12 ? "Good morning" : h < 18 ? "Good afternoon" : "Good evening";
}

export function LibraryView({ section }: { section: LibrarySection }) {
  const s = useStore();
  const def = SECTIONS[section];
  const books = useMemo(() => s.books.filter(def.filter), [s.books, def]);
  const reading = s.books.filter((b) => b.status === "reading").length;
  const subtitle =
    section === "all"
      ? `${greeting()}. ${s.books.length} ${s.books.length === 1 ? "book" : "books"} in your library${reading ? ` · ${reading} in progress` : ""}.`
      : `${books.length} ${books.length === 1 ? "book" : "books"}`;
  const libraryEmpty = s.books.length === 0;
  return (
    <BookBrowser
      key={section}
      storageKey={section}
      title={section === "all" ? "Library" : def.title}
      subtitle={subtitle}
      books={books}
      showRecent={section === "all"}
      defaultSort={def.sort}
      emptyState={
        libraryEmpty ? (
          <div className="empty">
            <div className="art">
              <Icon name="books" size={40} />
            </div>
            <h2>Your library is empty</h2>
            <p>
              Drag e-books onto this window, or import files and folders. PDF, EPUB, MOBI, AZW/AZW3, FB2, TXT, RTF, HTML and
              Markdown are supported. Everything stays on this computer.
            </p>
            <div style={{ display: "flex", gap: 8 }}>
              <button className="btn" onClick={() => pickAndImport(s.importPaths, true)}>
                <Icon name="folderPlus" size={16} /> Import Folder
              </button>
              <button className="btn primary" onClick={() => pickAndImport(s.importPaths, false)}>
                <Icon name="import" size={16} /> Import Books
              </button>
            </div>
          </div>
        ) : (
          <div className="empty">
            <div className="art">
              <Icon name={section === "favorites" ? "star" : section === "finished" ? "checkCircle" : "bookOpen"} size={36} />
            </div>
            <h2>Nothing here yet</h2>
            <p>
              {section === "favorites"
                ? "Right-click a book and choose “Add to Favorites”."
                : section === "finished"
                  ? "Books you finish, or mark as finished, appear here."
                  : section === "reading"
                    ? "Open a book to start reading. It will show up here."
                    : "Books added in the last 30 days appear here."}
            </p>
          </div>
        )
      }
    />
  );
}

export function AuthorView({ name }: { name: string }) {
  const s = useStore();
  const books = useMemo(() => s.books.filter((b) => (b.author || "Unknown author") === name), [s.books, name]);
  return (
    <BookBrowser
      key={name}
      storageKey="author"
      title={
        <span dir="auto">
          <button className="icon-btn" style={{ verticalAlign: "middle", marginRight: 6 }} onClick={() => s.setView({ type: "authors" })} title="All authors">
            <Icon name="arrowLeft" size={18} />
          </button>
          {name}
        </span>
      }
      subtitle={`${books.length} ${books.length === 1 ? "book" : "books"}`}
      books={books}
      defaultSort="title"
    />
  );
}

export function AuthorsView() {
  const s = useStore();
  const [q, setQ] = useState("");
  const authors = useMemo(() => {
    const m = new Map<string, Book[]>();
    for (const b of s.books) {
      const a = b.author || "Unknown author";
      if (!m.has(a)) m.set(a, []);
      m.get(a)!.push(b);
    }
    const coll = new Intl.Collator(undefined, { sensitivity: "base" });
    return [...m.entries()].sort((x, y) => coll.compare(x[0], y[0]));
  }, [s.books]);
  const shown = authors.filter(([a]) => a.toLocaleLowerCase().includes(q.trim().toLocaleLowerCase()));
  return (
    <div className="page fade-in">
      <div className="page-header">
        <div>
          <h1 className="page-title">Authors</h1>
          <div className="page-subtitle">{authors.length} authors</div>
        </div>
      </div>
      <div className="toolbar">
        <div className="search">
          <Icon name="search" size={15} />
          <input className="input" placeholder="Search authors…" value={q} onChange={(e) => setQ(e.target.value)} dir="auto" />
        </div>
      </div>
      {authors.length === 0 ? (
        <div className="empty">
          <div className="art">
            <Icon name="user" size={36} />
          </div>
          <h2>No authors yet</h2>
          <p>Import some books and their authors will be listed here.</p>
        </div>
      ) : (
        <div className="author-grid">
          {shown.map(([name, books]) => {
            const [a, b] = paletteFor(name);
            const finished = books.filter((x) => x.status === "finished").length;
            return (
              <div key={name} className="author-card" onClick={() => s.setView({ type: "author", name })}>
                <div className="avatar" style={{ background: `linear-gradient(140deg, ${b}, ${a})` }}>
                  {initials(name)}
                </div>
                <div style={{ minWidth: 0 }}>
                  <div className="collection-name" dir="auto">
                    {name}
                  </div>
                  <div className="collection-sub">
                    {books.length} {books.length === 1 ? "book" : "books"}
                    {finished ? ` · ${finished} finished` : ""}
                  </div>
                </div>
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}

function initials(name: string) {
  const parts = name.split(/[\s,]+/).filter(Boolean);
  return ((parts[0]?.[0] ?? "") + (parts.length > 1 ? parts[parts.length - 1][0] : "")).toUpperCase() || "?";
}

export function orderedBooks(c: Collection, byId: Map<number, Book>): Book[] {
  return c.entries.map((e) => byId.get(e.bookId)).filter((b): b is Book => !!b);
}

export function CollectionStack({ c, height = 170 }: { c: Collection; height?: number }) {
  const s = useStore();
  const books = orderedBooks(c, s.booksById).slice(0, 3);
  if (c.hasCover) {
    return (
      <div className="stack" style={{ height }}>
        <div className="custom-cover">
          <img src={collectionCoverUrl(c)} alt="" loading="lazy" draggable={false} />
        </div>
      </div>
    );
  }
  if (books.length === 0) {
    const [a, b] = paletteFor(c.name);
    return (
      <div className="stack" style={{ height }}>
        <div className="custom-cover" style={{ background: `linear-gradient(150deg, ${b}, ${a})`, display: "grid", placeItems: "center", color: "rgba(255,255,255,.85)" }}>
          <Icon name={c.kind === "series" ? "layers" : "folder"} size={40} stroke={1.4} />
        </div>
      </div>
    );
  }
  const offsets = books.length === 1 ? [0] : books.length === 2 ? [-26, 26] : [-48, 0, 48];
  return (
    <div className="stack" style={{ height }}>
      {books.map((b, i) => (
        <div
          key={b.id}
          style={{
            position: "absolute",
            bottom: i === 1 && books.length === 3 ? 10 : 0,
            width: 96,
            transform: `translateX(${offsets[i]}px) rotate(${(i - (books.length - 1) / 2) * 5}deg)`,
            zIndex: i === 1 ? 3 : 2 - i,
          }}
        >
          <BookCover book={b} showBadges={false} showProgress={false} />
        </div>
      ))}
    </div>
  );
}

export function CollectionsView({ kind }: { kind: CollectionKind }) {
  const s = useStore();
  const openMenu = useMenu();
  const [q, setQ] = useState("");
  const list = s.collections.filter((c) => c.kind === kind && c.name.toLocaleLowerCase().includes(q.trim().toLocaleLowerCase()));
  const label = kind === "series" ? "Series" : "Collections";
  const all = s.collections.filter((c) => c.kind === kind);
  const menuFor = (e: MouseEvent, c: Collection) => {
    e.preventDefault();
    openMenu({
      x: e.clientX,
      y: e.clientY,
      items: [
        { heading: c.name },
        { label: "Open", icon: <Icon name="bookOpen" size={15} />, onClick: () => s.setView({ type: "collection", id: c.id }) },
        { label: "Rename / Edit…", icon: <Icon name="edit" size={15} />, onClick: () => s.setDialog({ type: "collectionEditor", kind: c.kind, id: c.id }) },
        { separator: true },
        { label: `Delete ${kind === "series" ? "Series" : "Collection"}…`, danger: true, icon: <Icon name="trash" size={15} />, onClick: () => s.setDialog({ type: "deleteCollection", id: c.id }) },
      ],
    });
  };
  return (
    <div className="page fade-in">
      <div className="page-header">
        <div>
          <h1 className="page-title">{label}</h1>
          <div className="page-subtitle">
            {kind === "series" ? "Ordered sets of books, read in sequence." : "Your own categories. A book can be in as many as you like."}
          </div>
        </div>
        <button className="btn primary" onClick={() => s.setDialog({ type: "collectionEditor", kind })}>
          <Icon name="plus" size={16} /> New {kind === "series" ? "Series" : "Collection"}
        </button>
      </div>
      {all.length > 0 && (
        <div className="toolbar">
          <div className="search">
            <Icon name="search" size={15} />
            <input className="input" placeholder={`Search ${label.toLowerCase()}…`} value={q} onChange={(e) => setQ(e.target.value)} dir="auto" />
          </div>
        </div>
      )}
      {all.length === 0 ? (
        <div className="empty">
          <div className="art">
            <Icon name={kind === "series" ? "layers" : "folder"} size={36} />
          </div>
          <h2>No {label.toLowerCase()} yet</h2>
          <p>
            {kind === "series"
              ? "Group books that belong together — like “Rust Programming” — and set their reading order."
              : "Create categories like “Programming”, “To read this summer” or “Classics”."}
          </p>
          <button className="btn primary" onClick={() => s.setDialog({ type: "collectionEditor", kind })}>
            <Icon name="plus" size={16} /> Create {kind === "series" ? "a Series" : "a Collection"}
          </button>
        </div>
      ) : (
        <div className="collection-grid">
          {list.map((c) => {
            const books = orderedBooks(c, s.booksById);
            const done = books.filter((b) => b.status === "finished").length;
            return (
              <div key={c.id} className="collection-card" onClick={() => s.setView({ type: "collection", id: c.id })} onContextMenu={(e) => menuFor(e, c)}>
                <CollectionStack c={c} />
                <div className="collection-name" dir="auto">
                  {c.name}
                </div>
                <div className="collection-sub">
                  {books.length} {books.length === 1 ? "book" : "books"}
                  {kind === "series" && books.length > 0 ? ` · ${done}/${books.length} read` : ""}
                </div>
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}

export function CollectionDetail({ id }: { id: number }) {
  const s = useStore();
  const c = s.collections.find((x) => x.id === id);
  const books = useMemo(() => (c ? orderedBooks(c, s.booksById) : []), [c, s.booksById]);
  const extra = (targets: number[]) => [
    { separator: true },
    {
      label: `Remove from this ${c?.kind === "series" ? "Series" : "Collection"}`,
      icon: <Icon name="minus" size={15} />,
      onClick: () => s.run(async () => {
        for (const t of targets) await api.removeFromCollection(id, t);
      }),
    },
  ];
  const { onMenu } = useBookActions(books, extra);
  const [sortMode, setSortMode] = useState<"order" | "title">("order");
  if (!c) {
    return (
      <div className="page">
        <div className="empty">
          <h2>This collection no longer exists</h2>
          <button className="btn" onClick={() => s.setView({ type: "collections", kind: "series" })}>
            Back
          </button>
        </div>
      </div>
    );
  }
  const isSeries = c.kind === "series";
  const entryFor = (bookId: number) => c.entries.find((e) => e.bookId === bookId);
  const shown = sortMode === "title" ? sortBooks(books, "title", false) : books;
  const finished = books.filter((b) => b.status === "finished").length;
  const nextUp = isSeries ? books.find((b) => b.status !== "finished") : undefined;

  const move = (from: number, to: number) => {
    if (to < 0 || to >= books.length) return;
    const ids = books.map((b) => b.id);
    const [x] = ids.splice(from, 1);
    ids.splice(to, 0, x);
    s.run(() => api.reorderCollection(c.id, ids));
  };

  const chooseCover = async () => {
    const f = await open({ multiple: false, filters: [{ name: "Images", extensions: ["jpg", "jpeg", "png", "webp", "gif", "bmp"] }] });
    if (f) s.run(() => api.setCollectionCoverFromFile(c.id, String(f)), "Cover updated");
  };

  return (
    <div className="page fade-in">
      <button className="btn ghost" style={{ marginBottom: 14, marginLeft: -10 }} onClick={() => s.setView({ type: "collections", kind: c.kind })}>
        <Icon name="arrowLeft" size={15} /> {isSeries ? "All Series" : "All Collections"}
      </button>
      <div className="collection-hero">
        <div className="hero-cover" style={{ width: 190 }}>
          <CollectionStack c={c} height={200} />
        </div>
        <div style={{ minWidth: 0, flex: 1 }}>
          <div className="kind">{isSeries ? "Series" : "Collection"}</div>
          <h1 dir="auto">{c.name}</h1>
          {c.description && <p dir="auto">{c.description}</p>}
          <div style={{ color: "var(--text-2)", marginBottom: 14 }}>
            {books.length} {books.length === 1 ? "book" : "books"}
            {books.length > 0 && ` · ${finished} finished`}
          </div>
          <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
            {nextUp && (
              <button className="btn primary" onClick={() => s.openReader(nextUp.id)}>
                <Icon name="bookOpen" size={15} /> {nextUp.status === "reading" ? "Continue" : "Start"}: <span dir="auto">{truncate(nextUp.title, 28)}</span>
              </button>
            )}
            <button className="btn" onClick={() => s.setDialog({ type: "collectionEditor", kind: c.kind, id: c.id })}>
              <Icon name="edit" size={15} /> Edit
            </button>
            <button className="btn" onClick={chooseCover}>
              <Icon name="image" size={15} /> {c.hasCover ? "Change Cover" : "Set Cover"}
            </button>
            {c.hasCover && (
              <button className="btn ghost" onClick={() => s.run(() => api.removeCollectionCover(c.id))}>
                Remove Cover
              </button>
            )}
            <button className="btn ghost" style={{ color: "var(--danger)" }} onClick={() => s.setDialog({ type: "deleteCollection", id: c.id })}>
              <Icon name="trash" size={15} /> Delete
            </button>
          </div>
        </div>
      </div>

      <div className="toolbar">
        <div className="section-title" style={{ margin: 0 }}>
          Books
        </div>
        <div className="spacer" />
        {!isSeries && books.length > 1 && (
          <div className="segmented">
            <button className={sortMode === "order" ? "on" : ""} onClick={() => setSortMode("order")}>
              Custom order
            </button>
            <button className={sortMode === "title" ? "on" : ""} onClick={() => setSortMode("title")}>
              Title
            </button>
          </div>
        )}
        <AddBooksButton collection={c} />
      </div>

      {books.length === 0 ? (
        <div className="empty" style={{ padding: "50px 20px" }}>
          <p>
            No books yet. Use “Add Books”, or right-click any book in your library and choose “Add to {isSeries ? "Series" : "Collection"}”.
          </p>
        </div>
      ) : (
        <div className="book-list">
          {shown.map((b, i) => {
            const entry = entryFor(b.id);
            return (
              <div key={b.id} className="series-row" onContextMenu={(e) => onMenu(e, b)}>
                <div className="order">{i + 1}</div>
                <div style={{ width: 46 }}>
                  <BookCover book={b} showBadges={false} />
                </div>
                <div>
                  {isSeries ? (
                    <input
                      className="input num-input"
                      title="Series number"
                      placeholder="#"
                      defaultValue={entry?.seriesNumber ?? ""}
                      key={`${b.id}-${entry?.seriesNumber}`}
                      onBlur={(e) => {
                        const raw = e.target.value.trim();
                        const n = raw === "" ? null : Number(raw.replace(",", "."));
                        if (raw !== "" && !Number.isFinite(n)) {
                          s.toast("Series number must be a number", "error");
                          return;
                        }
                        if (n !== (entry?.seriesNumber ?? null)) s.run(() => api.setSeriesNumber(c.id, b.id, n));
                      }}
                      onKeyDown={(e) => e.key === "Enter" && (e.target as HTMLInputElement).blur()}
                    />
                  ) : (
                    <span />
                  )}
                </div>
                <div style={{ minWidth: 0, cursor: "pointer" }} onClick={() => s.openReader(b.id)}>
                  <div className="title-cell" dir="auto" style={{ fontWeight: 600, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                    {b.title}
                  </div>
                  <div className="muted" dir="auto" style={{ color: "var(--text-2)" }}>
                    {b.author || "Unknown author"}
                  </div>
                </div>
                <div>
                  <div style={{ fontSize: 12, color: "var(--text-2)", marginBottom: 5 }}>
                    {b.status === "finished" ? "Finished" : b.status === "reading" ? `${Math.round(b.progress * 100)}%` : "Not started"}
                  </div>
                  <div className="mini-progress">
                    <div style={{ width: `${Math.round(b.progress * 100)}%` }} />
                  </div>
                </div>
                <div style={{ display: "flex", gap: 2 }}>
                  {sortMode === "order" && (
                    <>
                      <button className="icon-btn" title="Move up" disabled={i === 0} onClick={() => move(i, i - 1)}>
                        <Icon name="chevronUp" size={16} />
                      </button>
                      <button className="icon-btn" title="Move down" disabled={i === books.length - 1} onClick={() => move(i, i + 1)}>
                        <Icon name="chevronDown" size={16} />
                      </button>
                    </>
                  )}
                  <button className="icon-btn" title="Open" onClick={() => s.openReader(b.id)}>
                    <Icon name="bookOpen" size={16} />
                  </button>
                  <button className="icon-btn" title={`Remove from ${isSeries ? "series" : "collection"} (keeps the book)`} onClick={() => s.run(() => api.removeFromCollection(c.id, b.id))}>
                    <Icon name="x" size={16} />
                  </button>
                </div>
              </div>
            );
          })}
        </div>
      )}
      {isSeries && books.length > 1 && (
        <p style={{ color: "var(--text-3)", fontSize: 12, marginTop: 10 }}>
          Use the arrows to set the reading order. The number field is the optional series number (e.g. 1, 2, 2.5).
        </p>
      )}
    </div>
  );
}

function truncate(s: string, n: number) {
  return s.length > n ? s.slice(0, n - 1) + "…" : s;
}

function AddBooksButton({ collection }: { collection: Collection }) {
  const s = useStore();
  const [openList, setOpenList] = useState(false);
  const [q, setQ] = useState("");
  const [picked, setPicked] = useState<Set<number>>(new Set());
  const inIt = new Set(collection.entries.map((e) => e.bookId));
  const candidates = s.books
    .filter((b) => !inIt.has(b.id))
    .filter((b) => `${b.title} ${b.author}`.toLocaleLowerCase().includes(q.trim().toLocaleLowerCase()));
  return (
    <>
      <button className="btn" onClick={() => setOpenList(true)}>
        <Icon name="plus" size={15} /> Add Books
      </button>
      {openList && (
        <div className="scrim" onMouseDown={(e) => e.target === e.currentTarget && setOpenList(false)}>
          <div className="dialog">
            <div className="dialog-head">Add books to “{collection.name}”</div>
            <div className="dialog-body">
              <div className="search" style={{ maxWidth: "none" }}>
                <Icon name="search" size={15} />
                <input className="input" autoFocus placeholder="Search your library…" value={q} onChange={(e) => setQ(e.target.value)} dir="auto" />
              </div>
              <div className="pick-list">
                {candidates.length === 0 && <div className="side-empty">No other books to add.</div>}
                {candidates.slice(0, 300).map((b) => (
                  <label key={b.id} className="pick-item">
                    <input
                      type="checkbox"
                      checked={picked.has(b.id)}
                      onChange={() =>
                        setPicked((p) => {
                          const n = new Set(p);
                          if (n.has(b.id)) n.delete(b.id);
                          else n.add(b.id);
                          return n;
                        })
                      }
                      style={{ accentColor: "var(--accent)" }}
                    />
                    <span dir="auto" style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                      {b.title}
                    </span>
                    <span className="sub" dir="auto">
                      {b.author}
                    </span>
                  </label>
                ))}
              </div>
            </div>
            <div className="dialog-foot">
              <button className="btn" onClick={() => setOpenList(false)}>
                Cancel
              </button>
              <button
                className="btn primary"
                disabled={picked.size === 0}
                onClick={async () => {
                  const ok = await s.run(() => api.addToCollection(collection.id, [...picked]), `Added ${picked.size} ${picked.size === 1 ? "book" : "books"}`);
                  if (ok) {
                    setOpenList(false);
                    setPicked(new Set());
                  }
                }}
              >
                Add {picked.size || ""}
              </button>
            </div>
          </div>
        </div>
      )}
    </>
  );
}
