import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Edition, HouseRules } from "../../store/types";
import { BOOK_RULES, same, type RuleSet, type Start } from "../../store/houseRules";
import { fmtErr } from "../../utils";
import { button } from "../sr6/ui";
import ChangedRules from "./ChangedRules";
import DataNotes from "./DataNotes";
import HouseRulesEditor from "./HouseRulesEditor";
import { t } from "../../lang";

const is = (a: HouseRules | null, b: HouseRules | null) => (a && b ? same(a, b) : a === b);

/** Chooses the house rules for a new character, and keeps the named sets. */
export default function HouseRulesPicker({ edition, house, usual, method, start, onStart, onChange }: {
  edition: Edition;
  /** null: what the build method says. */
  house: HouseRules | null;
  /** The build method's books and custom data. */
  usual: HouseRules;
  /** The name of the build method chosen now. */
  method: string | null;
  /** What the campaign has kept. */
  start: Start;
  onStart: (start: Start) => void;
  onChange: (house: HouseRules | null) => void;
}) {
  const [sets, setSets] = useState<RuleSet[]>([]);
  const campaign = start.house;
  /** In the editor. null: it is closed. */
  const [editing, setEditing] = useState<HouseRules | null>(null);
  const [error, setError] = useState("");

  const load = useCallback(async () => {
    try {
      setSets(await invoke<RuleSet[]>("list_rule_sets", { edition }));
      setError("");
    } catch (err) {
      setError(fmtErr(err));
    }
  }, [edition]);
  useEffect(() => void load(), [load]);

  const options: { label: string; house: HouseRules | null }[] = [
    { label: t("As the build method has them"), house: null },
    { label: t("The rulebook's own rules, with every book"), house: BOOK_RULES },
    ...sets.map((s) => ({ label: s.name, house: s.house })),
  ];
  // A campaign keeps its own copy, which can differ from the set by now.
  for (const own of [campaign, house]) {
    if (own && !options.some((o) => is(o.house, own))) options.push({ label: t("{name} (as this campaign has it)", { name: own.name }), house: own });
  }
  const at = options.findIndex((o) => is(o.house, house));
  const isSet = house && sets.some((s) => same(s.house, house));

  const save = async (next: HouseRules) => {
    await invoke("save_rule_set", { set: { name: next.name, edition, house: next } });
    onChange(next);
    setEditing(null);
    await load();
  };
  const remove = async () => {
    if (!house) return;
    try {
      await invoke("delete_rule_set", { edition, name: house.name });
      onChange(null);
      setEditing(null);
      await load();
    } catch (err) {
      setError(fmtErr(err));
    }
  };
  const keep = async () => {
    try {
      const next = { house, method };
      await invoke("set_campaign_start", { start: next });
      onStart(next);
      setError("");
    } catch (err) {
      setError(fmtErr(err));
    }
  };

  return (
    <div>
      <label className="text-xs text-cyber-text-dim block mb-1 font-mono">{t("House rules")}</label>
      <select
        aria-label={t("House rules")}
        value={at}
        onChange={(e) => onChange(options[Number(e.target.value)].house)}
        className="w-full bg-cyber-card border border-cyber-border rounded px-3 py-2 text-sm"
      >
        {options.map((o, i) => <option key={i} value={i}>{o.label}</option>)}
      </select>
      <div className="flex flex-wrap items-center gap-2 mt-2">
        <button className={button} onClick={() => setEditing(BOOK_RULES)}>{t("New rules…")}</button>
        {isSet && <button className={button} onClick={() => setEditing(house)}>{t("Edit rules…")}</button>}
        {is(campaign, house) && start.method === method
          ? <span className="text-xs text-cyber-text-dim">{t("New characters of this campaign start with this build method and these rules.")}</span>
          : <button className={button} onClick={keep}>{t("Use for this campaign")}</button>}
      </div>
      {!house && usual.books && (
        <p className="text-xs text-cyber-text-dim mt-2">
          {t("Books in use: {books}", { books: usual.books.length > 6 ? usual.books.length : usual.books.join(", ") })}
        </p>
      )}
      <ChangedRules edition={edition} rules={(house ?? usual).rules} />
      <DataNotes edition={edition} house={house ?? usual} />
      {error && <p className="text-xs text-cyber-red mt-1">{error}</p>}
      {editing && (
        <HouseRulesEditor
          edition={edition}
          start={editing}
          save={save}
          saveLabel={t("Save rules")}
          note={t("Characters keep a copy. Changing these rules later doesn't change the characters made with them.")}
          more={isSet && editing === house && <button className={button} onClick={remove}>{t("Delete")}</button>}
          onClose={() => setEditing(null)}
        />
      )}
    </div>
  );
}
