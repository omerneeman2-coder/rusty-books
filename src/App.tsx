import { lazy, Suspense, useEffect, useRef } from "react";
import { pickAndImport } from "./components/BookBrowser";
import { ScrollCtx } from "./components/BookViews";
import { Dialogs } from "./components/Dialogs";
import { DropZone, Toasts } from "./components/Overlays";
import { Sidebar } from "./components/Sidebar";
import { MenuProvider } from "./components/useBookActions";
import { AuthorsView, AuthorView, CollectionDetail, CollectionsView, LibraryView } from "./components/Views";
import { StoreProvider, useStore } from "./store";

// The readers and the PDF engine are loaded only when first needed, keeping the library light.
const Reader = lazy(() => import("./reader/Reader").then((m) => ({ default: m.Reader })));

function Shell() {
  const s = useStore();
  const mainRef = useRef<HTMLDivElement>(null);
  // "linen" was the old name of the light theme
  const theme = s.settings.theme === "linen" ? "light" : s.settings.theme || "dark";

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
  }, [theme]);

  // Scroll to top when switching views.
  useEffect(() => {
    mainRef.current?.scrollTo({ top: 0 });
  }, [s.view]);

  // Global shortcuts.
  useEffect(() => {
    const h = (e: KeyboardEvent) => {
      if (s.readerBookId != null) return;
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "o") {
        e.preventDefault();
        pickAndImport(s.importPaths, e.shiftKey);
      }
    };
    window.addEventListener("keydown", h);
    return () => window.removeEventListener("keydown", h);
  }, [s.readerBookId, s.importPaths]);

  // Disable the webview's own context menu outside text fields.
  useEffect(() => {
    const h = (e: MouseEvent) => {
      const t = e.target as HTMLElement;
      if (!t.closest("input, textarea")) e.preventDefault();
    };
    window.addEventListener("contextmenu", h);
    return () => window.removeEventListener("contextmenu", h);
  }, []);

  usePdfEnrichment();

  const v = s.view;
  return (
    <div className="app">
      <Sidebar />
      <main className="main" ref={mainRef}>
        <ScrollCtx.Provider value={mainRef}>
          {!s.loaded ? null : v.type === "library" ? (
            <LibraryView section={v.section} />
          ) : v.type === "collections" ? (
            <CollectionsView key={v.kind} kind={v.kind} />
          ) : v.type === "collection" ? (
            <CollectionDetail id={v.id} />
          ) : v.type === "authors" ? (
            <AuthorsView />
          ) : (
            <AuthorView name={v.name} />
          )}
        </ScrollCtx.Provider>
      </main>
      {s.readerBookId != null && (
        <Suspense fallback={null}>
          <Reader key={s.readerBookId} bookId={s.readerBookId} />
        </Suspense>
      )}
      <Dialogs />
      <DropZone />
      <Toasts />
    </div>
  );
}

/** Generate PDF covers and read PDF document info in the background, one at a time. */
function usePdfEnrichment() {
  const { books, refresh, readerBookId } = useStore();
  const busy = useRef(false);
  const failed = useRef(new Set<number>());
  const reading = readerBookId != null;
  useEffect(() => {
    if (busy.current || reading) return;
    const next = books.find((b) => b.format === "pdf" && b.needsEnrich && !failed.current.has(b.id));
    if (!next) return;
    busy.current = true;
    let started = false;
    const t = setTimeout(async () => {
      started = true;
      try {
        const { enrichPdf } = await import("./reader/pdf");
        await enrichPdf(next);
      } catch {
        failed.current.add(next.id);
      } finally {
        busy.current = false;
        await refresh();
      }
    }, 150);
    return () => {
      // Free the slot only if the work never started. A running enrichment frees it itself when it
      // ends; freeing it here let a re-render start the same PDF again while the first was still running.
      if (!started) {
        clearTimeout(t);
        busy.current = false;
      }
    };
  }, [books, reading, refresh]);
}

export default function App() {
  return (
    <StoreProvider>
      <MenuProvider>
        <Shell />
      </MenuProvider>
    </StoreProvider>
  );
}
