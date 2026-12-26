// The languages of the app. How to add a text or a language: docs/translations.md
import { Fragment, createElement, useEffect, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { fmtErr } from "../utils";
import languages from "./languages.json";
import { MARKED, language, piecesOf, setNames, use, type Names, type Words } from "./words";

export { anything, codes, decimal, finds, k, language, name, num, said, sorted, spoken, t, tIn, tn, within, type Said } from "./words";

const files = import.meta.glob<Words>("./*/*.json", { eager: true, import: "default" });

/** Whether the made-up language is offered: only where the app is worked on. */
const WITH_MARKED = import.meta.env.DEV || !!import.meta.env.VITE_MARKED;

export const LANGUAGES = [
  { code: "en", name: "English", complete: true },
  ...languages,
  ...(WITH_MARKED ? [{ code: MARKED, name: "⟦Marked⟧", complete: true }] : []),
];

function wordsOf(code: string): Words {
  const own = Object.entries(files).filter(([path]) => path.startsWith(`./${code}/`));
  return Object.assign({}, ...own.map(([, words]) => words));
}

/** A sentence with elements in it: `rich("Costs {karma} now", { karma: <b>5</b> })`. */
export function rich(text: string, values: Record<string, ReactNode>): ReactNode {
  return piecesOf(text, values).map((piece, i) => createElement(Fragment, { key: i }, piece));
}

/** Has everything said in this language from here on. For the top of the app only: what is below it
 *  is rendered again when the names arrive. Returns what went wrong with those. */
export function useLanguage(wanted: string, edition: string, dataLoaded: boolean): string | null {
  const code = LANGUAGES.some((l) => l.code === wanted) ? wanted : "en";
  const [error, setError] = useState<string | null>(null);
  const [, again] = useState<Names>({});
  // Before anything below is rendered, so that nothing is shown in two languages.
  if (language() !== code) use(code, wordsOf(code));

  useEffect(() => {
    document.documentElement.lang = code === MARKED ? "en" : code;
    setError(null);
    if (code === "en" || code === MARKED || !dataLoaded) return;
    let current = true;
    invoke<Names>("list_names", { edition, language: code })
      .then((names) => {
        if (!current) return;
        setNames(names);
        again(names);
      })
      .catch((err) => current && setError(fmtErr(err)));
    return () => {
      current = false;
    };
  }, [code, edition, dataLoaded]);
  return error;
}
