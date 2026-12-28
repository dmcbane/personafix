import { anything, k, name, num, said, t, tn } from "../lang/words";
import type { ComputedCharacter, KnowledgeSkill, MagicTradition, OwnedItem, Pools, Sustained, Quality, Situational, Sr6Wounds } from "./types";

const QUALITY = "qualities/qualities";

/** For showing. */
export function metatypeLabel(metatype: string, metavariant?: string | null): string {
  const shown = name(["metatypes/metatypes", "critters/metatypes"], metatype);
  return metavariant ? `${shown} (${name(["metatypes/metavariants", "critters/metavariants", ""], metavariant)})` : shown;
}

/** A quality with what was picked for it, for showing. SR4 imports have that in the name already. */
export function qualityShown({ name: english, choice, level }: Quality): string {
  const shown = name(QUALITY, english);
  const label = level ? `${shown} ${level}` : shown;
  return choice && !english.endsWith(`(${choice})`) ? `${label} (${anything(choice)})` : label;
}

/** The same in English, as it is stored. */
export function qualityLabel({ name, choice, level }: Quality): string {
  const label = level ? `${name} ${level}` : name;
  return choice && !name.endsWith(`(${choice})`) ? `${label} (${choice})` : label;
}

const TRADITIONS: Record<MagicTradition, string> = {
  Magician: k("Magician"),
  Adept: k("Adept"),
  Technomancer: k("Technomancer"),
  MysticAdept: k("Mystic Adept"),
  AlternateMystic: k("Alternate mystic adept"),
  AspectedSorcery: k("Aspected Magician: Sorcery"),
  AspectedConjuring: k("Aspected Magician: Conjuring"),
  AspectedEnchanting: k("Aspected Magician: Enchanting"),
  Apprentice: k("Apprentice"),
  Enchanter: k("Enchanter"),
  Explorer: k("Explorer"),
  Aware: k("Aware"),
};

/** Splits Magic between spells and powers. */
export const isMystic = (talent: MagicTradition | null) => talent === "MysticAdept" || talent === "AlternateMystic";
export const hasPowers = (talent: MagicTradition | null) => talent === "Adept" || isMystic(talent);

/** What a talent can do with magic, SR6 aside. */
export function magicOf(talent: MagicTradition | null) {
  const one = (...all: MagicTradition[]) => talent !== null && all.includes(talent);
  return {
    /** Has a tradition, for drain. */
    casts: one("Magician", "MysticAdept", "AlternateMystic", "AspectedSorcery", "AspectedConjuring", "AspectedEnchanting", "Apprentice", "Enchanter"),
    learnsSpells: one("Magician", "MysticAdept", "AlternateMystic", "AspectedSorcery", "AspectedEnchanting", "Apprentice", "Enchanter"),
    summons: one("Magician", "MysticAdept", "AspectedConjuring", "Apprentice"),
    awakened: talent !== null && talent !== "Technomancer",
  };
}

export const traditionLabel = (tradition: MagicTradition): string => t(TRADITIONS[tradition]);

/** For showing: a skill. Exotic ones have what they cover in the name, "Exotic Melee Weapon (Whip)". */
export function skillShown(skill: string): string {
  const [, exotic, subject] = /^((?:Pilot )?Exotic .+) \((.+)\)$/.exec(skill) ?? [];
  return exotic ? `${skillShown(exotic)} (${specShown(subject)})` : name(["skills/skills", "skills/knowledgeskills", ""], skill);
}

export const knowledgeShown = (skill: string) => name(["skills/knowledgeskills", ""], skill);
export const specShown = (specialization: string) => name(["skills/specs", ""], specialization);

const ATTRIBUTES = [
  k("body"),
  k("agility"),
  k("reaction"),
  k("strength"),
  k("willpower"),
  k("logic"),
  k("intuition"),
  k("charisma"),
  k("edge"),
  k("magic"),
  k("resonance"),
  k("depth"),
];

/** For showing: an attribute as the ledger calls it. */
export const attributeShown = (attribute: string): string => {
  const [, ofAnimal] = attribute.split("animal_");
  if (ofAnimal) return t("Animal form: {name}", { name: attributeShown(ofAnimal) });
  return ATTRIBUTES.includes(attribute) ? t(attribute) : attribute;
};

/** For showing: a grade of an implant or a drug. */
export const gradeShown = (grade: string) => name(["cyberware/grades", "bioware/grades", "drugs/grades"], grade);

/** For showing: "Medkit 3", or "Sensor 2 (Camera)". */
export const itemShown = ({ kind, name: english, rating, choice }: Pick<OwnedItem, "kind" | "name" | "rating" | "choice">): string =>
  [name(kind, english), rating > 0 && num(rating), choice && `(${anything(choice)})`].filter(Boolean).join(" ");

/** SR6 knowledge has no ratings, and languages have named levels. */
export function sr6Knowledge({ category, native, rating }: KnowledgeSkill): string {
  if (native) return t("Native");
  if (category !== "Language") return t("Known");
  return [t("Basic"), t("Basic"), t("Specialist")][rating] ?? t("Expert");
}

/** SR4 rolls Initiative itself and acts several times; SR5 adds dice to it. */
export const initiativeText = ({ base, initiative, initiative_dice }: ComputedCharacter): string =>
  initiativeShown(base.edition, initiative, initiative_dice);

export function initiativeShown(edition: string, score: number, dice: number): string {
  if (edition !== "SR4") return t("{score} + {dice}d6", { score, dice });
  return tn(dice, "{score}, {n} pass", "{score}, {n} passes", { score });
}

const signed = (n: number) => (n > 0 ? `+${n}` : `${n}`);

/** Bonuses to add by hand when they apply, e.g. "+2 climbing (Gecko gloves)". */
export function situationalText(list: Situational[]): string {
  return list.map((s) => `${signed(s.value)} ${said(s.when)} (${name(["", QUALITY], s.source)})`).join("; ");
}

/** Dice lost to damage. Each monitor counts on its own. */
export function woundModifier({ wound_step, wound_offset, wound_shared = 0 }: Pools, physical: number, stun: number, wounds?: Sr6Wounds): number {
  if (wounds?.ignored) return 0;
  const lost = (filled: number) => Math.floor(Math.max(0, filled - wound_offset) / wound_step);
  const { double = false, less = 0 } = wounds ?? {};
  const boxes = wound_shared + (wounds?.boxes ?? 0);
  // Boxes that don't count are taken where they help most.
  const ways = Array.from({ length: Math.min(boxes, physical) + 1 }, (_, n) => lost(physical - n) + lost(stun - (boxes - n)));
  return -Math.max(0, Math.min(...ways) * (double ? 2 : 1) - less) || 0;
}

/** Dice lost to all that is kept up, before SR6. */
export function sustainPenalty(pools: Pools, sustained: Sustained[]): number {
  const { dice = 0, free = [] } = pools.sustain ?? {};
  let left = sustained.filter((s) => !s.focus).sort((a, b) => (b.force ?? 0) - (a.force ?? 0));
  for (const [most, count] of free) {
    const covered = left.filter((s) => !most || (s.force ?? 0) <= most).slice(0, count);
    left = left.filter((s) => !covered.includes(s));
  }
  return -dice * left.length || 0;
}

/** Martial arts for the sheet: each art and SR4's maneuvers, with what each one teaches. */
export function martialArts(items: OwnedItem[]): { id: string; name: string; teaches: string }[] {
  const mine = items.filter((i) => i.kind.startsWith("martialarts/"));
  return mine.map((i) => ({
    id: i.id,
    name: i.kind === "martialarts/maneuvers" ? t("Maneuver: {name}", { name: name(i.kind, i.name) }) : [name(i.kind, i.name), i.rating || ""].join(" ").trim(),
    teaches: i.children.map((c) => (c.choice ? `${name(c.kind, c.name)} (${name("", c.choice)})` : name(c.kind, c.name))).join(", "),
  }));
}

/** Knowledge that only software gives, which isn't among the learned skills. */
export function softwareKnowledge({ base, pools }: ComputedCharacter) {
  return pools.skills.filter((s) => s.knowledge && !base.knowledge_skills.some((k) => k.name === s.name));
}

/** For showing: adept powers at the level and price they have now, without those nothing gives any more. */
export function powersNow({ base, magic }: ComputedCharacter) {
  return base.adept_powers.flatMap((p) => {
    const now = magic.powers.find((m) => m.id === p.id);
    if (now?.level === 0) return [];
    const shown = name("powers/powers", p.name);
    return [{ ...p, name: p.choice ? `${shown} (${anything(p.choice)})` : shown, level: now?.level ?? p.rating, cost: now?.cost ?? p.cost }];
  });
}

/** Where a quality that costs nothing comes from. */
export const cameWith = (q: Quality) =>
  q.id.startsWith("granted:metatype:") ? t("from the metatype") : t("comes with something else");

/** Spirits and animals can have a single condition monitor, and so have SR4's A.I.s. */
export const oneMonitor = (saved: ComputedCharacter) => saved.stun_condition_monitor === 0;
