// Runs on the reader's own game data, so entries are picked by position and none is named here.

import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { choose, drawn } from "./sheets.mjs";

/** Chooses the nth option that can be chosen of the select with this label; returns its text. */
export const pick = (page, label, nth) =>
  page.until(`choice ${nth} of "${label}"`, (l, n) => {
    const select = document.querySelector(`select[aria-label="${l}"]`);
    const found = [...(select?.options ?? [])].filter((o) => o.value && !o.disabled)[n];
    if (!found) return "";
    Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(select, found.value);
    select.dispatchEvent(new Event("change", { bubbles: true }));
    return found.text;
  }, label, nth);

/** The number after this text on the page. */
const number = (page, before) =>
  page.evaluate((b) => {
    const text = document.body.innerText.replace(/\s+/g, " ");
    return Number(text.slice(text.indexOf(b) + b.length).match(/^\W*(\d+)/)?.[1] ?? NaN);
  }, before);

/** Writes in the field with this label. */
export const type = (page, label, value) =>
  page.until(`the field "${label}"`, (l, v) => {
    const field = [...document.querySelectorAll("label")].find((x) => x.innerText.trim().startsWith(l));
    const input = field?.querySelector("input");
    if (!input) return false;
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(input, v);
    input.dispatchEvent(new Event("input", { bubbles: true }));
    return true;
  }, label, value);

/** A new character can only keep a little nuyen: buys as many of something as it takes. */
export async function spend(page) {
  // Until the priorities are there it is 0.
  const left = Number(await page.until("nuyen to spend", () => {
    const left = document.body.innerText.match(/Nuyen left:\s*(-?[\d,]+)¥/)?.[1].replaceAll(",", "");
    return Number(left) > 1000 && left;
  }));
  await page.click("Ammunition");
  await pick(page, "Ammunition", 0);
  const cost = Number((await page.until("its price", () =>
    document.body.innerText.match(/Cost:\s*([\d,]+)¥/)?.[1])).replaceAll(",", ""));
  // It is sold in tens.
  await type(page, "Quantity", String(Math.floor((left - 1000) / cost) * 10));
  await page.until("a higher price", (c) =>
    Number(document.body.innerText.match(/Cost:\s*([\d,]+)¥/)?.[1].replaceAll(",", "")) > c, cost);
  await page.click("Add");
  await page.until("little nuyen left", () =>
    Number(document.body.innerText.match(/Nuyen left:\s*(-?[\d,]+)¥/)?.[1].replaceAll(",", "")) < 5000);
}

/** Every magician needs one. */
export async function followTradition(page) {
  await page.click("Magic");
  await page.until("the traditions", () =>
    document.querySelector('select[aria-label="tradition"]')?.options.length > 1);
  await pick(page, "tradition", 0);
  await page.click("Follow tradition");
  await page.text("dice against drain");
}

const check = (ok, what) => {
  if (!ok) throw new Error(`wrong: ${what}`);
};
const available = (page) => number(page, "Available:");
const scrollTo = (page, heading) =>
  page.evaluate((h) => {
    [...document.querySelectorAll("button")].find((b) => b.innerText.startsWith(h)).scrollIntoView();
  }, heading);
const top = (page) => page.evaluate(() => window.scrollTo(0, 0));

export default ({ page, shot, newCampaign }) => ({
  async "SR6 character: create, save, reopen and advance"() {
    await newCampaign("SR6");
    await page.fill("Character name", "Sixth");
    await page.click("Start Building");
    await page.text("Each letter is used once");
    await page.click("Magic/Resonance B");
    await page.text("// Talent");
    await page.click("Mystic Adept");
    await shot("sr6char-priorities");

    await page.click("Attributes");
    for (let i = 0; i < 3; i++) await page.click("Raise body: points");
    await page.click("Raise charisma: points");
    await page.click("Raise edge: adjustment");
    await page.click("Raise logic: karma levels");
    await page.text("Karma: 10/50");
    await shot("sr6char-attributes");

    await page.click("Skills");
    const skill = (await pick(page, "Skill to add", 1)).split(" (")[0];
    await page.click("Add skill");
    for (let i = 0; i < 4; i++) await page.click(`Raise ${skill}: points`);
    await page.fill("Specialization of", "Testing");
    await page.click(`Specialize ${skill}`);
    await page.text("Testing (+2)");
    await page.fill("Knowledge or language", "Old songs");
    await page.click("Add knowledge");
    await pick(page, "Kind of knowledge", 2);
    await page.fill("Knowledge or language", "Mumbling");
    await page.click("Add knowledge");
    await page.text("Native language");
    await page.text("Knowledge: 1/");
    await shot("sr6char-skills");

    await page.click("Qualities");
    await pick(page, "Quality", 1);
    await page.click("Add quality");
    await page.until("the chosen quality", () => !!document.querySelector('button[aria-label^="Remove "]'));
    await shot("sr6char-qualities");

    await page.click("Gear");
    await spend(page);
    await page.click("Raise nuyen: karma turned into nuyen");
    await page.click("Augs");
    await page.text("Essence: 6.00");
    await followTradition(page);
    await page.click("Contacts");
    await page.fill("Contact name", "Aunt");
    await page.click("Add Contact");
    await page.text("CON 1");
    await shot("sr6char-contacts");
    await page.click("Save Character");
    await page.text("// Derived Stats");

    const temp = mkdtempSync(join(tmpdir(), "personafix-e2e-"));
    const table = join(temp, "sixth.json");
    await choose(page, table);
    for (const [sheet, words] of [
      ["Roll20: Shadowrun Sixth World", /^(Agility|Reaction|Willpower|Logic|Intuition|Charisma|Magic|Resonance)$/],
      ["Roll20: Shadowrun6th-German", /^(Geschicklichkeit|Reaktion|Willenskraft|Logik|Intuition|Charisma|Magie|Resonanze)$/],
    ]) {
      writeFileSync(table, "");
      await page.click("↓ Tabletop");
      await page.text("Which sheet is the file for?");
      await shot("sr6char-tabletop");
      await page.click(sheet);
      await page.text("Copy the whole text of the file");
      const file = JSON.parse(readFileSync(table).toString());
      check(file.name === "Sixth" && file.contacts[0].name.startsWith("Aunt"), `the character for ${sheet}`);
      check(file.attributes[0].id === "BODY" && file.attributes[0].modifiedValue === 4, `Body for ${sheet}`);
      const speech = file.skills.find((s) => s.id === "language");
      check(speech.name === "Mumbling" && speech.rating === 4, `the native language for ${sheet}`);
      const known = file.skills.filter((s) => s.attribute !== "");
      check(known.length > 0 && known.every((s) => words.test(s.attribute)), `words for ${sheet}`);
    }
    writeFileSync(table, "");
    await page.click("↓ Tabletop");
    await page.click("FoundryVTT: shadowrun6-eden");
    await page.text("Make an actor of the type Player");
    const actor = JSON.parse(readFileSync(table).toString());
    check(actor.type === "Player" && actor.name === "Sixth", "the actor for FoundryVTT");
    const { base, mod } = actor.system.attributes.bod;
    check(base + mod === 4, "Body for FoundryVTT");
    check(actor.items.some((i) => i.type === "contact" && i.name === "Aunt"), "the contact for FoundryVTT");
    rmSync(temp, { recursive: true });

    // Advancement: 5 karma for each new rating, and 5 for a specialization or an expertise.
    for (let i = 1; i <= 13; i++) {
      const before = await number(page, "Karma Earned");
      await page.click("Apply");
      await page.text(`Karma Earned ${before + 5}`);
    }
    await page.click("// Karma Improvements");
    let left = await available(page);
    const pay = async (button, price) => {
      await page.click(button);
      left -= price;
      await page.text(`Available: ${left} karma`);
    };
    await pay("Raise body in play", 25);
    await pay(`Raise ${skill} in play`, 30);
    await pay("Expert in Testing", 5);
    await page.fill("New knowledge or language", "Bars");
    await pay("Learn the knowledge", 3);
    await scrollTo(page, "// Karma Improvements");
    await shot("sr6char-improve");
    await page.click("// Change Qualities");
    await page.until("the qualities to choose", () => !!document.querySelector('select[aria-label="Quality"]'));

    await page.click("← Characters");
    await page.click("Open");
    await page.text("// Derived Stats");
    await page.click("// Character Sheet");
    await page.text("rating 6");
    await page.text("Testing (+3)");
    await page.text("Bars");
    await page.text("Aunt");
    await page.text("Native");
    await page.click("// Karma Improvements");
    await page.text(`Available: ${left} karma`);
    await top(page);
    await shot("sr6char-sheet");
    await scrollTo(page, "// Character Sheet");
    await shot("sr6char-sheet-skills");
    await page.click("// Career Timeline");
    await page.text("Expertise: Testing");

    await page.click("⎙ Sheets");
    await drawn(page);
    await shot("sr6char-paper");
    await page.click("← Back");

    await page.click("⚔ Play");
    await page.text("Major / Minor Actions");
    await page.click("Gain Edge");
    await page.click("Roll Initiative");
    await page.text("score");
    await shot("sr6char-play");
  },

  async "SR6 character: what a metatype and a talent bring, and what is refused"() {
    await newCampaign("SR6");
    // The last metatype that comes with something.
    await page.until("a metatype with qualities of its own", () => {
      const select = document.querySelector("select");
      if (document.body.innerText.includes("Comes with:")) return true;
      if (select.options.length < 2) return false;
      const next = (select.selectedIndex || select.options.length) - 1;
      Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(select, `${next}`);
      select.dispatchEvent(new Event("change", { bubbles: true }));
      return false;
    });
    await shot("sr6char-metatype");
    await page.click("Start Building");
    await page.text("Each letter is used once");
    await page.until("a talent", () => {
      const talent = () => [...document.querySelectorAll("button")].find((b) => b.innerText.startsWith("Aspected Magician: Sorcery"));
      if (talent()) return talent().click(), true;
      const levels = [...document.querySelectorAll('button[aria-label^="Magic/Resonance "]')];
      levels.findLast((b) => b.innerText.startsWith("Rating") && !b.disabled)?.click();
      return false;
    });
    await page.click("Skills");
    await page.until("the magic that an aspected magician can't learn", () => {
      const options = [...document.querySelectorAll('select[aria-label="Skill to add"] option')];
      const open = (name) => options.some((o) => o.text.startsWith(name) && !o.disabled);
      return open("Sorcery") && !open("Conjuring");
    });
    const exotic = await page.until("an exotic skill", () => {
      const options = [...document.querySelectorAll('select[aria-label="Skill to add"] option')];
      return options.find((o) => o.text.startsWith("Exotic"))?.value;
    });
    await page.select(exotic);
    await page.click("Add skill");
    await page.text("say which weapon it is for");
    await shot("sr6char-exotic");
    await page.click("Save Character");
    await page.text("Cannot save");
    await page.fill("Weapon for", "Chair leg");
    await page.click(`Specialize ${exotic}`);
    await page.text("Chair leg (+2)");
    await page.click("Qualities");
    await page.text("from the metatype");
    await shot("sr6char-metatype-qualities");
    await page.click("Gear");
    await spend(page);
    await followTradition(page);
    await page.click("Save Character");
    await page.text("// Derived Stats");
    await page.text("Aspected Magician: Sorcery");
  },
});
