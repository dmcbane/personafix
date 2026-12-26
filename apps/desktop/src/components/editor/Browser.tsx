import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Edition } from "../../store/types";
import type { Book, CustomData } from "../../store/houseRules";
import { nameOf, type Data, type Explained, type Found, type Listed, type OwnEntry } from "../../store/editor";
import { fmtErr } from "../../utils";
import { button, field } from "../sr6/ui";
import type { Place, Task } from "./EntryForm";
import EntryView from "./EntryView";

const keyOf = (e: Place) => `${e.folder} ${e.kind} ${e.id}`;

/** Finds entries and shows one of them. */
export default function Browser({ edition, saved, onTask }: { edition: Edition; saved: Place | null; onTask: (task: Task) => void }) {
  const [query, setQuery] = useState({ text: "", kind: "", book: "", folder: "" });
  const [found, setFound] = useState<Found | null>(null);
  const [books, setBooks] = useState<Book[]>([]);
  const [folders, setFolders] = useState<CustomData[]>([]);
  const [chosen, setChosen] = useState("");
  const [shown, setShown] = useState<Explained | null>(null);
  const [error, setError] = useState("");
  const fail = (err: unknown) => setError(fmtErr(err));

  useEffect(() => {
    invoke<CustomData[]>("list_custom_data", { edition })
      .then(async (all) => {
        const usable = all.filter((f) => f.report.refused === null);
        setFolders(usable);
        setBooks(await invoke<Book[]>("list_books", { edition, data: usable.map((f) => f.data) }));
      })
      .catch(fail);
    if (saved) show(saved);
  }, [edition, saved]);

  // Only the answer to what was asked last counts.
  useEffect(() => {
    let current = true;
    const wait = setTimeout(() => {
      invoke<Found>("search_catalogue", { edition, query })
        .then((found) => {
          if (!current) return;
          setFound(found);
          setError("");
        })
        .catch((err) => current && fail(err));
    }, 150);
    return () => {
      current = false;
      clearTimeout(wait);
    };
  }, [edition, query, saved]);

  const show = async (entry: Place) => {
    setChosen(keyOf(entry));
    try {
      const { kind, id, folder } = entry;
      setShown(await invoke<Explained>("explain_entry", { edition, kind, id, folder }));
      setError("");
    } catch (err) {
      setShown(null);
      fail(err);
    }
  };

  const start = (how: "new" | "copy" | "change", { kind, id, folder }: Place) =>
    onTask({ how, kind, id, from: folder });
  const edit = async (shown: Explained) => {
    const { kind, folder, changed } = shown.entry;
    try {
      const { entries } = await invoke<{ entries: OwnEntry[] }>("list_own_entries", { id: folder });
      const name = nameOf(shown.data as Data);
      const all = entries.filter((e) => e.kind === kind && e.adds === !changed && nameOf(e.data) === name);
      if (all.length !== 1) throw new Error(`Look for ${name} in "My folders"`);
      onTask({ how: "edit", folder, entry: all[0] });
    } catch (err) {
      fail(err);
    }
  };
  const isOwn = (entry: Listed) => folders.some((f) => f.own && f.data.id === entry.folder);
  const label = found?.kinds.find((k) => k.kind === query.kind)?.label;

  const set = (part: Partial<typeof query>) => setQuery({ ...query, ...part });
  const kinds = found?.kinds ?? [];
  const group = (main: boolean) =>
    kinds.filter((k) => k.main === main).map((k) => (
      <option key={k.kind} value={k.kind}>{k.label} ({k.count})</option>
    ));

  return (
    <div className="flex-1 min-h-0 grid grid-cols-[minmax(18rem,2fr)_3fr] gap-4">
      <section className="min-h-0 flex flex-col gap-2">
        <input
          className={field}
          autoFocus
          placeholder="Part of a name"
          aria-label="Part of a name"
          value={query.text}
          onChange={(e) => set({ text: e.target.value })}
        />
        <select className={field} aria-label="Kind" value={query.kind} onChange={(e) => set({ kind: e.target.value })}>
          <option value="">Everything</option>
          {query.kind && !kinds.some((k) => k.kind === query.kind) && <option value={query.kind}>None of this kind</option>}
          <optgroup label="Kinds">{group(true)}</optgroup>
          <optgroup label="Lists that the app uses">{group(false)}</optgroup>
        </select>
        <div className="flex gap-2">
          <select className={`${field} flex-1 min-w-0`} aria-label="Book" value={query.book} onChange={(e) => set({ book: e.target.value })}>
            <option value="">All books</option>
            {books.map((b) => <option key={b.code} value={b.code}>{b.name}</option>)}
          </select>
          <select className={`${field} flex-1 min-w-0`} aria-label="From" value={query.folder} onChange={(e) => set({ folder: e.target.value })}>
            <option value="">From everywhere</option>
            {folders.map((f) => <option key={f.data.id} value={f.data.id}>{f.data.name}</option>)}
          </select>
        </div>
        {error && <p className="text-sm text-cyber-red">{error}</p>}
        {found && (
          <p className="text-xs text-cyber-text-dim">
            {found.total} found{found.total > found.entries.length && `, the first ${found.entries.length} are listed`}
          </p>
        )}
        {label && (
          <button className={button} onClick={() => start("new", { kind: query.kind, id: "", folder: "" })}>New entry: {label}</button>
        )}
        <ul aria-label="Found" className="flex-1 overflow-y-auto border border-cyber-border rounded divide-y divide-cyber-border">
          {found?.entries.map((e) => (
            <li key={keyOf(e)}>
              <button
                className={`w-full text-left px-2 py-1 text-sm hover:bg-cyber-card ${chosen === keyOf(e) ? "bg-cyber-card text-cyber-green" : ""}`}
                onClick={() => show(e)}
              >
                {e.name}
                <span className="block text-xs text-cyber-text-dim">
                  {[
                    !query.kind && found.kinds.find((k) => k.kind === e.kind)?.label,
                    e.category,
                    e.source && `${e.source} ${e.page}`,
                    e.from && `${e.removed ? "removed" : e.changed ? "changed" : "added"} by ${e.from}`,
                  ].filter(Boolean).join(" · ")}
                </span>
              </button>
            </li>
          ))}
        </ul>
      </section>
      <section className="min-h-0 overflow-y-auto">
        {shown ? (
          <EntryView shown={shown}>
            <div className="flex gap-2">
              {isOwn(shown.entry) && !shown.entry.removed && <button className={button} onClick={() => edit(shown)}>Edit</button>}
              {!shown.entry.folder && typeof shown.data === "object" && (
                <button className={button} onClick={() => start("change", shown.entry)}>Change it</button>
              )}
              {!shown.entry.removed && <button className={button} onClick={() => start("copy", shown.entry)}>Make a new one from it</button>}
            </div>
          </EntryView>
        ) : <p className="text-sm text-cyber-text-dim">Choose an entry to see what it does.</p>}
      </section>
    </div>
  );
}
