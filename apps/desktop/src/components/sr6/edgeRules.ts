import type { ComputedCharacter, Condition } from "../../store/types";
import { inStates } from "./states";

/** The most Edge there can be, and how much can be gained in a combat round (p. 45). */
export const MOST_EDGE = 7;
export const MOST_A_ROUND = 2;

export const edgeNow = (attribute: number, c: Condition) =>
  Math.max(0, attribute - c.edge_spent + (c.edge_gained ?? 0));

/** What has to change to have this much Edge. */
export const withEdge = (attribute: number, now: number): Partial<Condition> => ({
  edge_spent: Math.max(0, attribute - now),
  edge_gained: Math.max(0, now - attribute),
});

/** What keeps Edge from being gained or spent on anything now, or "". It can still be burned. */
export function edgeForbidden(saved: ComputedCharacter): string {
  const all = inStates(saved).filter((s) => s.no_edge && s.only.length === 0 && s.except.length === 0);
  return all.length > 0 ? `No Edge can be gained or spent: ${all.map((s) => s.label).join(", ")}` : "";
}

/** Why no Edge can be gained now, or "". */
export function noMoreEdge(saved: ComputedCharacter): string {
  const { condition: c, computed_attributes: { edge } } = saved;
  if (edgeForbidden(saved)) return edgeForbidden(saved);
  if (edgeNow(edge, c) >= MOST_EDGE) return `No one has more than ${MOST_EDGE}.`;
  if ((c.edge_round ?? 0) >= MOST_A_ROUND) return `No more than ${MOST_A_ROUND} in one round.`;
  return "";
}

/** So many points gained, as far as that can be. */
export function gainEdge(saved: ComputedCharacter, points = 1): Partial<Condition> {
  if (points < 1 || noMoreEdge(saved)) return {};
  const { condition, computed_attributes: { edge } } = saved;
  const one = { ...withEdge(edge, edgeNow(edge, condition) + 1), edge_round: (condition.edge_round ?? 0) + 1 };
  return { ...one, ...gainEdge({ ...saved, condition: { ...condition, ...one } }, points - 1) };
}
