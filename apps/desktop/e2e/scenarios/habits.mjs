// Addiction in play: SR5 core p. 77-78 and 414-415, SR4A p. 93 and 256-257.

import { type } from "./sr6char.mjs";

const shows = (page, text, there = true) =>
  page.until(`${there ? "" : "no "}"${text}" with the addictions`, (wanted, is) =>
    document.querySelector("[data-habits]")?.innerText.replace(/\s+/g, " ").includes(wanted) === is, text, there);

const addWeeks = async (page, from, to) => {
  await page.click("// Calendar");
  for (let week = from; week <= to; week++) {
    await page.click("Add week");
    await page.text(`Week ${week} of `);
  }
};

const addOther = async (page, called) => {
  await page.click("Something else that is addictive…");
  await page.fill("What it is, such as hot-sim", called);
  await page.click("Used it");
  await shows(page, called);
};

/** The Stun monitor, once every box is filled: how many it has. */
const full = (page) =>
  page.until("the Stun monitor is full", () => document.body.innerText.match(/Stun\s+(\d+)\/\1(?!\d)/)?.[1]).then(Number);

/** The dice that a button of the card offers. */
const dice = (page, label) =>
  page.until(`the dice of ${label}`, (l) => {
    const text = document.querySelector("[data-habits]")?.innerText.replace(/\s+/g, " ") ?? "";
    return text.match(new RegExp(`${l}: (\\d+) dice`))?.[1];
  }, label);

export default ({ page, shot, newCampaign }) => ({
  async "SR5 addiction: a drug starts the clock, and failed tests make it worse"() {
    await newCampaign("SR5");
    await page.click("Start Building");
    await page.click("Gear");
    await page.click("Drugs");
    await page.select("Jazz");
    await page.click("Add");
    await page.click("Save Character");
    await page.text("// Derived Stats");
    await addWeeks(page, 1, 1);
    await page.click("⚔ Play");
    await page.click("Take Jazz");
    await shows(page, "An Addiction Test is due in ");
    await page.click("Passed: Jazz");
    await shows(page, "Failed: Addiction (Mild)");
    await page.click("Failed: Jazz");
    await shows(page, "Failed: Addiction (Moderate)");
    await shows(page, "Cravings every 4 weeks");
    await page.click("Failed: Jazz");
    await shows(page, "Failed: Addiction (Severe)");
    await shows(page, "Cravings every 2 weeks");
    const before = Number(await dice(page, "Craving: physical"));
    await page.click("Withdrawal: Jazz");
    await shows(page, "−4 on tests with ");
    // The same dice: what withdrawal takes is what a craving takes.
    if (Number(await dice(page, "Craving: physical")) !== before) throw new Error("withdrawal counts twice");
    await page.evaluate(() => document.querySelector("[data-habits]").scrollIntoView({ block: "center" }));
    await shot("habits");
    // The next dose ends it.
    await page.click("Used Jazz again");
    await shows(page, "−4 on tests with ", false);
  },

  async "SR5 overdose: a second dose on top of the first"() {
    await newCampaign("SR5");
    await page.click("Start Building");
    await page.click("Gear");
    await page.click("Drugs");
    await page.select("Cram");
    await page.click("Add");
    await page.select("Jazz");
    await type(page, "Quantity", "3");
    await page.click("Add");
    await page.click("Save Character");
    await page.text("// Derived Stats");
    await page.click("⚔ Play");
    await page.click("Take Jazz");
    await page.text("Stun against Body + Willpower (SR5 p. 415)");
    await page.click("Take Cram");
    await page.text("Overdose of Cram");
    await page.evaluate(() => document.querySelector('[data-testid="overdose"]').scrollIntoView({ block: "center" }));
    await shot("overdose");
    const stun = () => page.evaluate(() => Number(document.body.innerText.match(/Stun\s+(\d+)\/\d+/)[1]));
    if ((await stun()) !== 0) throw new Error("hurt before anybody said so");
    // Whatever was rolled, the player says what comes of it.
    await page.click("Take 12 Stun");
    // One of two that the monitor can't take is Physical (p. 170).
    const boxes = await full(page);
    const over = Math.floor((12 - boxes) / 2);
    await page.until(`${over} Physical`, (n) => new RegExp(`Physical\\s+${n}/`).test(document.body.innerText), over);
    await page.until("the overdose is dealt with", () => !document.querySelector('[data-testid="overdose"]'));
    await page.click("Take another Jazz");
    await page.text("2 doses working now");
    await page.text("Overdose of Jazz");
    await page.click("No damage");
    await page.click("Jazz wears off");
  },

  async "SR4 overdose: a box for as many doses as Body, and all that is too much is Physical"() {
    await newCampaign("SR4");
    await page.click("Start Building");
    await page.click("Gear");
    await page.click("Gear", 1);
    await page.select("Jazz");
    await type(page, "Quantity", "3");
    await page.click("Add");
    await page.click("Save Character");
    await page.text("// Derived Stats");
    await page.click("⚔ Play");
    const boxes = await page.evaluate(() => document.querySelectorAll('[aria-label^="Stun damage box"]').length);
    await page.click(`Stun damage box ${boxes}`);
    await full(page);
    await page.click("Take Jazz");
    await page.text("By the guideline of SR4A p. 257");
    await page.click("Take another Jazz");
    await page.click("Take 1 Stun");
    await page.until("the box is Physical", () => /Physical\s+1\//.test(document.body.innerText));
  },

  async "SR4 addiction: the gamemaster says when, and it can be taken back"() {
    await newCampaign("SR4");
    await page.click("Start Building");
    await page.click("Save Character");
    await page.text("// Derived Stats");
    await page.click("⚔ Play");
    await page.evaluate(() => { document.querySelector("[data-habits]").open = true; });
    await addOther(page, "Glow");
    await shows(page, "The gamemaster says when a test is due.");
    await shows(page, "Threshold 1");
    await page.click("Failed: Glow");
    await shows(page, "Failed: Addiction (Moderate)");
    await page.click("Withdrawal: Glow");
    await shows(page, "The gamemaster can take dice");
    await page.evaluate(() => document.querySelector("[data-habits]").scrollIntoView({ block: "center" }));
    await shot("habits-sr4");
    await page.click("Stop following Glow");
    await shows(page, "Glow", false);
  },
});
