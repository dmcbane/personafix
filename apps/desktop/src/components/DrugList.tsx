import { AboutOwned } from "./BookText";
import type { DrugSheet, LedgerEvent } from "../store/types";
import { name, said, t } from "../lang";

const shown = (d: DrugSheet) => name(["drugs/drugs", "gear/gears"], d.name);

/** Drugs the character has, and which are working now. */
export default function DrugList({
  drugs,
  busy,
  apply,
}: {
  drugs: DrugSheet[];
  busy: boolean;
  apply: (events: LedgerEvent[]) => void;
}) {
  const change = (d: DrugSheet, to: { active: boolean; quantity?: number }): LedgerEvent => ({
    ItemChanged: { item_id: d.item_id, item_name: d.name, change: to, nuyen: 0, karma: 0 },
  });
  // The dose is gone once it wears off.
  const end = (d: DrugSheet) =>
    apply([
      d.quantity > 1
        ? change(d, { active: false, quantity: d.quantity - 1 })
        : { ItemRemoved: { item_id: d.item_id, item_name: d.name, nuyen: 0, reason: "Used up" } },
    ]);
  return (
    <div className="space-y-2">
      {drugs.map((d) => (
        <div key={d.item_id} className="bg-cyber-surface border border-cyber-border rounded px-3 py-2 text-sm">
          <div className="flex items-center gap-2">
            <span className="flex-1 text-cyber-text">{shown(d)}<AboutOwned id={d.item_id} /></span>
            {d.taken && <span className="text-xs font-mono text-cyber-yellow">{t("working now")}</span>}
            <button
              disabled={busy}
              onClick={() => (d.taken ? end(d) : apply([change(d, { active: true })]))}
              aria-label={d.taken ? t("{name} wears off", { name: shown(d) }) : t("Take {name}", { name: shown(d) })}
              className="px-2 py-0.5 text-xs font-mono border border-cyber-green-dim text-cyber-green rounded hover:border-cyber-green disabled:opacity-50"
            >
              {d.taken ? t("Wears off") : t("Take")}
            </button>
          </div>
          <p className="mt-1 text-xs text-cyber-text-dim">{d.facts.map(said).join(" · ")}</p>
        </div>
      ))}
    </div>
  );
}
