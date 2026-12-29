import { useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { Dialog, Status, useRun } from "../components/hub/parts";
import { button, field } from "../components/sr6/ui";
import { name as named, t, tn } from "../lang";
import { useCharacterStore } from "../store/characterStore";
import type { Edition } from "../store/types";
import { fileName, loadShelf, readBook, setFile, setFolder, useBooks, type Shelved } from "./shelf";

const EDITIONS: Edition[] = ["SR4", "SR5", "SR6"];
const NOT_THERE = "";
const AUTOMATIC = "?";

function Book({ book, files, busy, onFile }: { book: Shelved; files: string[]; busy: boolean; onFile: (file: string | null) => void }) {
  const [changing, setChanging] = useState(false);
  const title = named("books/books", book.name);
  return (
    <li className="border border-cyber-border rounded bg-cyber-surface px-3 py-2 space-y-1">
      <div className="flex items-center gap-2">
        <span className="flex-1 min-w-0">
          <span className="block truncate">{title}</span>
          <span className={`block truncate text-xs ${book.unclear.length ? "text-cyber-yellow" : "text-cyber-text-dim"}`} title={book.file ?? undefined}>
            {book.file ? fileName(book.file) : book.unclear.length ? t("Say which PDF it is: {files}", { files: book.unclear.map(fileName).join(", ") }) : t("No PDF found")}
          </span>
        </span>
        {book.file && <button className={button} disabled={busy} aria-label={t("Open {name}", { name: title })} onClick={() => readBook({ file: book.file!, title, page: null, find: "" })}>{t("Open")}</button>}
        <button className={button} aria-label={t("Choose the PDF of {name}", { name: title })} aria-expanded={changing} onClick={() => setChanging(!changing)}>{t("Change…")}</button>
      </div>
      {changing && (
        <select
          aria-label={t("PDF of {name}", { name: title })}
          className={`${field} w-full`}
          disabled={busy}
          value={book.chosen ? (book.file ?? NOT_THERE) : AUTOMATIC}
          onChange={(e) => onFile(e.target.value === AUTOMATIC ? null : e.target.value)}
        >
          <option value={AUTOMATIC}>{t("What the app finds")}</option>
          <option value={NOT_THERE}>{t("None of them")}</option>
          {files.map((f) => <option key={f} value={f}>{f}</option>)}
        </select>
      )}
    </li>
  );
}

/** The user's books: where they are, which PDF is which, and to open one. */
export default function ShelfList({ onClose }: { onClose: () => void }) {
  const shelf = useBooks((s) => s.shelf);
  const now = useCharacterStore((s) => s.savedCharacter?.base.edition ?? s.draft?.edition);
  const [edition, setEdition] = useState<Edition>(now ?? "SR5");
  const [wanted, setWanted] = useState("");
  const { doing, trouble, run } = useRun();
  useEffect(() => {
    void run(t("Looking for your books…"), loadShelf);
  }, [run]);

  const choose = () =>
    run(t("Looking for your books…"), async () => {
      const folder = await open({ title: t("Folder with your books"), directory: true, multiple: false });
      if (folder) await setFolder(folder);
    });
  const books = shelf?.books.filter((b) => b.edition === edition) ?? [];
  const here = books.filter((b) => b.file || b.unclear.length > 0);
  const missing = books.filter((b) => !here.includes(b));
  const used = new Set(shelf?.books.map((b) => b.file));
  const words = wanted.toLowerCase().split(/\s+/);
  const others = shelf?.files.filter((f) => !used.has(f)) ?? [];
  const shown = others.filter((f) => words.every((w) => f.toLowerCase().includes(w)));
  const list = (all: Shelved[]) => (
    <ul className="space-y-2">
      {all.map((b) => <Book key={`${b.edition} ${b.code}`} book={b} files={shelf!.files} busy={!!doing} onFile={(file) => void run(t("Looking for your books…"), () => setFile(b, file))} />)}
    </ul>
  );

  return (
    <Dialog title={t("Your books")} onClose={onClose}>
      <p>{t("Choose the folder with the PDFs of your books, and the app opens them at the right page. They stay where they are: nothing of them is saved, sent or printed, and only this computer knows the folder.")}</p>
      <Status doing={doing} trouble={trouble} />
      <div className="flex flex-wrap items-center gap-2">
        {shelf?.folder && <code className="flex-1 min-w-0 break-all text-xs">{shelf.folder}</code>}
        <button className={button} disabled={!!doing} onClick={() => void choose()}>{shelf?.folder ? t("Another folder…") : t("Choose the folder with your books…")}</button>
        {/* Also when it can't be read any more. */}
        {(shelf?.folder || trouble) && <button className={button} disabled={!!doing} onClick={() => void run(t("Looking for your books…"), () => setFolder(null))}>{t("Forget the folder")}</button>}
      </div>
      {shelf?.folder && (
        <div className="space-y-3 max-h-[50vh] overflow-y-auto">
          {shelf.closed.length > 0 && <p className="text-cyber-yellow break-words">{t("These folders can't be read: {names}", { names: shelf.closed.join(", ") })}</p>}
          <label className="flex items-center gap-2 text-xs">
            {t("Edition")}
            <select className={field} value={edition} onChange={(e) => setEdition(e.target.value as Edition)}>
              {EDITIONS.map((e) => <option key={e}>{e}</option>)}
            </select>
            <span className="text-cyber-text-dim">{t("{n} of {count} books found", { n: books.filter((b) => b.file).length, count: books.length })}</span>
          </label>
          {list(here)}
          {missing.length > 0 && (
            <details>
              <summary className="cursor-pointer text-xs text-cyber-text-dim">{tn(missing.length, "{n} book without a PDF", "{n} books without a PDF")}</summary>
              <div className="mt-2">{list(missing)}</div>
            </details>
          )}
          {others.length > 0 && (
            <details>
              <summary className="cursor-pointer text-xs text-cyber-text-dim">{tn(others.length, "{n} other PDF in the folder", "{n} other PDFs in the folder")}</summary>
              <input aria-label={t("Search these PDFs")} placeholder={t("Search these PDFs")} value={wanted} onChange={(e) => setWanted(e.target.value)} className={`${field} w-full my-2`} />
              <ul className="space-y-1">
                {shown.map((f) => (
                  <li key={f} className="flex items-center gap-2">
                    <span className="flex-1 min-w-0 truncate text-xs" title={f}>{fileName(f)}</span>
                    <button className={button} aria-label={t("Open {name}", { name: fileName(f) })} onClick={() => readBook({ file: f, title: fileName(f), page: null, find: "" })}>{t("Open")}</button>
                  </li>
                ))}
              </ul>
            </details>
          )}
        </div>
      )}
      <div className="flex justify-end">
        <button autoFocus className={button} onClick={onClose}>{t("Close")}</button>
      </div>
    </Dialog>
  );
}
