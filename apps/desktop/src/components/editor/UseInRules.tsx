import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { BOOK_RULES, type CustomData, type RuleSet } from "../../store/houseRules";
import { fmtErr } from "../../utils";
import { button } from "../sr6/ui";
import { t } from "../../lang";

/** Which of the player's house rules use a folder. */
export default function UseInRules({ folder }: { folder: CustomData }) {
  const { edition, data } = folder;
  const [sets, setSets] = useState<RuleSet[]>([]);
  const [error, setError] = useState("");

  const load = async () => setSets(await invoke<RuleSet[]>("list_rule_sets", { edition }));
  const run = async (work: () => Promise<void>) => {
    try {
      await work();
      await load();
      setError("");
    } catch (err) {
      setError(fmtErr(err));
    }
  };
  useEffect(() => void run(async () => {}), [edition]);

  const has = (set: RuleSet) => set.house.data.some((d) => d.id === data.id);
  const toggle = (set: RuleSet) =>
    run(async () => {
      const others = set.house.data.filter((d) => d.id !== data.id);
      const house = { ...set.house, data: has(set) ? others : [...others, data] };
      await invoke("save_rule_set", { set: { ...set, house } });
    });
  const make = () =>
    run(() => invoke("save_rule_set", { set: { name: data.name, edition, house: { ...BOOK_RULES, name: data.name, data: [data] } } }));

  return (
    <div>
      <p className="text-xs text-cyber-text-dim">{t("Characters use it when their house rules do:")}</p>
      <div className="flex flex-wrap items-center gap-3 my-1">
        {sets.map((set) => (
          <label key={set.name} className="flex items-center gap-1">
            <input type="checkbox" checked={has(set)} onChange={() => toggle(set)} />
            {set.name}
          </label>
        ))}
        {!sets.some((s) => s.name === data.name) && (
          <button className={button} onClick={make}>{t("New house rules with it")}</button>
        )}
      </div>
      {error && <p className="text-cyber-red">{error}</p>}
    </div>
  );
}
