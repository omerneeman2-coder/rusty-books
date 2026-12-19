import { useCallback, useEffect, useRef, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { api, errorMessage } from "../api";
import { Icon } from "../components/Icon";
import { useStore } from "../store";
import type { Book, Bookmark } from "../types";
import { MOD } from "../platform";

export interface ReaderPrefs {
  theme: "light" | "sepia" | "dark" | "black";
  font: "publisher" | "literata" | "sourceserif" | "inter" | "georgia" | "system";
  fontSize: number; // percent
  lineHeight: number;
  width: "narrow" | "medium" | "wide";
  justify: boolean;
}

export const DEFAULT_PREFS: ReaderPrefs = {
  theme: "dark",
  font: "literata",
  fontSize: 110,
  lineHeight: 1.65,
  width: "medium",
  justify: false,
};

export const READER_THEMES: Record<ReaderPrefs["theme"], { bg: string; fg: string; bar: string; muted: string; border: string; hover: string; link: string; label: string }> = {
  light: { bg: "#fbfaf7", fg: "#1f1e1c", bar: "#f3f1ec", muted: "#7a776f", border: "rgba(0,0,0,.08)", hover: "rgba(0,0,0,.05)", link: "#b4532a", label: "Light" },
  sepia: { bg: "#f4ecd8", fg: "#3b2f22", bar: "#ebe1c9", muted: "#857358", border: "rgba(60,40,10,.12)", hover: "rgba(60,40,10,.07)", link: "#9c4a1d", label: "Sepia" },
  dark: { bg: "#1b1b1d", fg: "#d9d6cf", bar: "#18181a", muted: "#85837d", border: "rgba(255,255,255,.07)", hover: "rgba(255,255,255,.06)", link: "#ec956a", label: "Dark" },
  black: { bg: "#000000", fg: "#c4c2bd", bar: "#0b0b0b", muted: "#6f6d68", border: "rgba(255,255,255,.08)", hover: "rgba(255,255,255,.07)", link: "#e48a5f", label: "Black" },
};

export function usePrefs(): [ReaderPrefs, (p: Partial<ReaderPrefs>) => void] {
  const s = useStore();
  let prefs = DEFAULT_PREFS;
  try {
    if (s.settings.reader) prefs = { ...DEFAULT_PREFS, ...JSON.parse(s.settings.reader) };
  } catch {
    /* fall back to defaults */
  }
  const update = useCallback(
    (p: Partial<ReaderPrefs>) => s.setSetting("reader", JSON.stringify({ ...prefs, ...p })),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [s.settings.reader, s.setSetting],
  );
  return [prefs, update];
}

export function themeVars(t: ReaderPrefs["theme"]): React.CSSProperties {
  const c = READER_THEMES[t];
  return {
    ["--reader-bg" as string]: c.bg,
    ["--reader-fg" as string]: c.fg,
    ["--reader-bar" as string]: c.bar,
    ["--reader-muted" as string]: c.muted,
    ["--reader-border" as string]: c.border,
    ["--reader-hover" as string]: c.hover,
  };
}

/** Fullscreen via the native window, plus auto-hiding chrome while immersed. */
export function useFullscreen() {
  const [fs, setFs] = useState(false);
  const [barVisible, setBarVisible] = useState(true);
  const timer = useRef<number | undefined>(undefined);
  const toggle = useCallback(async () => {
    try {
      const w = getCurrentWindow();
      const next = !(await w.isFullscreen());
      await w.setFullscreen(next);
      setFs(next);
    } catch {
      /* ignore */
    }
  }, []);
  const exit = useCallback(async () => {
    try {
      await getCurrentWindow().setFullscreen(false);
    } catch {
      /* ignore */
    }
    setFs(false);
  }, []);
  const poke = useCallback(() => {
    setBarVisible(true);
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => setBarVisible(false), 2200);
  }, []);
  useEffect(() => () => {
    window.clearTimeout(timer.current);
    getCurrentWindow().setFullscreen(false).catch(() => {});
  }, []);
  return { fs, toggle, exit, poke, barVisible };
}

export function useBookmarks(bookId: number) {
  const s = useStore();
  const [items, setItems] = useState<Bookmark[]>([]);
  useEffect(() => {
    api.listBookmarks(bookId).then(setItems).catch(() => {});
  }, [bookId]);
  const add = async (position: string, label: string) => {
    try {
      setItems(await api.addBookmark(bookId, position, label));
      s.toast("Bookmark added", "success");
    } catch (e) {
      s.toast(errorMessage(e), "error");
    }
  };
  const remove = async (id: number) => {
    try {
      setItems(await api.deleteBookmark(bookId, id));
    } catch (e) {
      s.toast(errorMessage(e), "error");
    }
  };
  return { items, add, remove };
}

export function BookmarkList({
  items,
  onGo,
  onRemove,
  describe,
}: {
  items: Bookmark[];
  onGo: (b: Bookmark) => void;
  onRemove: (id: number) => void;
  describe: (b: Bookmark) => string;
}) {
  if (items.length === 0)
    return (
      <div className="side-empty">
        No bookmarks yet.
        <br />
        Press <b>{MOD}B</b> or the bookmark button to add one.
      </div>
    );
  return (
    <>
      {items.map((b) => (
        <div key={b.id} className="bm-item" onClick={() => onGo(b)}>
          <Icon name="bookmark" size={15} />
          <div className="lbl">
            <div dir="auto">{b.label || "Bookmark"}</div>
            <small>
              {describe(b)} · {new Date(b.createdAt * 1000).toLocaleDateString()}
            </small>
          </div>
          <button
            className="icon-btn"
            style={{ width: 26, height: 26 }}
            title="Delete bookmark"
            onClick={(e) => {
              e.stopPropagation();
              onRemove(b.id);
            }}
          >
            <Icon name="x" size={14} />
          </button>
        </div>
      ))}
    </>
  );
}

export function ReaderError({ message, onBack }: { message: string; onBack: () => void }) {
  return (
    <div className="reader-error">
      <div className="empty" style={{ padding: 0 }}>
        <div className="art">
          <Icon name="bookOpen" size={34} />
        </div>
        <h2>This book could not be opened</h2>
        <p>{message}</p>
        <button className="btn" onClick={onBack}>
          <Icon name="arrowLeft" size={15} /> Back to Library
        </button>
      </div>
    </div>
  );
}

export function FinishButton({ book, progress }: { book: Book; progress: number }) {
  const s = useStore();
  const [done, setDone] = useState(book.status === "finished");
  if (progress < 0.97 || done) return null;
  return (
    <button
      className="btn"
      style={{ height: 26 }}
      onClick={async () => {
        if (await s.run(() => api.setStatus([book.id], "finished"), "Marked as finished")) setDone(true);
      }}
    >
      <Icon name="checkCircle" size={14} /> Mark as Finished
    </button>
  );
}
