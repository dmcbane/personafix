// Opens the PDFs of the user's own books. Only what is loaded when somebody reads imports this.
import { invoke } from "@tauri-apps/api/core";
import { getDocument, GlobalWorkerOptions, PDFDataRangeTransport, type PDFDocumentProxy } from "pdfjs-dist/legacy/build/pdf.min.mjs";
import workerUrl from "pdfjs-dist/legacy/build/pdf.worker.min.mjs?url";
import type { OpenedBook } from "./shelf";

/** Fonts and the like that a PDF can take for granted. All of it is in the app, and the licences are in
 * public/licences/pdfjs. Without what runs programs that are in a PDF. */
const FILES = import.meta.glob<string>(["/node_modules/pdfjs-dist/{cmaps,standard_fonts,wasm}/*", "!**/quickjs*", "!**/LICENSE*"], { query: "?url", import: "default", eager: true });
const FOLDERS: Record<string, string> = { cMapUrl: "cmaps", standardFontDataUrl: "standard_fonts", wasmUrl: "wasm" };

class OwnFiles {
  async fetch({ kind, filename }: { kind: string; filename: string }) {
    const url = FILES[`/node_modules/pdfjs-dist/${FOLDERS[kind]}/${filename}`];
    if (!url) throw new Error(`pdf.js wants ${kind} ${filename}`);
    const reply = await fetch(url);
    if (!reply.ok) throw new Error(`${filename}: ${reply.status}`);
    return new Uint8Array(await reply.arrayBuffer());
  }
}

const CHUNK = 1 << 18;

export interface OpenPdf {
  pdf: PDFDocumentProxy;
  close: () => Promise<void>;
}

/** Reads only the parts of the file that are needed, as many books are over 100 MB. */
export async function openPdf(book: OpenedBook, onTrouble: (err: unknown) => void): Promise<OpenPdf> {
  const { file, size, changed } = book;
  const read = async (start: number, end: number) =>
    new Uint8Array(await invoke<ArrayBuffer>("read_book", { part: { file, size, changed, start, length: end - start } }));
  // pdf.js would wait forever for a part that can't be read.
  let failed: (err: unknown) => void = onTrouble;
  const trouble = new Promise<never>((_, reject) => { failed = reject; });
  trouble.catch(() => {});
  class Parts extends PDFDataRangeTransport {
    override requestDataRange(begin: number, end: number) {
      read(begin, end).then((bytes) => this.onDataRange(begin, bytes), (err) => failed(err));
    }
  }
  const begin = await read(0, Math.min(CHUNK, size));
  // One for each book: closing one doesn't touch the next.
  const worker = new Worker(workerUrl, { type: "module" });
  GlobalWorkerOptions.workerPort = worker;
  const task = getDocument({
    range: new Parts(size, begin),
    rangeChunkSize: CHUNK,
    disableAutoFetch: true,
    disableStream: true,
    useWorkerFetch: false,
    BinaryDataFactory: OwnFiles,
    cMapUrl: "/",
    standardFontDataUrl: "/",
    wasmUrl: "/",
  });
  const close = async () => {
    try {
      await task.destroy();
    } finally {
      worker.terminate();
    }
  };
  try {
    const pdf = await Promise.race([task.promise, trouble]);
    failed = onTrouble;
    return { pdf, close };
  } catch (err) {
    await close();
    throw err;
  }
}
