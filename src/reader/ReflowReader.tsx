import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import literataLatin from "@fontsource-variable/literata/files/literata-latin-wght-normal.woff2?url";
import literataExt from "@fontsource-variable/literata/files/literata-latin-ext-wght-normal.woff2?url";
import literataCyr from "@fontsource-variable/literata/files/literata-cyrillic-wght-normal.woff2?url";
import serifLatin from "@fontsource-variable/source-serif-4/files/source-serif-4-latin-wght-normal.woff2?url";
import serifExt from "@fontsource-variable/source-serif-4/files/source-serif-4-latin-ext-wght-normal.woff2?url";
import interLatin from "@fontsource-variable/inter/files/inter-latin-wght-normal.woff2?url";
import interExt from "@fontsource-variable/inter/files/inter-latin-ext-wght-normal.woff2?url";
import interCyr from "@fontsource-variable/inter/files/inter-cyrillic-wght-normal.woff2?url";
import { api, errorMessage, RBOOK } from "../api";
import { Icon } from "../components/Icon";
import { useStore } from "../store";
import type { Book, ChapterContent, ReaderDoc, TocEntry } from "../types";
import { isMac, MOD } from "../platform";
import {
  BookmarkList,
  FinishButton,
  READER_THEMES,
  type ReaderPrefs,
  themeVars,
  useBookmarks,
  useFullscreen,
  usePrefs,
} from "./shared";

interface Pos {
  chapter: number;
  offset: number;
}

const abs = (u: string) => new URL(u, window.location.href).href;
const FONT_FACES = `
@font-face{font-family:"RB Literata";font-weight:200 900;font-display:block;src:url(${abs(literataLatin)}) format("woff2");unicode-range:U+0000-00FF,U+0131,U+0152-0153,U+02BB-02BC,U+02C6,U+02DA,U+02DC,U+2000-206F,U+2074,U+20AC,U+2122,U+2191,U+2193,U+2212,U+2215,U+FEFF,U+FFFD}
@font-face{font-family:"RB Literata";font-weight:200 900;font-display:block;src:url(${abs(literataExt)}) format("woff2");unicode-range:U+0100-02AF,U+0304,U+0308,U+0329,U+1E00-1E9F,U+1EF2-1EFF,U+2020,U+20A0-20AB,U+20AD-20C0,U+2113,U+2C60-2C7F,U+A720-A7FF}
@font-face{font-family:"RB Literata";font-weight:200 900;font-display:block;src:url(${abs(literataCyr)}) format("woff2");unicode-range:U+0301,U+0400-045F,U+0490-0491,U+04B0-04B1,U+2116}
@font-face{font-family:"RB Source Serif";font-weight:200 900;font-display:block;src:url(${abs(serifLatin)}) format("woff2");unicode-range:U+0000-00FF,U+0131,U+0152-0153,U+02BB-02BC,U+02C6,U+02DA,U+02DC,U+2000-206F,U+20AC,U+2122,U+2212,U+FEFF,U+FFFD}
@font-face{font-family:"RB Source Serif";font-weight:200 900;font-display:block;src:url(${abs(serifExt)}) format("woff2");unicode-range:U+0100-02AF,U+1E00-1EFF,U+20A0-20C0,U+2C60-2C7F,U+A720-A7FF}
@font-face{font-family:"RB Inter";font-weight:100 900;font-display:block;src:url(${abs(interLatin)}) format("woff2");unicode-range:U+0000-00FF,U+0131,U+0152-0153,U+02BB-02BC,U+02C6,U+02DA,U+02DC,U+2000-206F,U+20AC,U+2122,U+2212,U+FEFF,U+FFFD}
@font-face{font-family:"RB Inter";font-weight:100 900;font-display:block;src:url(${abs(interExt)}) format("woff2");unicode-range:U+0100-02AF,U+1E00-1EFF,U+20A0-20C0,U+2C60-2C7F,U+A720-A7FF}
@font-face{font-family:"RB Inter";font-weight:100 900;font-display:block;src:url(${abs(interCyr)}) format("woff2");unicode-range:U+0400-045F,U+0490-0491,U+04B0-04B1,U+2116}
`;

// Hebrew/Arabic fall back to fonts that ship with Windows.
const RTL_FALLBACK = `"Segoe UI", "David", "Frank Ruehl CLM", "Arial Hebrew", Tahoma, "Times New Roman"`;
const FONT_STACKS: Record<ReaderPrefs["font"], string> = {
  publisher: "",
  literata: `"RB Literata", Georgia, ${RTL_FALLBACK}, serif`,
  sourceserif: `"RB Source Serif", Georgia, ${RTL_FALLBACK}, serif`,
  inter: `"RB Inter", "Segoe UI", ${RTL_FALLBACK}, sans-serif`,
  georgia: `Georgia, "Times New Roman", ${RTL_FALLBACK}, serif`,
  system: `"Segoe UI", system-ui, ${RTL_FALLBACK}, sans-serif`,
};
const WIDTHS = { narrow: "34em", medium: "42em", wide: "56em" };

function buildDoc(c: ChapterContent, prefs: ReaderPrefs, doc: ReaderDoc): string {
  const t = READER_THEMES[prefs.theme];
  const font = FONT_STACKS[prefs.font];
  const override = prefs.font !== "publisher";
  const css = `
html{background:${t.bg};color:${t.fg};-webkit-font-smoothing:antialiased}
html,body{margin:0;padding:0}
body{max-width:${WIDTHS[prefs.width]};margin:0 auto !important;padding:56px 44px 30vh !important;box-sizing:border-box;
 font-size:${prefs.fontSize}% !important;line-height:${prefs.lineHeight} !important;
 ${override ? `font-family:${font} !important;` : ""}color:${t.fg} !important;background:transparent !important;
 overflow-wrap:break-word;text-rendering:optimizeLegibility;cursor:auto}
body *{${override ? "font-family:inherit !important;" : ""}line-height:inherit !important;color:inherit !important;background-color:transparent !important;max-width:100%}
p{${prefs.justify ? "text-align:justify;hyphens:auto;" : ""}margin-top:0;margin-bottom:.9em}
h1,h2,h3,h4{line-height:1.25 !important;text-wrap:balance}
img,svg,video{max-width:100% !important;height:auto !important;object-fit:contain}
svg image{max-width:100%}
a{color:${t.link} !important;text-decoration:none}
a:hover{text-decoration:underline}
pre,code{white-space:pre-wrap;font-family:Consolas,"Cascadia Mono",monospace !important;font-size:.9em}
blockquote{margin-inline:1.2em;opacity:.92}
table{border-collapse:collapse}td,th{border:1px solid ${t.border};padding:.3em .5em}
hr{border:0;border-top:1px solid ${t.border}}
::selection{background:${t.link}44}
.verse{margin:0 0 .2em 1.5em}
.chapter-end{margin:5em auto 0;text-align:center;opacity:.45;font-size:.85em;font-family:"RB Inter","Segoe UI",sans-serif !important}
::-webkit-scrollbar{width:11px}::-webkit-scrollbar-thumb{background:${t.border};border-radius:10px;border:3px solid transparent;background-clip:content-box}
`;
  const base = c.base ? `<base href="${RBOOK}${c.base}">` : "";
  const lang = doc.language ? ` lang="${doc.language.replace(/"/g, "")}"` : "";
  return `<!DOCTYPE html><html dir="${doc.dir}"${lang}><head><meta charset="utf-8">${base}<style>${FONT_FACES}</style>${c.head}<style>${css}</style></head><body class="${c.bodyClass.replace(/"/g, "")}">${c.body}</body></html>`;
}

function flattenToc(toc: TocEntry[], depth = 0, out: { e: TocEntry; depth: number }[] = []) {
  for (const e of toc) {
    out.push({ e, depth });
    flattenToc(e.children, depth + 1, out);
  }
  return out;
}

export function ReflowReader({ book, doc, onClose }: { book: Book; doc: ReaderDoc; onClose: () => void }) {
  const s = useStore();
  const [prefs, setPrefs] = usePrefs();
  const initial = useMemo<Pos>(() => {
    try {
      const p = book.position ? JSON.parse(book.position) : null;
      if (p && typeof p.chapter === "number") return { chapter: Math.min(p.chapter, doc.chapters.length - 1), offset: p.offset ?? 0 };
    } catch {
      /* ignore */
    }
    return { chapter: 0, offset: 0 };
  }, [book.position, doc.chapters.length]);
  const [chapter, setChapter] = useState(initial.chapter);
  const [content, setContent] = useState<ChapterContent | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [frac, setFrac] = useState(initial.offset);
  const [side, setSide] = useState<"toc" | "bookmarks" | null>(null);
  const [showPrefs, setShowPrefs] = useState(false);
  const frame = useRef<HTMLIFrameElement>(null);
  const pending = useRef<{ offset?: number; anchor?: string | null }>({ offset: initial.offset });
  const saveTimer = useRef<number | undefined>(undefined);
  const posRef = useRef<Pos>(initial);
  const fs = useFullscreen();
  const bm = useBookmarks(book.id);
  const n = doc.chapters.length;
  const rtl = doc.dir === "rtl";

  const progress = n ? (chapter + frac) / n : 0;

  // Load chapter HTML.
  useEffect(() => {
    let live = true;
    setContent(null);
    // A failed chapter must not keep showing its error once the reader moves to another one.
    setError(null);
    api
      .getChapter(book.id, chapter)
      .then((c) => live && setContent(c))
      .catch((e) => live && setError(errorMessage(e)));
    return () => {
      live = false;
    };
  }, [book.id, chapter]);

  const persist = useCallback(() => {
    const p = posRef.current;
    const overall = n ? Math.min(1, (p.chapter + p.offset) / n) : 0;
    api.saveProgress(book.id, JSON.stringify({ chapter: p.chapter, offset: Number(p.offset.toFixed(5)) }), overall).catch(() => {});
  }, [book.id, n]);

  const scheduleSave = useCallback(() => {
    window.clearTimeout(saveTimer.current);
    saveTimer.current = window.setTimeout(persist, 500);
  }, [persist]);

  useEffect(
    () => () => {
      window.clearTimeout(saveTimer.current);
      persist();
    },
    [persist],
  );

  const scroller = () => frame.current?.contentDocument?.scrollingElement as HTMLElement | null | undefined;

  const goChapter = useCallback(
    (i: number, opts: { offset?: number; anchor?: string | null } = {}) => {
      if (i < 0 || i >= n) return;
      pending.current = { offset: opts.offset ?? 0, anchor: opts.anchor };
      posRef.current = { chapter: i, offset: opts.offset ?? 0 };
      setFrac(opts.offset ?? 0);
      if (i === chapter) {
        applyPending();
      } else {
        setChapter(i);
      }
      scheduleSave();
    },
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [n, chapter, scheduleSave],
  );

  function applyPending() {
    const se = scroller();
    const d = frame.current?.contentDocument;
    if (!se || !d) return;
    const p = pending.current;
    if (p.anchor) {
      const el = d.getElementById(p.anchor) ?? d.getElementsByName(p.anchor)[0];
      if (el) {
        el.scrollIntoView({ block: "start" });
        pending.current = {};
        return;
      }
    }
    if (p.offset != null) se.scrollTop = p.offset * Math.max(0, se.scrollHeight - se.clientHeight);
    pending.current = {};
  }

  const page = useCallback(
    (dir: 1 | -1) => {
      const se = scroller();
      if (!se) return;
      const max = se.scrollHeight - se.clientHeight;
      if (dir > 0 && se.scrollTop >= max - 4) return goChapter(chapter + 1, { offset: 0 });
      if (dir < 0 && se.scrollTop <= 4) return goChapter(chapter - 1, { offset: 1 });
      se.scrollBy({ top: dir * se.clientHeight * 0.9, behavior: "smooth" });
    },
    [chapter, goChapter],
  );

  const addBookmark = useCallback(() => {
    const d = frame.current?.contentDocument;
    let snippet = "";
    if (d) {
      const el = d.elementFromPoint(d.documentElement.clientWidth / 2, 70);
      snippet = (el?.textContent ?? "").replace(/\s+/g, " ").trim().slice(0, 70);
    }
    const title = doc.chapters[chapter]?.title || tocLabelFor(chapter) || `Chapter ${chapter + 1}`;
    bm.add(JSON.stringify(posRef.current), snippet ? `${title} — ${snippet}` : title);
  }, [bm, chapter, doc.chapters]);

  const keyHandler = useRef<(e: KeyboardEvent) => void>(() => {});
  keyHandler.current = (e: KeyboardEvent) => {
    const target = e.target as HTMLElement | null;
    if (target && ["INPUT", "TEXTAREA", "SELECT"].includes(target.tagName) && target.ownerDocument === document) return;
    const next = rtl ? "ArrowLeft" : "ArrowRight";
    const prev = rtl ? "ArrowRight" : "ArrowLeft";
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "b") {
      e.preventDefault();
      addBookmark();
    } else if (e.ctrlKey && e.key === next) {
      e.preventDefault();
      goChapter(chapter + 1);
    } else if (e.ctrlKey && e.key === prev) {
      e.preventDefault();
      goChapter(chapter - 1);
    } else if (e.key === next || e.key === "PageDown" || (e.key === " " && !e.shiftKey)) {
      e.preventDefault();
      page(1);
    } else if (e.key === prev || e.key === "PageUp" || (e.key === " " && e.shiftKey)) {
      e.preventDefault();
      page(-1);
    } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      if (e.target instanceof Node && e.target.ownerDocument === document) {
        e.preventDefault();
        scroller()?.scrollBy({ top: e.key === "ArrowDown" ? 60 : -60 });
      }
    } else if (e.key === "Home" && e.ctrlKey) {
      goChapter(0);
    } else if (e.key === "F11" || (e.metaKey && e.ctrlKey && e.key.toLowerCase() === "f")) {
      e.preventDefault();
      fs.toggle();
    } else if (e.key === "Escape") {
      if (showPrefs) setShowPrefs(false);
      else if (fs.fs) fs.exit();
      else onClose();
    } else if (e.key.toLowerCase() === "t" && !e.ctrlKey) {
      setSide((v) => (v === "toc" ? null : "toc"));
    }
  };

  useEffect(() => {
    const h = (e: KeyboardEvent) => keyHandler.current(e);
    window.addEventListener("keydown", h);
    return () => window.removeEventListener("keydown", h);
  }, []);

  const srcDoc = useMemo(() => (content ? buildDoc(content, prefs, doc) : ""), [content, prefs, doc]);

  // When only the look changes, keep the reading position.
  const prevSrc = useRef("");
  useEffect(() => {
    if (prevSrc.current && content && pending.current.offset == null && !pending.current.anchor) {
      pending.current = { offset: posRef.current.offset };
    }
    prevSrc.current = srcDoc;
  }, [srcDoc, content]);

  const onFrameLoad = () => {
    const d = frame.current?.contentDocument;
    const w = frame.current?.contentWindow;
    if (!d || !w) return;
    applyPending();
    d.addEventListener("keydown", (e) => keyHandler.current(e));
    d.addEventListener("mousemove", () => fs.fs && fs.poke());
    w.addEventListener(
      "scroll",
      () => {
        const se = d.scrollingElement as HTMLElement;
        const max = se.scrollHeight - se.clientHeight;
        const f = max > 0 ? Math.min(1, Math.max(0, se.scrollTop / max)) : 1;
        posRef.current = { chapter: posRef.current.chapter, offset: f };
        setFrac(f);
        scheduleSave();
      },
      { passive: true },
    );
    d.addEventListener("click", (e) => {
      const a = (e.target as Element | null)?.closest?.("a[href]") as HTMLAnchorElement | null;
      if (!a) return;
      e.preventDefault();
      const raw = a.getAttribute("href") ?? "";
      if (raw.startsWith("#")) {
        const el = d.getElementById(raw.slice(1)) ?? d.getElementsByName(raw.slice(1))[0];
        el?.scrollIntoView({ block: "start" });
        return;
      }
      const prefix = `${RBOOK}epub/${book.id}/`;
      const href = a.href;
      if (href.startsWith(prefix)) {
        const [path, anchor] = decodeURIComponent(href.slice(prefix.length)).split("#");
        const idx = doc.chapters.findIndex((c) => c.href === path);
        if (idx >= 0) goChapter(idx, { anchor: anchor ?? null });
        return;
      }
      if (/^https?:/i.test(raw) && !raw.includes("rbook.localhost")) s.toast(`External link (Rusty Books stays offline): ${raw}`);
    });
    // Mark the end of a chapter with a button-like hint.
    if (posRef.current.chapter < n - 1 && !d.querySelector(".chapter-end")) {
      const end = d.createElement("div");
      end.className = "chapter-end";
      end.textContent = "End of chapter — press → or Space to continue";
      if (rtl) end.textContent = "סוף הפרק — המשך עם ← או רווח";
      d.body.appendChild(end);
    }
    posRef.current = { ...posRef.current, chapter };
  };

  const flatToc = useMemo(() => flattenToc(doc.toc), [doc.toc]);
  function tocLabelFor(ch: number) {
    let label: string | null = null;
    for (const { e } of flatToc) if (e.chapter <= ch) label = e.label;
    return label;
  }
  const currentToc = useMemo(() => {
    let idx = -1;
    flatToc.forEach(({ e }, i) => {
      if (e.chapter <= chapter) idx = i;
    });
    return idx;
  }, [flatToc, chapter]);

  const chapterTitle = doc.chapters[chapter]?.title || tocLabelFor(chapter) || `Section ${chapter + 1} of ${n}`;
  const t = READER_THEMES[prefs.theme];

  return (
    <div
      className={`reader ${fs.fs ? "immersive" : ""} ${fs.fs && fs.barVisible ? "show-bar" : ""}`}
      style={themeVars(prefs.theme)}
      onMouseMove={() => fs.fs && fs.poke()}
      data-theme={prefs.theme === "light" || prefs.theme === "sepia" ? "light" : "dark"}
    >
      <div className="reader-bar">
        <button className="icon-btn" title="Back to library (Esc)" onClick={onClose}>
          <Icon name="arrowLeft" size={18} />
        </button>
        <button className={`icon-btn ${side === "toc" ? "active" : ""}`} title="Contents (T)" onClick={() => setSide(side === "toc" ? null : "toc")}>
          <Icon name="toc" size={18} />
        </button>
        <button className={`icon-btn ${side === "bookmarks" ? "active" : ""}`} title="Bookmarks" onClick={() => setSide(side === "bookmarks" ? null : "bookmarks")}>
          <Icon name="bookmark" size={17} />
        </button>
        <div className="reader-title" dir="auto">
          {book.title}
          <small dir="auto">{book.author}</small>
        </div>
        <button className="icon-btn" title={`Add bookmark (${MOD}B)`} onClick={addBookmark}>
          <Icon name="plus" size={17} />
        </button>
        <button className={`icon-btn ${showPrefs ? "active" : ""}`} title="Appearance" onClick={() => setShowPrefs((v) => !v)}>
          <Icon name="type" size={18} />
        </button>
        <button className="icon-btn" title={isMac ? "Full screen (⌃⌘F)" : "Full screen (F11)"} onClick={fs.toggle}>
          <Icon name={fs.fs ? "minimize" : "maximize"} size={17} />
        </button>
      </div>
      <div className="reader-body">
        {side && (
          <div className="reader-side">
            <div className="side-tabs">
              <button className={side === "toc" ? "on" : ""} onClick={() => setSide("toc")}>
                Contents
              </button>
              <button className={side === "bookmarks" ? "on" : ""} onClick={() => setSide("bookmarks")}>
                Bookmarks{bm.items.length ? ` (${bm.items.length})` : ""}
              </button>
            </div>
            <div className="side-scroll">
              {side === "toc" &&
                (flatToc.length ? (
                  flatToc.map(({ e, depth }, i) => (
                    <button
                      key={i}
                      className={`toc-item ${i === currentToc ? "current" : ""}`}
                      style={{ paddingInlineStart: 10 + depth * 16 }}
                      dir="auto"
                      onClick={() => goChapter(e.chapter, { anchor: e.anchor })}
                    >
                      {e.label || `Section ${e.chapter + 1}`}
                    </button>
                  ))
                ) : (
                  doc.chapters.map((c, i) => (
                    <button key={i} className={`toc-item ${i === chapter ? "current" : ""}`} onClick={() => goChapter(i)} dir="auto">
                      {c.title || `Section ${i + 1}`}
                    </button>
                  ))
                ))}
              {side === "bookmarks" && (
                <BookmarkList
                  items={bm.items}
                  onRemove={bm.remove}
                  describe={(b) => {
                    try {
                      const p = JSON.parse(b.position) as Pos;
                      return `${Math.round(((p.chapter + p.offset) / n) * 100)}%`;
                    } catch {
                      return "";
                    }
                  }}
                  onGo={(b) => {
                    try {
                      const p = JSON.parse(b.position) as Pos;
                      goChapter(p.chapter, { offset: p.offset });
                    } catch {
                      /* ignore */
                    }
                  }}
                />
              )}
            </div>
          </div>
        )}
        <div className="reader-stage" style={{ background: t.bg }}>
          {error ? (
            <div style={{ position: "absolute", inset: 0, overflow: "auto" }}>
              <div className="reader-error">
                <h2>This section could not be displayed</h2>
                <p>{error}</p>
                <div style={{ display: "flex", gap: 8, justifyContent: "center" }}>
                  <button className="btn" onClick={() => { setError(null); goChapter(chapter + 1); }} disabled={chapter >= n - 1}>
                    Skip to next section
                  </button>
                  <button className="btn" onClick={onClose}>Back to Library</button>
                </div>
              </div>
            </div>
          ) : !content ? (
            <div className="loading">
              <div className="spinner" />
            </div>
          ) : (
            <iframe key={chapter} ref={frame} className="reader-frame" title="Book content" srcDoc={srcDoc} onLoad={onFrameLoad} />
          )}
          {chapter > 0 && (
            <button className={`icon-btn chapter-nav ${rtl ? "next" : "prev"}`} title="Previous section" onClick={() => goChapter(chapter - 1, { offset: 1 })}>
              <Icon name={rtl ? "chevronRight" : "chevronLeft"} size={22} />
            </button>
          )}
          {chapter < n - 1 && (
            <button className={`icon-btn chapter-nav ${rtl ? "prev" : "next"}`} title="Next section" onClick={() => goChapter(chapter + 1)}>
              <Icon name={rtl ? "chevronLeft" : "chevronRight"} size={22} />
            </button>
          )}
          {showPrefs && <PrefsPanel prefs={prefs} setPrefs={setPrefs} onClose={() => setShowPrefs(false)} />}
        </div>
      </div>
      <div className="reader-foot">
        <span className="chap" dir="auto" title={chapterTitle}>
          {chapterTitle}
        </span>
        <input
          type="range"
          min={0}
          max={1000}
          value={Math.round(progress * 1000)}
          dir={doc.dir}
          onChange={(e) => {
            const v = (Number(e.target.value) / 1000) * n;
            const ch = Math.min(n - 1, Math.floor(v));
            goChapter(ch, { offset: Math.min(1, v - ch) });
          }}
          aria-label="Reading position"
        />
        <span>{Math.round(progress * 100)}%</span>
        <FinishButton book={book} progress={progress} />
      </div>
    </div>
  );
}

function PrefsPanel({ prefs, setPrefs, onClose }: { prefs: ReaderPrefs; setPrefs: (p: Partial<ReaderPrefs>) => void; onClose: () => void }) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const h = (e: MouseEvent) => {
      if (ref.current && e.target instanceof Node && !ref.current.contains(e.target) && !(e.target as HTMLElement).closest?.(".reader-bar")) onClose();
    };
    window.addEventListener("mousedown", h);
    return () => window.removeEventListener("mousedown", h);
  }, [onClose]);
  return (
    <div className="reader-pop" ref={ref}>
      <h4>Theme</h4>
      <div className="theme-swatches">
        {(Object.keys(READER_THEMES) as ReaderPrefs["theme"][]).map((k) => (
          <button
            key={k}
            className={prefs.theme === k ? "on" : ""}
            style={{ background: READER_THEMES[k].bg, color: READER_THEMES[k].fg, borderColor: prefs.theme === k ? undefined : READER_THEMES[k].border }}
            title={READER_THEMES[k].label}
            onClick={() => setPrefs({ theme: k })}
          >
            Aa
          </button>
        ))}
      </div>
      <h4>Font</h4>
      <select className="select" style={{ width: "100%" }} value={prefs.font} onChange={(e) => setPrefs({ font: e.target.value as ReaderPrefs["font"] })}>
        <option value="literata">Literata</option>
        <option value="sourceserif">Source Serif</option>
        <option value="georgia">Georgia</option>
        <option value="inter">Inter</option>
        <option value="system">Segoe UI (system)</option>
        <option value="publisher">Publisher’s font</option>
      </select>
      <h4>Text size</h4>
      <div className="stepper">
        <button className="btn" onClick={() => setPrefs({ fontSize: Math.max(60, prefs.fontSize - 10) })} title="Smaller">
          A−
        </button>
        <span className="val">{prefs.fontSize}%</span>
        <button className="btn" onClick={() => setPrefs({ fontSize: Math.min(260, prefs.fontSize + 10) })} title="Larger">
          A+
        </button>
      </div>
      <h4>Line spacing</h4>
      <div className="segmented" style={{ width: "100%" }}>
        {[1.3, 1.5, 1.65, 1.85, 2.1].map((v) => (
          <button key={v} style={{ flex: 1 }} className={prefs.lineHeight === v ? "on" : ""} onClick={() => setPrefs({ lineHeight: v })}>
            {v}
          </button>
        ))}
      </div>
      <h4>Page width</h4>
      <div className="segmented" style={{ width: "100%" }}>
        {(["narrow", "medium", "wide"] as const).map((v) => (
          <button key={v} style={{ flex: 1 }} className={prefs.width === v ? "on" : ""} onClick={() => setPrefs({ width: v })}>
            {v[0].toUpperCase() + v.slice(1)}
          </button>
        ))}
      </div>
      <label className="check" style={{ marginTop: 14 }}>
        <input type="checkbox" checked={prefs.justify} onChange={(e) => setPrefs({ justify: e.target.checked })} />
        Justify text
      </label>
    </div>
  );
}
