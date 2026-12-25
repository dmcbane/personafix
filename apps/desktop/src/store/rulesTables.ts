import type {
  PriorityLevel,
  AugmentationGrade,
} from "./types";

export const GRADE_MULTIPLIER: Record<AugmentationGrade, number> = {
  Standard: 100,
  Alpha: 80,
  Beta: 70,
  Delta: 50,
  Used: 125,
};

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
  { key: "metatype", label: "Metatype" },
  { key: "attributes", label: "Attributes" },
  { key: "magic_or_resonance", label: "Magic/Resonance" },
  { key: "skills", label: "Skills" },
  { key: "resources", label: "Resources" },
];

// Priority table data for display
export const PRIORITY_TABLE: Record<
  PriorityCategory,
  Record<PriorityLevel, string>
> = {
  metatype: {
    A: "Any (13 special)",
    B: "Any (11 special)",
    C: "Any (9 special)",
    D: "Human/Elf (0)",
    E: "Human (0)",
  },
  attributes: { A: "24", B: "20", C: "16", D: "14", E: "12" },
  magic_or_resonance: {
    A: "Magician (6)",
    B: "Adept (6)",
    C: "Magician (3)",
    D: "Adept (2)",
    E: "Mundane",
  },
  skills: {
    A: "46/10",
    B: "36/5",
    C: "28/2",
    D: "22/0",
    E: "18/0",
  },
  resources: {
    A: "450,000¥",
    B: "275,000¥",
    C: "140,000¥",
    D: "50,000¥",
    E: "6,000¥",
  },
};

// SR5 priority numeric helpers (mirror Rust sr5_priority.rs constants)
export const SR5_ATTR_POINTS: Record<PriorityLevel, number> = {
  A: 24, B: 20, C: 16, D: 14, E: 12,
};

export const SR5_SKILL_POINTS: Record<PriorityLevel, [number, number]> = {
  A: [46, 10], B: [36, 5], C: [28, 2], D: [22, 0], E: [18, 0],
};

export const SR5_RESOURCE_NUYEN: Record<PriorityLevel, number> = {
  A: 450_000, B: 275_000, C: 140_000, D: 50_000, E: 6_000,
};

// Starting magic/resonance from magic priority; 0 = Mundane (no magic)
export const SR5_MAGIC_STARTING: Record<PriorityLevel, number> = {
  A: 6, B: 4, C: 3, D: 2, E: 0,
};

// Special attribute points from metatype priority (for raising Magic/Edge above starting/min)
export const SR5_SPECIAL_ATTR_POINTS: Record<PriorityLevel, number> = {
  A: 13, B: 11, C: 9, D: 4, E: 1,
};
