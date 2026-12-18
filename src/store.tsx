import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { listen } from "@tauri-apps/api/event";
import { api, errorMessage } from "./api";
import type { Book, Collection, CollectionKind, ImportProgress, View } from "./types";

export type Dialog =
  | { type: "metadata"; bookId: number }
  | { type: "addTo"; kind: CollectionKind; bookIds: number[] }
  | { type: "collectionEditor"; kind: CollectionKind; id?: number; bookIds?: number[] }
  | { type: "remove"; bookIds: number[] }
  | { type: "deleteCollection"; id: number }
  | { type: "settings" }
  | null;

export interface Toast {
  id: number;
  kind: "info" | "error" | "success";
  text: string;
}

interface Store {
  books: Book[];
  booksById: Map<number, Book>;
  collections: Collection[];
  settings: Record<string, string>;
  loaded: boolean;
  view: View;
  setView: (v: View) => void;
  readerBookId: number | null;
  openReader: (id: number) => void;
  closeReader: () => void;
  refresh: () => Promise<void>;
  setSetting: (key: string, value: string) => Promise<void>;
  dialog: Dialog;
  setDialog: (d: Dialog) => void;
  toasts: Toast[];
  toast: (text: string, kind?: Toast["kind"]) => void;
  dismissToast: (id: number) => void;
  importProgress: ImportProgress | null;
  clearImport: () => void;
  importPaths: (paths: string[]) => Promise<void>;
  run: (fn: () => Promise<unknown>, success?: string) => Promise<boolean>;
}

const Ctx = createContext<Store | null>(null);

export function useStore(): Store {
  const s = useContext(Ctx);
  if (!s) throw new Error("store missing");
  return s;
}

export function StoreProvider({ children }: { children: ReactNode }) {
  const [books, setBooks] = useState<Book[]>([]);
  const [collections, setCollections] = useState<Collection[]>([]);
  const [settings, setSettings] = useState<Record<string, string>>({});
  const [loaded, setLoaded] = useState(false);
  const [view, setView] = useState<View>({ type: "library", section: "all" });
  const [readerBookId, setReaderBookId] = useState<number | null>(null);
  const [dialog, setDialog] = useState<Dialog>(null);
  const [toasts, setToasts] = useState<Toast[]>([]);
  const [importProgress, setImportProgress] = useState<ImportProgress | null>(null);
  const toastId = useRef(1);

  const toast = useCallback((text: string, kind: Toast["kind"] = "info") => {
    const id = toastId.current++;
    setToasts((t) => [...t, { id, kind, text }]);
    setTimeout(() => setToasts((t) => t.filter((x) => x.id !== id)), kind === "error" ? 7000 : 3500);
  }, []);
  const dismissToast = useCallback((id: number) => setToasts((t) => t.filter((x) => x.id !== id)), []);

  const refresh = useCallback(async () => {
    try {
      const lib = await api.getLibrary();
      setBooks(lib.books);
      setCollections(lib.collections);
    } catch (e) {
      toast(`Could not load the library: ${errorMessage(e)}`, "error");
    }
  }, [toast]);

  const run = useCallback(
    async (fn: () => Promise<unknown>, success?: string) => {
      try {
        await fn();
        await refresh();
        if (success) toast(success, "success");
        return true;
      } catch (e) {
        toast(errorMessage(e), "error");
        await refresh();
        return false;
      }
    },
    [refresh, toast],
  );

  useEffect(() => {
    (async () => {
      try {
        setSettings(await api.getSettings());
      } catch (e) {
        toast(errorMessage(e), "error");
      }
      await refresh();
      setLoaded(true);
    })();
  }, [refresh, toast]);

  // Background import events.
  useEffect(() => {
    const un1 = listen<ImportProgress>("import-progress", (e) => setImportProgress(e.payload));
    const un2 = listen("library-changed", () => refresh());
    return () => {
      un1.then((f) => f());
      un2.then((f) => f());
    };
  }, [refresh]);

  // Refresh periodically during an import so new books appear as they land.
  useEffect(() => {
    if (!importProgress || importProgress.finished) return;
    const t = setInterval(refresh, 1500);
    return () => clearInterval(t);
  }, [importProgress, refresh]);

  const setSetting = useCallback(
    async (key: string, value: string) => {
      setSettings((s) => ({ ...s, [key]: value }));
      try {
        await api.setSetting(key, value);
      } catch (e) {
        toast(errorMessage(e), "error");
      }
    },
    [toast],
  );

  const importPaths = useCallback(
    async (paths: string[]) => {
      if (!paths.length) return;
      try {
        setImportProgress({ total: 0, done: 0, imported: 0, skipped: 0, current: "", errors: [], finished: false });
        await api.importPaths(paths);
      } catch (e) {
        setImportProgress(null);
        toast(errorMessage(e), "error");
      }
    },
    [toast],
  );

  const booksById = useMemo(() => new Map(books.map((b) => [b.id, b])), [books]);

  const value: Store = {
    books,
    booksById,
    collections,
    settings,
    loaded,
    view,
    setView,
    readerBookId,
    openReader: setReaderBookId,
    closeReader: () => {
      setReaderBookId(null);
      refresh();
    },
    refresh,
    setSetting,
    dialog,
    setDialog,
    toasts,
    toast,
    dismissToast,
    importProgress,
    clearImport: () => setImportProgress(null),
    importPaths,
    run,
  };
  return <Ctx.Provider value={value}>{children}</Ctx.Provider>;
}
