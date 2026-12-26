// Says everything in the player's language. The English text is the key; without a translation it is
// shown as it is. See docs/translations.md. No imports here: tools/i18n tests this as it is.

export type Translation = string | Record<string, string>;
export type Words = Record<string, Translation>;
/** By kind and English name. */
export type Names = Record<string, Record<string, string>>;
export type Values = Record<string, string | number>;

/** A message from Rust: `model/said.rs`. */
export interface Said {
  english: string;
  template?: string;
  one?: string;
  args?: Record<string, Arg>;
}

type Arg =
  | string
  | number
  | { number: number; digits: number }
  | { name: string; kind: string }
  | { word: string; context?: string }
  | { list: Arg[]; with: "comma" | "semicolon" | "space" | "lines" | "and" | "or" }
  | Said;

/** A made-up language for tests, which puts marks around every text that can be translated. */
export const MARKED = "x-marked";
const MARKS = ["⟦", "⟧"];

let code = "en";
let words: Words = {};
let names: Names = {};
let plural = new Intl.PluralRules("en");
let order = new Intl.Collator("en");
let changes = 0;

const own = <T>(from: Record<string, T> | undefined, key: string) =>
  from && Object.prototype.hasOwnProperty.call(from, key) ? from[key] : undefined;

export function use(language: string, itsWords: Words) {
  code = language;
  words = itsWords;
  names = {};
  changes += 1;
  const locale = language === MARKED ? "en" : language;
  plural = new Intl.PluralRules(locale);
  order = new Intl.Collator(locale);
}

/** What the game data has for the edition in view. */
export function setNames(all: Names) {
  names = all;
  changes += 1;
}

/** Changes whenever texts do. For the dependencies of a `useMemo` that has translated text. */
export const spoken = () => changes;

export const language = () => code;
const english = () => code === "en" || code === MARKED;
const shown = (text: string) => (code === MARKED && text ? MARKS[0] + text + MARKS[1] : text);

const value = (v: string | number) =>
  typeof v === "string" || english()
    ? String(v)
    : v.toLocaleString(code, { useGrouping: false, maximumFractionDigits: 20 });

/** The template in pieces, with what goes in its places. */
export function pieces<T>(template: string, values: Record<string, T>): (string | T)[] {
  return template
    .split(/(\{\w+\})/)
    .map((part) => {
      const place = /^\{(\w+)\}$/.exec(part)?.[1];
      return (place && own(values, place)) ?? part;
    })
    .filter((part) => part !== "");
}

/** The marked language marks only what is written here, so that a name filled in without `name(…)`
 *  can be told. */
function filled(template: string, values?: Values): string {
  if (code !== MARKED && !values) return template;
  return template
    .split(/(\{\w+\})/)
    .map((part) => {
      const filling = own(values, /^\{(\w+)\}$/.exec(part)?.[1] ?? "");
      return filling === undefined ? shown(part) : value(filling);
    })
    .join("");
}

/** The template in the player's language, with its places still open. */
export function template(text: string): string {
  const found = own(words, text);
  return typeof found === "string" ? found : text;
}

/** `t("Raise {name}", { name })`. The text has to be written here: a tool collects them. */
export function t(text: string, values?: Values): string {
  return filled(template(text), values);
}

/** For a word with two meanings: `tIn("spirit", "Force")`. */
export function tIn(context: string, text: string, values?: Values): string {
  const key = `${text} @${context}`;
  const found = template(key);
  return filled(found === key ? text : found, values);
}

/** What depends on a number: `tn(left, "{n} point left", "{n} points left")`. */
export function tn(n: number, one: string, many: string, values?: Values): string {
  const found = own(words, `${one} | ${many}`);
  const form = typeof found === "object" ? (own(found, plural.select(n)) ?? found.other) : found;
  return filled(form ?? (n === 1 ? one : many), { n, ...values });
}

/** The pieces of a sentence that has more than text in it, such as a coloured number. Components use
 *  `rich` of lang/index.ts. */
export function piecesOf<T>(text: string, values: Record<string, T>): (string | T)[] {
  return pieces(template(text), values).map((piece) => (typeof piece === "string" ? shown(piece) : piece));
}

/** Puts a text on the list of those to translate, for a constant: those are made before the language
 *  is known. Where it is shown it needs `t(…)`. */
export const k = (text: string) => text;

/** "12,500", or with so many decimals. */
export function num(n: number, digits?: number): string {
  if (english()) return digits === undefined ? n.toLocaleString() : n.toFixed(digits);
  return n.toLocaleString(code, { minimumFractionDigits: digits, maximumFractionDigits: digits });
}

/** As it is in English, and with the comma of the language in others: 7.5 or 7,5. */
export const decimal = (n: number): string => (english() ? `${n}` : num(n));

function named(kind: string | string[], name: string): string {
  for (const one of Array.isArray(kind) ? kind : [kind]) {
    const found = own(own(names, one), name);
    if (found) return found;
  }
  return name;
}

/** The name of something in the game data, such as `name("qualities/qualities", q.name)`. Only for
 *  showing: what is stored, compared or sent stays English. */
export function name(kind: string | string[], name: string): string {
  return shown(named(kind, name));
}

/** The game data's short codes, such as "10P" or "SA/BF". They are translated word by word, as one
 *  letter means something else in every context. The list is `CODES` in sheets/mod.rs. */
export function codes(context: string, text: string): string {
  const one = (part: string) => {
    const found = own(words, `${part} @${context}`) ?? own(words, part);
    return typeof found === "string" ? found : undefined;
  };
  return shown(one(text) ?? text.replace(/[A-Za-z]+/g, (word) => one(word) ?? word));
}

/** Something that can be of any kind, such as what was picked for a quality: a skill, an attribute,
 *  or the player's own words. Of a sum such as "Logic + Firewall", each part. */
export function anything(name: string): string {
  // Where an implant of a pair is.
  if (name === "Left") return tIn("side", "Left");
  if (name === "Right") return tIn("side", "Right");
  const found = named("", name);
  if (found !== name) return shown(found);
  const word = template(name);
  if (word === name && name.includes(" + ")) return name.split(" + ").map(anything).join(" + ");
  return shown(word);
}

/** A word as it stands within a sentence, where English has no capital: `within(t("Weapons"))`. */
export const within = (word: string) => (english() ? word.toLowerCase() : word);

/** Whether a search means something: by its English name or by the one shown. */
export function finds(search: string, ...names: string[]): boolean {
  const wanted = search.toLowerCase();
  return names.some((n) => n.toLowerCase().includes(wanted));
}

/** By what is shown. English lists keep the order they have. */
export function sorted<T>(list: T[], by: (item: T) => string): T[] {
  return english() ? list : [...list].sort((a, b) => order.compare(by(a), by(b)));
}

const JOINTS = { comma: ", ", semicolon: "; ", space: " ", lines: "\n- " };

function part(arg: Arg): string {
  if (typeof arg !== "object") return value(arg);
  if ("english" in arg) return said(arg);
  if ("name" in arg) return name(arg.kind, arg.name);
  if ("word" in arg) return arg.context ? tIn(arg.context, arg.word) : t(arg.word);
  if ("list" in arg) {
    const between = arg.with === "and" || arg.with === "or" ? t(` ${arg.with} `) : JOINTS[arg.with];
    return arg.list.map(part).join(between);
  }
  return num(arg.number, arg.digits);
}

/** A message from Rust. Those that have no parts yet stay English. */
export function said(message: Said | string): string {
  if (typeof message === "string") return message;
  if (code === "en" || !message.template) return message.english;
  const values = Object.fromEntries(Object.entries(message.args ?? {}).map(([k, v]) => [k, typeof v === "number" ? v : part(v)]));
  const { n } = values;
  return message.one && typeof n === "number"
    ? tn(n, message.one, message.template, values)
    : t(message.template, values);
}
