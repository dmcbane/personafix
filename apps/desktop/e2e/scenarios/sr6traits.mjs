// Runs on the reader's own game data, so qualities are found by what they ask, and none is named here.
import { pick, spend } from "./sr6char.mjs";

/** Chooses the first quality that has more prices than levels, such as how bad it is and how common. */
const several = (page) =>
  page.until("a quality with kinds", () => {
    const select = document.querySelector('select[aria-label="Quality"]');
    const kinds = [...(document.querySelector('select[aria-label="Level"]')?.options ?? [])];
    if (kinds.some((o) => o.text.includes(", "))) return select.selectedOptions[0].text;
    if (select.options.length < 3) return "";
    Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set
      .call(select, select.options[select.selectedIndex + 1].value);
    select.dispatchEvent(new Event("change", { bubbles: true }));
    return "";
  });

/** Writes what the chosen quality is about. */
const answer = (page, what) =>
  page.until("the field for what it is about", (w) => {
    const input = document.querySelector('input[placeholder^="Which one?"]');
    if (!input) return false;
    const listed = input.getAttribute("list") && document.getElementById(input.getAttribute("list"))?.querySelector("option");
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(input, w ?? listed?.value ?? "Anything");
    input.dispatchEvent(new Event("input", { bubbles: true }));
    return true;
  }, what);

const added = (page, count) =>
  page.until(`${count} qualities`, (n) => {
    const all = [...document.querySelectorAll('button[aria-label^="Remove "]')];
    return all.length === n;
  }, count);

const button = (page, start) =>
  page.until(`a button "${start}…"`, (s) => {
    const all = [...document.querySelectorAll("button[aria-label]")];
    const found = all.find((b) => b.getAttribute("aria-label").startsWith(s) && !b.disabled);
    found?.scrollIntoView({ block: "center" });
    found?.click();
    return found?.getAttribute("aria-label");
  }, start);

const edge = (page) =>
  page.evaluate(() => Number(document.querySelector('button[aria-label="Spend Edge"]').nextElementSibling.innerText));

/** How many dice a test has now. */
const dice = (page, name) =>
  page.evaluate((n) => parseInt(document.querySelector(`button[aria-label="Roll ${n}"]`).innerText), name);

const becomes = (page, name, wanted) =>
  page.until(`${name} with ${wanted} dice`, (n, w) =>
    parseInt(document.querySelector(`button[aria-label="Roll ${n}"]`)?.innerText) === w, name, wanted);

/** Rolls a test, and checks that so many dice were rolled. */
async function roll(page, name, wanted) {
  await page.click(`Roll ${name}`);
  await page.text(`${name} (${wanted})`);
}

/** The quality of this data that gives dice for a skill, in some cases only. */
const giver = (page) =>
  page.evaluate(async () => {
    const { offers } = await window.__TAURI_INTERNALS__.invoke("list_sr6_qualities");
    for (const { quality } of offers) {
      const line = quality.data?.play?.lines?.find((l) => l.dice > 0 && !l.always);
      if (line) return { id: quality.id, skill: line.at[0], dice: line.dice };
    }
    return null;
  });

/** A quality to remember between sessions, that asks for nothing. */
const quiet = (page) =>
  page.evaluate(async () => {
    const { offers } = await window.__TAURI_INTERNALS__.invoke("list_sr6_qualities");
    return offers.find((o) => !o.ask && o.quality.data?.play?.lines?.some((l) => l.at.includes("Session")))?.quality.id;
  });

async function add(page, id, count) {
  await page.until(`the quality ${id}`, (wanted) => {
    const select = document.querySelector('select[aria-label="Quality"]');
    Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(select, wanted);
    select.dispatchEvent(new Event("change", { bubbles: true }));
    return select.value === wanted;
  }, id);
  await page.click("Add quality");
  await added(page, count);
}

/** Clicks the box next to a text that starts like this; returns the whole text. */
const check = (page, start) =>
  page.until(`a box for "${start}"`, (s) => {
    const label = [...document.querySelectorAll("label")].find((l) => l.innerText.trim().startsWith(s));
    label?.querySelector("input").click();
    return label?.innerText;
  }, start);

const scrollTo = (page, heading) =>
  page.evaluate((h) => {
    [...document.querySelectorAll("h2, button")].find((b) => b.innerText.startsWith(h)).scrollIntoView();
  }, heading);

export default ({ page, shot, newCampaign }) => ({
  async "SR6 qualities: choose, save, reopen, use in play and advance"() {
    await newCampaign("SR6");
    await page.fill("Character name", "Traits");
    await page.click("Start Building");
    await page.text("Each letter is used once");
    await page.click("Attributes");
    for (let i = 0; i < 5; i++) await page.click("Raise body: points");
    for (let i = 0; i < 4; i++) await page.click("Raise charisma: points");
    await page.click("Qualities");
    await page.until("the qualities", () => (document.querySelector('select[aria-label="Quality"]')?.options.length ?? 0) > 1);

    // One that asks for something from a list, one that gives Edge, and one that can be mild or bad.
    await pick(page, "Quality", 0);
    await answer(page);
    await page.click("Add quality");
    await added(page, 1);
    await pick(page, "Quality", 2);
    await page.click("Add quality");
    await added(page, 2);
    const name = await several(page);
    await answer(page, "Dust");
    const kind = await pick(page, "Level", 3);
    await page.click("Add quality");
    await added(page, 3);
    await page.text(`${name} (Dust) ${kind}`);
    const gives = await giver(page);
    if (!gives) throw new Error("No quality gives dice in some cases only");
    await add(page, gives.id, 4);
    await add(page, await quiet(page), 5);
    await shot("sr6traits-choose");

    await page.click("Gear");
    await spend(page);
    await page.click("Save Character");
    await page.text("// Derived Stats");
    await page.click("← Characters");
    await page.click("Open");
    await page.text("// Derived Stats");

    await page.click("⚔ Play");
    await page.text("// Now");
    await page.text("Exposed to Dust");
    // Lose a point first, so that there is room to gain one.
    await page.click("Spend Edge");
    const before = await edge(page);
    await button(page, "Gain 1 Edge from ");
    await page.until("one more Edge", (n) =>
      Number(document.querySelector('button[aria-label="Spend Edge"]').nextElementSibling.innerText) === n + 1, before);

    // A switch for the dice of one test, then a state that takes dice from tests with some attributes.
    const skill = await dice(page, gives.skill);
    await check(page, `+${gives.dice} `);
    await becomes(page, gives.skill, skill + gives.dice);
    await roll(page, gives.skill, skill + gives.dice);
    const body = await dice(page, "Resist damage");
    await check(page, "Exposed to Dust");
    const less = await page.evaluate(() => Number(document.body.innerText.match(/-(\d+) on tests with BOD/)[1]));
    if (body <= less) throw new Error(`${body} dice are too few to see ${less} less`);
    await becomes(page, "Resist damage", body - less);
    await becomes(page, gives.skill, skill + gives.dice);
    await roll(page, "Resist damage", body - less);
    await scrollTo(page, "// Now");
    await shot("sr6traits-play");
    await scrollTo(page, "// Remember");
    await shot("sr6traits-remember");

    // What is on stays on.
    await page.click("← Sheet");
    await page.text("// Derived Stats");
    await page.click("← Characters");
    await page.click("Open");
    await page.click("⚔ Play");
    await becomes(page, "Resist damage", body - less);
    await page.click("← Sheet");

    // Gain one more in play, for twice the karma.
    for (let i = 0; i < 6; i++) {
      await page.click("Apply");
      await page.text(`Karma Earned ${await earned(page, i)}`);
    }
    await page.click("// Change Qualities");
    await page.until("the qualities", () => (document.querySelector('select[aria-label="Quality"]')?.options.length ?? 0) > 1);
    await pick(page, "Quality", 1);
    await page.click("Add quality");
    await page.until("the quality on the sheet", () => document.querySelectorAll('button[aria-label^="Remove "]').length >= 6);
    await scrollTo(page, "// Change Qualities");
    await shot("sr6traits-advance");
  },
});

/** Karma earned after this many more awards of 5. */
let start;
async function earned(page, awards) {
  start ??= await page.evaluate(() =>
    Number(document.body.innerText.replace(/\s+/g, " ").match(/Karma Earned (\d+)/)[1]));
  return awards === 0 ? start : start + 5 * awards;
}
