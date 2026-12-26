// The saved character, its contacts and its home in other languages: all of it can be translated, it
// has room in German, and what is done in play is stored as in English.
import { readdirSync, statSync } from "node:fs";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { inPictures } from "../pictures.mjs";
import { inWords, words } from "../words.mjs";

// Places in the books, and what the player wrote.
const OWN = [/^\([+-]?\d+ (, -?[\d a-z]+¥)?\) \( , [A-Z0-9]+ \d+\)$/, /^\(?[A-Z0-9]{2,5}( \d+)?\)?$/, "Ada", "Chess", "Cousin", "Clerk", "Met the Johnson", "Saved the block", "The Loft", "Tea ceremony", "Street Samurai", "Bonus", ": Ada"];
// What was taken back is stored as a sentence.
OWN.push("charisma 1 → 2");

export default ({ page, shot, home, temp }) => {
  const { create, expectMarked } = inWords(page);

  /** The first select with this label, with the option at a place. */
  const pick = (label, at) =>
    page.until(`select "${label}"`, (l, n) => {
      const found = [...document.querySelectorAll("select")].find((e) => e.ariaLabel === l && e.options.length > n);
      if (!found) return false;
      Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(found, found.options[n].value);
      found.dispatchEvent(new Event("change", { bubbles: true }));
      return true;
    }, label, at);
  /** The option that is stored as this, in whichever select has it. */
  const choose = (value) =>
    page.until(`option of "${value}"`, (v) => {
      for (const select of document.querySelectorAll("select")) {
        const found = [...select.options].find((o) => (o.value === v || o.value.startsWith(`${v}|`)) && !o.disabled);
        if (!found) continue;
        Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(select, found.value);
        select.dispatchEvent(new Event("change", { bubbles: true }));
        return true;
      }
      return false;
    }, value);
  const write = (placeholder, text) =>
    page.until(`text field "${placeholder}"`, (p, v) => {
      const area = [...document.querySelectorAll("textarea")].find((e) => e.placeholder.startsWith(p));
      if (!area) return false;
      Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, "value").set.call(area, v);
      area.dispatchEvent(new Event("input", { bubbles: true }));
      return true;
    }, placeholder, text);
  /** All that was written down, without ids and times. */
  const ledger = () => {
    const files = readdirSync(temp, { recursive: true }).map((f) => join(temp, String(f))).filter((f) => f.endsWith(".srx"));
    const newest = files.sort((a, b) => statSync(b).mtimeMs - statSync(a).mtimeMs)[0];
    const file = new DatabaseSync(newest, { readOnly: true });
    file.exec("PRAGMA busy_timeout = 5000");
    const events = file.prepare("SELECT payload_json AS event FROM ledger ORDER BY id").all();
    file.close();
    return events.map(({ event }) =>
      event
        .replace(/[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}/g, "id")
        // The dice for the starting nuyen.
        .replace(/"amount":\d+,"reason":"Starting nuyen: (.+), rolled \d+/, "$1")
        .replace(/\d{4}-\d\d-\d\dT[\d:.]+Z?/g, "then"));
  };

  /** Plays one character; `w` gives the words of the language, `n` the names of its game data. */
  const play = async (w, n, look) => {
    const say = (text, values) => Object.entries(values).reduce((all, [k, v]) => all.replace(`{${k}}`, v), w(text));
    /** Opens a part of the page, does something in it and closes it. */
    const section = async (title, name, act, there) => {
      await page.click(`// ${w(title)}`);
      if (there) await page.text(there);
      const show = () =>
        page.until(`"${title}"`, (l) => {
          const found = [...document.querySelectorAll("button")].find((b) => b.innerText.trim().startsWith(l));
          found?.scrollIntoView();
          return !!found;
        }, `// ${w(title)}`);
      await show();
      await look(name);
      if (act) {
        await act();
        await show();
        await look(`${name}-after`);
      }
      await page.click(`// ${w(title)}`);
    };

    await create("SR5", w);
    await page.click(w("Start Building"));
    await page.click(w("Attributes"));
    await page.click("+", 1);
    await page.click(w("Skills"));
    await choose("Pistols");
    await page.click(w("Add"));
    await page.click(w("Contacts"));
    await page.click(w("▼ more about the contact"));
    await page.fill(w("Contact name"), "Ada");
    await page.fill(w("What the contact does"), "Fixer");
    await page.fill(w("How you know each other"), "Cousin");
    await page.fill(w("Hobby or vice"), "Chess");
    await look("contact-form");
    await page.click(w("Add Contact"));
    await page.click(w("Gear"));
    await page.select(n("weapons/weapons", "Ares Predator V"));
    await page.click(w("Add"));
    await page.click(w("Build a lifestyle"));
    await page.fill(w("Name of the place"), "The Loft");
    await pick(w("Lifestyle"), 5);
    await pick(w("Comforts"), 1);
    await look("home");
    await page.click(w("Move in"));
    await page.text(w("paid for {n} month | paid for {n} months", 1));
    await page.click(w("Save Character"));
    await page.text(`// ${w("Derived Stats")}`);
    await look("top");

    for (let i = 0; i < 6; i++) await page.click(w("Apply")); // 5 karma each
    await section("Dice Roller", "dice", async () => {
      await page.click(w("▼ untrained skills and other tests"));
      await page.click(w("Roll"));
    });
    await section("Belongings", "belongings", async () => {
      await page.click(say("Pay a month for {name}", { name: "The Loft" }));
      await page.text(w("paid for {n} month | paid for {n} months", 2));
      await page.click(say("A month passes at {name}", { name: "The Loft" }));
      await page.text(w("paid for {n} month | paid for {n} months", 1));
      await page.click(say("Remove {name}", { name: n("weapons/weapons", "Ares Predator V") }));
      await page.text(say("Remove {name}, with everything in it?", { name: n("weapons/weapons", "Ares Predator V") }));
      await look("remove");
      await page.click(w("Remove"));
    });
    await section("Change Qualities", "qualities");
    await section("Contacts", "contacts", async () => {
      await page.click(say("About {name}", { name: "Ada" }));
      await page.click(say("Change {name}", { name: "Ada" }));
      await page.click(say("Raise {name}", { name: w("Loyalty") }));
      await page.click(w("Save as a reward"));
      await page.text(say("Loyalty {loyalty}", { loyalty: 2 }));
    });
    await section("Reputation", "reputation", async () => {
      await page.fill(w("What for"), "Saved the block");
      await page.click(w("Change reputation"));
      await page.text(w("From play"));
    });
    await section("Calendar", "calendar", async () => {
      await write(w("What happened that week"), "Met the Johnson");
      await page.click(w("Add week"));
      await page.text(say("Week {week} of {year}", { week: 1, year: 2075 }));
    });
    await section("Karma Improvements", "karma", async () => {
      await page.click(say("Raise {name} in play", { name: w("charisma") }));
      await page.text(`${w("Karma Spent")} 10`); // or what follows doesn't know of it
      await page.text(w("Skill groups"));
    });
    await section("Accounts", "accounts", async () => {
      await page.fill(w("What it was for"), "Bonus");
      await page.click(w("Take back: {what}").split("{")[0]);
    });
    await section("Character Sheet", "sheet");
    await section("Description and Pictures", "description");
    await section("Character Notes", "notes");
    await section("Career Timeline", "timeline", undefined, w("Taken back"));
    await page.text(`// ${w("Career")}`);
    return ledger();
  };

  /** Also the forms of what is counted, which `words` leaves alone. */
  const inLanguage = {
    en: (text, n) => (n === undefined ? text : text.split(" | ")[n === 1 ? 0 : 1].replace("{n}", n)),
    de: (text, n) => (n === undefined ? words.de(text) : { 1: "für 1 Monat bezahlt", 2: "für 2 Monate bezahlt" }[n]),
  };

  return {
    "a saved character can be translated": async () => {
      await home("x-marked");
      await play(inLanguage.en, (_, x) => x, (where) => expectMarked(`on ${where}`, OWN));
    },
    "a saved character fits in German, and its career is stored as in English": async () => {
      await home("en");
      const english = await play(inLanguage.en, (_, x) => x, async () => {});
      await home("de");
      const names = await page.evaluate(() => window.__TAURI_INTERNALS__.invoke("list_names", { edition: "SR5", language: "de" }));
      const pictures = inPictures(page, shot);
      const german = await play(inLanguage.de, (kind, x) => names[kind]?.[x] ?? x, (name) => pictures(`view-${name}`));
      for (const [at, event] of english.entries())
        if (event !== german[at]) throw new Error(`Stored differently.\nEnglish: ${event}\nGerman: ${german[at]}`);
      if (english.length < 10 || english.length !== german.length) throw new Error(`${english.length} and ${german.length} events`);
    },
  };
};
