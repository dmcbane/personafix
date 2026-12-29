import { name, sorted } from "../lang";
import type { Said } from "../lang/words";
import type { BuildSettings, CustomRef, Edition, HouseRules } from "./types";

/** Nothing changed. */
export const BOOK_RULES: HouseRules = { name: "", books: null, rules: {}, data: [] };

export interface RuleSet {
  name: string;
  edition: Edition;
  house: HouseRules;
}

/** What new characters of a campaign start with. */
export interface Start {
  /** null: what the build method says. */
  house: HouseRules | null;
  /** The name of the build method. null: nobody has chosen one. */
  method: string | null;
}

export const NO_START: Start = { house: null, method: null };

export interface Book {
  code: string;
  name: string;
  /** It can't be left out. */
  core: boolean;
}

/** As they are listed: by the name that is shown, the core book first. */
export const inOrder = (books: Book[]) => [
  ...books.filter((b) => b.core),
  ...sorted(books.filter((b) => !b.core), (b) => name("books/books", b.name)),
];

/** A folder with custom data, and how checking it went. */
export interface CustomData {
  edition: Edition;
  path: string;
  data: CustomRef;
  description: string;
  report: {
    applied: number;
    problems: Said[];
    /** What had nothing to do. */
    idle: Said[];
    /** Why it can't be used at all. */
    refused: Said | null;
  };
  /** The app made it, and can write in it. */
  own: boolean;
}

/** The same text for the same rules, whatever order their parts are in. */
export const keyOf = (house: HouseRules): string =>
  JSON.stringify(house, (_, value) =>
    value && typeof value === "object" && !Array.isArray(value)
      ? Object.fromEntries(Object.entries(value).sort(([a], [b]) => (a < b ? -1 : 1)))
      : value,
  );

export const same = (a: HouseRules, b: HouseRules) => keyOf(a) === keyOf(b);

/** Whether these are just the rulebook's. */
export const plain = (house: HouseRules) => same({ ...house, name: "" }, BOOK_RULES);

/** Whether the table, or the way the character is made, turned a yes-or-no rule on that is usually off. */
export const hasRule = (build: BuildSettings | null | undefined, rule: string): boolean =>
  !!(build?.house?.rules[rule] ?? build?.rules?.[rule]);
