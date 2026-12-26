import type { ComputedCharacter, KnowledgeSkill, MagicTradition, OwnedItem, Pools, Sustained, Quality, Situational, Sr6Wounds } from "./types";

export function metatypeLabel(metatype: string, metavariant?: string | null): string {
  return metavariant ? `${metatype} (${metavariant})` : metatype;
}

/** A quality with what was picked for it. SR4 imports have that in the name already. */
export function qualityLabel({ name, choice, level }: Quality): string {
  const label = level ? `${name} ${level}` : name;
  return choice && !name.endsWith(`(${choice})`) ? `${label} (${choice})` : label;
}

const TRADITIONS: Partial<Record<MagicTradition, string>> = {
  MysticAdept: "Mystic Adept",
  AspectedSorcery: "Aspected Magician: Sorcery",
  AspectedConjuring: "Aspected Magician: Conjuring",
  AspectedEnchanting: "Aspected Magician: Enchanting",
};

export const traditionLabel = (t: MagicTradition): string => TRADITIONS[t] ?? t;

/** SR6 knowledge has no ratings, and languages have named levels. */
export function sr6Knowledge({ category, native, rating }: KnowledgeSkill): string {
  if (native) return "Native";
  if (category !== "Language") return "Known";
  return ["Basic", "Basic", "Specialist"][rating] ?? "Expert";
}

/** SR4 rolls Initiative itself and acts several times; SR5 adds dice to it. */
export function initiativeText({ base, initiative, initiative_dice: dice }: ComputedCharacter): string {
  if (base.edition !== "SR4") return `${initiative} + ${dice}d6`;
  return `${initiative}, ${dice} pass${dice === 1 ? "" : "es"}`;
}

const signed = (n: number) => (n > 0 ? `+${n}` : `${n}`);

/** Bonuses to add by hand when they apply, e.g. "+2 climbing (Gecko gloves)". */
export function situationalText(list: Situational[]): string {
  return list.map((s) => `${signed(s.value)} ${s.when} (${s.source})`).join("; ");
}

/** Dice lost to damage. Each monitor counts on its own. */
export function woundModifier({ wound_step, wound_offset }: Pools, physical: number, stun: number, wounds?: Sr6Wounds): number {
  if (wounds?.ignored) return 0;
  const lost = (filled: number) => Math.floor(Math.max(0, filled - wound_offset) / wound_step);
  const { boxes = 0, double = false, less = 0 } = wounds ?? {};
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
    name: i.kind === "martialarts/maneuvers" ? `Maneuver: ${i.name}` : [i.name, i.rating || ""].join(" ").trim(),
    teaches: i.children.map((c) => c.name).join(", "),
  }));
}

/** Knowledge that only software gives, which isn't among the learned skills. */
export function softwareKnowledge({ base, pools }: ComputedCharacter) {
  return pools.skills.filter((s) => s.knowledge && !base.knowledge_skills.some((k) => k.name === s.name));
}

/** Adept powers at the level and price they have now, without those nothing gives any more. */
export function powersNow({ base, magic }: ComputedCharacter) {
  return base.adept_powers.flatMap((p) => {
    const now = magic.powers.find((m) => m.id === p.id);
    if (now?.level === 0) return [];
    const name = p.choice ? `${p.name} (${p.choice})` : p.name;
    return [{ ...p, name, level: now?.level ?? p.rating, cost: now?.cost ?? p.cost }];
  });
}

/** Where a quality that costs nothing comes from. */
export const cameWith = (q: Quality) =>
  q.id.startsWith("granted:metatype:") ? "from the metatype" : "comes with something else";

/** Spirits and animals can have a single condition monitor, and so have SR4's A.I.s. */
export const oneMonitor = (saved: ComputedCharacter) => saved.stun_condition_monitor === 0;
