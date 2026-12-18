import { createContext, useContext, useEffect, useLayoutEffect, useRef, useState, type MouseEvent, type RefObject } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { FORMAT_LABEL } from "../api";
import type { Book, Layout } from "../types";
import { BookCover } from "./BookCover";

/** The scrolling `.main` element; list virtualization measures against it. */
export const ScrollCtx = createContext<RefObject<HTMLDivElement | null> | null>(null);

export interface BookViewProps {
  books: Book[];
  selected: Set<number>;
  onActivate: (e: MouseEvent, b: Book) => void;
  onMenu: (e: MouseEvent, b: Book) => void;
  layout: Layout;
}

function useWidth(ref: RefObject<HTMLElement | null>) {
  const [w, setW] = useState(0);
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const ro = new ResizeObserver(() => setW(el.clientWidth));
    ro.observe(el);
    setW(el.clientWidth);
    return () => ro.disconnect();
  }, [ref]);
  return w;
}

function useScrollMargin(ref: RefObject<HTMLElement | null>, deps: unknown[]) {
  const [m, setM] = useState(0);
  useLayoutEffect(() => {
    if (ref.current) setM(ref.current.offsetTop);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, deps);
  return m;
}

export function BookView(props: BookViewProps) {
  if (props.layout === "grid") return <BookGrid {...props} />;
  return <BookList {...props} />;
}

const MIN_CARD = 148;
const GAP = 26;
const ROW_GAP = 30;

function BookGrid({ books, selected, onActivate, onMenu }: BookViewProps) {
  const scrollRef = useContext(ScrollCtx);
  const ref = useRef<HTMLDivElement>(null);
  const width = useWidth(ref);
  const cols = Math.max(1, Math.floor((width + GAP) / (MIN_CARD + GAP)));
  const cardW = width > 0 ? (width - GAP * (cols - 1)) / cols : MIN_CARD;
  const rowH = cardW * 1.5 + 74 + ROW_GAP;
  const rows = Math.ceil(books.length / cols);
  const margin = useScrollMargin(ref, [books.length, width]);
  const v = useVirtualizer({
    count: rows,
    getScrollElement: () => scrollRef?.current ?? null,
    estimateSize: () => rowH,
    overscan: 3,
    scrollMargin: margin,
  });
  useEffect(() => v.measure(), [rowH, v]);
  return (
    <div ref={ref} style={{ position: "relative", height: v.getTotalSize() }}>
      {v.getVirtualItems().map((row) => (
        <div
          key={row.key}
          className="book-grid"
          style={{
            position: "absolute",
            top: 0,
            left: 0,
            right: 0,
            transform: `translateY(${row.start - margin}px)`,
            gridTemplateColumns: `repeat(${cols}, minmax(0, 1fr))`,
          }}
        >
          {books.slice(row.index * cols, row.index * cols + cols).map((b) => (
            <BookCard key={b.id} book={b} selected={selected.has(b.id)} onActivate={onActivate} onMenu={onMenu} />
          ))}
        </div>
      ))}
    </div>
  );
}

export function BookCard({
  book,
  selected,
  onActivate,
  onMenu,
}: {
  book: Book;
  selected: boolean;
  onActivate: (e: MouseEvent, b: Book) => void;
  onMenu: (e: MouseEvent, b: Book) => void;
}) {
  const pct = Math.round(book.progress * 100);
  return (
    <div
      className={`book-card ${selected ? "selected" : ""}`}
      role="button"
      aria-label={`Open ${book.title}${book.author ? ` by ${book.author}` : ""}`}
      tabIndex={0}
      onClick={(e) => onActivate(e, book)}
      onKeyDown={(e) => e.key === "Enter" && onActivate(e as unknown as MouseEvent, book)}
      onContextMenu={(e) => onMenu(e, book)}
      title={`${book.title}${book.author ? ` — ${book.author}` : ""}`}
    >
      <BookCover book={book} />
      <div className="book-meta">
        <div className="book-title" dir="auto">
          {book.title}
        </div>
        <div className="book-author" dir="auto">
          {book.author || "Unknown author"}
        </div>
        <div className="book-sub">
          <span className="badge">{FORMAT_LABEL[book.format] ?? book.format.toUpperCase()}</span>
          {book.status === "reading" && <span>{pct}%</span>}
          {book.status === "finished" && <span>Finished</span>}
          {book.status === "unread" && <span>New</span>}
        </div>
      </div>
    </div>
  );
}

const STATUS_LABEL = { unread: "Not started", reading: "Reading", finished: "Finished" };

function BookList({ books, selected, onActivate, onMenu, layout }: BookViewProps) {
  const scrollRef = useContext(ScrollCtx);
  const ref = useRef<HTMLDivElement>(null);
  const detailed = layout === "detailed";
  const rowH = detailed ? 108 : 44;
  const margin = useScrollMargin(ref, [books.length, layout]);
  const v = useVirtualizer({
    count: books.length,
    getScrollElement: () => scrollRef?.current ?? null,
    estimateSize: () => rowH,
    overscan: 8,
    scrollMargin: margin,
  });
  useEffect(() => v.measure(), [rowH, v]);
  return (
    <div className="book-list">
      {!detailed && (
        <div className="list-head">
          <span />
          <span>Title</span>
          <span>Author</span>
          <span>Format</span>
          <span>Status</span>
          <span>Progress</span>
        </div>
      )}
      <div ref={ref} style={{ position: "relative", height: v.getTotalSize() }}>
        {v.getVirtualItems().map((it) => {
          const b = books[it.index];
          const pct = Math.round(b.progress * 100);
          return (
            <div
              key={b.id}
              className={`list-row ${detailed ? "detailed" : "compact"} ${selected.has(b.id) ? "selected" : ""}`}
              style={{ position: "absolute", top: 0, left: 0, right: 0, transform: `translateY(${it.start - margin}px)` }}
              role="button"
              aria-label={`Open ${b.title}`}
              onClick={(e) => onActivate(e, b)}
              onContextMenu={(e) => onMenu(e, b)}
            >
              {detailed ? (
                <>
                  <div className="mid-cover">
                    <BookCover book={b} showBadges={false} />
                  </div>
                  <div style={{ minWidth: 0 }}>
                    <div className="title-cell" dir="auto">
                      {b.title}
                    </div>
                    <div className="muted" dir="auto">
                      {b.author || "Unknown author"}
                      {b.published ? ` · ${b.published.slice(0, 4)}` : ""}
                      {b.publisher ? ` · ${b.publisher}` : ""}
                    </div>
                    {b.description && (
                      <div className="desc" dir="auto">
                        {b.description}
                      </div>
                    )}
                  </div>
                  <div>
                    <span className="badge">{FORMAT_LABEL[b.format] ?? b.format}</span>{" "}
                    <span className="muted" style={{ fontSize: 12 }}>
                      {formatSize(b.fileSize)}
                    </span>
                  </div>
                  <div>
                    <div className="muted" style={{ fontSize: 12, marginBottom: 5 }}>
                      {b.favorite ? "★ " : ""}
                      {STATUS_LABEL[b.status]}
                      {b.status === "reading" ? ` · ${pct}%` : ""}
                    </div>
                    <div className="mini-progress">
                      <div style={{ width: `${pct}%` }} />
                    </div>
                  </div>
                </>
              ) : (
                <>
                  <div className="mini-cover">
                    <BookCover book={b} showBadges={false} showProgress={false} />
                  </div>
                  <div className="title-cell" dir="auto">
                    {b.favorite ? "★ " : ""}
                    {b.title}
                  </div>
                  <div className="muted" dir="auto">
                    {b.author || "—"}
                  </div>
                  <div>
                    <span className="badge">{FORMAT_LABEL[b.format] ?? b.format}</span>
                  </div>
                  <div className="muted">{STATUS_LABEL[b.status]}</div>
                  <div className="mini-progress">
                    <div style={{ width: `${pct}%` }} />
                  </div>
                </>
              )}
            </div>
          );
        })}
      </div>
    </div>
  );
}

export function formatSize(n: number): string {
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(0)} KB`;
  return `${(n / 1024 / 1024).toFixed(1)} MB`;
}
