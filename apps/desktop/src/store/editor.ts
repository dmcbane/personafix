import type { Edition } from "./types";
import type { Pick } from "../components/ChoiceField";

/** An entry of the catalogue as a list shows it. */
export interface Listed {
  kind: string;
  id: string;
  name: string;
  category: string;
  source: string;
  page: string;
  /** Id and name of the folder it is from. "": it is of the game data. */
  folder: string;
  from: string;
  /** The folder changes one of the game data. */
  changed: boolean;
  removed: boolean;
}

export interface KindCount {
  kind: string;
  label: string;
  count: number;
  /** Players take things from it; the others are lists for the app. */
  main: boolean;
}

export interface Found {
  /** How many there are, though not all are listed. */
  total: number;
  entries: Listed[];
  kinds: KindCount[];
}

export interface Meaning {
  does: string[];
  not: string[];
}

export interface Explained {
  entry: Listed;
  kind: string;
  book: string;
  facts: { label: string; value: string; was: string | null }[];
  needs: string[];
  meaning: Meaning;
  data: unknown;
}

export const EDITIONS: Edition[] = ["SR4", "SR5", "SR6"];

/** An entry as a file of an own folder has it. */
export interface OwnEntry {
  file: string;
  kind: string;
  /** It is a new one. Otherwise it takes the place of one of the game data. */
  adds: boolean;
  data: Data;
}

/** An entry with all its fields. In lists it can be just a word. */
export type Data = Record<string, unknown> | string;

export interface About {
  name: string;
  version: string;
  description: string;
}

/** What an entry is called. */
export function nameOf(data: Data): string {
  if (typeof data === "string") return data;
  for (const field of [data.name, data]) {
    if (typeof field === "string") return field;
    const text = (field as Record<string, unknown> | undefined)?.["$text"];
    if (typeof text === "string") return text;
  }
  return "no name";
}

// -- Writing entries --

/** What a field takes: see `bonus_guide::table`. */
export type Holds =
  | { is: "number" | "text" | "attribute" }
  | { is: "flag"; value: string }
  | { is: "name_of"; kind: string }
  | { is: "one_of"; options: [string, string][] };

export interface GuideField {
  /** Where it goes: "name", "power/val", or "" for the whole. */
  path: string;
  label: string;
  holds: Holds;
  needed: boolean;
}

export interface Guided {
  tag: string;
  label: string;
  fields: GuideField[];
}

export interface Bonus extends Guided {
  group: string;
  /** What the player picks when taking the thing. "": nothing. */
  asks: string;
}

/** Something an SR6 effect can change. */
export interface Part {
  field: string;
  label: string;
  takes: "number" | "by_attribute" | "by_skill" | "by_test" | "by_firing_mode" | "flag";
  on: "character" | "weapon" | "both";
}

export interface Shaped {
  name: string;
  label: string;
  holds: "text" | "number" | "truth" | "flag" | "list" | "more";
  always: boolean;
  /** How many of a hundred entries have it. */
  share: number;
  examples: string[];
}

export interface Form {
  shape: { label: string; words: boolean; fields: Shaped[] };
  bonuses: Bonus[];
  parts: Part[];
  tests: string[];
  needs: Guided[];
  /** Codes and names. */
  attributes: [string, string][];
}

export interface Checked {
  /** Why it can't be kept. */
  stops: string[];
  notes: string[];
  needs: string[];
  meaning: Meaning;
  price: string;
}

/** An entry that is being written. */
export interface Work {
  folder: string;
  was: OwnEntry | null;
  kind: string;
  /** The id of the entry of the game data that it changes. */
  changes: string | null;
  data: Data;
}

/** What an entry did to somebody it was tried on. */
export interface TriedOut {
  person: string;
  /** How they got it. */
  how: string;
  choice: string;
  pick: Pick | null;
  notes: string[];
  differences: { part: string; what: string; before: string; after: string }[];
}
