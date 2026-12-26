import { t, tIn, type Said } from "../lang/words";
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
  label: Said;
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
  does: Said[];
  not: Said[];
}

export interface Explained {
  entry: Listed;
  kind: Said;
  book: string;
  facts: { label: Said; value: Said; was: Said | null }[];
  needs: Said[];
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
  return t("no name");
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
  /** What has bonuses of this sort. */
  on: string;
}

/** What a bonus is called. */
export const labelOf = (b: Bonus) => (b.on === "vehicle" && b.tag === "body" ? tIn("vehicle", "Body") : t(b.label));

/** Something an SR6 effect can change. */
export interface Part {
  field: string;
  label: string;
  takes: "number" | "by_attribute" | "by_skill" | "by_test" | "by_firing_mode" | "flag";
  on: "character" | "weapon" | "both";
}

export interface Shaped {
  name: string;
  label: Said;
  holds: "text" | "number" | "truth" | "flag" | "list" | "more";
  always: boolean;
  /** How many of a hundred entries have it. */
  share: number;
  examples: string[];
}

export interface Form {
  shape: { label: Said; words: boolean; fields: Shaped[] };
  bonuses: Bonus[];
  parts: Part[];
  tests: string[];
  needs: Guided[];
  /** Codes and names. */
  attributes: [string, string][];
}

export interface Checked {
  /** Why it can't be kept. */
  stops: Said[];
  notes: Said[];
  needs: Said[];
  meaning: Meaning;
  /** null: it isn't sold by itself. */
  price: Said | null;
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
  how: Said;
  choice: string;
  pick: Pick | null;
  notes: Said[];
  /** `what`: where on the sheet, in English pieces such as "Skills", "Juggling". Alike ones stand
   *  together. */
  differences: { part: string; what: string[][]; before: string; after: string }[];
}
