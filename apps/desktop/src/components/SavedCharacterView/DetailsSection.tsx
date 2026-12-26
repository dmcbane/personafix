import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import type { ComputedCharacter } from "../../store/types";
import { fmtErr } from "../../utils";
import { k, t } from "../../lang";

const SHORT = {
  alias: k("Alias"),
  player: k("Player"),
  sex: k("Sex"),
  age: k("Age"),
  height: k("Height"),
  weight: k("Weight"),
  eyes: k("Eyes"),
  hair: k("Hair"),
  skin: k("Skin"),
  group_name: k("Group"),
};
const LONG = {
  concept: k("Concept"),
  description: k("Description"),
  background: k("Background"),
  game_notes: k("Notes from play"),
  group_notes: k("Notes about the group"),
};
type Details = Record<keyof typeof SHORT | keyof typeof LONG, string>;
interface Shown {
  details: Details;
  portraits: { id: string; contact_id: string; url: string }[];
}

const FIELD =
  "w-full bg-cyber-surface border border-cyber-border rounded px-2 py-1 text-sm text-cyber-text focus:border-cyber-green outline-none";
const BUTTON =
  "px-2 py-1 rounded border border-cyber-border text-xs text-cyber-text hover:border-cyber-green disabled:opacity-40";

/** What the character is like, and pictures of it and its contacts. */
export default function DetailsSection({ base }: { base: ComputedCharacter["base"] }) {
  const [expanded, setExpanded] = useState(false);
  const [details, setDetails] = useState<Details | null>(null);
  const [portraits, setPortraits] = useState<Shown["portraits"]>([]);
  const [changed, setChanged] = useState(false);
  const [of, setOf] = useState("");
  const [error, setError] = useState<string | null>(null);
  const characterId = base.id;

  const load = useCallback(async () => {
    const shown = await invoke<Shown>("get_details", { characterId });
    setPortraits(shown.portraits);
    return shown.details;
  }, [characterId]);

  useEffect(() => {
    if (!expanded) return;
    load().then(setDetails, (e) => setError(fmtErr(e)));
  }, [expanded, load]);

  const act = async (action: () => Promise<unknown>) => {
    setError(null);
    try {
      await action();
      await load();
    } catch (e) {
      setError(fmtErr(e));
    }
  };

  const add = () =>
    act(async () => {
      const path = await open({
        title: t("Add a picture"),
        filters: [{ name: t("Picture"), extensions: ["png", "jpg", "jpeg"] }],
      });
      if (path) await invoke("add_portrait", { characterId, contactId: of, path });
    });

  const saveDetails = () =>
    act(async () => {
      await invoke("save_details", { characterId, details });
      setChanged(false);
    });

  const change = (field: string, value: string) => {
    setDetails((d) => d && { ...d, [field]: value });
    setChanged(true);
  };

  const nameOf = (contact: string) =>
    contact === "" ? base.name : (base.contacts.find((c) => c.id === contact)?.name ?? t("a contact that is gone"));

  return (
    <div className="bg-cyber-card border border-cyber-border rounded-lg p-4 mb-4">
      <button
        onClick={() => setExpanded((e) => !e)}
        className="text-lg font-semibold text-cyber-heading font-mono flex items-center gap-2 w-full text-left"
      >
        // {t("Description and Pictures")}
        <span className="text-xs text-cyber-text-dim ml-auto">{expanded ? t("▲ collapse") : t("▼ expand")}</span>
      </button>
      {error && <p className="text-cyber-red text-sm mt-2">{error}</p>}
      {expanded && details && (
        <div className="mt-3 space-y-3">
          <div className="flex flex-wrap gap-3">
            {portraits.map((p) => (
              <figure key={p.id} className="w-32 text-xs text-cyber-text-dim">
                <img src={p.url} alt={nameOf(p.contact_id)} className="w-32 h-40 object-contain bg-cyber-surface rounded" />
                <figcaption className="truncate my-1">{nameOf(p.contact_id)}</figcaption>
                <div className="flex gap-1">
                  {portraits.find((o) => o.contact_id === p.contact_id) !== p && (
                    <button className={BUTTON} onClick={() => act(() => invoke("make_main_portrait", { id: p.id }))}>
                      {t("Use first")}
                    </button>
                  )}
                  <button className={BUTTON} onClick={() => act(() => invoke("remove_portrait", { id: p.id }))}>
                    {t("Remove")}
                  </button>
                </div>
              </figure>
            ))}
          </div>
          <div className="flex gap-2 items-center">
            <button className={BUTTON} onClick={add}>
              {t("Add a picture…")}
            </button>
            {base.contacts.length > 0 && (
              <select aria-label={t("Picture of")} value={of} onChange={(e) => setOf(e.target.value)} className={`${FIELD} w-auto`}>
                <option value="">{t("of {name}", { name: base.name })}</option>
                {base.contacts.map((c) => (
                  <option key={c.id} value={c.id}>
                    {t("of {name}", { name: c.name })}
                  </option>
                ))}
              </select>
            )}
          </div>
          <div className="grid grid-cols-2 sm:grid-cols-3 gap-2">
            {Object.entries(SHORT).map(([field, label]) => (
              <label key={field} className="text-xs text-cyber-text-dim">
                {t(label)}
                <input
                  aria-label={t(label)}
                  value={details[field as keyof Details]}
                  onChange={(e) => change(field, e.target.value)}
                  className={FIELD}
                />
              </label>
            ))}
          </div>
          {Object.entries(LONG).map(([field, label]) => (
            <label key={field} className="block text-xs text-cyber-text-dim">
              {t(label)}
              <textarea
                aria-label={t(label)}
                rows={3}
                value={details[field as keyof Details]}
                onChange={(e) => change(field, e.target.value)}
                className={FIELD}
              />
            </label>
          ))}
          <button className={BUTTON} disabled={!changed} onClick={saveDetails}>
            {t("Save Description")}
          </button>
        </div>
      )}
    </div>
  );
}
