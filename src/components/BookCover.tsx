import { memo, useState } from "react";
import { coverUrl } from "../api";
import type { Book } from "../types";
import { Icon } from "./Icon";

const PALETTES = [
  ["#3d2f4f", "#6b4e7a"],
  ["#2d4a43", "#4c7a6b"],
  ["#4f2f2a", "#8a4b3c"],
  ["#2b3a55", "#4a628f"],
  ["#4a4130", "#857350"],
  ["#3b3b42", "#64646f"],
  ["#2f4553", "#3f6d7e"],
  ["#523045", "#8b4d6c"],
];

export function hashString(s: string): number {
  let h = 2166136261;
  for (let i = 0; i < s.length; i++) {
    h ^= s.charCodeAt(i);
    h = Math.imul(h, 16777619);
  }
  return Math.abs(h);
}

export function paletteFor(s: string) {
  return PALETTES[hashString(s) % PALETTES.length];
}

/** Typographic cover for books that have no cover image. */
function GeneratedCover({ title, author }: { title: string; author: string }) {
  const [a, b] = paletteFor(title + author);
  return (
    <div className="gen-cover" style={{ background: `linear-gradient(160deg, ${b}, ${a})` }}>
      <div className="t" dir="auto">
        {title}
      </div>
      <div className="rule" />
      <div className="a" dir="auto">
        {author || "Unknown author"}
      </div>
    </div>
  );
}

export const BookCover = memo(function BookCover({
  book,
  showProgress = true,
  showBadges = true,
}: {
  book: Book;
  showProgress?: boolean;
  showBadges?: boolean;
}) {
  const [failed, setFailed] = useState(false);
  const pct = Math.round(book.progress * 100);
  return (
    <div className="cover">
      {book.hasCover && !failed ? (
        <img src={coverUrl(book)} alt="" loading="lazy" decoding="async" draggable={false} onError={() => setFailed(true)} />
      ) : (
        <GeneratedCover title={book.title} author={book.author} />
      )}
      {showBadges && book.favorite && (
        <span className="fav">
          <Icon name="star" size={15} fill />
        </span>
      )}
      {showBadges && book.status === "finished" && <span className="done">FINISHED</span>}
      {showProgress && book.status === "reading" && pct > 0 && pct < 100 && (
        <div className="progress-bar">
          <div style={{ width: `${pct}%` }} />
        </div>
      )}
    </div>
  );
});
