import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { TextLayer, type PDFDocumentProxy } from "pdfjs-dist/legacy/build/pdf.min.mjs";
import { button, field } from "../components/sr6/ui";
import { t } from "../lang";
import { fmtErr } from "../utils";
import { piecesWith } from "./find";
import { aheadOf } from "./pages";
import { openPdf } from "./pdf";
import type { OpenedBook, Reading } from "./shelf";

/** Bigger ones take much memory, and some systems don't draw them at all. */
const MOST_PIXELS = 16_000_000;
const ZOOMS = [0.5, 0.75, 1, 1.25, 1.5, 2, 3];

/** Works out the page numbers and keeps them, as that can take a while. The book can be read even if they can't be kept. */
async function findPages(pdf: PDFDocumentProxy, { file, changed }: OpenedBook, onTrouble: (err: unknown) => void, going?: () => boolean) {
  const ahead = await aheadOf(pdf, going);
  if (ahead !== null) invoke("keep_book_pages", { file, changed, ahead }).catch(onTrouble);
  return ahead;
}

const cancelled = (err: unknown) => err instanceof Error && ["RenderingCancelledException", "AbortException"].includes(err.name);

/** A page as a picture, with its text above it to be selected and marked. */
function Page({ pdf, at, zoom, find, onTrouble }: { pdf: PDFDocumentProxy; at: number; zoom: number; find: string; onTrouble: (text: string) => void }) {
  const room = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const layer = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(0);
  const [drawn, setDrawn] = useState<{ at: number; divs: HTMLElement[]; pieces: string[] } | null>(null);

  useEffect(() => {
    const own = room.current;
    if (!own) return;
    const measure = new ResizeObserver(() => setWidth(own.clientWidth));
    measure.observe(own);
    return () => measure.disconnect();
  }, []);
  useEffect(() => {
    if (room.current) room.current.scrollTop = 0;
  }, [at]);

  useEffect(() => {
    if (!width) return;
    let current = true;
    let stop = () => {};
    const draw = async () => {
      const page = await pdf.getPage(at);
      const [picture, texts] = [canvas.current, layer.current];
      if (!current || !picture || !texts) return;
      const full = page.getViewport({ scale: 1 });
      // As wide as the window, but not wider than what is easy to read.
      const view = page.getViewport({ scale: (Math.min(width - 24, 1000) / full.width) * zoom });
      const sharp = Math.min(window.devicePixelRatio || 1, Math.sqrt(MOST_PIXELS / (view.width * view.height)));
      // Drawn aside, so that the page before stays until this one is ready.
      const next = document.createElement("canvas");
      next.width = Math.floor(view.width * sharp);
      next.height = Math.floor(view.height * sharp);
      const task = page.render({ canvas: next, viewport: view, transform: [sharp, 0, 0, sharp, 0, 0] });
      stop = () => task.cancel();
      await task.promise;
      const content = await page.getTextContent();
      if (!current) return;
      picture.width = next.width;
      picture.height = next.height;
      picture.getContext("2d")?.drawImage(next, 0, 0);
      const own = picture.parentElement!;
      own.style.width = `${view.width}px`;
      own.style.height = `${view.height}px`;
      own.style.setProperty("--total-scale-factor", String(view.scale));
      texts.replaceChildren();
      const above = new TextLayer({ textContentSource: content, container: texts, viewport: view });
      stop = () => above.cancel();
      await above.render();
      page.cleanup();
      // Over the font that is set for the app, or the text wouldn't be where the picture has it.
      for (const div of above.textDivs) div.style.setProperty("font-family", div.style.fontFamily, "important");
      if (current) setDrawn({ at, divs: above.textDivs, pieces: above.textContentItemsStr });
    };
    draw().catch((err) => current && !cancelled(err) && onTrouble(fmtErr(err)));
    return () => {
      current = false;
      stop();
    };
  }, [pdf, at, zoom, width, onTrouble]);

  useEffect(() => {
    if (drawn?.at !== at) return;
    const marked = new Set(piecesWith(drawn.pieces, find).flat());
    drawn.divs.forEach((div, i) => div.classList.toggle("found", marked.has(i)));
    drawn.divs.find((_, i) => marked.has(i))?.scrollIntoView({ block: "center" });
  }, [drawn, at, find]);

  return (
    <div ref={room} data-book-page={drawn?.at} tabIndex={0} className="flex-1 min-h-0 overflow-auto bg-cyber-bg focus:outline-none">
      <div className="relative mx-auto my-3 bg-white">
        <canvas ref={canvas} aria-hidden className="block w-full h-full" />
        <div ref={layer} lang="en" className="book-page-text" />
      </div>
    </div>
  );
}

function Tools({ pdf, book, ahead, setAhead, at, go, find, setFind, onTrouble }: {
  pdf: PDFDocumentProxy;
  book: OpenedBook;
  ahead: number | null;
  setAhead: (ahead: number | null) => void;
  at: number;
  go: (at: number) => void;
  find: string;
  setFind: (find: string) => void;
  onTrouble: (text: string) => void;
}) {
  const number = String(at - (ahead ?? 0));
  const [page, setPage] = useState(number);
  const [wanted, setWanted] = useState(find);
  const [searching, setSearching] = useState(0);
  const [said, setSaid] = useState("");
  const [wrong, setWrong] = useState<string | null>(null);
  const turn = useRef(0);
  useEffect(() => setPage(number), [number]);
  useEffect(() => () => { turn.current = -1; }, []);

  /** The next page with the words, or the one before. */
  const search = async (step: 1 | -1) => {
    const own = ++turn.current;
    const count = pdf.numPages;
    setSaid("");
    // On this page first, if they are new.
    const start = wanted === find ? step : 0;
    setFind(wanted);
    try {
      for (let n = 0; n < count; n++) {
        const next = ((at - 1 + start + step * n) % count + count) % count + 1;
        setSearching(next);
        const one = await pdf.getPage(next);
        const { items } = await one.getTextContent();
        if (next !== at) one.cleanup();
        if (turn.current !== own) return;
        if (piecesWith(items.map((i) => ("str" in i ? i.str : "")), wanted).length > 0) {
          setSearching(0);
          return next === at && start !== 0 ? setSaid(t("Only on this page")) : go(next);
        }
      }
      setSaid(t("Not in this book"));
    } catch (err) {
      if (turn.current === own) onTrouble(fmtErr(err));
    }
    if (turn.current === own) setSearching(0);
  };
  const stop = () => {
    turn.current++;
    setSearching(0);
  };
  const correct = async (next: number | null) => {
    try {
      await invoke("set_book_pages", { file: book.file, ahead: next });
      setAhead(next ?? (await findPages(pdf, book, (err) => onTrouble(fmtErr(err)))));
      setWrong(null);
    } catch (err) {
      onTrouble(fmtErr(err));
    }
  };
  const whole = (text: string) => /^\s*\d+\s*$/.test(text);

  return (
    <>
      <div className="flex items-center gap-1">
        <button className={button} aria-label={t("Previous page")} disabled={at <= 1} onClick={() => go(at - 1)}>←</button>
        <form onSubmit={(e) => { e.preventDefault(); if (whole(page)) go(Number(page) + (ahead ?? 0)); }}>
          <input aria-label={t("Page")} value={page} onChange={(e) => setPage(e.target.value)} onFocus={(e) => e.target.select()} inputMode="numeric" className={`${field} w-14 text-center`} />
        </form>
        <button className={button} aria-label={t("Next page")} disabled={at >= pdf.numPages} onClick={() => go(at + 1)}>→</button>
        {wrong === null ? (
          <button className="text-xs text-cyber-text-dim underline hover:text-cyber-text" onClick={() => setWrong(number)}>{t("Wrong number?")}</button>
        ) : (
          <form className="flex items-center gap-1 text-xs" onSubmit={(e) => { e.preventDefault(); if (whole(wrong)) void correct(at - Number(wrong)); }}>
            <label className="flex items-center gap-1">
              {t("Printed on this page:")}
              <input autoFocus aria-label={t("Printed on this page:")} value={wrong} onChange={(e) => setWrong(e.target.value)} inputMode="numeric" className={`${field} w-14`} />
            </label>
            <button className={button} disabled={!whole(wrong)}>{t("Correct it")}</button>
            <button type="button" className={button} onClick={() => void correct(null)}>{t("Let the app find it")}</button>
          </form>
        )}
      </div>
      <form className="flex items-center gap-1" onSubmit={(e) => { e.preventDefault(); if (wanted.trim()) void search(1); }}>
        <input aria-label={t("Find in this book")} placeholder={t("Find in this book")} value={wanted} onChange={(e) => setWanted(e.target.value)} className={`${field} w-48`} />
        <button className={button} disabled={!wanted.trim()}>{t("Find next")}</button>
        <button type="button" className={button} disabled={!wanted.trim()} onClick={() => void search(-1)}>{t("Find previous")}</button>
        {searching > 0 && <button type="button" className={button} onClick={stop}>{t("Stop")}</button>}
        <span role="status" className="text-xs text-cyber-text-dim">
          {searching > 0 ? t("Searching page {n} of {count}…", { n: searching, count: pdf.numPages }) : said}
        </span>
      </form>
    </>
  );
}

/** Shows a book over everything else. */
export default function Reader({ reading, onClose }: { reading: Reading; onClose: () => void }) {
  const own = useRef<HTMLDialogElement>(null);
  const [open, setOpen] = useState<{ pdf: PDFDocumentProxy; book: OpenedBook } | null>(null);
  const [ahead, setAhead] = useState<number | null>(null);
  const [at, setAt] = useState(1);
  const [zoom, setZoom] = useState(1);
  const [find, setFind] = useState(reading.find);
  const [trouble, setTrouble] = useState("");

  useEffect(() => {
    const dialog = own.current;
    dialog?.showModal();
    return () => dialog?.close();
  }, []);
  useEffect(() => {
    let current = true;
    let close: (() => Promise<void>) | null = null;
    const failed = (err: unknown) => current && setTrouble(fmtErr(err));
    const begin = async () => {
      const book = await invoke<OpenedBook>("open_book", { file: reading.file });
      const opened = await openPdf(book, failed);
      close = opened.close;
      if (!current) return close();
      const ahead = book.ahead ?? (await findPages(opened.pdf, book, failed, () => current));
      if (!current) return;
      setAhead(ahead);
      if (reading.page !== null) setAt(Math.min(opened.pdf.numPages, Math.max(1, reading.page + (ahead ?? 0))));
      setOpen({ pdf: opened.pdf, book });
    };
    begin().catch(failed);
    return () => {
      current = false;
      close?.().catch((err) => console.error("The book wasn't closed", err));
    };
  }, [reading]);

  const count = open?.pdf.numPages ?? 1;
  const go = useCallback((next: number) => {
    setTrouble("");
    setAt(Math.min(count, Math.max(1, next)));
  }, [count]);
  const keys = (e: React.KeyboardEvent) => {
    if (!open || e.ctrlKey || e.altKey || e.metaKey || (e.target as HTMLElement).closest("input")) return;
    if (e.key === "ArrowLeft") go(at - 1);
    else if (e.key === "ArrowRight") go(at + 1);
    else return;
    e.preventDefault();
  };
  const place = ZOOMS.indexOf(zoom);

  return (
    <dialog
      ref={own}
      aria-label={reading.title}
      onCancel={(e) => { e.preventDefault(); onClose(); }}
      onKeyDown={keys}
      className="book-reader !m-auto w-[96vw] h-[96vh] max-w-none max-h-none p-0 bg-cyber-card border border-cyber-border rounded-lg text-sm text-cyber-text backdrop:bg-cyber-bg/80"
    >
      <div className="h-full flex flex-col">
        <div className="flex flex-wrap items-center gap-x-4 gap-y-2 px-4 py-2 border-b border-cyber-border">
          <h2 className="font-semibold text-cyber-heading truncate max-w-xs" title={reading.file}>{reading.title}</h2>
          {open && <Tools pdf={open.pdf} book={open.book} ahead={ahead} setAhead={setAhead} at={at} go={go} find={find} setFind={setFind} onTrouble={setTrouble} />}
          <div className="ml-auto flex items-center gap-1">
            <button className={button} aria-label={t("Smaller")} disabled={place <= 0} onClick={() => setZoom(ZOOMS[place - 1])}>−</button>
            <span className="text-xs font-mono w-12 text-center">{zoom * 100} %</span>
            <button className={button} aria-label={t("Larger")} disabled={place >= ZOOMS.length - 1} onClick={() => setZoom(ZOOMS[place + 1])}>+</button>
            <button autoFocus className={button} onClick={onClose}>{t("Close the book")}</button>
          </div>
        </div>
        {trouble && <p role="alert" className="px-4 py-2 text-cyber-red break-words">{trouble}</p>}
        {open && ahead === null && (
          <p className="px-4 py-1 text-xs text-cyber-yellow">{t("The app can't tell the printed page numbers of this book. Look at the number on this page and enter it at “Wrong number?”.")}</p>
        )}
        {!open && !trouble && <p role="status" className="p-4 text-cyber-text-dim">{t("Opening the book…")}</p>}
        {open && <Page pdf={open.pdf} at={at} zoom={zoom} find={find} onTrouble={setTrouble} />}
      </div>
    </dialog>
  );
}
