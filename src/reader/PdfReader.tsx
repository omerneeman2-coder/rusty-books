import { memo, useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import "pdfjs-dist/web/pdf_viewer.css";
import { api, errorMessage } from "../api";
import { Icon } from "../components/Icon";
import type { Book } from "../types";
import { loadPdf, pdfjs, type PDFDoc } from "./pdf";
import { BookmarkList, FinishButton, ReaderError, useBookmarks, useFullscreen } from "./shared";
import { isMac, MOD } from "../platform";

type ScaleMode = "fitWidth" | "fitPage" | "custom";
interface Size {
  w: number;
  h: number;
}
interface OutlineItem {
  title: string;
  dest: unknown;
  items: OutlineItem[];
}
interface Hit {
  page: number;
  snippet: string;
  at: number;
}

const GAP = 14;
const PAD = 20;
const MAX_PAGE_PIXELS = 4_000_000;

export function PdfReader({ book, onClose }: { book: Book; onClose: () => void }) {
  const [pdf, setPdf] = useState<PDFDoc | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [sizes, setSizes] = useState<Size[]>([]);
  const [mode, setMode] = useState<ScaleMode>("custom");
  const [custom, setCustom] = useState(0.89);
  const [viewport, setViewport] = useState({ w: 0, h: 0 });
  const [current, setCurrent] = useState(1);
  const [side, setSide] = useState<"thumbs" | "toc" | "search" | "bookmarks" | null>(null);
  const [outline, setOutline] = useState<OutlineItem[]>([]);
  const [query, setQuery] = useState("");
  const [hits, setHits] = useState<Hit[] | null>(null);
  const [searching, setSearching] = useState(false);
  const [highlight, setHighlight] = useState("");
  const [pageInput, setPageInput] = useState("1");
  const scrollRef = useRef<HTMLDivElement>(null);
  const textCache = useRef<Map<number, string>>(new Map());
  const restore = useRef<{ page: number; offset: number } | null>(null);
  const saveTimer = useRef<number | undefined>(undefined);
  const posRef = useRef({ page: 1, offset: 0 });
  const searchInput = useRef<HTMLInputElement>(null);
  const fs = useFullscreen();
  const bm = useBookmarks(book.id);

  // Open the document.
  useEffect(() => {
    let live = true;
    const task = loadPdf(book.id);
    task.promise
      .then(async (d) => {
        if (!live) return;
        const first = (await d.getPage(1)).getViewport({ scale: 1 });
        const base = { w: first.width, h: first.height };
        setSizes(Array.from({ length: d.numPages }, () => base));
        try {
          const p = book.position ? JSON.parse(book.position) : null;
          if (p && typeof p.page === "number") restore.current = { page: Math.min(Math.max(1, p.page), d.numPages), offset: p.offset ?? 0 };
        } catch {
          /* ignore */
        }
        setPdf(d);
        d.getOutline().then((o) => live && setOutline((o as OutlineItem[] | null) ?? [])).catch(() => {});
        // Learn real page sizes in the background (mixed-size documents).
        const real: Size[] = [];
        for (let i = 1; i <= d.numPages && live; i++) {
          try {
            const v = (await d.getPage(i)).getViewport({ scale: 1 });
            real.push({ w: v.width, h: v.height });
          } catch {
            real.push(base);
          }
          if (i % 200 === 0 || i === d.numPages) {
            const differs = real.some((r) => Math.abs(r.w - base.w) > 1 || Math.abs(r.h - base.h) > 1);
            if (differs && live) {
              const snapshot = [...real];
              keepPosition();
              setSizes((prev) => prev.map((s, k) => snapshot[k] ?? s));
            }
          }
        }
      })
      .catch((e) => {
        if (!live) return;
        const msg = e?.name === "PasswordException" ? "This PDF is password-protected." : errorMessage(e);
        setError(msg);
      });
    return () => {
      live = false;
      task.destroy().catch(() => {});
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [book.id]);

  // Track the stage size.
  useLayoutEffect(() => {
    const el = scrollRef.current;
    if (!el) return;
    const ro = new ResizeObserver(() => {
      keepPosition();
      setViewport({ w: el.clientWidth, h: el.clientHeight });
    });
    ro.observe(el);
    setViewport({ w: el.clientWidth, h: el.clientHeight });
    return () => ro.disconnect();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [pdf]);

  const base = sizes[0] ?? { w: 612, h: 792 };
  const maxW = useMemo(() => sizes.reduce((m, s) => Math.max(m, s.w), 0), [sizes]);
  const scale = useMemo(() => {
    if (!viewport.w) return 1;
    if (mode === "fitWidth") return Math.max(0.2, (viewport.w - PAD * 2 - 14) / base.w);
    if (mode === "fitPage") return Math.max(0.2, Math.min((viewport.w - PAD * 2) / base.w, (viewport.h - PAD * 2) / base.h));
    return custom;
  }, [mode, custom, viewport, base.w, base.h]);

  const offsets = useMemo(() => {
    const o: number[] = [];
    let y = PAD;
    for (const s of sizes) {
      o.push(y);
      y += Math.floor(s.h * scale) + GAP;
    }
    o.push(y);
    return o;
  }, [sizes, scale]);

  function keepPosition() {
    if (!restore.current) restore.current = { ...posRef.current };
  }

  // Re-apply the remembered position after any layout change.
  useLayoutEffect(() => {
    const el = scrollRef.current;
    const r = restore.current;
    if (!el || !r || !pdf || !viewport.w) return;
    const i = r.page - 1;
    const h = (offsets[i + 1] ?? 0) - (offsets[i] ?? 0) - GAP;
    el.scrollTop = (offsets[i] ?? 0) + r.offset * h - (r.offset === 0 ? PAD / 2 : 0);
    restore.current = null;
    setCurrent(r.page);
    setPageInput(String(r.page));
  }, [offsets, pdf, viewport.w]);

  const numPages = pdf?.numPages ?? 0;

  const persist = useCallback(() => {
    if (!numPages) return;
    const p = posRef.current;
    const progress = Math.min(1, (p.page - 1 + p.offset) / numPages + (p.page === numPages && p.offset > 0.5 ? 1 / numPages : 0));
    api.saveProgress(book.id, JSON.stringify({ page: p.page, offset: Number(p.offset.toFixed(4)) }), progress).catch(() => {});
  }, [book.id, numPages]);

  useEffect(
    () => () => {
      window.clearTimeout(saveTimer.current);
      persist();
    },
    [persist],
  );

  const onScroll = () => {
    const el = scrollRef.current;
    if (!el || !numPages) return;
    const y = el.scrollTop + el.clientHeight * 0.3;
    let lo = 0,
      hi = numPages - 1;
    while (lo < hi) {
      const mid = (lo + hi + 1) >> 1;
      if (offsets[mid] <= y) lo = mid;
      else hi = mid - 1;
    }
    const page = lo + 1;
    const h = offsets[lo + 1] - offsets[lo] - GAP;
    const offset = Math.min(1, Math.max(0, (el.scrollTop - offsets[lo]) / h));
    posRef.current = { page, offset: el.scrollTop + el.clientHeight >= el.scrollHeight - 2 ? 1 : offset };
    if (page !== current) {
      setCurrent(page);
      setPageInput(String(page));
    }
    window.clearTimeout(saveTimer.current);
    saveTimer.current = window.setTimeout(persist, 500);
  };

  const goPage = useCallback(
    (p: number, offset = 0) => {
      const el = scrollRef.current;
      if (!el || !numPages) return;
      const page = Math.min(numPages, Math.max(1, Math.round(p)));
      const h = offsets[page] - offsets[page - 1] - GAP;
      el.scrollTop = offsets[page - 1] - PAD / 2 + offset * h;
      setCurrent(page);
      setPageInput(String(page));
    },
    [numPages, offsets],
  );

  const zoom = (factor: number) => {
    keepPosition();
    setCustom(Math.min(6, Math.max(0.25, +(scale * factor).toFixed(3))));
    setMode("custom");
  };
  const setFit = (m: ScaleMode) => {
    keepPosition();
    setMode(m);
  };

  const runSearch = async () => {
    const q = query.trim().toLocaleLowerCase();
    if (!pdf || !q) return;
    setSearching(true);
    setHighlight(q);
    const out: Hit[] = [];
    for (let i = 1; i <= pdf.numPages && out.length < 500; i++) {
      let text = textCache.current.get(i);
      if (text == null) {
        try {
          const tc = await (await pdf.getPage(i)).getTextContent();
          text = tc.items.map((it) => ("str" in it ? it.str : "")).join(" ").replace(/\s+/g, " ");
        } catch {
          text = "";
        }
        textCache.current.set(i, text);
      }
      const lower = text.toLocaleLowerCase();
      let at = lower.indexOf(q);
      let perPage = 0;
      while (at >= 0 && perPage < 20) {
        out.push({ page: i, at, snippet: text.slice(Math.max(0, at - 40), at + q.length + 60) });
        at = lower.indexOf(q, at + q.length);
        perPage++;
      }
      if (i % 25 === 0) setHits([...out]);
    }
    setHits(out);
    setSearching(false);
  };

  const goOutline = async (item: OutlineItem) => {
    if (!pdf) return;
    try {
      const dest = typeof item.dest === "string" ? await pdf.getDestination(item.dest) : (item.dest as unknown[] | null);
      if (!dest) return;
      const ref = dest[0];
      const idx = typeof ref === "number" ? ref : await pdf.getPageIndex(ref as Parameters<PDFDoc["getPageIndex"]>[0]);
      goPage(idx + 1);
    } catch {
      /* broken outline entry */
    }
  };

  // Keyboard.
  const keys = useRef<(e: KeyboardEvent) => void>(() => {});
  keys.current = (e: KeyboardEvent) => {
    const t = e.target as HTMLElement;
    const typing = ["INPUT", "TEXTAREA", "SELECT"].includes(t?.tagName);
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "f") {
      e.preventDefault();
      setSide("search");
      setTimeout(() => searchInput.current?.focus(), 0);
      return;
    }
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "b") {
      e.preventDefault();
      addBookmark();
      return;
    }
    if (e.key === "Escape") {
      if (typing) return (t as HTMLInputElement).blur();
      if (fs.fs) fs.exit();
      else onClose();
      return;
    }
    if (e.key === "F11" || (e.metaKey && e.ctrlKey && e.key.toLowerCase() === "f")) {
      e.preventDefault();
      fs.toggle();
      return;
    }
    if (typing) return;
    if (((e.ctrlKey || e.metaKey) && (e.key === "=" || e.key === "+")) || e.key === "+") {
      e.preventDefault();
      zoom(1.15);
    } else if (((e.ctrlKey || e.metaKey) && e.key === "-") || e.key === "-") {
      e.preventDefault();
      zoom(1 / 1.15);
    } else if ((e.ctrlKey || e.metaKey) && e.key === "0") {
      setFit("fitWidth");
    } else if (e.key === "ArrowRight" || e.key === "ArrowDown" || e.key === "PageDown" || (e.key === " " && !e.shiftKey)) {
      e.preventDefault();
      goPage(current + 1);
    } else if (e.key === "ArrowLeft" || e.key === "ArrowUp" || e.key === "PageUp" || (e.key === " " && e.shiftKey)) {
      e.preventDefault();
      goPage(current - 1);
    } else if (e.key === "Home") {
      e.preventDefault();
      goPage(1);
    } else if (e.key === "End") {
      e.preventDefault();
      goPage(numPages);
    }
  };
  useEffect(() => {
    const h = (e: KeyboardEvent) => keys.current(e);
    window.addEventListener("keydown", h);
    return () => window.removeEventListener("keydown", h);
  }, []);

  const onWheel = (e: React.WheelEvent) => {
    if (e.ctrlKey) {
      e.preventDefault();
      zoom(e.deltaY < 0 ? 1.1 : 1 / 1.1);
    }
  };
  useEffect(() => {
    const el = scrollRef.current;
    if (!el) return;
    const stop = (e: WheelEvent) => e.ctrlKey && e.preventDefault();
    el.addEventListener("wheel", stop, { passive: false });
    return () => el.removeEventListener("wheel", stop);
  }, [pdf]);

  function addBookmark() {
    const p = posRef.current;
    bm.add(JSON.stringify(p), `Page ${p.page}`);
  }

  const progress = numPages ? (current - 1 + posRef.current.offset) / numPages : 0;

  if (error) {
    return (
      <div className="reader">
        <div className="reader-bar">
          <button className="icon-btn" onClick={onClose} title="Back">
            <Icon name="arrowLeft" size={18} />
          </button>
        </div>
        <ReaderError message={error} onBack={onClose} />
      </div>
    );
  }

  return (
    <div className={`reader ${fs.fs ? "immersive" : ""} ${fs.fs && fs.barVisible ? "show-bar" : ""}`} onMouseMove={() => fs.fs && fs.poke()}>
      <div className="reader-bar">
        <button className="icon-btn" title="Back to library (Esc)" onClick={onClose}>
          <Icon name="arrowLeft" size={18} />
        </button>
        <button className={`icon-btn ${side === "thumbs" ? "active" : ""}`} title="Page thumbnails" onClick={() => setSide(side === "thumbs" ? null : "thumbs")}>
          <Icon name="sidebar" size={17} />
        </button>
        <button className={`icon-btn ${side === "toc" ? "active" : ""}`} title="Outline" onClick={() => setSide(side === "toc" ? null : "toc")}>
          <Icon name="toc" size={18} />
        </button>
        <button className={`icon-btn ${side === "search" ? "active" : ""}`} title={`Search (${MOD}F)`} onClick={() => { setSide(side === "search" ? null : "search"); setTimeout(() => searchInput.current?.focus(), 0); }}>
          <Icon name="search" size={17} />
        </button>
        <button className={`icon-btn ${side === "bookmarks" ? "active" : ""}`} title="Bookmarks" onClick={() => setSide(side === "bookmarks" ? null : "bookmarks")}>
          <Icon name="bookmark" size={17} />
        </button>
        <div className="reader-title" dir="auto">
          {book.title}
          <small dir="auto">{book.author}</small>
        </div>
        <button className="icon-btn" title="Zoom out (−)" onClick={() => zoom(1 / 1.15)}>
          <Icon name="zoomOut" size={17} />
        </button>
        <span className="zoom-val">{Math.round(scale * 100)}%</span>
        <button className="icon-btn" title="Zoom in (+)" onClick={() => zoom(1.15)}>
          <Icon name="zoomIn" size={17} />
        </button>
        <button className={`icon-btn ${mode === "fitWidth" ? "active" : ""}`} title="Fit width" onClick={() => setFit("fitWidth")}>
          <Icon name="fitWidth" size={17} />
        </button>
        <button className={`icon-btn ${mode === "fitPage" ? "active" : ""}`} title="Fit page" onClick={() => setFit("fitPage")}>
          <Icon name="fitPage" size={17} />
        </button>
        <button className="icon-btn" title={`Add bookmark (${MOD}B)`} onClick={addBookmark}>
          <Icon name="plus" size={17} />
        </button>
        <button className="icon-btn" title={isMac ? "Full screen (⌃⌘F)" : "Full screen (F11)"} onClick={fs.toggle}>
          <Icon name={fs.fs ? "minimize" : "maximize"} size={17} />
        </button>
      </div>
      <div className="reader-body">
        {side && pdf && (
          <div className="reader-side">
            {side === "thumbs" && <Thumbnails pdf={pdf} current={current} onGo={goPage} />}
            {side === "toc" && (
              <div className="side-scroll">
                {outline.length ? <OutlineTree items={outline} onGo={goOutline} depth={0} /> : <div className="side-empty">This PDF has no outline.</div>}
              </div>
            )}
            {side === "search" && (
              <>
                <div className="search-panel">
                  <input
                    ref={searchInput}
                    className="input"
                    placeholder="Search in document… (Enter)"
                    value={query}
                    dir="auto"
                    onChange={(e) => setQuery(e.target.value)}
                    onKeyDown={(e) => e.key === "Enter" && runSearch()}
                  />
                  <div style={{ fontSize: 12, color: "var(--text-3)", marginTop: 6 }}>
                    {searching ? "Searching…" : hits ? `${hits.length}${hits.length >= 500 ? "+" : ""} results` : "Press Enter to search"}
                  </div>
                </div>
                <div className="side-scroll">
                  {hits?.map((h, i) => (
                    <div key={i} className="search-result" onClick={() => { setHighlight(query.trim().toLocaleLowerCase()); goPage(h.page); }}>
                      <small>Page {h.page}</small>
                      <Snippet text={h.snippet} q={query.trim()} />
                    </div>
                  ))}
                </div>
              </>
            )}
            {side === "bookmarks" && (
              <div className="side-scroll">
                <BookmarkList
                  items={bm.items}
                  onRemove={bm.remove}
                  describe={(b) => {
                    try {
                      return `Page ${JSON.parse(b.position).page}`;
                    } catch {
                      return "";
                    }
                  }}
                  onGo={(b) => {
                    try {
                      const p = JSON.parse(b.position);
                      goPage(p.page, p.offset ?? 0);
                    } catch {
                      /* ignore */
                    }
                  }}
                />
              </div>
            )}
          </div>
        )}
        <div className="reader-stage">
          <div className="pdf-scroll" ref={scrollRef} onScroll={onScroll} onWheel={onWheel} tabIndex={-1}>
            {!pdf ? (
              <div className="loading">
                <div className="spinner" />
              </div>
            ) : (
              <div className="pdf-pages" style={{ height: offsets[offsets.length - 1] + 40, width: `max(100%, ${Math.ceil(maxW * scale) + PAD * 2}px)` }}>
                {sizes.map((s, i) => (
                  <PdfPage
                    key={i}
                    pdf={pdf}
                    index={i + 1}
                    width={Math.floor(s.w * scale)}
                    height={Math.floor(s.h * scale)}
                    top={offsets[i]}
                    scale={scale}
                    root={scrollRef}
                    highlight={highlight}
                  />
                ))}
              </div>
            )}
          </div>
        </div>
      </div>
      <div className="reader-foot">
        <span>Page</span>
        <input
          className="input page-input"
          value={pageInput}
          onChange={(e) => setPageInput(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter") {
              const n = parseInt(pageInput, 10);
              if (Number.isFinite(n)) goPage(n);
              (e.target as HTMLInputElement).blur();
            }
          }}
          onBlur={() => setPageInput(String(current))}
        />
        <span>of {numPages || "…"}</span>
        <input type="range" min={1} max={Math.max(1, numPages)} value={current} onChange={(e) => goPage(Number(e.target.value))} aria-label="Page" />
        <span>{Math.round(progress * 100)}%</span>
        <FinishButton book={book} progress={current === numPages ? 1 : progress} />
      </div>
    </div>
  );
}

function Snippet({ text, q }: { text: string; q: string }) {
  const i = text.toLocaleLowerCase().indexOf(q.toLocaleLowerCase());
  if (i < 0 || !q) return <span dir="auto">{text}</span>;
  return (
    <span dir="auto">
      …{text.slice(0, i)}
      <mark>{text.slice(i, i + q.length)}</mark>
      {text.slice(i + q.length)}…
    </span>
  );
}

function OutlineTree({ items, onGo, depth }: { items: OutlineItem[]; onGo: (i: OutlineItem) => void; depth: number }) {
  return (
    <>
      {items.map((it, i) => (
        <div key={i}>
          <button className="toc-item" style={{ paddingInlineStart: 10 + depth * 16 }} onClick={() => onGo(it)} dir="auto">
            {it.title}
          </button>
          {it.items?.length > 0 && <OutlineTree items={it.items} onGo={onGo} depth={depth + 1} />}
        </div>
      ))}
    </>
  );
}

/** A single page: rendered only while near the viewport, released when far away. */
const PdfPage = memo(function PdfPage({
  pdf,
  index,
  width,
  height,
  top,
  scale,
  root,
  highlight,
}: {
  pdf: PDFDoc;
  index: number;
  width: number;
  height: number;
  top: number;
  scale: number;
  root: React.RefObject<HTMLDivElement | null>;
  highlight: string;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const textRef = useRef<HTMLDivElement>(null);
  const rendered = useRef(false);
  const [visible, setVisible] = useState(false);

  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const io = new IntersectionObserver(([e]) => setVisible(e.isIntersecting), { root: root.current, rootMargin: "40% 0px" });
    io.observe(el);
    return () => io.disconnect();
  }, [root]);

  useEffect(() => {
    if (!visible) return;
    let cancelled = false;
    let task: ReturnType<Awaited<ReturnType<PDFDoc["getPage"]>>["render"]> | null = null;
    let textLayer: InstanceType<typeof pdfjs.TextLayer> | null = null;
    (async () => {
      try {
        const page = await pdf.getPage(index);
        if (cancelled) return;
        const vp = page.getViewport({ scale });
        // Sharp on high-DPI screens, but never more than ~4 MP (16 MB) per page bitmap.
        const dpr = Math.min(window.devicePixelRatio || 1, 2, Math.sqrt(MAX_PAGE_PIXELS / (vp.width * vp.height)));
        const canvas = canvasRef.current!;
        canvas.width = Math.floor(vp.width * dpr);
        canvas.height = Math.floor(vp.height * dpr);
        task = page.render({ canvas, viewport: vp, transform: dpr !== 1 ? [dpr, 0, 0, dpr, 0, 0] : undefined, background: "#ffffff" });
        await task.promise;
        if (cancelled) return;
        const holder = textRef.current!;
        holder.replaceChildren();
        holder.style.setProperty("--scale-factor", String(scale));
        holder.style.setProperty("--total-scale-factor", String(scale));
        textLayer = new pdfjs.TextLayer({ textContentSource: await page.getTextContent(), container: holder, viewport: vp });
        await textLayer.render();
        if (cancelled) return;
        markHighlights(holder, highlight);
      } catch (e) {
        if ((e as Error)?.name !== "RenderingCancelledException") console.warn("page render failed", index, e);
      }
    })();
    return () => {
      cancelled = true;
      task?.cancel();
      textLayer?.cancel();
    };
  }, [visible, pdf, index, scale, highlight]);

  // Free memory of pages that scrolled far away.
  useEffect(() => {
    if (visible) rendered.current = true;
    else if (rendered.current && canvasRef.current) {
      rendered.current = false;
      canvasRef.current.width = 0;
      canvasRef.current.height = 0;
      textRef.current?.replaceChildren();
      // Drop the engine's per-page caches (decoded images, operator lists) too.
      pdf.getPage(index).then((p) => p.cleanup()).catch(() => {});
    }
  }, [visible, pdf, index]);

  return (
    <div ref={ref} className="pdf-page" style={{ width, height, position: "absolute", top, left: "50%", marginLeft: -width / 2 }} data-page={index}>
      <canvas ref={canvasRef} />
      <div ref={textRef} className="textLayer" />
      <div className="page-num">{index}</div>
    </div>
  );
});

function markHighlights(holder: HTMLElement, q: string) {
  if (!q) return;
  for (const span of holder.querySelectorAll("span")) {
    if ((span.textContent ?? "").toLocaleLowerCase().includes(q)) span.classList.add("hl");
  }
}

function Thumbnails({ pdf, current, onGo }: { pdf: PDFDoc; current: number; onGo: (p: number) => void }) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    ref.current?.querySelector(`[data-thumb="${current}"]`)?.scrollIntoView({ block: "nearest" });
  }, [current]);
  return (
    <div className="side-scroll" ref={ref}>
      <div className="thumbs">
        {Array.from({ length: pdf.numPages }, (_, i) => (
          <Thumb key={i} pdf={pdf} index={i + 1} current={current === i + 1} onGo={onGo} root={ref} />
        ))}
      </div>
    </div>
  );
}

const Thumb = memo(function Thumb({ pdf, index, current, onGo, root }: { pdf: PDFDoc; index: number; current: boolean; onGo: (p: number) => void; root: React.RefObject<HTMLDivElement | null> }) {
  const ref = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const [visible, setVisible] = useState(false);
  const [done, setDone] = useState(false);
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const io = new IntersectionObserver(([e]) => setVisible(e.isIntersecting), { root: root.current, rootMargin: "200px 0px" });
    io.observe(el);
    return () => io.disconnect();
  }, [root]);
  useEffect(() => {
    const c = canvas.current;
    if (!c) return;
    if (!visible) {
      // Release the bitmap of thumbnails that scrolled away; keep the box size.
      c.width = c.height = 0;
      return;
    }
    let cancelled = false;
    let task: { cancel: () => void } | null = null;
    (async () => {
      try {
        const page = await pdf.getPage(index);
        if (cancelled) return;
        const vp1 = page.getViewport({ scale: 1 });
        const vp = page.getViewport({ scale: (120 * Math.min(window.devicePixelRatio || 1, 2)) / vp1.width });
        c.width = Math.floor(vp.width);
        c.height = Math.floor(vp.height);
        const t = page.render({ canvas: c, viewport: vp, background: "#ffffff" });
        task = t;
        await t.promise;
        if (!cancelled) setDone(true);
      } catch {
        /* ignore */
      }
    })();
    return () => {
      cancelled = true;
      task?.cancel();
    };
  }, [pdf, index, visible]);
  return (
    <div ref={ref} className={`thumb ${current ? "current" : ""}`} data-thumb={index} onClick={() => onGo(index)}>
      <canvas ref={canvas} style={{ aspectRatio: visible && done ? undefined : "0.77" }} />
      {index}
    </div>
  );
});
