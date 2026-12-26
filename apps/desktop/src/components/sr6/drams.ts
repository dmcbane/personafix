import { t } from "../../lang";
import type { LedgerEvent, Sr6Magic } from "../../store/types";

/** Takes drams from what the character has. What is lacking isn't taken; `lacking` says so. */
export function spendReagents(magic: Sr6Magic, drams: number): LedgerEvent[] {
  const events: LedgerEvent[] = [];
  let left = drams;
  for (const r of magic.reagents) {
    const taken = Math.min(left, r.drams);
    if (taken <= 0) continue;
    left -= taken;
    events.push(
      taken === r.drams
        ? { ItemRemoved: { item_id: r.id, item_name: r.name, nuyen: 0, reason: "Used up" } }
        : { ItemChanged: { item_id: r.id, item_name: r.name, change: { quantity: r.drams - taken }, nuyen: 0, karma: 0 } },
    );
  }
  return events;
}

/** Those the character has. */
export const dramsOf = (magic: Sr6Magic) => magic.reagents.reduce((sum, r) => sum + r.drams, 0);

/** Why that many can't be spent, or "". */
export const lacking = (magic: Sr6Magic, wanted: number) =>
  wanted > dramsOf(magic) ? t("This takes {wanted} drams of reagents, and you have {there}.", { wanted, there: dramsOf(magic) }) : "";
