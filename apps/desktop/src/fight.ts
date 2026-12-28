// The order of actions in a fight, as the game master runs it. SR4: 20th Anniversary p. 144-145.
// SR5: core p. 159-160. SR6: core p. 106-107. `Fight` is kept with the campaign.
import type { Fight, Fighter } from "./store/types";
import type { Throw } from "./dice";

type Edition = "SR4" | "SR5" | "SR6";

/** What counts at this moment, with wounds. For characters of the campaign it comes from their sheet. */
export interface Now {
  initiative: number;
  /** Initiative Dice, or passes in SR4. */
  dice: number;
  edge: number;
  reaction: number;
  intuition: number;
  physical: number;
  stun: number;
  physical_boxes: number;
  /** 0: there is only one monitor. */
  stun_boxes: number;
}
export type NowOf = (fighter: Fighter) => Now;

export const NEW_FIGHTER: Fighter = {
  id: "", name: "", against: true, character: null, hub: null, place: "",
  initiative: 0, dice: 1, edge: 0, reaction: 0, intuition: 0,
  physical_boxes: 10, stun_boxes: 10, physical: 0, stun: 0,
  rolled: null, acted: false, out: false, notes: "",
};

/** Dice lost by someone with ordinary monitors: one for each three boxes on each. */
export const wounds = ({ physical, stun }: Pick<Now, "physical" | "stun">) => Math.floor(physical / 3) + Math.floor(stun / 3);

export const isDown = (now: Now) =>
  now.physical >= now.physical_boxes || (now.stun_boxes > 0 && now.stun >= now.stun_boxes);

/** What the passes before have taken. */
const taken = (edition: Edition, pass: number) => (edition === "SR5" ? (pass - 1) * 10 : 0);

/** null: not rolled yet. */
export const scoreOf = (edition: Edition, fighter: Fighter, now: Now, pass: number): number | null =>
  fighter.rolled === null ? null : now.initiative + fighter.rolled - taken(edition, pass);

function acts(edition: Edition, fighter: Fighter, now: Now, pass: number): boolean {
  if (fighter.out || isDown(now)) return false;
  const score = scoreOf(edition, fighter, now, pass);
  if (score === null) return false;
  return edition === "SR4" ? pass <= now.dice : edition === "SR5" ? score > 0 : pass === 1;
}

export interface Placed {
  fighter: Fighter;
  now: Now;
  score: number;
  /** Nothing breaks the tie with another: toss a coin, or both act at once. */
  tied: boolean;
}

/** Everybody who acts in this pass, the first one first. */
export function order(edition: Edition, { fighters, pass }: Fight, nowOf: NowOf): Placed[] {
  const all = fighters.map((fighter) => ({ fighter, now: nowOf(fighter) })).filter(({ fighter, now }) => acts(edition, fighter, now, pass));
  const placed = all.map((one) => ({ ...one, score: scoreOf(edition, one.fighter, one.now, pass) ?? 0 }));
  const ranks = ({ score, now }: (typeof placed)[number]) =>
    [score, now.edge, ...(edition === "SR4" ? [now.initiative, now.reaction] : [now.reaction, now.intuition])];
  const compare = (a: (typeof placed)[number], b: (typeof placed)[number]) => {
    const theirs = ranks(b);
    return ranks(a).map((rank, i) => theirs[i] - rank).find((by) => by !== 0) ?? 0;
  };
  return placed.sort(compare).map((one) => ({ ...one, tied: placed.some((other) => other !== one && compare(one, other) === 0) }));
}

const change = (fight: Fight, to: (fighter: Fighter) => Partial<Fighter>): Fight =>
  ({ ...fight, fighters: fight.fighters.map((f) => ({ ...f, ...to(f) })) });

/** The next turn. In SR6 the order of the first one stands. */
export const nextRound = (edition: Edition, fight: Fight): Fight =>
  ({ ...change(fight, ({ rolled }) => ({ acted: false, rolled: edition === "SR6" ? rolled : null })), round: fight.round + 1, pass: 1 });

/** If everybody has acted, the next pass, or a new turn. */
export function goOn(edition: Edition, fight: Fight, nowOf: NowOf): Fight {
  if (order(edition, fight, nowOf).some((o) => !o.fighter.acted)) return fight;
  const next = { ...change(fight, () => ({ acted: false })), pass: fight.pass + 1 };
  return order(edition, next, nowOf).length > 0 ? next : nextRound(edition, fight);
}

/** Someone has acted. */
export const done = (edition: Edition, fight: Fight, id: string, nowOf: NowOf): Fight =>
  goOn(edition, change(fight, (f) => (f.id === id ? { acted: true } : {})), nowOf);

/** Begins, with what was said before; or begins anew. */
export const start = (fight: Fight): Fight =>
  ({ ...change(fight, ({ rolled }) => ({ acted: false, rolled: fight.round === 0 ? rolled : null })), round: 1, pass: 1 });

/** Whose turn it is as it was `before`. Damage, notes and who takes part stay as they are now. */
export function takeBack(before: Fight, now: Fight): Fight {
  const then = new Map(before.fighters.map((f) => [f.id, f]));
  const turns = change(now, ({ id, acted, rolled }) => {
    const was = then.get(id);
    return was ? { acted: was.acted, rolled: was.rolled } : { acted, rolled };
  });
  return { ...turns, round: before.round, pass: before.pass };
}

/** Rolls for everybody who has no score yet. */
export function roll(edition: Edition, fight: Fight, nowOf: NowOf, dice: Throw): Fight {
  const thrown = (now: Now) =>
    edition === "SR4" ? dice(Math.max(0, now.initiative)).filter((d) => d >= 5).length : dice(now.dice).reduce((sum, d) => sum + d, 0);
  return change(fight, (f) => (f.rolled === null && !f.out ? { rolled: thrown(nowOf(f)) } : {}));
}

/** The score that a player says, as it is in this pass. */
export const typed = (edition: Edition, fight: Fight, id: string, score: number, nowOf: NowOf): Fight =>
  change(fight, (f) => (f.id === id ? { rolled: score - nowOf(f).initiative + taken(edition, fight.pass) } : {}));

/** So many like this one. They are numbered, on from those who are there. */
export function copies(one: Fighter, count: number, there: Fighter[], id: () => string): Fighter[] {
  const numbers = there.map((f) => (f.name === one.name ? 1 : f.name.startsWith(`${one.name} `) ? Number(f.name.slice(one.name.length + 1)) : 0));
  const last = Math.max(0, ...numbers.filter((n) => Number.isInteger(n)));
  const plain = count === 1 && last === 0;
  return Array.from({ length: count }, (_, i) => ({ ...one, id: id(), name: plain ? one.name : `${one.name} ${last + i + 1}` }));
}
