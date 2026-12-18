import { useEffect, useState } from "react";
import { api, errorMessage } from "../api";
import { Icon } from "../components/Icon";
import { useStore } from "../store";
import type { Book, ReaderDoc } from "../types";
import { PdfReader } from "./PdfReader";
import { ReflowReader } from "./ReflowReader";
import { ReaderError } from "./shared";

export function Reader({ bookId }: { bookId: number }) {
  const s = useStore();
  const [state, setState] = useState<{ book: Book; doc: ReaderDoc } | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let live = true;
    api
      .openBook(bookId)
      .then((r) => live && setState(r))
      .catch((e) => live && setError(errorMessage(e)));
    return () => {
      live = false;
    };
  }, [bookId]);

  useEffect(() => {
    if (!error) return;
    const h = (e: KeyboardEvent) => e.key === "Escape" && s.closeReader();
    window.addEventListener("keydown", h);
    return () => window.removeEventListener("keydown", h);
  }, [error, s]);

  if (error) {
    return (
      <div className="reader">
        <div className="reader-bar">
          <button className="icon-btn" onClick={s.closeReader} title="Back">
            <Icon name="arrowLeft" size={18} />
          </button>
        </div>
        <ReaderError message={error} onBack={s.closeReader} />
      </div>
    );
  }
  if (!state) {
    return (
      <div className="reader">
        <div className="loading">
          <div className="spinner" />
        </div>
      </div>
    );
  }
  if (state.doc.kind === "pdf") return <PdfReader book={state.book} onClose={s.closeReader} />;
  return <ReflowReader book={state.book} doc={state.doc} onClose={s.closeReader} />;
}
