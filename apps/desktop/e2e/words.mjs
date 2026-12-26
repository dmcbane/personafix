// For scenarios that run in more than one language.
import { readFileSync, readdirSync } from "node:fs";

const folder = new URL("../src/lang/de/", import.meta.url);
const german = Object.assign({}, ...readdirSync(folder).map((f) => JSON.parse(readFileSync(new URL(f, folder), "utf8"))));
export const words = {
  en: (text) => text,
  de: (text) => {
    if (typeof german[text] !== "string") throw new Error(`No German for "${text}"`);
    return german[text];
  },
};

export function inWords(page) {
  const create = async (edition, w = words.en) => {
    await page.click(edition);
    await page.fill(w("Campaign name"), `${edition} campaign`);
    await page.click(w("Create"));
    await page.text(w("New Character"));
    await page.text(w("Loaded game data from {path} ({n} skills)").split(" {")[0]);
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
