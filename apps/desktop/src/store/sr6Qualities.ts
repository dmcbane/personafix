import { t } from "../lang/words";
import { hasRule } from "./houseRules";
import type { BuildSettings, CharacterDraft, MagicTradition, Quality, Sr6InfectedPicks } from "./types";

/** `arts` of a quality's game data, as far as the choices need it. */
interface Rules {
  infection?: {
    strain: string;
    attributes?: Record<string, number>;
    awakens?: string;
    ifAwakened?: number;
    others?: string[];
    othersKarma?: number;
    ends?: string[];
  };
  infectedPower?: boolean;
  houseRule?: string;
  buyOff?: number;
  notDoubled?: boolean;
  /** Levels it adds to attributes for good, or takes. */
  attributes?: Record<string, number>;
}

export const PHYSICAL = ["body", "agility", "reaction", "strength"];
export const MENTAL = ["willpower", "logic", "intuition", "charisma"];

export const rulesOf = (q: Quality) => (q.data?.arts ?? {}) as Rules;
/** Whether the table has it at all: some come with an optional rule. */
export const atTable = (q: Quality, build: BuildSettings | null | undefined) => {
  const rule = rulesOf(q).houseRule;
  return !rule || hasRule(build, rule);
};
const picksOf = (q: Quality) => q.data?.picks as Sr6InfectedPicks | undefined;
const entry = (q: Quality) => (q.data?.id as string | undefined) ?? q.id;
const infection = (draft: CharacterDraft) => draft.qualities.find((q) => rulesOf(q).infection);

/** Magic that every member of the species has. null: none. */
export const innateMagic = (draft: CharacterDraft) => draft.racial_limits?.bonus?.magic?.[0] ?? null;

/** What the talent was, or is without an infection. */
export function talentBefore(draft: CharacterDraft): MagicTradition | null {
  const q = infection(draft);
  return q ? picksOf(q)?.was ?? null : draft.magic_tradition;
}

const awakened = (t: MagicTradition | null) => t !== null && t !== "Technomancer";

function changeOf(q: Quality, draft: CharacterDraft, name: string): number {
  const rules = rulesOf(q).infection;
  const picks = picksOf(q);
  if (!rules || !picks) return 0;
  if (name === "magic") {
    if (!awakened(picks.was) && !innateMagic(draft)) return 1;
    return rules.strain === "I" || rules.strain === "Ia" ? 0 : -1;
  }
  const points = [...picks.physical, ...picks.mental].filter((p) => p === name).length;
  return points + (rules.attributes?.[name] ?? 0);
}

/** Levels of an attribute that the infection gave or took. */
export function infectionChange(draft: CharacterDraft, name: string): number {
  const q = infection(draft);
  return q ? changeOf(q, draft, name) : 0;
}

/** The same for the other qualities. Nobody has less than 1, so not all of it has to go: `rest` is
 *  what the attribute has beyond the points and karma paid for it. */
export function qualityChange(draft: CharacterDraft, name: string, rest: number): number {
  const by = draft.qualities.reduce((sum, q) => sum + (rulesOf(q).attributes?.[name] ?? 0), 0);
  const value = draft.attributes[name as "body"] ?? 0;
  return by < 0 && value <= 1 ? Math.min(0, Math.max(by, rest)) : by;
}

/** With the levels that a quality gives, or without them again. */
function leveled(draft: CharacterDraft, q: Quality, by: 1 | -1): CharacterDraft {
  const attributes = { ...draft.attributes };
  for (const [name, n] of Object.entries(rulesOf(q).attributes ?? {})) {
    const value = attributes[name as "body"];
    // One that couldn't go below 1 doesn't come back higher.
    if (by === -1 && n < 0 && value <= 1) continue;
    attributes[name as "body"] = Math.max(1, value + by * n);
  }
  return { ...draft, attributes };
}

function talentAfter(q: Quality, was: MagicTradition | null): MagicTradition | null {
  const awakens = rulesOf(q).infection?.awakens;
  if (!awakens) return was;
  if (was === null) return awakens as MagicTradition;
  const other = awakens === "Magician" ? "Adept" : "Magician";
  const aspected = awakens === "Adept" && was.startsWith("Aspected");
  return was === other || aspected ? "MysticAdept" : was;
}

/** With an infection's changes added, or taken away again. */
function changed(draft: CharacterDraft, q: Quality, by: 1 | -1): CharacterDraft {
  const attributes = { ...draft.attributes };
  for (const name of [...PHYSICAL, ...MENTAL] as ("body")[]) {
    attributes[name] = Math.max(1, attributes[name] + by * changeOf(q, draft, name));
  }
  const magic = (attributes.magic ?? 0) + by * changeOf(q, draft, "magic");
  const was = picksOf(q)?.was ?? null;
  const had = awakened(was) || innateMagic(draft) !== null;
  return {
    ...draft,
    attributes: { ...attributes, magic: by === 1 || had ? magic : null },
    magic_tradition: by === 1 ? talentAfter(q, was) : was,
  };
}

export function withQuality(draft: CharacterDraft, q: Quality): CharacterDraft {
  if (!rulesOf(q).infection) return { ...leveled(draft, q, 1), qualities: [...draft.qualities, q] };
  const picks = { ...picksOf(q), was: draft.magic_tradition };
  const own = { ...q, data: { ...q.data, picks } };
  const next = changed(draft, own, 1);
  return { ...next, qualities: [...draft.qualities, own] };
}

export function withoutQuality(draft: CharacterDraft, q: Quality): CharacterDraft {
  const next = rulesOf(q).infection ? changed(draft, q, -1) : leveled(draft, q, -1);
  return { ...next, qualities: next.qualities.filter((x) => x.id !== q.id) };
}

/** Changes a character as it was before an infection, and infects it again. */
export function asBefore(draft: CharacterDraft, next: (d: CharacterDraft) => CharacterDraft): CharacterDraft {
  const q = infection(draft);
  return q ? withQuality(next(withoutQuality(draft, q)), q) : next(draft);
}

/** Why a new character can't be infected; empty if it can. */
export function infectionBlocked(draft: CharacterDraft, q: Quality): string {
  if (!rulesOf(q).infection) return "";
  if (infection(draft)) return t("There can only be one kind of infection.");
  return draft.magic_tradition === "Technomancer" ? t("The virus doesn't go with Resonance.") : "";
}

/** Karma for becoming one of them. */
export function infectionPrice(q: Quality, metatype: string, talent: MagicTradition | null): number {
  const rules = rulesOf(q).infection;
  if (!rules) return q.cost;
  return Number(q.data?.karma ?? 0)
    + (awakened(talent) ? rules.ifAwakened ?? 0 : 0)
    + (rules.others?.includes(metatype) ? rules.othersKarma ?? 0 : 0);
}

/** There is no cure for an infection, and the steps of a path end with other steps. */
export const canLeave = (q: Quality) =>
  !rulesOf(q).infection && (!q.data?.qualityPath || rulesOf(q).buyOff !== undefined);

/** Karma for gaining or losing a quality in play: twice its price for a positive quality, or to be
 *  rid of a negative one. */
export function priceInPlay(
  q: Quality,
  removing: boolean,
  who: { metatype: string; magic_tradition: MagicTradition | null; qualities: Quality[] },
): number {
  const rules = rulesOf(q);
  if (removing && rules.buyOff !== undefined) return rules.buyOff;
  if (!removing && rules.infection) {
    const ended = who.qualities.filter((o) => !o.free && rules.infection?.ends?.includes(entry(o)));
    const refund = ended.reduce((sum, o) => sum + Math.max(0, o.cost), 0);
    return infectionPrice(q, who.metatype, who.magic_tradition) - refund;
  }
  if (!removing && (rules.notDoubled || rules.infectedPower)) return q.cost;
  return (q.quality_type === "Negative") === removing ? 2 * Math.abs(q.cost) : 0;
}
