import { useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { api, FORMAT_LABEL } from "../api";
import { useStore } from "../store";
import type { CollectionKind, MetadataUpdate } from "../types";
import { BookCover } from "./BookCover";
import { formatSize } from "./BookViews";
import { Icon } from "./Icon";
import { Modal } from "./Modal";

export function Dialogs() {
  const s = useStore();
  const d = s.dialog;
  if (!d) return null;
  const close = () => s.setDialog(null);
  switch (d.type) {
    case "metadata":
      return <MetadataDialog bookId={d.bookId} onClose={close} />;
    case "addTo":
      return <AddToDialog kind={d.kind} bookIds={d.bookIds} onClose={close} />;
    case "collectionEditor":
      return <CollectionEditor kind={d.kind} id={d.id} bookIds={d.bookIds} onClose={close} />;
    case "remove":
      return <RemoveDialog bookIds={d.bookIds} onClose={close} />;
    case "deleteCollection":
      return <DeleteCollectionDialog id={d.id} onClose={close} />;
    case "settings":
      return <SettingsDialog onClose={close} />;
  }
}

function MetadataDialog({ bookId, onClose }: { bookId: number; onClose: () => void }) {
  const s = useStore();
  const book = s.booksById.get(bookId);
  const [m, setM] = useState<MetadataUpdate>(() => ({
    title: book?.title ?? "",
    author: book?.author ?? "",
    description: book?.description ?? "",
    publisher: book?.publisher ?? "",
    published: book?.published ?? "",
    language: book?.language ?? "",
    isbn: book?.isbn ?? "",
  }));
  if (!book) return null;
  const f = (k: keyof MetadataUpdate) => ({
    value: m[k],
    onChange: (e: { target: { value: string } }) => setM({ ...m, [k]: e.target.value }),
    dir: "auto" as const,
  });
  const save = async () => {
    if (!m.title.trim()) {
      s.toast("Title cannot be empty", "error");
      return;
    }
    if (await s.run(() => api.updateMetadata(book.id, m), "Metadata saved")) onClose();
  };
  const chooseCover = async () => {
    const file = await open({ multiple: false, filters: [{ name: "Images", extensions: ["jpg", "jpeg", "png", "webp", "gif", "bmp"] }] });
    if (file) await s.run(() => api.setBookCoverFromFile(book.id, String(file)), "Cover updated");
  };
  return (
    <Modal
      wide
      title="Edit Metadata"
      onClose={onClose}
      footer={
        <>
          <button className="btn" onClick={onClose}>
            Cancel
          </button>
          <button className="btn primary" onClick={save}>
            Save
          </button>
        </>
      }
    >
      <div style={{ display: "flex", gap: 22 }}>
        <div style={{ width: 150, flex: "none" }}>
          <BookCover book={book} showBadges={false} />
          <button className="btn" style={{ width: "100%", marginTop: 12, justifyContent: "center" }} onClick={chooseCover}>
            <Icon name="image" size={15} /> Change Cover
          </button>
          {book.hasCover && (
            <button className="btn ghost" style={{ width: "100%", marginTop: 4, justifyContent: "center" }} onClick={() => s.run(() => api.removeBookCover(book.id))}>
              Remove Cover
            </button>
          )}
          <div style={{ fontSize: 11.5, color: "var(--text-3)", marginTop: 14, lineHeight: 1.6, userSelect: "text", wordBreak: "break-all" }}>
            {FORMAT_LABEL[book.format]} · {formatSize(book.fileSize)}
            {book.pageCount ? ` · ${book.pageCount} pages` : ""}
            <br />
            {book.managed ? "Copy in library folder" : "Referenced in place"}
            <br />
            <span title={book.filePath}>{book.filePath}</span>
          </div>
        </div>
        <div className="form-grid" style={{ flex: 1, alignContent: "start" }}>
          <label className="field full">
            <span>Title</span>
            <input className="input" autoFocus {...f("title")} />
          </label>
          <label className="field full">
            <span>Author(s)</span>
            <input className="input" placeholder="Separate several authors with commas" {...f("author")} />
          </label>
          <label className="field">
            <span>Publisher</span>
            <input className="input" {...f("publisher")} />
          </label>
          <label className="field">
            <span>Published</span>
            <input className="input" placeholder="e.g. 2019" {...f("published")} />
          </label>
          <label className="field">
            <span>Language</span>
            <input className="input" placeholder="e.g. en, he" {...f("language")} />
          </label>
          <label className="field">
            <span>ISBN</span>
            <input className="input" {...f("isbn")} />
          </label>
          <label className="field full">
            <span>Description</span>
            <textarea className="input" rows={6} {...f("description")} />
          </label>
        </div>
      </div>
    </Modal>
  );
}

function AddToDialog({ kind, bookIds, onClose }: { kind: CollectionKind; bookIds: number[]; onClose: () => void }) {
  const s = useStore();
  const list = s.collections.filter((c) => c.kind === kind);
  const [q, setQ] = useState("");
  const shown = list.filter((c) => c.name.toLocaleLowerCase().includes(q.trim().toLocaleLowerCase()));
  const label = kind === "series" ? "Series" : "Collection";
  const n = bookIds.length;
  const add = async (id: number, name: string) => {
    if (await s.run(() => api.addToCollection(id, bookIds), `Added ${n === 1 ? "book" : `${n} books`} to “${name}”`)) onClose();
  };
  return (
    <Modal title={`Add ${n === 1 ? "book" : `${n} books`} to ${label}`} onClose={onClose}>
      {list.length > 5 && (
        <div className="search" style={{ maxWidth: "none" }}>
          <Icon name="search" size={15} />
          <input className="input" autoFocus placeholder={`Search ${label.toLowerCase()}…`} value={q} onChange={(e) => setQ(e.target.value)} />
        </div>
      )}
      <div className="pick-list">
        {list.length === 0 && <div className="side-empty">You have no {label.toLowerCase()} yet.</div>}
        {shown.map((c) => {
          const already = bookIds.every((b) => c.entries.some((e) => e.bookId === b));
          return (
            <div key={c.id} className="pick-item" onClick={() => !already && add(c.id, c.name)} style={already ? { opacity: 0.5, cursor: "default" } : undefined}>
              <Icon name={kind === "series" ? "layers" : "folder"} size={16} />
              <span dir="auto">{c.name}</span>
              <span className="sub">{already ? "Already added" : `${c.entries.length} books`}</span>
            </div>
          );
        })}
      </div>
      <div className="dialog-foot" style={{ padding: "10px 0 16px" }}>
        <button className="btn" onClick={onClose}>
          Cancel
        </button>
        <button className="btn primary" onClick={() => s.setDialog({ type: "collectionEditor", kind, bookIds })}>
          <Icon name="plus" size={15} /> New {label}…
        </button>
      </div>
    </Modal>
  );
}

function CollectionEditor({ kind, id, bookIds, onClose }: { kind: CollectionKind; id?: number; bookIds?: number[]; onClose: () => void }) {
  const s = useStore();
  const existing = id != null ? s.collections.find((c) => c.id === id) : undefined;
  const [name, setName] = useState(existing?.name ?? "");
  const [desc, setDesc] = useState(existing?.description ?? "");
  const label = kind === "series" ? "Series" : "Collection";
  const save = async () => {
    if (!name.trim()) {
      s.toast("Please enter a name", "error");
      return;
    }
    if (existing) {
      if (await s.run(() => api.updateCollection(existing.id, name, desc), `${label} saved`)) onClose();
    } else {
      let newId = 0;
      const ok = await s.run(async () => {
        newId = await api.createCollection(name, kind, desc, bookIds ?? []);
      }, `${label} “${name.trim()}” created`);
      if (ok) {
        onClose();
        if (!bookIds?.length) s.setView({ type: "collection", id: newId });
      }
    }
  };
  return (
    <Modal
      title={existing ? `Edit ${label}` : `New ${label}`}
      onClose={onClose}
      footer={
        <>
          <button className="btn" onClick={onClose}>
            Cancel
          </button>
          <button className="btn primary" onClick={save}>
            {existing ? "Save" : "Create"}
          </button>
        </>
      }
    >
      <div className="form-grid" style={{ gridTemplateColumns: "1fr" }}>
        <label className="field">
          <span>Name</span>
          <input
            className="input"
            autoFocus
            value={name}
            dir="auto"
            placeholder={kind === "series" ? "e.g. Rust Programming" : "e.g. Favourite Classics"}
            onChange={(e) => setName(e.target.value)}
            onKeyDown={(e) => e.key === "Enter" && save()}
          />
        </label>
        <label className="field">
          <span>Description (optional)</span>
          <textarea className="input" rows={4} value={desc} dir="auto" onChange={(e) => setDesc(e.target.value)} />
        </label>
        {bookIds && bookIds.length > 0 && !existing && (
          <p style={{ margin: 0 }}>
            {bookIds.length === 1 ? "The selected book" : `The ${bookIds.length} selected books`} will be added.
          </p>
        )}
      </div>
    </Modal>
  );
}

function RemoveDialog({ bookIds, onClose }: { bookIds: number[]; onClose: () => void }) {
  const s = useStore();
  const books = bookIds.map((id) => s.booksById.get(id)).filter(Boolean);
  const managed = books.filter((b) => b!.managed).length;
  const [deleteCopies, setDeleteCopies] = useState(false);
  const n = books.length;
  const remove = async () => {
    if (await s.run(() => api.removeBooks(bookIds, deleteCopies), `Removed ${n === 1 ? "1 book" : `${n} books`} from the library`)) onClose();
  };
  return (
    <Modal
      title={n === 1 ? "Remove book from library?" : `Remove ${n} books from library?`}
      onClose={onClose}
      footer={
        <>
          <button className="btn" onClick={onClose}>
            Cancel
          </button>
          <button className="btn danger" onClick={remove}>
            Remove
          </button>
        </>
      }
    >
      <p dir="auto">
        {n === 1 ? <b>{books[0]!.title}</b> : `${n} books`} will be removed from Rusty Books, along with reading progress and bookmarks.
      </p>
      <p>
        <b>Your original files are not deleted.</b>
      </p>
      {managed > 0 && (
        <label className="check" style={{ marginBottom: 10 }}>
          <input type="checkbox" checked={deleteCopies} onChange={(e) => setDeleteCopies(e.target.checked)} />
          Also delete the {managed === 1 ? "copy" : `${managed} copies`} Rusty Books made in its library folder
        </label>
      )}
    </Modal>
  );
}

function DeleteCollectionDialog({ id, onClose }: { id: number; onClose: () => void }) {
  const s = useStore();
  const c = s.collections.find((x) => x.id === id);
  if (!c) return null;
  const label = c.kind === "series" ? "series" : "collection";
  const del = async () => {
    if (await s.run(() => api.deleteCollection(id), `Deleted ${label} “${c.name}”`)) {
      onClose();
      if (s.view.type === "collection" && s.view.id === id) s.setView({ type: "collections", kind: c.kind });
    }
  };
  return (
    <Modal
      title={`Delete ${label}?`}
      onClose={onClose}
      footer={
        <>
          <button className="btn" onClick={onClose}>
            Cancel
          </button>
          <button className="btn danger" onClick={del}>
            Delete {label}
          </button>
        </>
      }
    >
      <p dir="auto">
        “{c.name}” will be deleted. The {c.entries.length} {c.entries.length === 1 ? "book" : "books"} in it stay in your library.
      </p>
    </Modal>
  );
}

function SettingsDialog({ onClose }: { onClose: () => void }) {
  const s = useStore();
  const mode = s.settings.storageMode || "reference";
  const theme = s.settings.theme || "dark";
  const chooseDir = async () => {
    const d = await open({ directory: true, multiple: false, title: "Choose the Rusty Books library folder" });
    if (d) s.setSetting("libraryDir", String(d));
  };
  return (
    <Modal wide title="Settings" onClose={onClose} footer={<button className="btn primary" onClick={onClose}>Done</button>}>
      <h4 style={{ margin: "4px 0 10px" }}>Appearance</h4>
      <div className="segmented" style={{ marginBottom: 22 }}>
        <button className={theme === "dark" ? "on" : ""} onClick={() => s.setSetting("theme", "dark")} style={{ padding: "0 14px" }}>
          <Icon name="moon" size={14} /> &nbsp;Dark
        </button>
        <button className={theme === "light" ? "on" : ""} onClick={() => s.setSetting("theme", "light")} style={{ padding: "0 14px" }}>
          <Icon name="sun" size={14} /> &nbsp;Light
        </button>
        <button className={theme === "linen" ? "on" : ""} onClick={() => s.setSetting("theme", "linen")} style={{ padding: "0 14px" }}>
          <span style={{ width: 12, height: 12, borderRadius: 3, background: "#f4eee7", border: "1px solid rgba(0,0,0,.35)", display: "inline-block" }} /> &nbsp;Linen
        </button>
      </div>

      <h4 style={{ margin: "4px 0 10px" }}>When importing books</h4>
      <label className={`radio-card ${mode === "reference" ? "on" : ""}`}>
        <input type="radio" name="storage" checked={mode === "reference"} onChange={() => s.setSetting("storageMode", "reference")} />
        <div>
          <b>Keep files where they are</b>
          <small>Rusty Books remembers where each book lives. Nothing is moved or copied.</small>
        </div>
      </label>
      <label className={`radio-card ${mode === "copy" ? "on" : ""}`}>
        <input type="radio" name="storage" checked={mode === "copy"} onChange={() => s.setSetting("storageMode", "copy")} />
        <div style={{ flex: 1, minWidth: 0 }}>
          <b>Copy into the Rusty Books library folder</b>
          <small>A copy is organised by author. Your original files are left untouched.</small>
          {mode === "copy" && (
            <div style={{ display: "flex", gap: 8, marginTop: 10, alignItems: "center" }}>
              <input className="input" readOnly value={s.settings.libraryDir ?? ""} style={{ flex: 1, minWidth: 0 }} />
              <button className="btn" onClick={chooseDir}>
                Change…
              </button>
            </div>
          )}
        </div>
      </label>

      <h4 style={{ margin: "20px 0 8px" }}>Privacy</h4>
      <p style={{ margin: 0 }}>
        Rusty Books works entirely offline. Your books, reading progress and settings are stored only on this computer, in{" "}
        <span style={{ userSelect: "text", color: "var(--text)" }}>{s.settings.dataDir}</span>. Nothing is ever sent anywhere.
      </p>
      <h4 style={{ margin: "20px 0 8px" }}>Keyboard</h4>
      <p style={{ margin: 0, lineHeight: 1.8 }}>
        <b>Ctrl+F</b> search · <b>Ctrl+O</b> import books · <b>Ctrl+Click</b> select several books · In the reader: <b>← →</b> page,{" "}
        <b>Ctrl+B</b> bookmark, <b>F11</b> full screen, <b>Esc</b> back to library
      </p>
    </Modal>
  );
}
