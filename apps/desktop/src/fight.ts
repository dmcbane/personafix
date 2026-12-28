// The order of actions in a fight, as the game master runs it. SR4: 20th Anniversary p. 144-145.
// SR5: core p. 159-160. SR6: core p. 106-107. `Fight` is kept with the campaign.
import type { Fight, Fighter, Opponent, Squad } from "./store/types";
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
  physical_boxes: 10, stun_boxes: 0, physical: 0, stun: 0,
  rolled: null, acted: false, out: false, notes: "",
  squad: null, lieutenant: false, block: null, ic: null,
};

export const NO_FIGHT: Fight = { round: 0, pass: 1, fighters: [], squads: [], foes: [], host: null, chase: null };

/** Dice lost: one for so many boxes on each monitor. Grunts of SR6 lose one for each two (core p. 203). */
export const wounds = ({ physical, stun }: Pick<Now, "physical" | "stun">, step = 3) => Math.floor(physical / step) + Math.floor(stun / step);

/** The one monitor of a grunt. SR4A p. 280, SR5 p. 379, SR6 core p. 203. */
export const monitorOf = (edition: Edition, { body, willpower, rating, lieutenant }: { body: number; willpower: number; rating: number; lieutenant: boolean }) =>
  8 + Math.ceil(Math.max(body, willpower) / 2) + (edition === "SR6" && lieutenant ? rating : 0);

/** Whether a group gives up, by how many are out of the fight. SR4A p. 281, SR5 p. 380, SR6 core p. 204. */
export function flees(edition: Edition, { rating, size }: Squad, left: number): boolean {
  if (left === 0) return false;
  const lost = (size - left) / size;
  const steps: [number, number][] =
    edition === "SR4" ? [[0, 1 / 4], [2, 1 / 2], [4, 3 / 4]] : edition === "SR5" ? [[0, 0], [2, 1 / 4], [4, 1 / 2]] : [[0, 0], [4, 1 / 4], [7, 1 / 2]];
  const step = steps.find(([most]) => rating <= most);
  return !!step && lost > step[1];
}

/** null: the attribute isn't known. */
export function dicePool({ attributes }: Opponent, { attribute, rating }: Opponent["skills"][number]): number | null {
  const found = attributes.find((a) => a.code === attribute);
  return found ? found.value + rating : null;
}

/** What a stat block says about somebody in the fight. */
export function numbersOf(block: Opponent): Partial<Fighter> {
  const of = (code: string) => block.attributes.find((a) => a.code === code)?.value ?? 0;
  const { initiative, dice, boxes, lieutenant } = block;
  return { block, initiative, dice, lieutenant, physical_boxes: boxes, stun_boxes: 0, reaction: of("REA"), intuition: of("INT") };
}

/** So many opponents come into the fight. Those of the same kind and rating are one group. */
export function enlist(fight: Fight, block: Opponent, count: number, id: () => string): Fight {
  const name = block.category || block.name;
  // By the ratings of its members: Leadership can have raised that of the group.
  const same = (squad: string) => fight.fighters.some((f) => f.squad === squad && f.block?.rating === block.rating);
  const there = fight.squads.find((s) => s.name === name && same(s.id));
  const squad = there ?? { id: id(), name, rating: block.rating, size: 0, edge_spent: 0, edge_round: 0 };
  const grown = { ...squad, size: squad.size + count };
  const one: Fighter = { ...NEW_FIGHTER, ...numbersOf(block), name: block.name, squad: squad.id };
  const added = copies(one, count, fight.fighters, id).map((f) => ({ ...f, block: structuredClone(block) }));
  return {
    ...fight,
    fighters: [...fight.fighters, ...added],
    squads: there ? fight.squads.map((s) => (s === there ? grown : s)) : [...fight.squads, grown],
  };
}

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
  placed.sort(compare);
  // The lieutenant always goes before the own group (SR4A p. 281, SR5 p. 381).
  const mates = (a: (typeof placed)[number], b: (typeof placed)[number]) => a.fighter.squad !== null && a.fighter.squad === b.fighter.squad;
  const leads = (a: (typeof placed)[number], b: (typeof placed)[number]) =>
    edition !== "SR6" && mates(a, b) && a.fighter.lieutenant && !b.fighter.lieutenant && a.score === b.score;
  for (const lead of placed.filter((p) => p.fighter.lieutenant)) {
    const first = placed.findIndex((other) => leads(lead, other));
    if (first === -1 || first > placed.indexOf(lead)) continue;
    placed.splice(placed.indexOf(lead), 1);
    placed.splice(first, 0, lead);
  }
  // Those of a group act together.
  const ties = (a: (typeof placed)[number], b: (typeof placed)[number]) => a !== b && !mates(a, b) && compare(a, b) === 0;
  return placed.map((one) => ({ ...one, tied: placed.some((other) => ties(one, other)) }));
}

const change = (fight: Fight, to: (fighter: Fighter) => Partial<Fighter>): Fight =>
  ({ ...fight, fighters: fight.fighters.map((f) => ({ ...f, ...to(f) })) });

/** The next turn. In SR6 the order of the first one stands. */
export const nextRound = (edition: Edition, fight: Fight): Fight =>
  ({ ...change(fight, ({ rolled }) => ({ acted: false, rolled: edition === "SR6" ? rolled : null })), round: fight.round + 1, pass: 1 });

/** One more like this one, unhurt. */
export function another(fight: Fight, like: string, id: () => string): Fight {
  const found = fight.fighters.find((f) => f.id === like);
  if (!found) return fight;
  const fresh = { ...found, name: found.name.replace(/ \d+$/, ""), block: structuredClone(found.block), physical: 0, stun: 0, rolled: null, acted: false, out: false };
  return {
    ...fight,
    fighters: [...fight.fighters, ...copies(fresh, 1, fight.fighters, id)],
    squads: fight.squads.map((s) => (s.id === found.squad ? { ...s, size: s.size + 1 } : s)),
  };
}

/** Takes somebody away. Once the fight has begun, a group has lost them. */
export function without(fight: Fight, id: string): Fight {
  const gone = fight.fighters.find((f) => f.id === id);
  const fighters = fight.fighters.filter((f) => f.id !== id);
  const squads = fight.squads.map((s) => (s.id === gone?.squad && fight.round === 0 ? { ...s, size: s.size - 1 } : s));
  return { ...fight, fighters, squads: squads.filter((s) => fighters.some((f) => f.squad === s.id)) };
}

const attributeOf = (attributes: Opponent["attributes"], code: string) => attributes.find((a) => a.code === code)?.value ?? 0;
/** What the rules make of its attributes and rank. */
const ruleBoxes = (edition: Edition, block: Opponent) =>
  monitorOf(edition, { ...block, body: attributeOf(block.attributes, "BOD"), willpower: attributeOf(block.attributes, "WIL") });

/** Changes the rating, or whether it leads the others. The monitor follows as long as it is what the rules make of it. */
export function withRank(edition: Edition, block: Opponent, rank: Partial<Pick<Opponent, "rating" | "lieutenant">>): Opponent {
  const next = { ...block, ...rank };
  return { ...next, boxes: block.boxes === ruleBoxes(edition, block) ? ruleBoxes(edition, next) : block.boxes };
}

/** Changes an attribute, and with it the Initiative and the monitor as long as they are what it makes of them. */
export function withAttribute(edition: Edition, block: Opponent, code: string, value: number): Opponent {
  const known = block.attributes.some((a) => a.code === code);
  const changed = known ? block.attributes.map((a) => (a.code === code ? { code, natural: value, value } : a)) : [...block.attributes, { code, natural: value, value }];
  const attributes = changed.filter((a) => a.value > 0 || !["MAG", "RES"].includes(a.code));
  const initiative = (all: typeof attributes) => attributeOf(all, "REA") + attributeOf(all, "INT");
  return {
    ...block,
    attributes,
    initiative: block.initiative === initiative(block.attributes) ? initiative(attributes) : block.initiative,
    boxes: block.boxes === ruleBoxes(edition, block) ? ruleBoxes(edition, { ...block, attributes }) : block.boxes,
  };
}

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
  ({ ...change(fight, ({ rolled }) => ({ acted: false, rolled: fight.round === 0 ? rolled : null })), round: 1, pass: 1, host: fight.host && { ...fight.host, launched: 0 }, squads: fight.squads.map((s) => ({ ...s, edge_round: 0 })) });

/** Whose turn it is as it was `before`. Damage, notes and who takes part stay as they are now. */
export function takeBack(before: Fight, now: Fight): Fight {
  const then = new Map(before.fighters.map((f) => [f.id, f]));
  const turns = change(now, ({ id, acted, rolled }) => {
    const was = then.get(id);
    return was ? { acted: was.acted, rolled: was.rolled } : { acted, rolled };
  });
  return { ...turns, round: before.round, pass: before.pass };
}

/** Rolls for everybody who has no score yet. A group rolls once, but its lieutenant has a roll of their own. */
export function roll(edition: Edition, fight: Fight, nowOf: NowOf, dice: Throw): Fight {
  const thrown = (now: Now) =>
    edition === "SR4" ? dice(Math.max(0, now.initiative)).filter((d) => d >= 5).length : dice(now.dice).reduce((sum, d) => sum + d, 0);
  const groups = new Map<string, number>();
  // Those with other dice, such as an augmented specialist, roll for themselves.
  const group = (f: Fighter) => (f.squad === null || f.lieutenant ? null : `${f.squad} ${f.initiative} ${f.dice}`);
  for (const f of fight.fighters) {
    const key = group(f);
    if (key !== null && f.rolled !== null) groups.set(key, f.rolled);
  }
  const rolled = (f: Fighter) => {
    const key = group(f);
    if (key === null) return thrown(nowOf(f));
    // Wounds of one of them don't count for the others.
    const common = groups.get(key) ?? thrown({ ...nowOf(f), initiative: f.initiative });
    groups.set(key, common);
    return common;
  };
  return change(fight, (f) => (f.rolled === null && !f.out ? { rolled: rolled(f) } : {}));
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
