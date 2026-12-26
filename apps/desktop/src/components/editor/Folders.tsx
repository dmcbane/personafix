import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import type { Edition } from "../../store/types";
import type { CustomData } from "../../store/houseRules";
import type { About } from "../../store/editor";
import { fmtErr } from "../../utils";
import { button, field } from "../sr6/ui";
import type { Place, Task } from "./EntryForm";
import FolderContents from "./FolderContents";
import UseInRules from "./UseInRules";

export type Run = (work: () => Promise<string | void>) => Promise<void>;

/** The player's own folders: makes, describes, copies, sends and deletes them. */
export default function Folders({ edition, saved, onEdition, onTask }: {
  edition: Edition;
  saved: Place | null;
  onEdition: (edition: Edition) => void;
  onTask: (task: Task) => void;
}) {
  const [all, setAll] = useState<CustomData[]>([]);
  const [open_, setOpen] = useState("");
  const [name, setName] = useState("");
  const [file, setFile] = useState("");
  /** A folder in the file that is here already. */
  const [again, setAgain] = useState("");
  const [note, setNote] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  const load = useCallback(async () => {
    await invoke("list_own_folders", { edition });
    setAll(await invoke<CustomData[]>("list_custom_data", { edition }));
  }, [edition]);
  /** What the work gives back is told to the player. */
  const run: Run = async (work) => {
    setBusy(true);
    setNote("");
    try {
      setNote((await work()) ?? "");
      await load();
      setError("");
    } catch (err) {
      setError(fmtErr(err));
    }
    setBusy(false);
  };
  useEffect(() => void run(async () => {}), [load, saved]);

  const make = () =>
    run(async () => {
      const about: About = { name, version: "", description: "" };
      setOpen(await invoke<string>("save_own_folder", { edition, id: null, about }));
      setName("");
    });
  const copy = (from: CustomData) =>
    run(async () => {
      const name = `${from.data.name} (my copy)`;
      const { id, left } = await invoke<{ id: string; left: string[] }>("copy_custom_data", { edition, id: from.data.id, name });
      setOpen(id);
      return left.length ? `Left out of the copy: ${left.join("; ")}` : "Copied. The original stays as it is.";
    });
  const bring = (how: "ask" | "replace" | "both") =>
    run(async () => {
      const got = await invoke<{ edition: Edition; name: string; id: string | null }>("import_custom_data", { path: file, again: how });
      if (got.id === null) {
        setAgain(got.name);
        return;
      }
      setAgain("");
      setFile("");
      setOpen(got.id);
      if (got.edition !== edition) onEdition(got.edition);
      return `${got.name} is here now.`;
    });
  const browse = async () => {
    try {
      const found = await open({ title: "Custom data that somebody sent", filters: [{ name: "Custom data", extensions: ["json"] }] });
      if (typeof found === "string") setFile(found);
    } catch (err) {
      setError(fmtErr(err));
    }
  };

  const own = all.filter((c) => c.own);
  const others = all.filter((c) => !c.own);
  return (
    <div className="flex-1 min-h-0 overflow-y-auto space-y-6 text-sm">
      {error && <p className="text-cyber-red">{error}</p>}
      {note && <p className="text-cyber-green">{note}</p>}
      <section>
        <h2 className="text-cyber-heading font-semibold">My folders for {edition}</h2>
        <p className="text-xs text-cyber-text-dim my-1">
          Your own entries, and changes to those of the books, are kept in folders. The game data itself never changes.
        </p>
        {own.map((c) => (
          <div key={c.data.id} className="border-t border-cyber-border py-2">
            <button
              className="text-left w-full flex gap-2 hover:text-cyber-green"
              aria-expanded={open_ === c.data.id}
              onClick={() => setOpen(open_ === c.data.id ? "" : c.data.id)}
            >
              <span>{open_ === c.data.id ? "▾" : "▸"}</span>
              <span className="font-medium">{c.data.name}</span>
              <span className="text-cyber-text-dim">{c.data.version} · {c.report.applied} {c.report.applied === 1 ? "change" : "changes"}</span>
            </button>
            {open_ === c.data.id && <Own folder={c} busy={busy} run={run} onTask={onTask} />}
          </div>
        ))}
        <div className="flex gap-2 mt-2">
          <input className={`${field} flex-1`} placeholder="Name of a new folder" value={name} onChange={(e) => setName(e.target.value)} />
          <button className={button} disabled={busy || !name.trim()} onClick={make}>Make folder</button>
        </div>
      </section>
      <section>
        <h2 className="text-cyber-heading font-semibold">From somebody else</h2>
        <div className="flex gap-2 my-2">
          <input className={`${field} flex-1`} placeholder="Path of the file they sent" value={file} onChange={(e) => { setFile(e.target.value); setAgain(""); }} />
          <button className={button} disabled={busy} onClick={browse}>Browse…</button>
          <button className={button} disabled={busy || !file.trim()} onClick={() => bring("ask")}>Import</button>
        </div>
        {again && (
          <p className="flex items-center gap-2 text-cyber-yellow">
            You have {again} already.
            <button className={button} disabled={busy} onClick={() => bring("replace")}>Replace mine</button>
            <button className={button} disabled={busy} onClick={() => bring("both")}>Keep both</button>
          </p>
        )}
        {others.map((c) => (
          <div key={c.data.id} className="flex items-center gap-2 border-t border-cyber-border py-2">
            <span className="flex-1" title={c.path}>{c.data.name} <span className="text-cyber-text-dim">{c.data.version} · read only</span></span>
            <button className={button} disabled={busy} onClick={() => copy(c)}>Copy to edit</button>
          </div>
        ))}
        <p className="text-xs text-cyber-text-dim">
          Folders made for Chummer are added in the house rules. They stay as they are; you can edit a copy.
        </p>
      </section>
    </div>
  );
}

function Own({ folder, busy, run, onTask }: {
  folder: CustomData;
  busy: boolean;
  run: Run;
  onTask: (task: Task) => void;
}) {
  const { edition, data, description, report } = folder;
  const { id } = data;
  const [about, setAbout] = useState<About>({ name: data.name, version: data.version, description });
  const [path, setPath] = useState("");
  const [sure, setSure] = useState(false);

  const send = () =>
    run(async () => {
      let to: string | null = path.trim();
      if (!to) {
        const defaultPath = `${data.name.replace(/[^\p{L}\p{N} _-]/gu, "")}.json`;
        to = await save({ title: "Export custom data", defaultPath, filters: [{ name: "Custom data", extensions: ["json"] }] });
      }
      if (!to) return;
      await invoke("export_own_folder", { id, path: to });
      return `Written to ${to}`;
    });
  const set = (part: Partial<About>) => setAbout({ ...about, ...part });
  const problems = [...(report.refused ? [`It can't be used: ${report.refused}`] : []), ...report.problems, ...report.idle];
  return (
    <div className="ml-5 mt-2 space-y-3">
      {problems.length > 0 && (
        <ul className="list-disc ml-5 text-cyber-yellow">{problems.map((p, i) => <li key={i}>{p}</li>)}</ul>
      )}
      <FolderContents key={data.print} id={id} busy={busy} run={run} onTask={onTask} />
      <UseInRules folder={folder} />
      <div className="grid grid-cols-[2fr_1fr] gap-2">
        <input className={field} aria-label="Name of the folder" value={about.name} onChange={(e) => set({ name: e.target.value })} />
        <input className={field} aria-label="Version of the folder" placeholder="Version" value={about.version} onChange={(e) => set({ version: e.target.value })} />
        <textarea className={`${field} col-span-2`} rows={2} aria-label="What the folder is for" placeholder="What it is for" value={about.description} onChange={(e) => set({ description: e.target.value })} />
      </div>
      <div className="flex flex-wrap gap-2">
        <button className={button} disabled={busy} onClick={() => run(async () => { await invoke("save_own_folder", { edition, id, about }); })}>Save name and description</button>
        <input className={`${field} flex-1`} placeholder="Path of a file, or empty to choose one" aria-label="Export to" value={path} onChange={(e) => setPath(e.target.value)} />
        <button className={button} disabled={busy} onClick={send}>Export as one file</button>
        {sure ? (
          <button className={`${button} text-cyber-red`} disabled={busy} onClick={() => run(async () => { await invoke("delete_own_folder", { id }); })}>
            Delete it with all entries
          </button>
        ) : (
          <button className={button} onClick={() => setSure(true)}>Delete folder…</button>
        )}
      </div>
    </div>
  );
}
