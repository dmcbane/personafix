import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { nameOf, type OwnEntry } from "../../store/editor";
import { fmtErr } from "../../utils";
import { button } from "../sr6/ui";
import type { Task } from "./EntryForm";
import type { Run } from "./Folders";
import { name, said, t, type Said } from "../../lang";

const shown = (entry: OwnEntry) => name(entry.kind, nameOf(entry.data));

/** The entries of an own folder. */
export default function FolderContents({ id, busy, run, onTask }: {
  id: string;
  busy: boolean;
  run: Run;
  onTask: (task: Task) => void;
}) {
  const [entries, setEntries] = useState<OwnEntry[] | null>(null);
  const [rules, setRules] = useState<string[]>([]);
  const [kinds, setKinds] = useState<Record<string, Said>>({});
  const [error, setError] = useState("");

  useEffect(() => {
    invoke<{ entries: OwnEntry[]; rules: string[]; kinds: Record<string, Said> }>("list_own_entries", { id })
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
      {entries.length === 0 && <p className="text-cyber-text-dim">{t("Nothing is in it yet.")}</p>}
      <ul aria-label={t("In the folder")}>
        {entries.map((e, i) => (
          <li key={i} className="flex items-center gap-2 py-0.5">
            <span className="flex-1">
              {shown(e)} <span className="text-cyber-text-dim">{e.adds ? t("new") : t("changed")} · {kinds[e.kind] && said(kinds[e.kind])}</span>
            </span>
            <button className={button} disabled={busy} aria-label={t("Edit {data}", { data: shown(e) })} onClick={() => onTask({ how: "edit", folder: id, entry: e })}>{t("Edit")}</button>
            <button
              className={button}
              disabled={busy}
              aria-label={t("Delete {data}", { data: shown(e) })}
              onClick={() => run(async () => { await invoke("delete_own_entry", { id, entry: e }); })}
            >
              {t("Delete")}
            </button>
          </li>
        ))}
      </ul>
      {rules.length > 0 && (
        <p className="text-xs text-cyber-text-dim">
          {t("Also used, but only to be edited as files: {join}", { join: rules.join(", ") })}
        </p>
      )}
    </div>
  );
}
