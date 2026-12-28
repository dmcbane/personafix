/** How Edge comes in SR6 (core p. 45), and at a table with optional rules (Companion p. 143). */

/** The most that anyone can have. */
export const MOST_EDGE = 7;

export interface EdgeLimits {
  /** What can be gained in a round, or for a test. */
  most: number;
  bank: boolean;
}

export interface EdgeState {
  edge_spent: number;
  edge_gained?: number;
  edge_round?: number;
  edge_bank?: number;
}

export const edgeNow = (attribute: number, c: EdgeState) =>
  Math.max(0, attribute - c.edge_spent + (c.edge_gained ?? 0));

/** What has to change to have this much Edge. */
export const withEdge = (attribute: number, now: number) => ({
  edge_spent: Math.max(0, attribute - now),
  edge_gained: Math.max(0, now - attribute),
});

/** So many points gained, as far as that can be. What is too much goes into the bank, if there is one. */
export function gained(attribute: number, c: EdgeState, limits: EdgeLimits, points: number) {
  const edge = edgeNow(attribute, c);
  const round = c.edge_round ?? 0;
  const own = Math.max(0, Math.min(points, MOST_EDGE - edge, limits.most - round));
  const banked = limits.bank ? points - own : 0;
  return {
    ...(own > 0 && { ...withEdge(attribute, edge + own), edge_round: round + own }),
    ...(banked > 0 && { edge_bank: (c.edge_bank ?? 0) + banked }),
  };
}
