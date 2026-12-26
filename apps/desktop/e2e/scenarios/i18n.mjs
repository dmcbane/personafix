// The app in other languages. The made-up one shows what can't be translated yet.
import { readFileSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";

const folder = new URL("../../src/lang/de/", import.meta.url);
const german = Object.assign({}, ...readdirSync(folder).map((f) => JSON.parse(readFileSync(new URL(f, folder), "utf8"))));
const words = {
  en: (text) => text,
  de: (text) => {
    if (typeof german[text] !== "string") throw new Error(`No German for "${text}"`);
    return german[text];
  },
};

/** All that a campaign's file has, without what is new each time: ids, times and dice. */
function stored(path) {
  const file = new DatabaseSync(path, { readOnly: true });
  const tables = file.prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name != '_sqlx_migrations' ORDER BY name").all();
  const rows = tables.map(({ name }) => `${name}: ${JSON.stringify(file.prepare(`SELECT * FROM "${name}"`).all())}`);
  file.close();
  return plain(rows.join("\n"));
}
function plain(text) {
  const ids = new Map();
  return text
    .replace(/[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}/g, (id) => ids.get(id) ?? ids.set(id, `id${ids.size}`).get(id))
    .replace(/SR5 campaign \(\d+\)/g, "SR5 campaign")
    // The dice for the starting nuyen: 5000 + 20 for each point of 1d6.
    .replace(/\b5(020|040|060|080|100|120)\b/g, "nuyen")
    .replace(/rolled \d on 1d6/g, "rolled")
    .replace(/\d{4}-\d\d-\d\d[T ]\d\d:\d\d(:\d\d(\.\d+)?)?(Z|[+-]\d\d:\d\d)?/g, "then");
}
function same(what, english, other) {
  if (english === other) return;
  let at = 0;
  while (english[at] === other[at]) at++;
  const near = (text) => text.slice(Math.max(0, at - 200), at + 200);
  throw new Error(`${what} differs.\nEnglish: ${near(english)}\nGerman: ${near(other)}`);
}

export default ({ page, shot, home, temp }) => {
  const create = async (edition, w = words.en) => {
    await page.click(edition);
    await page.fill(w("Campaign name"), `${edition} campaign`);
    await page.click(w("Create"));
    await page.text(w("New Character"));
    await page.text(w("Loaded game data from {path} ({n} skills)").split(" {")[0]);
    await page.select(w("The rulebook's own rules, with every book"));
  };
  /** Chooses an option by what is stored for it. */
  const pick = (value) =>
    page.until(`option of "${value}"`, (v) => {
      for (const select of document.querySelectorAll("select")) {
        const found = [...select.options].find((o) => (o.value === v || o.value.startsWith(`${v}|`)) && !o.disabled);
        if (!found) continue;
        Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(select, found.value);
        select.dispatchEvent(new Event("change", { bubbles: true }));
        return found.text;
      }
      return null;
    }, value);
  const invoke = (cmd, args) =>
    page.evaluate((cmd, args) => window.__TAURI_INTERNALS__.invoke(cmd, args), cmd, args);
  const expectMarked = async (where, own) => {
    // Sets of house rules have the names that players gave them.
    const sets = await page.evaluate(() => window.__TAURI_INTERNALS__.invoke("list_rule_sets", { edition: "SR5" }));
    own = [...own, ...sets.map((s) => s.name)];
    const left = await page.evaluate(() => window.unmarked());
    const odd = left.filter((text) => !own.some((o) => (o instanceof RegExp ? o.test(text) : o === text)));
    if (odd.length) throw new Error(`Can't be translated ${where}:\n${odd.join("\n")}`);
  };

  /** Waits for what was done in play. */
  const changedInPlay = async (path) => {
    for (let i = 0; i < 100; i++) {
      const file = new DatabaseSync(path, { readOnly: true });
      const found = file.prepare(`SELECT c.id AS character, c.campaign_id AS campaign FROM characters c
        JOIN ledger l ON l.character_id = c.id WHERE l.payload_json LIKE '%Will to Live%'`).get();
      file.close();
      if (found) return found;
      await new Promise((r) => setTimeout(r, 50));
    }
    throw new Error("The quality bought in play isn't stored");
  };

  return {
    "the home screen and the SR5 qualities can be translated": async () => {
      await home("x-marked");
      const names = [/^SR[456]\b/, "personafix", "English", "SR5 campaign", "Street Samurai", /\.srx?$/, /game_data\.db/, /personafix\//];
      await expectMarked("on the home screen", names);
      await page.click("Open settings");
      await page.text("Light background");
      // The languages are in their own words.
      const languages = await page.evaluate(() => [...document.querySelector("label select").options].map((o) => o.text));
      await expectMarked("in the settings", [...names, ...languages, "Fira Code", "OpenDyslexic", "XL"]);
      await page.click("Close settings");
      await create("SR5");
      await expectMarked("in a campaign", names);
      await shot("i18n-marked-home");
      await page.click("Start Building");
      await page.click("Qualities");
      await page.text("Select a quality");
      await shot("i18n-marked-qualities");
      await expectMarked("among the qualities", names);
      for (const quality of ["+ Ambidextrous", "+ Aptitude", "- Allergy", "- Addiction"]) {
        await page.select(quality);
        await expectMarked(`with ${quality}`, names);
      }
    },

    "a character made in German is stored as in English": async () => {
      const made = {};
      for (const [language, w] of Object.entries(words)) {
        await home(language);
        await create("SR5", w);
        await page.select("Elf"); // the same word in both
        await page.fill(w("Character name"), "Same");
        await page.click(w("Start Building"));
        await page.click(w("Qualities"));
        for (const quality of ["Ambidextrous", "Allergy (Common, Mild)"]) {
          await pick(quality);
          if (quality.startsWith("Allergy")) await page.fill(w("Your choice…"), "Pollen");
          await page.click(w("Add"));
        }
        await shot(`i18n-${language}-qualities`);
        await page.click(w("Contacts"));
        await page.click(w("Attributes"));
        await page.click("+", 0);
        await page.click(w("Save Character"));
        await page.click("// Change Qualities");
        await pick("Will to Live");
        await page.click(w("Add"));

        const files = readdirSync(temp, { recursive: true }).map(String).filter((f) => f.endsWith(".srx"));
        const newest = files.map((f) => join(temp, f)).sort((a, b) => statSync(b).mtimeMs - statSync(a).mtimeMs)[0];
        const { campaign, character } = await changedInPlay(newest);
        const json = join(temp, `i18n-${language}.json`);
        const chummer = join(temp, `i18n-${language}.chum5`);
        const before = stored(newest);
        await invoke("export_character_json", { characterId: character, outPath: json });
        await invoke("export_chummer_character", { characterId: character, outPath: chummer });
        await invoke("import_character_json", { campaignId: campaign, filePath: json });
        await invoke("import_chummer_character", { campaignId: campaign, chumPath: chummer, settings: null });
        made[language] = {
          "What is stored": before,
          "The JSON file": plain(readFileSync(json, "utf8")),
          "The Chummer file": plain(readFileSync(chummer, "utf8")),
          "What is stored after the import": stored(newest),
        };
      }
      if (!made.en["What is stored"].includes("Pollen")) throw new Error("The allergy isn't stored");
      for (const [what, english] of Object.entries(made.en)) same(what, english, made.de[what]);
    },

    "names are found and sorted in German, and so are sheets": async () => {
      await home("de");
      await create("SR5", words.de);
      await page.click(words.de("Start Building"));
      await page.click(words.de("Qualities"));
      const names = (await invoke("list_names", { edition: "SR5", language: "de" }))["qualities/qualities"];
      const options = () =>
        page.evaluate(() => [...document.querySelectorAll("select")].at(-1).selectedOptions[0].parentElement.innerText.split("\n").slice(1));
      const bare = (option) => option.replace(/^\s*[+-] /, "").replace(/ \([^()]*\)( — .*)?$/, "");
      const order = new Intl.Collator("de").compare;
      const all = (await options()).map(bare);
      if (all.length < 100) throw new Error(`Only ${all.length} qualities`);
      const wrong = all.findIndex((name, i) => i > 0 && order(all[i - 1], name) > 0);
      if (wrong > 0) throw new Error(`"${all[wrong - 1]}" comes before "${all[wrong]}"`);
      const shown = names["Will to Live"];
      if (!shown || shown === "Will to Live") throw new Error("The quality has no German name");
      for (const search of ["Will to Live", shown]) {
        await page.fill(words.de("Search qualities…"), search);
        const found = (await options()).map(bare);
        if (!found.includes(shown)) throw new Error(`Searching for "${search}" finds ${found}`);
      }
      await page.click(words.de("Save Character"));
      await page.click("⎙ Sheets");
      await page.text(words.de("Character Sheets"));
      await page.until("the pages", () => {
        const all = [...document.querySelectorAll("main img")];
        return document.querySelector('main[aria-busy="false"]') && all.length > 0 && all.every((i) => i.complete);
      });
      await page.text(words.de("Attributes"));
      await shot("i18n-de-sheet");
    },
  };
};
