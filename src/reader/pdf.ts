import * as pdfjs from "pdfjs-dist";
import workerUrl from "pdfjs-dist/build/pdf.worker.min.mjs?url";
import { api, fileUrl } from "../api";
import type { Book } from "../types";

pdfjs.GlobalWorkerOptions.workerSrc = workerUrl;

const asset = (p: string) => new URL(`/pdfjs/${p}/`, window.location.href).href;

export type PDFDoc = pdfjs.PDFDocumentProxy;
export { pdfjs };

/** Open a library PDF through the local `rbook` protocol. All engine data is bundled. */
export function loadPdf(bookId: number) {
  return pdfjs.getDocument({
    url: fileUrl(bookId),
    cMapUrl: asset("cmaps"),
    cMapPacked: true,
    standardFontDataUrl: asset("standard_fonts"),
    wasmUrl: asset("wasm"),
    iccUrl: asset("iccs"),
    disableRange: true,
    disableStream: true,
    enableXfa: false,
  });
}

function cleanInfo(v: unknown): string | null {
  if (typeof v !== "string") return null;
  const s = v.replace(/\u0000/g, "").trim();
  if (!s || s.length > 300) return null;
  if (/^(untitled|unknown|microsoft word|document\d*$)/i.test(s)) return null;
  if (/\.(docx?|pdf|indd|tex|dvi|qxd|odt|rtf)$/i.test(s)) return null;
  return s;
}

/**
 * Background pass that fills in what the backend leaves to the PDF engine:
 * a first-page cover, the document title/author and the page count.
 */
export async function enrichPdf(book: Book): Promise<void> {
  let title: string | null = null;
  let author: string | null = null;
  let pages: number | null = null;
  let cover: string | null = null;
  const task = loadPdf(book.id);
  try {
    const doc = await task.promise;
    pages = doc.numPages;
    try {
      const meta = await doc.getMetadata();
      const info = (meta?.info ?? {}) as Record<string, unknown>;
      title = cleanInfo(info.Title);
      author = cleanInfo(info.Author);
    } catch {
      /* metadata is optional */
    }
    if (!book.hasCover) {
      const page = await doc.getPage(1);
      const vp1 = page.getViewport({ scale: 1 });
      const viewport = page.getViewport({ scale: 420 / vp1.width });
      const canvas = document.createElement("canvas");
      canvas.width = Math.ceil(viewport.width);
      canvas.height = Math.ceil(viewport.height);
      await page.render({ canvas, viewport, background: "#ffffff" }).promise;
      cover = canvas.toDataURL("image/jpeg", 0.86);
      canvas.width = canvas.height = 0;
    }
  } catch {
    /* corrupt or encrypted: still clear the flag below so we don't retry forever */
  } finally {
    task.destroy().catch(() => {});
  }
  await api.applyPdfEnrichment(book.id, title, author, pages, cover);
}
