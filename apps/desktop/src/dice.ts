// How dice are rolled and counted, and what a point of Edge does to that in SR4 and SR5.
// Pages are those of the SR4 20th Anniversary rulebook (SR4) and of the SR5 core rulebook.

export interface RollResult {
  dice: number[];
  hits: number;
  ones: number;
  isGlitch: boolean;
  isCriticalGlitch: boolean;
  label: string;
  /** Rolled again for sixes, on top of the dice. */
  again?: number[];
  /** A point of Edge was used on it, and there can't be a second one. */
  edged?: boolean;
  /** SR6: the first of the dice is a wild one. */
  wild?: boolean;
  /** The dice are added up instead of counting hits. */
  sum?: boolean;
}

/** What makes glitches worse for a character. */
export interface Glitches {
  /** Twos count as ones, but not for critical glitches. */
  twos: boolean;
  /** Every glitch is critical and has no hits. */
  critical: boolean;
  /** Half the dice are enough (SR4 p. 62). SR5 (p. 45) and SR6 (p. 35) want more than half. */
  half?: boolean;
}

export const PLAIN: Glitches = { twos: false, critical: false };

/** Throws so many dice. Tests bring their own. */
export type Throw = (count: number) => number[];

export const thrown: Throw = (count) => Array.from({ length: Math.max(0, count) }, () => Math.floor(Math.random() * 6) + 1);

const hitsOf = (dice: number[]) => dice.filter((d) => d >= 5).length;

/** Sixes are rolled again, and again if they are sixes then (SR4 p. 62, SR5 p. 56). */
function sixes(dice: number[], roll: Throw): number[] {
  const all: number[] = [];
  let next = dice;
  while (next.includes(6)) {
    next = roll(next.filter((d) => d === 6).length);
    all.push(...next);
  }
  return all;
}

/** Counts dice that lie on the table. What was rolled again only adds hits. */
function counted(dice: number[], again: number[], label: string, { twos, critical, half }: Glitches): RollResult {
  const ones = dice.filter((d) => d === 1).length;
  const enough = (n: number) => dice.length > 0 && (half ? n >= dice.length / 2 : n > dice.length / 2);
  const isGlitch = enough(ones + (twos ? dice.filter((d) => d === 2).length : 0));
  const hits = critical && isGlitch ? 0 : hitsOf(dice) + hitsOf(again);
  const isCriticalGlitch = critical ? isGlitch : enough(ones) && hits === 0;
  return { dice, hits, ones, isGlitch, isCriticalGlitch, label, ...(again.length > 0 && { again }) };
}

/** `wild`: one of the dice is a wild one (SR6 p. 48). It counts three hits, but a one on it cancels all fives. */
export function rollPool(count: number, label: string, glitches: Glitches = PLAIN, roll: Throw = thrown, wild = false): RollResult {
  const dice = roll(Math.max(0, count));
  const plain = counted(dice, [], label, glitches);
  if (!wild || dice.length === 0) return plain;
  const [first, ...others] = dice;
  const hits = first === 1 ? others.filter((d) => d === 6).length : hitsOf(others) + (first >= 5 ? 3 : 0);
  // A glitch without hits is a critical one, and the hits aren't those of plain dice.
  const more = Math.floor(dice.length / 2) + 1;
  const critical = glitches.critical ? plain.isGlitch : plain.ones >= more && hits === 0;
  return { ...plain, hits: glitches.critical && plain.isGlitch ? 0 : hits, isCriticalGlitch: critical, wild: true };
}

/** The dice of each of several attacks at once (SR6 p. 111). `kinds`: with two kinds of attack, of which this is one.
 *  `twice`: with Anticipation (p. 47) there are twice as many to share. */
export function split(pool: number, targets: number, kinds = false, twice = false): number[] {
  const all = Math.floor((Math.max(0, pool) * (twice ? 2 : 1)) / (kinds ? 2 : 1));
  return Array.from({ length: targets }, (_, i) => Math.floor(all / targets) + (i < all % targets ? 1 : 0));
}

/** Dice that are added up, as for Initiative. They have no hits and no glitches. */
export function rollSum(count: number, label: string, roll: Throw = thrown): RollResult {
  const dice = roll(count);
  return { ...counted(dice, [], label, PLAIN), hits: dice.reduce((sum, d) => sum + d, 0), isGlitch: false, isCriticalGlitch: false, sum: true };
}

/** Edge that was declared before the roll: its rating in dice, and sixes go on (SR4 p. 74, SR5 p. 56).
 *  What takes dice counts against those of Edge too, if the pool is given as less than nothing. In SR4 nothing but Edge dice is rolled if there were none, and sixes don't go on: a Long Shot (p. 61). */
export function pushBefore(pool: number, edge: number, label: string, glitches: Glitches, longShots: boolean, roll: Throw = thrown): RollResult {
  const dice = roll(longShots ? Math.max(0, pool) + edge : Math.max(0, pool + edge));
  const again = longShots && pool <= 0 ? [] : sixes(dice, roll);
  return { ...counted(dice, again, label, glitches), edged: true };
}

/** The same after the roll. Only sixes of the new dice go on. */
export function pushAfter(r: RollResult, edge: number, glitches: Glitches, roll: Throw = thrown): RollResult {
  const more = roll(edge);
  return { ...counted([...r.dice, ...more], sixes(more, roll), r.label, glitches), edged: true };
}

/** Every die that isn't a hit once more (SR4 p. 74, SR5 p. 56). In SR5 a glitch stays what it is. */
export function secondChance(r: RollResult, glitches: Glitches, glitchStays: boolean, roll: Throw = thrown): RollResult {
  const kept = r.dice.filter((d) => d >= 5);
  const now = counted([...kept, ...roll(r.dice.length - kept.length)], [], r.label, glitches);
  return {
    ...now,
    isGlitch: now.isGlitch || (glitchStays && r.isGlitch),
    isCriticalGlitch: now.isCriticalGlitch || (glitchStays && r.isCriticalGlitch),
    edged: true,
  };
}

/** A glitch does nothing, and a critical one is only a glitch (SR4 p. 62 and 74, SR5 p. 56). */
export const closeCall = (r: RollResult): RollResult => ({ ...r, isGlitch: r.isCriticalGlitch, isCriticalGlitch: false, edged: true });
