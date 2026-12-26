import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Edition } from "../../store/types";
import type { CustomData } from "../../store/houseRules";
import { nameOf, type About, type Checked, type Data, type Form, type OwnEntry, type Work } from "../../store/editor";
import { k, said, t, type Said } from "../../lang";
import { fmtErr } from "../../utils";
import { button, field } from "../sr6/ui";
import BonusList from "./BonusList";
import EffectList from "./EffectList";
import NeedsList from "./NeedsList";
import PlainFields from "./PlainFields";
import RawValue from "./RawValue";
import TryOut from "./TryOut";

/** What to open the form for. */
export type Task =
  | { how: "new" | "copy" | "change"; kind: string; id: string; from: string }
  | { how: "edit"; folder: string; entry: OwnEntry };

/** Where to find an entry that was saved. */
export interface Place {
  kind: string;
  id: string;
  folder: string;
}

/** Blocks with bonuses: which entries have them, and when they count. */
const BLOCKS: [string, string][] = [
  ["bonus", k("What it does")],
  ["wirelessbonus", k("What it does besides when it is wireless")],
  ["pairbonus", k("What a pair of it does")],
];
type Fields = Record<string, unknown>;

/** Writes an entry of an own folder. */
export default function EntryForm({ edition, task, onClose }: { edition: Edition; task: Task; onClose: (saved?: Place) => void }) {
  const kind = task.how === "edit" ? task.entry.kind : task.kind;
  const [form, setForm] = useState<Form | null>(null);
  const [data, setData] = useState<Data | null>(null);
  const [changes, setChanges] = useState<string | null>(null);
  const [folders, setFolders] = useState<CustomData[]>([]);
  const [folder, setFolder] = useState(task.how === "edit" ? task.folder : "");
  const [checked, setChecked] = useState<Checked | null>(null);
  const [raw, setRaw] = useState(false);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    const load = async () => {
      let own = await invoke<CustomData[]>("list_own_folders", { edition });
      if (own.length === 0) {
        const about: About = { name: t("My data"), version: "", description: "" };
        await invoke("save_own_folder", { edition, id: null, about });
        own = await invoke<CustomData[]>("list_own_folders", { edition });
      }
      setFolders(own);
      if (task.how !== "edit") setFolder(own[0].data.id);
      setForm(await invoke<Form>("entry_form", { edition, kind }));
      const opened = task.how === "edit"
        ? await invoke<{ data: Data; changes: string | null }>("open_own_entry", { id: task.folder, entry: task.entry })
        : await invoke<{ data: Data; changes: string | null }>("start_entry", { edition, kind, how: task.how, id: task.id, folder: task.from });
      setChanges(opened.changes);
      setData(opened.data);
    };
    load().catch((err) => setError(fmtErr(err)));
  }, []);

  const work: Work | null = data === null || !folder ? null : { folder, was: task.how === "edit" ? task.entry : null, kind, changes, data };
  const asked = JSON.stringify(work);
  // Only the answer about what is there now counts.
  useEffect(() => {
    if (!work) return;
    let current = true;
    setChecked(null);
    const wait = setTimeout(() => {
      invoke<Checked>("check_entry", { work })
        .then((c) => {
          if (!current) return;
          setChecked(c);
          setError("");
        })
        .catch((err) => current && setError(fmtErr(err)));
    }, 400);
    return () => {
      current = false;
      clearTimeout(wait);
    };
  }, [asked]);

  const save = async () => {
    setBusy(true);
    try {
      onClose({ kind, folder, id: await invoke<string>("save_entry", { work }) });
    } catch (err) {
      setError(fmtErr(err));
      setBusy(false);
    }
  };

  if (!form || data === null) return <p className="text-sm">{error || t("Opening…")}</p>;
  const title = task.how === "edit" ? t("Edit {name}", { name: nameOf(task.entry.data) })
    : changes ? t("Change {name}", { name: nameOf(data) })
    : t("New: {what}", { what: said(form.shape.label) });
  return (
    <div className="flex-1 min-h-0 grid grid-cols-[3fr_minmax(16rem,1fr)] gap-6 text-sm">
      <section className="min-h-0 overflow-y-auto space-y-5 pr-2">
        <header className="flex items-center gap-2">
          <h2 className="flex-1 text-lg text-cyber-heading font-semibold">{title}</h2>
          <button className={button} aria-pressed={raw} onClick={() => setRaw(!raw)}>{raw ? t("Show the form") : t("Show the raw data")}</button>
        </header>
        {raw ? (
          <RawValue label={t("The whole entry, raw")} rows={24} value={data} onChange={(v) => setData(v as Data)} />
        ) : typeof data === "string" ? (
          <input className={`${field} w-full`} aria-label={t("Name")} placeholder={t("Name")} value={data} onChange={(e) => setData(e.target.value)} />
        ) : (
          <Whole edition={edition} kind={kind} form={form} data={data} onChange={setData} />
        )}
      </section>
      <aside className="min-h-0 overflow-y-auto space-y-3">
        <label className="block text-cyber-text-dim">
          {t("Kept in")}
          <select className={`${field} w-full`} value={folder} disabled={task.how === "edit"} onChange={(e) => setFolder(e.target.value)}>
            {folders.map((f) => <option key={f.data.id} value={f.data.id}>{f.data.name}</option>)}
          </select>
        </label>
        <div className="flex gap-2">
          <button className={button} disabled={busy || !checked || checked.stops.length > 0} onClick={save}>{t("Save")}</button>
          <button className={button} disabled={busy} onClick={() => onClose()}>{t("Cancel")}</button>
        </div>
        {error && <p className="text-cyber-red">{error}</p>}
        <Report checked={checked} />
        {work && <TryOut edition={edition} work={work} ready={!!checked && checked.stops.length === 0} />}
      </aside>
    </div>
  );
}

function Report({ checked }: { checked: Checked | null }) {
  if (!checked) return <p className="text-cyber-text-dim">{t("Checking…")}</p>;
  const { stops, notes, needs, meaning, price } = checked;
  return (
    <div className="space-y-3" aria-label={t("Check")}>
      <p className={stops.length ? "text-cyber-red" : "text-cyber-green"}>
        {stops.length ? t("It can't be saved yet") : t("It can be used")}
      </p>
      <Lines all={stops} colour="text-cyber-red" />
      {price && <p>{said(price)}</p>}
      <Lines all={meaning.does} colour="" />
      <Lines title={t("Who can have it")} all={needs} colour="" />
      <Lines title={t("The app leaves to you")} all={meaning.not} colour="text-cyber-yellow" />
      <Lines title={t("To know")} all={notes} colour="text-cyber-yellow" />
    </div>
  );
}

function Lines({ title, all, colour }: { title?: string; all: Said[]; colour: string }) {
  if (all.length === 0) return null;
  return (
    <div>
      {title && <h3 className="text-cyber-heading font-mono text-xs">{title}</h3>}
      <ul className={`list-disc ml-5 ${colour}`}>{all.map((one, i) => <li key={i}>{said(one)}</li>)}</ul>
    </div>
  );
}

function Whole({ edition, kind, form, data, onChange }: {
  edition: Edition;
  kind: string;
  form: Form;
  data: Fields;
  onChange: (data: Fields) => void;
}) {
  const set = (name: string, value: unknown) => {
    const next = { ...data, [name]: value };
    if (value === null) delete next[name];
    onChange(next);
  };
  const category = typeof data.category === "string" ? data.category : "";
  const effects = kind === "qualities/qualities" ? "bonuses" : "effects";
  const shown = new Set(["id", "name", "required", "forbidden", effects, ...BLOCKS.map((b) => b[0]), ...form.shape.fields.map((f) => f.name)]);
  const rest = Object.keys(data).filter((f) => !shown.has(f));
  return (
    <>
      <label className="grid grid-cols-[10rem_1fr] gap-2 items-center">
        <span className="text-cyber-text-dim">{t("Name")}</span>
        <input className={field} autoFocus value={nameOf(data)} onChange={(e) => set("name", e.target.value)} />
      </label>
      <PlainFields edition={edition} shape={form.shape.fields} data={data} onChange={onChange} />
      {edition === "SR6" ? (
        <EffectList edition={edition} kind={kind} form={form} value={data[effects]} onChange={(v) => set(effects, v)} />
      ) : (
        BLOCKS.filter(([block]) => block === "bonus" || block in data || (edition === "SR5" && kind.includes("ware"))).map(([block, title]) => (
          <BonusList key={block} edition={edition} kind={kind} category={category} title={t(title)} form={form} value={data[block]} onChange={(v) => set(block, v)} />
        ))
      )}
      <NeedsList edition={edition} form={form} data={data} onChange={onChange} />
      {rest.length > 0 && <p className="text-xs text-cyber-text-dim">{t("Only in the raw data: {join}", { join: rest.join(", ") })}</p>}
    </>
  );
}
