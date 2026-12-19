import { useEffect, useState } from "react";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { useStore } from "../store";
import { Icon } from "./Icon";

/** Toasts plus the background import progress panel. */
export function Toasts() {
  const s = useStore();
  const p = s.importProgress;
  const [showErrors, setShowErrors] = useState(false);
  useEffect(() => {
    if (p?.finished && p.errors.length === 0) {
      const t = setTimeout(() => s.clearImport(), 4000);
      return () => clearTimeout(t);
    }
  }, [p, s]);
  const pct = p && p.total > 0 ? Math.round((p.done / p.total) * 100) : 0;
  return (
    <div className="toasts">
      {p && (
        <div className="import-panel">
          <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
            {!p.finished ? <div className="spinner" style={{ width: 16, height: 16, borderWidth: 2 }} /> : <Icon name={p.errors.length ? "import" : "checkCircle"} size={18} />}
            <b style={{ flex: 1 }}>
              {!p.finished ? (p.total ? `Importing ${p.done} of ${p.total}…` : "Scanning files…") : `Import finished`}
            </b>
            {p.finished && (
              <button className="icon-btn" style={{ width: 24, height: 24 }} onClick={s.clearImport} title="Close">
                <Icon name="x" size={14} />
              </button>
            )}
          </div>
          {!p.finished && (
            <>
              <div className="bar">
                <div style={{ width: `${pct}%` }} />
              </div>
              <div className="cur" dir="auto">
                {p.current}
              </div>
            </>
          )}
          {p.finished && (
            <div style={{ color: "var(--text-2)", marginTop: 6 }}>
              {p.imported} added
              {p.skipped ? ` · ${p.skipped} already in library` : ""}
              {p.errors.length ? (
                <>
                  {" · "}
                  <a style={{ color: "var(--danger)", cursor: "pointer" }} onClick={() => setShowErrors((v) => !v)}>
                    {p.errors.length} could not be imported
                  </a>
                </>
              ) : null}
            </div>
          )}
          {p.errors.length > 0 && (showErrors || !p.finished) && (
            <div className="import-errors">
              {p.errors.map((e, i) => (
                <div key={i} dir="auto">
                  <b>{e.path.split(/[\\/]/).pop() || "Import"}</b>: {e.message}
                </div>
              ))}
            </div>
          )}
        </div>
      )}
      {s.toasts.map((t) => (
        <div key={t.id} className={`toast ${t.kind}`} onClick={() => s.dismissToast(t.id)}>
          <span style={{ flex: 1 }} dir="auto">
            {t.text}
          </span>
        </div>
      ))}
    </div>
  );
}

/** Native file drag & drop from the file manager (real paths, files and folders). */
export function DropZone() {
  const s = useStore();
  const [over, setOver] = useState(false);
  useEffect(() => {
    const un = getCurrentWebview().onDragDropEvent((e) => {
      const t = e.payload.type;
      if (t === "enter" || t === "over") setOver(true);
      else if (t === "leave") setOver(false);
      else if (t === "drop") {
        setOver(false);
        if (e.payload.paths.length) s.importPaths(e.payload.paths);
      }
    });
    return () => {
      un.then((f) => f());
    };
  }, [s]);
  if (!over || s.readerBookId != null) return null;
  return (
    <div className="drop-overlay">
      <div>
        <Icon name="import" size={36} />
        <div style={{ marginTop: 10 }}>Drop to add to your library</div>
        <small>Files and whole folders are welcome</small>
      </div>
    </div>
  );
}
