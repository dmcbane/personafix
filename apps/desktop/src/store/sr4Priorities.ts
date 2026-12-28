// What the priorities give an SR4 character (Runner's Companion p. 38-40), as `rules/sr4_priority.rs`
// has it. The table is with the build settings.
import type { MagicTradition } from "./types";

export type Letter = "A" | "B" | "C" | "D" | "E";
type ByLetter<T> = Partial<Record<Letter, T>>;

export interface Sr4Talent {
  tradition: MagicTradition;
  rating: number;
  spells: number;
  forms: number;
}

export interface Sr4Priorities {
  heritage: ByLetter<Record<string, number>>;
  sapient: ByLetter<number>;
  talents: ByLetter<Sr4Talent[]>;
  attributes: ByLetter<number>;
  skills: ByLetter<{ points: number; groups: number }>;
  contacts: ByLetter<number>;
  contactPoints: number;
  knack?: Letter | null;
}

const LETTERS: Letter[] = ["A", "B", "C", "D", "E"];

/** Special attribute points with this letter; null when the metatype can't be had with it. */
export function specialPoints(
  table: Sr4Priorities,
  who: { metatype: string; category: string; metavariant: string | null },
  letter: Letter,
): number | null {
  if (who.category === "Sapient Critter") return table.sapient[letter] ?? null;
  if (who.category && who.category !== "Metahuman") return null;
  // A metavariant gets what stands one letter lower.
  const row = LETTERS[LETTERS.indexOf(letter) + (who.metavariant ? 1 : 0)];
  return (row && table.heritage[row]?.[who.metatype]) ?? null;
}

export const talentAt = (table: Sr4Priorities, letter: Letter, tradition: MagicTradition | null) =>
  table.talents[letter]?.find((t) => t.tradition === tradition);

/** The talent it has, if the letter allows it; otherwise the first that it does. */
export const firstTalent = (table: Sr4Priorities, letter: Letter, now: MagicTradition | null): MagicTradition | null =>
  (talentAt(table, letter, now) ?? table.talents[letter]?.[0])?.tradition ?? null;
