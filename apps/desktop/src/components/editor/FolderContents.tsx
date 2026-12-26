import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { nameOf, type OwnEntry } from "../../store/editor";
import { fmtErr } from "../../utils";
import { button } from "../sr6/ui";
import type { Task } from "./EntryForm";
import type { Run } from "./Folders";

/** The entries of an own folder. */
export default function FolderContents({ id, busy, run, onTask }: {
  id: string;
  busy: boolean;
  run: Run;
  onTask: (task: Task) => void;
}) {
  const [entries, setEntries] = useState<OwnEntry[] | null>(null);
  const [rules, setRules] = useState<string[]>([]);
  const [kinds, setKinds] = useState<Record<string, string>>({});
  const [error, setError] = useState("");

  useEffect(() => {
    invoke<{ entries: OwnEntry[]; rules: string[]; kinds: Record<string, string> }>("list_own_entries", { id })
      .then((all) => {
        setEntries(all.entries);
        setRules(all.rules);
        setKinds(all.kinds);
      })
      .catch((err) => setError(fmtErr(err)));
  }, [id]);

  if (error) return <p className="text-cyber-red">{error}</p>;
  if (!entries) return null;
  return (
    <div>
      {entries.length === 0 && <p className="text-cyber-text-dim">Nothing is in it yet.</p>}
      <ul aria-label="In the folder">
        {entries.map((e, i) => (
          <li key={i} className="flex items-center gap-2 py-0.5">
            <span className="flex-1">
              {nameOf(e.data)} <span className="text-cyber-text-dim">{e.adds ? "new" : "changed"} · {kinds[e.kind]}</span>
            </span>
            <button className={button} disabled={busy} aria-label={`Edit ${nameOf(e.data)}`} onClick={() => onTask({ how: "edit", folder: id, entry: e })}>Edit</button>
            <button
              className={button}
              disabled={busy}
              aria-label={`Delete ${nameOf(e.data)}`}
              onClick={() => run(async () => { await invoke("delete_own_entry", { id, entry: e }); })}
            >
              Delete
            </button>
          </li>
        ))}
      </ul>
      {rules.length > 0 && (
        <p className="text-xs text-cyber-text-dim">
          Also used, but only to be edited as files: {rules.join(", ")}
        </p>
      )}
    </div>
  );
}
