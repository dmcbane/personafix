import { useEffect, useState } from "react";
import { create } from "zustand";
import { useCharacterStore } from "../store/characterStore";
import type { OwnedItem } from "../store/types";
import { useSettingsStore } from "../store/settingsStore";
import { Problem, useAnswer } from "./magic/parts";
import { name as named, t } from "../lang";
import { pageIn } from "../books/pages";
import { listBooks, loadShelf, readBook, useBooks } from "../books/shelf";
import { fmtErr } from "../utils";
import { button } from "./sr6/ui";

/** An entry of the game data. With only a name it can be more than one. */
export interface Entry {
  /** Catalogue kinds that it can be of, such as "gear/gears". */
  kinds: string | string[];
  id?: string;
  /** In English. */
  name: string;
  source?: string;
  /** Needed where no character is open. */
  edition?: string;
}

interface Described {
  kind: string;
  name: string;
  source: string;
  /** Its title. */
  book: string;
  page: string;
  text: { heading: string; exact: boolean; page: string; text: string } | null;
  missing: "no_file" | "no_pdf" | "not_found" | null;
}

type Asked = Entry & { edition: string };

/** What the dialog shows. The text itself is only in the dialog, never in a store: nothing that is
 * saved, sent or printed may have it. */
const useAsked = create<{ asked: Asked | null }>(() => ({ asked: null }));

/** The entry of an owned thing, also of one inside another. */
function find(items: OwnedItem[], id: string): Entry | null {
  for (const i of items) {
    if (i.id === id) return { kinds: i.kind, id: i.catalog_id, name: i.name, source: String(i.data?.source ?? "") };
    const inside = find(i.children, id);
    if (inside) return inside;
  }
  return null;
}

/** Opens what the player's own books say about something. */
export function About({ of }: { of: Entry | null | undefined }) {
  // Named here, so that the button changes with the language.
  useSettingsStore((s) => s.language);
  // The same order as in App.tsx.
  const open = useCharacterStore((s) => s.savedCharacter?.base.edition ?? s.draft?.edition);
  const edition = of?.edition ?? open;
  if (!of?.name || !edition) return null;
  const label = t("What the book says about {name}", { name: named(of.kinds, of.name) });
  return (
    <button
      type="button"
      aria-label={label}
      title={label}
      onClick={() => useAsked.setState({ asked: { ...of, edition } })}
      className="ml-1.5 w-4 h-4 inline-flex items-center justify-center shrink-0 rounded-full border border-cyber-border text-[10px] leading-none font-serif italic before:content-['i'] text-cyber-text-dim hover:text-cyber-green hover:border-cyber-green transition-colors"
    />
  );
}

/** The same for something that the saved character owns. */
export function AboutOwned({ id }: { id: string }) {
  const items = useCharacterStore((s) => s.savedCharacter?.base.items);
  return <About of={id ? find(items ?? [], id) : null} />;
}

const why = (missing: Described["missing"]) => {
  switch (missing) {
    case "no_file": return t("No texts were read from your own books yet. docs/book-texts.md says how to do it.");
    case "no_pdf": return t("This book isn't among your PDFs.");
    case "not_found": return t("The book has no text of its own about it, or it wasn't found.");
    case null: return "";
  }
};

/** Opens the book itself, if its PDF is there. */
function OpenBook({ of, edition }: { of: Described; edition: string }) {
  const shelf = useBooks((s) => s.shelf);
  if (!shelf) return null;
  if (!shelf.folder) return <button className={button} onClick={listBooks}>{t("Choose the folder with your books…")}</button>;
  const file = shelf.books.find((b) => b.edition === edition && b.code === of.source)?.file;
  if (!file) return <button className={button} onClick={listBooks}>{t("Choose the PDF of this book…")}</button>;
  const page = pageIn(of.text?.page ?? of.page);
  const book = named("books/books", of.book);
  return (
    <button className={button} onClick={() => readBook({ file, title: book, page, find: of.text?.heading ?? of.name })}>
      {page === null ? t("Open the book") : t("Open the book at p. {page}", { page })}
    </button>
  );
}

function One({ of, edition }: { of: Described; edition: string }) {
  const book = named("books/books", of.book);
  return (
    <section className="space-y-2">
      <h3 className="font-semibold text-cyber-text">{named(of.kind, of.name)}</h3>
      <p className="text-xs font-mono text-cyber-blue">
        {of.page ? t("{book}, p. {page}", { book, page: of.page }) : book}
        {of.text && of.text.page !== of.page && ` · ${t("text on p. {page}", { page: of.text.page })}`}
      </p>
      {of.text && !of.text.exact && (
        <p className="text-xs text-cyber-yellow">{t("From the text under “{heading}”, which it belongs to.", { heading: of.text.heading })}</p>
      )}
      {of.text ? (
        <div lang="en" data-book-text className="text-sm text-cyber-text whitespace-pre-line leading-relaxed">{of.text.text}</div>
      ) : (
        <p className="text-sm text-cyber-text-dim">{why(of.missing)}</p>
      )}
      <OpenBook of={of} edition={edition} />
    </section>
  );
}

function Shown({ asked, close }: { asked: Asked; close: () => void }) {
  const { edition, kinds, id = "", name, source = "" } = asked;
  const { answer, error } = useAnswer<Described[]>("describe_entry", { edition, kinds: [kinds].flat(), id, name, source });
  useEffect(() => {
    // Not for what is open above this.
    const key = (e: KeyboardEvent) => e.key === "Escape" && !document.querySelector("dialog[open]") && close();
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [close]);
  const [trouble, setTrouble] = useState("");
  useEffect(() => {
    loadShelf().catch((err) => setTrouble(fmtErr(err)));
  }, []);
  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center p-6">
      <div className="absolute inset-0 bg-cyber-bg/80 backdrop-blur-sm" onClick={close} />
      <div
        role="dialog"
        aria-modal
        aria-label={t("From your books")}
        className="relative z-10 w-full max-w-2xl max-h-full flex flex-col bg-cyber-card border border-cyber-border rounded-lg shadow-glow"
      >
        <div className="p-5 flex-1 overflow-y-auto space-y-6">
          <h2 className="text-cyber-heading font-semibold font-mono">// {t("From your books")}</h2>
          <Problem text={error} />
          {!answer && !error && <p className="text-sm text-cyber-text-dim">{t("Loading…")}</p>}
          {answer?.length === 0 && <p className="text-sm text-cyber-text-dim">{t("The game data has nothing called {name}.", { name })}</p>}
          {answer?.map((d) => <One key={`${d.kind} ${d.source} ${d.page} ${d.name}`} of={d} edition={edition} />)}
          <Problem text={trouble} />
        </div>
        <div className="p-5 pt-3 text-right">
          <button autoFocus onClick={close} className="px-3 py-1 text-xs font-mono border border-cyber-border hover:border-cyber-green text-cyber-text hover:text-cyber-green rounded transition-colors">
            {t("Close")}
          </button>
        </div>
      </div>
    </div>
  );
}

const close = () => useAsked.setState({ asked: null });

/** Once in the app, for everything that has an [`About`]. */
export default function BookText() {
  const asked = useAsked((s) => s.asked);
  return asked && <Shown asked={asked} close={close} />;
}
