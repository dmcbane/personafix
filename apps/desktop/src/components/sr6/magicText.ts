import { anything, codes, k, name, num, said, t, tIn } from "../../lang";
import { initiativeText } from "./ui";
import type { Sr6Magic, Sr6Power, Sr6Ritual, Sr6Spell, Sustained } from "../../store/types";

const DURATIONS: Record<string, string> = { I: k("instant"), S: k("sustained"), L: k("limited"), P: k("permanent") };

/** Kinds of spells, which every edition calls the same. */
const CATEGORIES = [k("Combat"), k("Detection"), k("Health"), k("Illusion"), k("Manipulation"), k("Rituals")];
export const spellKindShown = (category: string) => (CATEGORIES.includes(category) ? t(category) : name("spells/categories", category));

/** What sets a preparation off, for showing. */
export const triggerShown = (trigger: string) =>
  trigger === "Command" ? t("Command") : trigger === "Contact" ? tIn("trigger", "Contact") : trigger === "Time" ? t("Time") : trigger;

export const SPELL = "spells/spells";
export const FOCUS = "gear/gears";
export const SPIRITS = "traditions/spirits";

/** An adept power can have what it is for behind its name. */
export const powerShown = (power: string) => name("powers/powers", power);

const some = (parts: (string | false | null)[]) => parts.filter(Boolean).join(" · ");
const ratings = (all: (number | null)[]) => all.map((r) => r ?? "—").join("/");

export const spellDetails = (s: Sr6Spell) =>
  some([
    spellKindShown(s.category),
    s.pool !== null && t("{dice} dice", { dice: s.pool }),
    t("drain {drain}", { drain: s.drain }),
    s.damage && t("{damage} + net hits", { damage: codes("damage", s.damage) }),
    s.attack_ratings.length > 0 ? `${tIn("attack rating", "AR")} ${ratings(s.attack_ratings)}` : s.attack_rating !== null && `${tIn("attack rating", "AR")} ${s.attack_rating}`,
    anything(s.range),
    t(DURATIONS[s.duration] ?? s.duration),
  ]);

export const ritualDetails = (r: Sr6Ritual) =>
  some([
    t("Ritual"),
    r.pool !== null && t("{dice} dice", { dice: r.pool }),
    t("threshold {threshold}", { threshold: r.threshold }),
    t("{n} reagents", { n: r.reagents }),
    t("drain of {dice} dice", { dice: r.drain_dice }),
  ]);

export const powerDetails = (p: Sr6Power) =>
  some([
    p.levels && t("level {n}", { n: p.level }),
    p.activation && anything(p.activation),
    p.roll !== null && t("{dice} dice", { dice: p.roll }),
    p.initiative > 0 && t("Initiative +{n}", { n: p.initiative }),
    p.drain > 0 && t("drain {drain}", { drain: p.drain }),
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
  return -magic.sustain_penalty * (own.length - Math.min(easy, magic.sustains));
}

/** Everything magical for a sheet: titles, each with names and details, all of it as it is shown. */
export function magicLines(magic: Sr6Magic | null): [string, [string, string][]][] {
  if (!magic) return [];
  const { mentor, astral } = magic;
  const own: [string, string][] = [];
  if (magic.tradition) own.push([name("traditions/traditions", magic.tradition), t("{drain} dice against drain", { drain: magic.drain ?? 0 })]);
  if (mentor) own.push([name("mentors/mentors", mentor.name), [...mentor.advantages.map(said), mentor.drawback].join(" · ")]);
  if (magic.grade > 0) {
    const dice = [magic.grade_drain > 0 && t("+{n} dice against drain with a Minor Action", { n: magic.grade_drain }), magic.grade_shield > 0 && t("+{n} dice to boost defense", { n: magic.grade_shield })];
    own.push([t("Initiation"), some([t("grade {grade}", { grade: magic.grade }), ...dice])]);
  }
  const all: [string, [string, string][]][] = [
    [t("Magic"), own],
    [t("Spells"), magic.spells.map((s) => [name(SPELL, s.name), spellDetails(s)])],
    [t("Rituals"), magic.rituals.map((r) => [name(SPELL, r.name), ritualDetails(r)])],
    [t("Adept Powers"), magic.powers.map((p) => [powerShown(p.name), some([powerDetails(p), p.cost > 0 && t("{cost} PP", { cost: num(p.cost / 100, 2) })])])],
    [t("Foci"), magic.foci.map((f) => [name(FOCUS, f.name), some([f.bonded ? t("bonded") : t("not bonded"), f.bonded && !f.active && t("off")])])],
    [t("Magical Tests"), magic.rolls.map((r) => [anything(r.name), t("{dice} dice", { dice: r.pool })])],
    [t("Spirits"), magic.spirits.map((s) => [t("{name}, Force {force}", { name: name(SPIRITS, s.name), force: s.force }), t("{n} services", { n: s.services })])],
    [t("Preparations"), magic.preparations.map((p) => [name(SPELL, p.name), `${triggerShown(p.trigger)} · ${t("Potency {n}", { n: p.potency })}`])],
  ];
  if (astral) {
    const { projection } = astral;
    all.push([t("Astral Plane"), [
      [t("Initiative"), projection ? initiativeText(projection.initiative, projection.initiative_dice) : t("can't leave the body")],
      [t("Defense Rating"), `${astral.defense_rating}`],
      [t("Reading auras"), t("{dice} dice", { dice: astral.assensing })],
    ]]);
  }
  return all.filter(([, lines]) => lines.length > 0);
}
