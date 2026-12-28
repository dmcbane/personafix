import { anything, t } from "../../lang";
import type { ComputedCharacter, Condition, Sr6EdgeUse } from "../../store/types";
import { edgeNow, gained, MOST_EDGE, withEdge } from "./edgeGain";
import { inStates } from "./states";

export { edgeNow, withEdge };

/** What one use of Edge costs this character. Techniques can make some cheaper, and a few cost nothing
 *  then (Firing Squad p. 103-106); others never do (core p. 46). */
export function edgeCost(saved: ComputedCharacter, use: Sr6EdgeUse): number {
  const cheaper = (saved.sr6?.cheaper_edge ?? []).find((c) => c.id === use.id);
  if (!cheaper) return use.cost;
  return cheaper.free ? 0 : Math.max(1, use.cost - cheaper.less);
}

/** What keeps Edge from being gained or spent on anything now, or "". It can still be burned. */
export function edgeForbidden(saved: ComputedCharacter): string {
  const all = inStates(saved).filter((s) => s.no_edge && s.only.length === 0 && s.except.length === 0);
  return all.length > 0 ? t("No Edge can be gained or spent: {why}", { why: all.map((s) => anything(s.label)).join(", ") }) : "";
}

/** Why no Edge can be gained now, or "". What is too much can go into the team's bank. */
export function noMoreEdge(saved: ComputedCharacter): string {
  const { condition: c, computed_attributes: { edge } } = saved;
  const { most, per_test: perTest, bank } = saved.sr6!.edge;
  if (edgeForbidden(saved)) return edgeForbidden(saved);
  if (bank) return "";
  if (edgeNow(edge, c) >= MOST_EDGE) return t("No one has more than {most}.", { most: MOST_EDGE });
  if ((c.edge_round ?? 0) < most) return "";
  return perTest ? t("No more than {most} for one test.", { most }) : t("No more than {most} in one round.", { most });
}

/** So many points gained, as far as that can be. */
export function gainEdge(saved: ComputedCharacter, points = 1): Partial<Condition> {
  if (points < 1 || noMoreEdge(saved)) return {};
  return gained(saved.computed_attributes.edge, saved.condition, saved.sr6!.edge, points);
}
