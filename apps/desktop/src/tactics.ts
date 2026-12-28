// Maneuvers of a team. SR5: Run & Gun p. 98-102. SR6: Firing Squad p. 86-89. SR4 has no rules for them.
// What they do is kept with the surroundings, for some people only and until a turn or pass is over.
import type { Edition, Maneuver, OtherModifier, Shift, Surroundings } from "./store/types";

/** The place as it is for one of them: a character's id, or that of an opponent in the fight. */
export const forWhom = (now: Surroundings, id: string): Surroundings =>
  now.others.some((o) => o.who.length > 0) ? { ...now, others: now.others.filter((o) => o.who.length === 0 || o.who.includes(id)) } : now;

/** What isn't dice. The words for it are where it is shown. */
const RATINGS = ["ar", "dr", "dv", "initiative"];

export interface Outcome {
  hits: number;
  /** Somebody's glitch was a critical one. */
  critical: boolean;
  team: { id: string; glitch: boolean }[];
  enemies: string[];
  /** 0: the fight hasn't begun. */
  round: number;
  pass: number;
}

export interface Performed {
  works: boolean;
  /** SR6: the leader gives a point of Edge to somebody (p. 86). */
  edge: boolean;
  modifiers: OtherModifier[];
}

export function perform(edition: Edition, maneuver: Maneuver, { hits, critical, team, enemies, round: now, pass }: Outcome): Performed {
  const round = Math.max(1, now);
  const works = !critical && hits >= Math.max(1, maneuver.hits);
  const turn = { round, pass: 0 };
  const one = (who: string[], dice: number, tests: string, until: OtherModifier["until"], note = ""): OtherModifier => ({ what: maneuver.name, dice, tests, who, until, note });
  const amount = ({ by, per }: Shift) => (per > 0 ? by * Math.floor(hits / per) : by);
  const of = (who: string[], shifts: Shift[]) =>
    shifts.filter((s) => who.length > 0 && amount(s) !== 0).map((s) =>
      RATINGS.includes(s.on) ? one(who, 0, "", turn, `${s.on} ${amount(s)}`) : one(who, amount(s), s.on === "all" ? "" : s.on, turn));
  const modifiers = works ? [...of(team.map((t) => t.id), maneuver.team), ...of(enemies, maneuver.enemy)] : [];
  // One that changes no number still says what it does.
  if (works && modifiers.length === 0 && maneuver.note) modifiers.push(one(team.map((t) => t.id), 0, "", turn, maneuver.note));
  // Run & Gun p. 99: out of position, for as many dice as the maneuver would have given.
  const lost = works ? team.filter((t) => t.glitch) : team;
  const bonus = Math.max(0, ...maneuver.team.filter((s) => s.per === 0).map((s) => s.by));
  if (edition === "SR5" && bonus > 0 && lost.length > 0) {
    modifiers.push(one(lost.map((t) => t.id), -bonus, "defense", critical ? turn : { round, pass: Math.max(1, pass) }));
  }
  return { works, edge: edition === "SR6" && works && maneuver.hits > 0 && hits >= maneuver.hits + 2, modifiers };
}

/** What is over at this moment of the fight. null: it has ended. */
export function expire(all: OtherModifier[], fight: { round: number; pass: number } | null) {
  const over = ({ until }: OtherModifier) =>
    until !== null && (!fight || fight.round > until.round || (until.pass > 0 && fight.round === until.round && fight.pass > until.pass));
  return { left: all.filter((o) => !over(o)), gone: all.filter(over) };
}

/** Those that had ended with a turn that is taken back. */
export const restore = (all: OtherModifier[], gone: OtherModifier[]) => [...all, ...gone];
