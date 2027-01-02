// The app in other languages. The made-up one shows what can't be translated yet.
import { readFileSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { NAMED, OTHER, inWords, words } from "../words.mjs";

/** All that a campaign's file has, without what is new each time: ids, times and dice. */
function stored(path) {
  const file = new DatabaseSync(path, { readOnly: true });
  file.exec("PRAGMA busy_timeout = 5000");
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
  const { create, expectMarked } = inWords(page);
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
  /** Waits for what was done in play. */
  const changedInPlay = async (path) => {
    for (let i = 0; i < 100; i++) {
      const file = new DatabaseSync(path, { readOnly: true });
      file.exec("PRAGMA busy_timeout = 5000");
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
        const german = (await invoke("list_names", { edition: "SR5", language: "de" }))["cyberware/cyberwares"];
        // In German another thing has the same name, so the English one stands beside it.
        const shown = language === "de" && NAMED ? german["Wired Reflexes"] : "Wired Reflexes";
        const wired = language === "de" && OTHER === "de" ? `${shown} [Wired Reflexes]` : shown;
        const elf = language === "de" ? (await invoke("list_names", { edition: "SR5", language: "de" }))["metatypes/metatypes"].Elf ?? "Elf" : "Elf";
        await page.select(elf);
        await page.fill(w("Character name"), "Same");
        await page.click(w("Start Building"));
        await page.click(`${new Intl.NumberFormat(language === "de" ? OTHER : "en").format(275000)}¥`);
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
        await page.click(w("Skills"));
        await pick("Pistols");
        await page.click(w("Add"));
        await page.click(w("Augs"));
        // Its grade, its rating and the way it is used are chosen among translated words.
        await page.select(wired);
        await pick("Alphaware");
        await page.text(w("Availability"));
        await page.click(w("Add"));
        await page.click(w("Gear"));
        await page.click(w("Drugs"));
        await page.click(w("Make your own"));
        await page.fill(w("Name of the drug"), "Mix");
        await pick("Genius");
        await page.text(w("Availability"));
        await page.click(w("Add"));
        await page.text("Mix");
        await page.click(w("Save Character"));
        await page.click(`// ${w("Change Qualities")}`);
        await pick("Will to Live");
        await page.click(w("Add"));

        const files = readdirSync(temp, { recursive: true }).map(String).filter((f) => f.endsWith(".srx"));
        const newest = files.map((f) => join(temp, f)).sort((a, b) => statSync(b).mtimeMs - statSync(a).mtimeMs)[0];
        const { campaign, character } = await changedInPlay(newest);
        const json = join(temp, `i18n-${language}.json`);
        const chummer = join(temp, `i18n-${language}.chum5`);
        const table = join(temp, `i18n-${language}-table.json`);
        const before = stored(newest);
        await invoke("export_character_json", { characterId: character, outPath: json });
        await invoke("export_chummer_character", { characterId: character, outPath: chummer });
        await invoke("export_tabletop", { characterId: character, outPath: table, target: "Sr5" });
        await invoke("import_character_json", { campaignId: campaign, filePath: json });
        await invoke("import_chummer_character", { campaignId: campaign, chumPath: chummer, settings: null });
        made[language] = {
          "What is stored": before,
          "The JSON file": plain(readFileSync(json, "utf8")),
          "The Chummer file": plain(readFileSync(chummer, "utf8")),
          "The file for tabletops": plain(readFileSync(table, "utf8")),
          "What is stored after the import": stored(newest),
        };
      }
      if (!made.en["What is stored"].includes("Pollen")) throw new Error("The allergy isn't stored");
      for (const bought of ["Alphaware", "Pistols", "Genius"]) {
        if (!made.en["What is stored"].includes(bought)) throw new Error(`${bought} isn't stored`);
      }
      for (const [what, english] of Object.entries(made.en)) same(what, english, made.de[what]);
    },

    "names are found and sorted in German, and so are sheets": async () => {
      await home("de");
      await create("SR5", words.de);
      await page.click(words.de("Start Building"));
      await page.click(words.de("Qualities"));
      const names = (await invoke("list_names", { edition: "SR5", language: "de" }))["qualities/qualities"] ?? {};
      const options = () =>
        page.evaluate(() => [...document.querySelectorAll("select")].at(-1).selectedOptions[0].parentElement.innerText.split("\n").slice(1));
      const bare = (option) => option.replace(/^\s*[+-] /, "").replace(/ \([^()]*\)( — .*)?$/, "");
      const order = new Intl.Collator(OTHER).compare;
      const all = (await options()).map(bare);
      if (all.length < 100) throw new Error(`Only ${all.length} qualities`);
      const wrong = all.findIndex((name, i) => i > 0 && order(all[i - 1], name) > 0);
      if (wrong > 0) throw new Error(`"${all[wrong - 1]}" comes before "${all[wrong]}"`);
      const shown = NAMED ? names["Will to Live"] : "Will to Live";
      if (!shown || (NAMED && shown === "Will to Live")) throw new Error("The quality has no German name");
      for (const search of ["Will to Live", shown]) {
        await page.fill(words.de("Search qualities…"), search);
        const found = (await options()).map(bare);
        if (!found.includes(shown)) throw new Error(`Searching for "${search}" finds ${found}`);
      }
      await page.click(words.de("Save Character"));
      await page.click(words.de("⎙ Sheets"));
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
