import { AboutOwned } from "./BookText";
import type { DrugSheet, LedgerEvent } from "../store/types";
import OverdoseDue, { OverdoseAhead, type Due } from "./Overdose";
import { decimal, name, said, t } from "../lang";
import { useState } from "react";

const shown = (d: DrugSheet) => name(["drugs/drugs", "gear/gears"], d.name);

/** Drugs the character has, and which are working now. */
export default function DrugList({
  drugs,
  busy,
  apply,
  roll,
  hurt,
}: {
  drugs: DrugSheet[];
  busy: boolean;
  apply: (events: LedgerEvent[]) => void;
  /** In play: rolls and says the hits. */
  roll?: (dice: number, label: string) => number;
  hurt?: (kind: "physical" | "stun", boxes: number) => void;
}) {
  const [due, setDue] = useState<Due | null>(null);
  const take = (d: DrugSheet) => {
    apply([change(d, d.taken ? { quantity: d.quantity - 1, doses: d.doses + 1 } : { active: true })]);
    if (d.overdose) setDue({ name: shown(d), overdose: d.overdose });
  };
  const change = (d: DrugSheet, to: { active?: boolean; quantity?: number; doses?: number }): LedgerEvent => ({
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
      {due && roll && hurt && <OverdoseDue due={due} roll={roll} hurt={hurt} done={() => setDue(null)} />}
      {drugs.map((d) => (
        <div key={d.item_id} className="bg-cyber-surface border border-cyber-border rounded px-3 py-2 text-sm">
          <div className="flex items-center gap-2">
            <span className="flex-1 text-cyber-text">{shown(d)}{d.quantity !== 1 && ` ×${decimal(d.quantity)}`}<AboutOwned id={d.item_id} /></span>
            {d.taken && <span className="text-xs font-mono text-cyber-yellow">{d.doses > 1 ? t("{n} doses working now", { n: d.doses }) : t("working now")}</span>}
            {d.doses > 0 && d.quantity > 1 && (
              <button
                disabled={busy}
                onClick={() => take(d)}
                aria-label={t("Take another {name}", { name: shown(d) })}
                className="px-2 py-0.5 text-xs font-mono border border-cyber-border text-cyber-text-dim rounded hover:border-cyber-green disabled:opacity-50"
              >
                {t("Take another")}
              </button>
            )}
            <button
              disabled={busy}
              onClick={() => (d.taken ? end(d) : take(d))}
              aria-label={d.taken ? t("{name} wears off", { name: shown(d) }) : t("Take {name}", { name: shown(d) })}
              className="px-2 py-0.5 text-xs font-mono border border-cyber-green-dim text-cyber-green rounded hover:border-cyber-green disabled:opacity-50"
            >
              {d.taken ? t("Wears off") : t("Take")}
            </button>
          </div>
          <p className="mt-1 text-xs text-cyber-text-dim">{d.facts.map(said).join(" · ")}</p>
          {d.overdose && (!d.taken || d.quantity > 1) && <OverdoseAhead of={d.overdose} />}
        </div>
      ))}
    </div>
  );
}
