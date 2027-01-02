// For scenarios that run in more than one language.
import { readFileSync, readdirSync } from "node:fs";

/** The language of the scenarios "in German": $E2E_LANGUAGE=ja runs them in another one. */
const chosen = process.env.E2E_LANGUAGE;
export const OTHER = chosen && chosen !== "x-marked" ? chosen : "de";
/** Whether the game data has names in that language. Chummer has none in Spanish, so they stay English. */
export const NAMED = OTHER !== "es";
const folder = new URL(`../src/lang/${OTHER}/`, import.meta.url);
const german = Object.assign({}, ...readdirSync(folder).map((f) => JSON.parse(readFileSync(new URL(f, folder), "utf8"))));
export const words = {
  en: (text) => text,
  de: (text) => {
    if (typeof german[text] !== "string") throw new Error(`No ${OTHER} for "${text}"`);
    return german[text];
  },
};

/** What depends on a number, in the other language. */
export const counted = (key, n) =>
  (german[key][new Intl.PluralRules(OTHER).select(n)] ?? german[key].other).replace("{n}", n);

export function inWords(page) {
  const create = async (edition, w = words.en) => {
    await page.click(edition);
    await page.fill(w("Campaign name"), `${edition} campaign`);
    await page.click(w("Create"));
    await page.text(w("New Character"));
    // The longest piece between the places: in some languages a text begins with one.
    const loaded = w("Loaded game data from {path} ({n} skills)").split(/ ?\{\w+\}/);
    await page.text(loaded.sort((a, b) => b.length - a.length)[0]);
    await page.select(w("The rulebook's own rules, with every book"));
  };
  const expectMarked = async (where, own) => {
    // Sets of house rules have the names that players gave them.
    const sets = await page.evaluate(() => window.__TAURI_INTERNALS__.invoke("list_rule_sets", { edition: "SR5" }));
    own = [...own, ...sets.map((s) => s.name)];
    const left = await page.evaluate(() => window.unmarked());
    const odd = left.filter((text) => !own.some((o) => (o instanceof RegExp ? o.test(text) : o === text)));
    if (odd.length) throw new Error(`Can't be translated ${where}:\n${odd.join("\n")}`);
  };

  return { create, expectMarked };
}
