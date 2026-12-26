import { useEffect, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { save } from "@tauri-apps/plugin-dialog";
import { useSettingsStore, type Paper } from "../../store/settingsStore";
import { fmtErr } from "../../utils";
import type { Edition } from "../../store/types";
import { Button, FIELD } from "../magic/parts";
import OwnSheets, { useOwnSheets } from "./OwnSheets";
import { k, language, said, t, tn, type Said } from "../../lang";

const KINDS = {
  full: k("Full sheet"),
  short: k("Short sheet"),
  game_master: k("Summary for the game master"),
  dossier: k("Dossier without numbers"),
  vehicles: k("Vehicles and drones"),
  matrix: k("Commlinks and Matrix"),
  monitors: k("Condition monitors"),
  magic: k("Magic, spirits and sprites"),
  contacts: k("Contacts"),
  calendar: k("Calendar"),
  accounts: k("Karma and nuyen"),
  notes: k("Background and notes"),
};
const PAPERS: Record<Paper, string> = { a4: "A4", letter: "Letter" };
const ORDERS = { name: k("by name"), rating: k("by rating"), category: k("by category") };
const FORMATS = {
  pdf: { name: "PDF", extension: "pdf" },
  html: { name: "HTML", extension: "html" },
  text: { name: k("Text"), extension: "txt" },
};
type Format = keyof typeof FORMATS;

interface Preview {
  sections: [string, string][];
  pages: string[];
  count: number;
  problems: Said[];
}

interface Person {
  id: string;
  name: string;
  edition: Edition;
}

function Choice<T extends string>(props: { label: string; value: T; of: Record<T, string>; set: (value: T) => void }) {
  return (
    <label className="block text-xs text-cyber-text-dim">
      {props.label}
      <select
        aria-label={props.label}
        value={props.value}
        onChange={(e) => props.set(e.target.value as T)}
        className={`${FIELD} w-full`}
      >
        {Object.entries<string>(props.of).map(([value, label]) => (
          <option key={value} value={value}>
            {t(label)}
          </option>
        ))}
      </select>
    </label>
  );
}

function Tick({ label, on, set }: { label: string; on: boolean; set: (on: boolean) => void }) {
  return (
    <label className="flex items-center gap-2 text-sm text-cyber-text">
      <input type="checkbox" checked={on} onChange={(e) => set(e.target.checked)} />
      <span className="truncate">{label}</span>
    </label>
  );
}

const Heading = ({ children }: { children: ReactNode }) => (
  <h2 className="text-xs font-mono text-cyber-text-dim pt-2">{children}</h2>
);

const toggled = (all: string[], id: string, on: boolean) => (on ? [...all, id] : all.filter((x) => x !== id));

function usePages(svgs: string[]) {
  const [urls, setUrls] = useState<string[]>([]);
  useEffect(() => {
    const made = svgs.map((svg) => URL.createObjectURL(new Blob([svg], { type: "image/svg+xml" })));
    setUrls(made);
    return () => made.forEach((url) => URL.revokeObjectURL(url));
  }, [svgs]);
  return urls;
}

const NONE: string[] = [];

/** Sheets of one or more characters as they will be on paper. */
export default function SheetView({ people, first, onBack }: { people: Person[]; first: string[]; onBack: () => void }) {
  const { paper, setPaper } = useSettingsStore();
  const own = useOwnSheets(people[0]?.edition);
  const [chosen, setChosen] = useState(first);
  const [kind, setKind] = useState("full");
  const [without, setWithout] = useState<string[]>([]);
  const [skills, setSkills] = useState<keyof typeof ORDERS>("name");
  const [untrained, setUntrained] = useState(false);
  /** Goes up when a template may have changed. */
  const [tries, setTries] = useState(0);
  const [preview, setPreview] = useState<Preview | null>(null);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<string[]>([]);
  const [error, setError] = useState<string | null>(null);
  const pages = usePages(preview?.pages ?? NONE);

  // In the order of the list, however they were chosen.
  const characters = people.filter((p) => chosen.includes(p.id)).map((p) => p.id);
  const template = own.sheets.find((s) => s.path === kind)?.path ?? null;
  // An own sheet may be gone again.
  const options = { kind: kind in KINDS ? kind : "full", without, skills, untrained };
  const wanted = JSON.stringify({ characters, options, paper, template, language: language() });

  useEffect(() => {
    let current = true;
    setBusy(true);
    invoke<Preview>("preview_sheet", { wanted: JSON.parse(wanted) })
      .then((made) => {
        if (!current) return;
        setPreview(made);
        setError(null);
      })
      .catch((e) => {
        if (!current) return;
        setPreview(null);
        setError(fmtErr(e));
      })
      .finally(() => current && setBusy(false));
    return () => {
      current = false;
    };
  }, [wanted, tries]);

  const act = async (action: () => Promise<string[]>) => {
    setMessage([]);
    setBusy(true);
    try {
      setMessage(await action());
      setError(null);
    } catch (e) {
      setError(fmtErr(e));
    } finally {
      setBusy(false);
    }
  };

  const store = (format: Format) =>
    act(async () => {
      const { name, extension } = FORMATS[format];
      const who = characters.length === 1 ? people.find((p) => p.id === characters[0])!.name : "characters";
      const path = await save({
        title: t("Save as {format}", { format: t(name) }),
        filters: [{ name: t(name), extensions: [extension] }],
        defaultPath: `${who.replace(/[\s/\\:*?"<>|]+/g, "_")}.${extension}`,
      });
      if (!path) return [];
      await invoke("save_sheet", { wanted: JSON.parse(wanted), format, path });
      return [t("Saved to {path}", { path })];
    });

  const print = () =>
    act(async () => {
      await invoke("print_sheet", { wanted: JSON.parse(wanted) });
      return [t("The sheet opens in your program for PDF files. Print it from there.")];
    });

  const ready = preview !== null && !busy;
  return (
    <div className="min-h-screen flex">
      <aside className="w-72 shrink-0 h-screen sticky top-0 overflow-y-auto p-4 space-y-3 border-r border-cyber-border bg-cyber-surface">
        <div className="flex items-center justify-between">
          <h1 className="text-lg font-semibold text-cyber-heading">{t("Character Sheets")}</h1>
          <Button onClick={onBack}>← {t("Back")}</Button>
        </div>
        <Choice label={t("Kind")} value={template ?? options.kind} of={{ ...KINDS, ...own.names }} set={setKind} />
        <Choice label={t("Paper")} value={paper} of={PAPERS} set={setPaper} />
        <Choice label={t("Skills")} value={skills} of={ORDERS} set={setSkills} />
        <Tick label={t("Skills without a rating too")} on={untrained} set={setUntrained} />
        <div className="flex flex-wrap gap-2">
          <Button disabled={!ready} onClick={print}>
            {t("Print…")}
          </Button>
          {(Object.keys(FORMATS) as Format[]).map((format) => (
            <Button key={format} disabled={!ready} label={t("Save as {format}", { format: t(FORMATS[format].name) })} onClick={() => store(format)}>
              ↓ {t(FORMATS[format].name)}
            </Button>
          ))}
        </div>
        {error && <p className="text-sm text-cyber-red whitespace-pre-line">{error}</p>}
        {message.map((line) => (
          <p key={line} className="text-sm text-cyber-green break-words">
            {line}
          </p>
        ))}
        {preview?.problems.map((line) => (
          <p key={line.english} className="text-sm text-cyber-yellow">
            {said(line)}
          </p>
        ))}
        <OwnSheets own={own} onReload={() => setTries(tries + 1)} />
        {people.length > 1 && (
          <>
            <Heading>// {t("Characters")}</Heading>
            {people.map((p) => (
              <Tick key={p.id} label={p.name} on={chosen.includes(p.id)} set={(on) => setChosen(toggled(chosen, p.id, on))} />
            ))}
          </>
        )}
        {(preview?.sections.length ?? 0) > 1 && <Heading>// {t("Sections")}</Heading>}
        {preview && preview.sections.length > 1 && preview.sections.map(([id, title]) => (
          <Tick key={id} label={title} on={!without.includes(id)} set={(on) => setWithout(toggled(without, id, !on))} />
        ))}
      </aside>
      <main className="flex-1 min-w-0 p-6 space-y-6 bg-cyber-bg" aria-busy={busy}>
        <p className="text-xs font-mono text-cyber-text-dim">
          {busy ? t("Laying out the pages…") : preview && pageCount(preview)}
        </p>
        {pages.map((url, i) => (
          <img key={url} src={url} alt={t("Page {n}", { n: i + 1 })} className="block mx-auto w-full max-w-4xl bg-white shadow-lg" />
        ))}
      </main>
    </div>
  );
}

function pageCount({ count, pages }: Preview) {
  const all = tn(count, "{n} page", "{n} pages");
  return pages.length < count ? t("{all}, of which the first {shown} are shown here", { all, shown: pages.length }) : all;
}
