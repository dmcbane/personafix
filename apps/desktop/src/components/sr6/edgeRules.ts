import type { Condition } from "../../store/types";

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

/** Why no Edge can be gained now, or "". */
export function noMoreEdge(attribute: number, c: Condition): string {
  if (edgeNow(attribute, c) >= MOST_EDGE) return `No one has more than ${MOST_EDGE}.`;
  if ((c.edge_round ?? 0) >= MOST_A_ROUND) return `No more than ${MOST_A_ROUND} in one round.`;
  return "";
}

/** So many points gained, as far as that can be. */
export function gainEdge(attribute: number, c: Condition, points = 1): Partial<Condition> {
  if (points < 1 || noMoreEdge(attribute, c)) return {};
  const one = { ...withEdge(attribute, edgeNow(attribute, c) + 1), edge_round: (c.edge_round ?? 0) + 1 };
  return { ...one, ...gainEdge(attribute, { ...c, ...one }, points - 1) };
}
