import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pick, spend } from "./sr6char.mjs";

export default ({ page, shot, newCampaign }) => ({
  async "the whole catalogue can be looked through"() {
    await newCampaign("SR5");
    await open(page);
    await page.fill("Part of a name", "reflex");
    await kind(page, "cyberware/cyberwares");
    await first(page);
    await page.text("What the app does with it");
    await page.text("Initiative");
    await shot("editor-look-up");
    for (const edition of ["SR4", "SR6"]) {
      await page.click(edition);
      await kind(page, "gear/gears");
      await first(page);
      await page.text("What is written about it");
      await shot(`editor-look-up-${edition}`);
    }
    await page.click("Back");
    await page.text("New Character");
  },

  async "entries are written, checked, kept and sent"() {
    const dir = mkdtempSync(join(tmpdir(), "personafix-e2e-"));
    try {
      for (const edition of ["SR4", "SR5", "SR6"]) await write(page, shot, newCampaign, edition, join(dir, `${edition}.json`));
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  },

  async "critters are shown and made"() {
    for (const edition of ["SR4", "SR5", "SR6"]) {
      await newCampaign(edition);
      await open(page);
      await page.click("My folders");
      await page.fill("Name of a new folder", "Our zoo");
      await page.click("Make folder");
      await page.text("Nothing is in it yet.");
      await page.click("Look up");
      await kind(page, "critters/metatypes");
      await first(page);
      await page.text("What is written about it");
      await shot(`editor-critter-${edition}`);
      await page.click("Make a new one from it");
      await label(page, "Name", "Fluffy the Third");
      await page.text("It can be used");
      await page.click("Save");
      await page.text("Fluffy the Third");
      await shot(`editor-critter-made-${edition}`);
      await page.click("Back");
      await page.text("New Character");
    }
  },

  async "one thing gets a name, a price and a bonus, and a character bonuses by hand"() {
    for (const edition of ["SR4", "SR5", "SR6"]) await byHand(page, shot, newCampaign, edition);
  },
});

/** Adds the bonus that the open form is for. */
async function bonus(page, edition, value) {
  if (edition === "SR6") {
    await page.click("Add an effect");
    await choose(page, "Add to the effect", "Defense Rating");
    await label(page, "Defense Rating: how much", value);
  } else {
    await choose(page, "Add to What it does", "Initiative");
    await label(page, "Number", value);
  }
}

async function byHand(page, shot, newCampaign, edition) {
  await newCampaign(edition);
  await page.fill("Character name", "Tinker");
  await page.click("Start Building");
  if (edition === "SR5") await page.click("275,000¥");
  if (edition === "SR6") await page.click("Resources A");
  await page.click("Gear");
  await page.click("Armor");
  await page.until("a list of armor", () => document.querySelector('select[aria-label="Armor"]')?.options.length > 1);
  await pick(page, "Armor", 0);
  await page.text("Cost:");
  await page.click("Add");
  const name = await page.until("the armor", () =>
    document.querySelector('button[aria-label^="Change "]')?.getAttribute("aria-label").replace("Change ", ""));
  await page.click(`Change ${name}`);
  await page.until("what is written", () => {
    const own = [...document.querySelectorAll("summary")].find((s) => s.innerText === "Written by hand");
    own?.click();
    return !!own;
  });
  await page.fill("Own name", "Old Faithful");
  await page.fill("Own price", "77");
  await label(page, `Notes on ${name}`, "Won at cards");
  await bonus(page, edition, "2");
  await shot(`editor-one-thing-${edition}`);
  await page.click("Keep what is written");
  await page.text(`Old Faithful (${name})`);
  await page.text("Won at cards");
  await page.text("77¥");
  await page.click("New bonus by hand");
  await label(page, "What the bonus is from", "Blessing");
  await bonus(page, edition, "3");
  await page.click("Keep the bonus");
  await page.text("Blessing");
  await shot(`editor-by-hand-${edition}`);

  if (edition === "SR6") await spend(page);
  await page.click("Save Character");
  await page.text("// Derived Stats");
  await page.click("← Characters");
  await page.click("Open");
  await page.text("// Derived Stats");
  const total = () => page.until("the total", (l) => {
    const text = document.body.innerText.replace(/\s+/g, " ");
    return Number(text.match(new RegExp(`${l}:? (\\d+)`, "i"))?.[1]) || false;
  }, edition === "SR6" ? "Defense Rating" : "Initiative");
  const all = await total();
  await page.click("// Belongings");
  await page.text("Won at cards");
  await page.click("Edit Blessing");
  await label(page, "What the bonus is from", "Curse");
  await page.click("Keep the bonus");
  await page.text("Curse");
  await page.until("its switch", () => {
    const box = document.querySelector('input[aria-label="Counts: Curse"]');
    if (!box || box.disabled) return false;
    box.click();
    return true;
  });
  await page.until("the bonus gone", (l, was) => {
    const text = document.body.innerText.replace(/\s+/g, " ");
    return Number(text.match(new RegExp(`${l}:? (\\d+)`, "i"))?.[1]) === was - 3;
  }, edition === "SR6" ? "Defense Rating" : "Initiative", all);
  await shot(`editor-played-${edition}`);
  if (edition !== "SR6") await brings(page, shot, edition);
  await page.click("← Characters");
}

/** A bonus brings a quality for as long as it counts. */
async function brings(page, shot, edition) {
  const count = () =>
    page.until("its switch", () => {
      const box = document.querySelector('input[aria-label="Counts: Curse"]');
      if (!box || box.disabled) return false;
      box.click();
      return true;
    });
  await page.click("Edit Curse");
  await choose(page, "Add to What it does", "A quality");
  await label(page, "Quality", "Guts");
  await page.click("Keep the bonus");
  await page.click("// Change Qualities");
  const has = (on) =>
    page.until(`Guts ${on ? "there" : "gone"}`, (on) => !!document.querySelector('[aria-label="Remove Guts"]') === on, on);
  await has(false);
  await count();
  await has(true);
  await shot(`editor-brings-${edition}`);
  await count();
  await has(false);
}

async function write(page, shot, newCampaign, edition, file) {
  await newCampaign(edition);
  await open(page);
  await page.click("My folders");
  await page.text(`My folders for ${edition}`);
  await page.fill("Name of a new folder", "Our table");
  await page.click("Make folder");
  await page.text("Nothing is in it yet.");
  await shot(`editor-folder-${edition}`);

  await page.click("Look up");
  await kind(page, "gear/gears");
  await page.click("New entry");
  await page.text("Give it a name");
  await label(page, "Name", "Lucky Spanner");
  await page.text("It can be used");
  if (edition === "SR6") {
    await page.click("Add an effect");
    await choose(page, "Add to the effect", "Defense Rating");
    await page.text("Defense Rating");
  } else {
    await choose(page, "Add to What it does", "Composure");
    await label(page, "Dice", "2");
    await page.text("Composure: +2");
  }
  await page.text("It can be used");
  await page.click("Try");
  await page.text(edition === "SR6" ? "Defense rating" : "Tests: Composure");
  await shot(`editor-new-${edition}`);
  await page.click("Save");

  // One of the book, changed.
  await page.text("New entry");
  await first(page);
  await page.click("Change it");
  await page.text("Nothing is changed yet");
  await choose(page, "Add a field", "", 1);
  await page.click("Show the raw data");
  await shot(`editor-raw-${edition}`);
  await page.click("Show the form");
  await page.text("It can be used");
  await page.click("Save");
  await page.text("Changed by your custom data");
  await page.text("changed by Our table");
  await shot(`editor-changed-${edition}`);

  await page.click("My folders");
  await page.text("2 changes");
  await page.click("▸");
  await page.click("Edit Lucky Spanner");
  await label(page, "Name", "Luckier Spanner");
  await page.text("It can be used");
  await page.click("Save");
  await page.text("Luckier Spanner");
  await page.click("New house rules with it");
  await page.fill("Path of a file, or empty", file);
  await page.click("Export as one file");
  await page.text("Written to");
  if (!JSON.stringify(JSON.parse(readFileSync(file, "utf8"))).includes("Luckier Spanner")) throw new Error("not in the file");
  await page.click("Delete Luckier Spanner");
  await page.text("1 change");
  await page.fill("Path of the file they sent", file);
  await page.click("Import");
  await page.text("You have Our table already.");
  await page.click("Replace mine");
  await page.text("Luckier Spanner");
  await shot(`editor-folder-full-${edition}`);
}

/** Types into the field that a label, or its name for screen readers, belongs to. */
const label = (page, name, value) =>
  page.until(`field ${name}`, (n, v) => {
    const named = [...document.querySelectorAll("label")].find((l) => l.innerText.trim().startsWith(n));
    const input = named?.querySelector("input") ?? document.querySelector(`:is(input, textarea)[aria-label="${n}"]`);
    if (!input) return false;
    Object.getOwnPropertyDescriptor(Object.getPrototypeOf(input), "value").set.call(input, v);
    input.dispatchEvent(new Event("input", { bubbles: true }));
    return true;
  }, name, value);

/** Chooses in the list of this name, by the start of the text or by position. */
const choose = (page, name, text, nth = 0) =>
  page.until(`${text} in ${name}`, (name, text, nth) => {
    const list = document.querySelector(`select[aria-label="${name}"]`);
    const option = [...(list?.options ?? [])].filter((o) => o.text.startsWith(text))[nth];
    if (!option) return false;
    Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(list, option.value);
    list.dispatchEvent(new Event("change", { bubbles: true }));
    return true;
  }, name, text, nth);

async function open(page) {
  await page.click("Look up and edit data");
  await page.text("// Game data");
}

/** Chooses a kind once the list has it. */
const kind = (page, wanted) =>
  page.until(`kind ${wanted}`, (k) => {
    const list = document.querySelector('select[aria-label="Kind"]');
    if (![...(list?.options ?? [])].some((o) => o.value === k)) return false;
    Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(list, k);
    list.dispatchEvent(new Event("change", { bubbles: true }));
    return true;
  }, wanted);

const first = async (page) => {
  await new Promise((done) => setTimeout(done, 600)); // Until the list is the one for what was typed.
  await page.until("an entry", () => {
    const entry = document.querySelector('ul[aria-label="Found"] button');
    entry?.click();
    return !!entry;
  });
};
