import { k } from "../lang/words";
import { talentAt } from "./sr4Priorities";
import type {
  BuildSettings,
  MagicTradition,
  RacialLimits,
  PriorityLevel,
} from "./types";

export const KNOWLEDGE_SKILL_CATEGORIES = [
  "Academic",
  "Interest",
  "Language",
  "Professional",
  "Street",
  "Technical",
] as const;

export const ATTRIBUTE_NAMES = [
  "body",
  "agility",
  "reaction",
  "strength",
  "willpower",
  "logic",
  "intuition",
  "charisma",
  "edge",
] as const;

export type AttributeName = (typeof ATTRIBUTE_NAMES)[number];

export const PRIORITY_LEVELS: PriorityLevel[] = ["A", "B", "C", "D", "E"];

export type PriorityCategory =
  | "metatype"
  | "attributes"
  | "magic_or_resonance"
  | "skills"
  | "resources";

export const PRIORITY_CATEGORIES: {
  key: PriorityCategory;
  label: string;
}[] = [
  { key: "metatype", label: k("Metatype") },
  { key: "attributes", label: k("Attributes") },
  { key: "magic_or_resonance", label: k("Magic/Resonance") },
  { key: "skills", label: k("Skills") },
  { key: "resources", label: k("Resources") },
];

// Priority table data for display, with t(…)
export const PRIORITY_TABLE: Record<
  Exclude<PriorityCategory, "metatype" | "resources">,
  Record<PriorityLevel, string>
> = {
  attributes: { A: "24", B: "20", C: "16", D: "14", E: "12" },
  magic_or_resonance: {
    A: k("Magician/Techno (6)"),
    B: k("Adept (6), aspected (5), others (4)"),
    C: k("Adept (4), others (3)"),
    D: k("Adept, aspected (2)"),
    E: k("Mundane"),
  },
  skills: {
    A: "46/10",
    B: "36/5",
    C: "28/2",
    D: "22/0",
    E: "18/0",
  },
};

// Starting Magic or Resonance (mirrors sr5_priority::starting_magic). Missing: not available.
const FULL_CASTER = { A: 6, B: 4, C: 3 };
const ASPECTED = { B: 5, C: 3, D: 2 };
const SR5_STARTING_MAGIC: Partial<Record<MagicTradition, Partial<Record<PriorityLevel, number>>>> = {
  Magician: FULL_CASTER,
  MysticAdept: FULL_CASTER,
  Technomancer: FULL_CASTER,
  Adept: { B: 6, C: 4, D: 2 },
  AspectedSorcery: ASPECTED,
  AspectedConjuring: ASPECTED,
  AspectedEnchanting: ASPECTED,
};

/** 0 when mundane, or when the tradition isn't available at that level. */
/** Depth of an A.I. at each priority for magic. */
export const STARTING_DEPTH: Record<PriorityLevel, number> = { A: 6, B: 4, C: 3, D: 2, E: 1 };

/** Magic or Resonance that a letter gives. 0 when mundane, or when it doesn't have that talent. */
export function startingMagic(build: BuildSettings | null | undefined, level: PriorityLevel | undefined, tradition: MagicTradition | null): number {
  if (!build?.sr4) return sr5StartingMagic(level, tradition) || lesserTalent(build, level, tradition)?.magic || 0;
  return (level && talentAt(build.sr4, level, tradition)?.rating) || 0;
}

/** What a letter gives a talent of another book than the core rulebook, if the table uses that book. */
export function lesserTalent(build: BuildSettings | null | undefined, level: PriorityLevel | undefined, tradition: MagicTradition | null) {
  const books = build?.house?.books;
  return build?.sr5_talents?.find((one) => one.level === level && one.tradition === tradition && (!books || books.includes(one.source)));
}

function sr5StartingMagic(
  level: PriorityLevel | undefined,
  tradition: MagicTradition | null,
): number {
  return (level && tradition && SR5_STARTING_MAGIC[tradition]?.[level]) || 0;
}

/** Special attribute points from the metatype priority; null when it isn't allowed there. */
export function sr5SpecialPoints(limits: RacialLimits, level: PriorityLevel): number | null {
  return limits.priority.find((g) => g.level === level)?.special_points ?? null;
}

/** What each level is worth with Sum-to-Ten. */
export const PRIORITY_VALUE: Record<PriorityLevel, number> = { A: 4, B: 3, C: 2, D: 1, E: 0 };
