import type { Sr6Magic, Sr6Power, Sr6Ritual, Sr6Spell, Sustained } from "../../store/types";

const DURATIONS: Record<string, string> = { I: "instant", S: "sustained", L: "limited", P: "permanent" };

const some = (parts: (string | false | null)[]) => parts.filter(Boolean).join(" · ");
const ratings = (all: (number | null)[]) => all.map((r) => r ?? "—").join("/");

export const spellDetails = (s: Sr6Spell) =>
  some([
    s.category,
    s.pool !== null && `${s.pool} dice`,
    `drain ${s.drain}`,
    s.damage && `${s.damage} + net hits`,
    s.attack_ratings.length > 0 ? `AR ${ratings(s.attack_ratings)}` : s.attack_rating !== null && `AR ${s.attack_rating}`,
    s.range,
    DURATIONS[s.duration] ?? s.duration,
  ]);

export const ritualDetails = (r: Sr6Ritual) =>
  some(["Ritual", r.pool !== null && `${r.pool} dice`, `threshold ${r.threshold}`, `${r.reagents} reagents`, `drain of ${r.drain_dice} dice`]);

export const powerDetails = (p: Sr6Power) =>
  some([
    p.levels && `level ${p.level}`,
    p.activation,
    p.roll !== null && `${p.roll} dice`,
    p.initiative > 0 && `Initiative +${p.initiative}`,
    p.drain > 0 && `drain ${p.drain}`,
  ]);

/** The focus that keeps a spell up, if it can. */
export const canSustain = (magic: Sr6Magic, category: string, drain: number) =>
  magic.foci.filter((f) => f.active && f.sustains === category && f.force >= drain);

/** Dice that the spells kept up take from every action (p. 132). */
export function sustainPenalty(magic: Sr6Magic | null, sustained: Sustained[]): number {
  if (!magic) return 0;
  const busy = new Set<string>();
  const own = sustained.filter((s) => {
    const kept = !busy.has(s.focus) && canSustain(magic, s.category, s.drain).some((f) => f.id === s.focus);
    if (kept) busy.add(s.focus);
    return !kept;
  });
  const easy = own.filter((s) => s.drain <= magic.sustains_drain).length;
  return -2 * (own.length - Math.min(easy, magic.sustains));
}

/** Everything magical for a sheet: titles, each with names and details. */
export function magicLines(magic: Sr6Magic | null): [string, [string, string][]][] {
  if (!magic) return [];
  const { mentor, astral } = magic;
  const own: [string, string][] = [];
  if (magic.tradition) own.push([magic.tradition, `${magic.drain} dice against drain`]);
  if (mentor) own.push([mentor.name, [...mentor.advantages, mentor.drawback].join(" · ")]);
  if (magic.grade > 0) {
    const dice = [magic.grade_drain > 0 && `+${magic.grade_drain} dice against drain with a Minor Action`, magic.grade_shield > 0 && `+${magic.grade_shield} dice to boost defense`];
    own.push(["Initiation", some([`grade ${magic.grade}`, ...dice])]);
  }
  const all: [string, [string, string][]][] = [
    ["Magic", own],
    ["Spells", magic.spells.map((s) => [s.name, spellDetails(s)])],
    ["Rituals", magic.rituals.map((r) => [r.name, ritualDetails(r)])],
    ["Adept Powers", magic.powers.map((p) => [p.name, some([powerDetails(p), p.cost > 0 && `${(p.cost / 100).toFixed(2)} PP`])])],
    ["Foci", magic.foci.map((f) => [f.name, some([f.bonded ? "bonded" : "not bonded", f.bonded && !f.active && "off"])])],
    ["Magical Tests", magic.rolls.map((r) => [r.name, `${r.pool} dice`])],
    ["Spirits", magic.spirits.map((s) => [`${s.name}, Force ${s.force}`, `${s.services} services`])],
    ["Preparations", magic.preparations.map((p) => [p.name, `${p.trigger} · Potency ${p.potency}`])],
  ];
  if (astral) {
    const { projection } = astral;
    all.push(["Astral Plane", [
      ["Initiative", projection ? `${projection.initiative} + ${projection.initiative_dice}D6` : "can't leave the body"],
      ["Defense Rating", `${astral.defense_rating}`],
      ["Reading auras", `${astral.assensing} dice`],
    ]]);
  }
  return all.filter(([, lines]) => lines.length > 0);
}
