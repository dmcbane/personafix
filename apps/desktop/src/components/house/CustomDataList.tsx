import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import type { CustomRef, Edition } from "../../store/types";
import type { CustomData } from "../../store/houseRules";
import { fmtErr } from "../../utils";
import { button, field } from "../sr6/ui";
import { said, t, tn, type Said } from "../../lang";

/** The player's folders with custom data, and which of them count. */
export default function CustomDataList({ edition, value, onChange }: {
  edition: Edition;
  value: CustomRef[];
  onChange: (value: CustomRef[]) => void;
}) {
  const [all, setAll] = useState<CustomData[]>([]);
  const [path, setPath] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  const run = async (work: () => Promise<void>) => {
    setBusy(true);
    try {
      await work();
      setError("");
    } catch (err) {
      setError(fmtErr(err));
    }
    setBusy(false);
  };
  useEffect(() => {
    void run(async () => setAll(await invoke<CustomData[]>("list_custom_data", { edition })));
  }, [edition]);

  const add = (path: string) =>
    run(async () => {
      const found = await invoke<CustomData[]>("add_custom_data", { edition, path });
      setAll(found);
      setPath("");
      // What was chosen already is chosen as it is now.
      onChange(value.map((v) => found.find((f) => f.data.id === v.id)?.data ?? v));
    });
  const choose = () =>
    run(async () => {
      const found = await open({ title: t("Folder with custom data"), directory: true, multiple: false });
      if (found) setPath(found);
    });
  const remove = (data: CustomRef) =>
    run(async () => {
      await invoke("remove_custom_data", { edition, id: data.id });
      setAll((all) => all.filter((c) => c.data.id !== data.id));
      onChange(value.filter((v) => v.id !== data.id));
    });

  const place = (id: string) => value.findIndex((v) => v.id === id);
  const missing = value.filter((v) => !all.some((c) => c.data.id === v.id));

  return (
    <section>
      <h3 className="text-cyber-heading text-sm font-mono">{t("Custom data ({n} in use)", { n: value.length })}</h3>
      <p className="text-xs text-cyber-text-dim my-1">
        {edition === "SR6"
          ? t("Folders with your own entries as JSON files.")
          : t("Folders with your own entries, as for Chummer or as JSON files.")}
        {" "}{t("They are used in the order you tick them. Your files stay where they are. You can also make entries in the app: \"Look up and edit data\" on the start screen.")}
      </p>
      <div className="flex gap-2 my-2">
        <input className={`${field} flex-1`} placeholder={t("Path of a folder")} value={path} onChange={(e) => setPath(e.target.value)} />
        <button className={button} disabled={busy} onClick={choose}>{t("Browse…")}</button>
        <button className={button} disabled={busy || !path.trim()} onClick={() => add(path)}>{t("Add folder")}</button>
      </div>
      {error && <p className="text-xs text-cyber-red">{error}</p>}
      {missing.map((v) => (
        <Row key={v.id} name={v.name} chosen place={place(v.id)} toggle={() => onChange(value.filter((o) => o.id !== v.id))}>
          <p className="text-xs text-cyber-yellow">{t("Not on this computer")}</p>
        </Row>
      ))}
      {all.map((c) => (
        <Row
          key={c.data.id}
          name={`${c.data.name}${c.data.version && ` ${c.data.version}`}`}
          chosen={place(c.data.id) >= 0}
          place={place(c.data.id)}
          disabled={c.report.refused !== null && place(c.data.id) < 0}
          toggle={() => onChange(place(c.data.id) >= 0 ? value.filter((v) => v.id !== c.data.id) : [...value, c.data])}
          buttons={<>
            <button className={button} disabled={busy} title={c.path} onClick={() => add(c.path)}>{t("Check again")}</button>
            {!c.own && <button className={button} disabled={busy} onClick={() => remove(c.data)} aria-label={t("Forget {name}", { name: c.data.name })}>{t("Forget")}</button>}
          </>}
        >
          <Outcome data={c} />
        </Row>
      ))}
    </section>
  );
}

function Row({ name, chosen, place, disabled, toggle, buttons, children }: {
  name: string;
  chosen: boolean;
  /** In the order of use. */
  place: number;
  disabled?: boolean;
  toggle: () => void;
  buttons?: React.ReactNode;
  children: React.ReactNode;
}) {
  return (
    <div className="border-t border-cyber-border py-2 text-sm">
      <div className="flex items-center gap-2">
        <label className="flex-1 flex items-center gap-2">
          <input type="checkbox" checked={chosen} disabled={disabled} onChange={toggle} />
          {name}
          {chosen && <span className="text-xs text-cyber-text-dim">{t("(number {n})", { n: place + 1 })}</span>}
        </label>
        {buttons}
      </div>
      {children}
    </div>
  );
}

function Outcome({ data: { report, description } }: { data: CustomData }) {
  return (
    <div className="ml-6 text-xs text-cyber-text-dim">
      {description && <p className="whitespace-pre-line line-clamp-4">{description}</p>}
      {report.refused !== null && <p className="text-cyber-red">{t("It can't be used: {why}", { why: said(report.refused) })}</p>}
      <p>{tn(report.applied, "{n} change", "{n} changes")}</p>
      <Told title={t("{n} couldn't be used", { n: report.problems.length })} all={report.problems} className="text-cyber-yellow" />
      <Told title={t("{n} found nothing to change", { n: report.idle.length })} all={report.idle} />
    </div>
  );
}

function Told({ title, all, className }: { title: string; all: Said[]; className?: string }) {
  if (all.length === 0) return null;
  return (
    <details>
      <summary className={`cursor-pointer ${className ?? ""}`}>{title}</summary>
      <ul className="list-disc ml-5 break-words">{all.map((p, i) => <li key={i}>{said(p)}</li>)}</ul>
    </details>
  );
}
