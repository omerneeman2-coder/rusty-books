import { useStore } from "../store";
import type { LibrarySection, View } from "../types";
import { Icon } from "./Icon";
import logo from "../../app-icon.svg";

function same(a: View, b: View) {
  return JSON.stringify(a) === JSON.stringify(b);
}

export function Sidebar() {
  const s = useStore();
  const v = s.view;
  const counts = {
    all: s.books.length,
    recent: s.books.filter((b) => Date.now() / 1000 - b.addedAt < 60 * 60 * 24 * 30).length,
    reading: s.books.filter((b) => b.status === "reading").length,
    finished: s.books.filter((b) => b.status === "finished").length,
    favorites: s.books.filter((b) => b.favorite).length,
  };
  const item = (target: View, icon: string, label: string, count?: number) => {
    const active =
      same(v, target) ||
      (target.type === "collections" && v.type === "collection" && s.collections.find((c) => c.id === v.id)?.kind === target.kind) ||
      (target.type === "authors" && v.type === "author");
    return (
      <button className={`nav-item ${active ? "active" : ""}`} onClick={() => s.setView(target)}>
        <Icon name={icon} size={17} />
        <span className="name">{label}</span>
        {count != null && count > 0 && <span className="count">{count}</span>}
      </button>
    );
  };
  const sec = (section: LibrarySection, icon: string, label: string) =>
    item({ type: "library", section }, icon, label, counts[section]);
  const series = s.collections.filter((c) => c.kind === "series");
  const cols = s.collections.filter((c) => c.kind === "collection");
  const authorCount = new Set(s.books.map((b) => b.author || "Unknown author")).size;

  return (
    <aside className="sidebar">
      <div className="brand">
        <img src={logo} alt="" />
        Rusty Books
      </div>
      <div className="nav-label">Library</div>
      {sec("all", "books", "All Books")}
      {sec("recent", "clock", "Recently Added")}
      {sec("reading", "bookOpen", "Currently Reading")}
      {sec("finished", "checkCircle", "Finished")}
      {sec("favorites", "star", "Favorites")}
      <div className="nav-label">Organize</div>
      {item({ type: "collections", kind: "series" }, "layers", "Series", series.length)}
      {item({ type: "collections", kind: "collection" }, "folder", "Collections", cols.length)}
      {item({ type: "authors" }, "user", "Authors", authorCount)}

      {series.length + cols.length > 0 && (
        <>
          <div className="nav-label">Shelves</div>
          {[...series, ...cols].slice(0, 30).map((c) => (
            <button
              key={c.id}
              className={`nav-item ${v.type === "collection" && v.id === c.id ? "active" : ""}`}
              onClick={() => s.setView({ type: "collection", id: c.id })}
              title={c.name}
            >
              <Icon name={c.kind === "series" ? "layers" : "folder"} size={15} />
              <span className="name" dir="auto">
                {c.name}
              </span>
              <span className="count">{c.entries.length}</span>
            </button>
          ))}
        </>
      )}

      <div className="sidebar-footer">
        <button className="nav-item" onClick={() => s.setDialog({ type: "settings" })}>
          <Icon name="settings" size={17} />
          <span className="name">Settings</span>
        </button>
      </div>
    </aside>
  );
}
