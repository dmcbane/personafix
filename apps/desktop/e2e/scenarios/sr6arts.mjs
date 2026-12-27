// Runs on the reader's own game data, so entries are found by what they do and none is named here.
import { pick, spend } from "./sr6char.mjs";
import { write } from "./sr6create.mjs";

const qualities = (page) =>
  page.until("the qualities", () => document.querySelectorAll('select[aria-label="Quality"] option').length > 1);

/** Ids of the first infection for humans that lives on Essence, and of two qualities that clash. */
export const entries = (page) =>
  page.until("the entries", () => {
    if (!window.found) {
      window.found = "waiting";
      window.__TAURI_INTERNALS__.invoke("list_sr6_qualities").then(({ offers }) => {
        const all = offers.map((o) => ({ ...o, id: o.quality.id, arts: o.quality.data.arts ?? {} }));
        const infection = all.find((o) => o.arts.infection?.mostEssence && !o.arts.infection.awakens
          && o.arts.infection.optional && o.quality.data.infectedMaximums?.Human);
        const plain = (o) => o && !o.ask && o.prices.length === 1 && o.quality.quality_type === "Positive";
        const clash = all.find((o) => plain(o) && o.arts.forbids?.some((f) => plain(all.find((x) => x.id === f))));
        const other = clash.arts.forbids.find((f) => plain(all.find((x) => x.id === f)));
        window.found = { infection: infection.id, clash: [clash.id, other] };
      });
    }
    return window.found !== "waiting" && window.found;
  });

const choose = (page, id) =>
  page.until("the quality", (i) => {
    const select = document.querySelector('select[aria-label="Quality"]');
    if (![...select.options].some((o) => o.value === i)) return false;
    Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(select, i);
    select.dispatchEvent(new Event("change", { bubbles: true }));
    return true;
  }, id);

const scrollTo = (page, heading) =>
  page.evaluate((h) => {
    [...document.querySelectorAll("h2, h3, button")].find((e) => e.innerText.startsWith(h)).scrollIntoView();
  }, heading);

const add = async (page, id) => {
  await choose(page, id);
  await page.click("Add quality");
};

export default ({ page, shot, newCampaign }) => ({
  async "SR6 qualities: requirements, an infection and a quality path"() {
    await newCampaign("SR6");
    await page.fill("Character name", "Pale");
    await page.click("Start Building");
    await page.text("Each letter is used once");
    await page.click("Qualities");
    await qualities(page);
    const { infection, clash } = await entries(page);

    // Two that can't be had together.
    for (const id of clash) await add(page, id);
    await page.click("Save Character");
    await page.text("don't go together");
    await shot("sr6arts-clash");
    for (let i = 0; i < 2; i++) await page.until("a quality to remove", () => {
      const button = document.querySelector('button[aria-label^="Remove "]');
      button?.click();
      return !!button;
    });

    await choose(page, infection);
    for (const point of ["physical point 1", "physical point 2", "mental point 1", "mental point 2"]) {
      await pick(page, point, 0);
    }
    await pick(page, "Free power", 0);
    await shot("sr6arts-infection");
    await page.click("Add quality");
    await page.text("comes with something else");
    await shot("sr6arts-infected");
    await page.click("Attributes");
    await page.text("Essence: 1.00");
    await shot("sr6arts-attributes");
    await page.click("Gear");
    await spend(page);
    await page.click("Save Character");
    await page.text("// Derived Stats");
    for (let i = 1; i <= 6; i++) {
      await page.click("Apply");
      await page.text(`Karma Earned ${5 + 5 * i}`);
    }

    await page.click("← Characters");
    await page.click("Open");
    await page.text("// Derived Stats");
    await page.click("⚔ Play");
    await page.text("// Powers");
    await page.text("Essence: 1.00");
    await page.click("Drain a point");
    await page.text("Essence: 2.00");
    await scrollTo(page, "// Powers");
    await shot("sr6arts-play");
    await page.click("← Sheet");

    // A power that new characters can't have, and a step on a path.
    await page.click("// Change Qualities");
    await qualities(page);
    const removable = () => document.querySelectorAll('button[aria-label^="Remove "]').length;
    // There is no cure.
    if ((await page.evaluate(removable)) !== 0) throw new Error("An infection can't be removed");
    const power = await page.until("a power", () => {
      const all = [...document.querySelectorAll('select[aria-label="Quality"] option')];
      return all.find((o) => o.value.includes("infectedpowers"))?.value;
    });
    await choose(page, power);
    await page.until("its price", () => /for \d+ karma/.test(document.querySelector('button[aria-label="Add quality"]').innerText));
    await page.click("Add quality");
    await page.until("the power", () => document.querySelectorAll('button[aria-label^="Remove "]').length === 1);
    // Heat starts more paths.
    const steps = () => [...document.querySelectorAll('select[aria-label="Path step"] option')].map((o) => o.value).filter(Boolean);
    const before = await page.evaluate(steps);
    await page.click("// Reputation");
    await pick(page, "What changes", 1);
    await write(page, "By how much", 20);
    await page.click("Change reputation");
    await page.text("Heat: 20");
    await page.until("a new step", (n) => document.querySelectorAll('select[aria-label="Path step"] option[value]:not([value=""])').length > n, before.length);
    const started = (await page.evaluate(steps)).find((s) => !before.includes(s));
    await page.evaluate((value) => {
      const select = document.querySelector('select[aria-label="Path step"]');
      Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(select, value);
      select.dispatchEvent(new Event("change", { bubbles: true }));
    }, started);
    await page.click("Take the step");
    await page.until("the step to be over", (s) => ![...document.querySelectorAll('select[aria-label="Path step"] option')].some((o) => o.value === s), started);
    await pick(page, "Path step", 0);
    await scrollTo(page, "// Change Qualities");
    await shot("sr6arts-path");
    await page.click("// Career Timeline");
    await page.text("Essence: 2.00");
    await scrollTo(page, "// Career Timeline");
    await shot("sr6arts-timeline");
  },

  async "SR6 qualities: an infection in play, and what it does to augmentations"() {
    await newCampaign("SR6");
    await page.fill("Character name", "Late");
    await page.click("Start Building");
    await page.text("Each letter is used once");
    await page.click("Resources A");
    await page.click("Augs");
    for (const kind of ["Cyberware", "Bioware"]) {
      await page.until(`the list of ${kind}`, (k) => {
        [...document.querySelectorAll("button")].filter((b) => b.innerText === k).at(-1)?.click();
        return document.querySelector(`select[aria-label="${k}"]`)?.options.length > 1;
      }, kind);
      await pick(page, kind, 0);
      await page.until("an offer", () => /Cost:\s*[\d,]+¥/.test(document.body.innerText));
      if (kind === "Bioware") {
        const costs = () => document.body.innerText.match(/Cost:\s*([\d,]+)¥/)?.[1];
        const once = await page.evaluate(costs);
        await page.evaluate(() => {
          const field = [...document.querySelectorAll("label")].find((l) => l.innerText.startsWith("Rating")).querySelector("input");
          Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(field, "2");
          field.dispatchEvent(new Event("input", { bubbles: true }));
        });
        await page.until("the price of rating 2", (c) => document.body.innerText.match(/Cost:\s*([\d,]+)¥/)?.[1] !== c, once);
      }
      const essence = () => document.body.innerText.match(/Essence: ([\d.]+)/)?.[1];
      const before = await page.evaluate(essence);
      await page.click("Add");
      await page.until("less Essence", (b) => document.body.innerText.match(/Essence: ([\d.]+)/)?.[1] !== b, before);
    }
    await page.click("Gear");
    await spend(page);
    await page.click("Save Character");
    await page.text("// Derived Stats");
    for (let i = 1; i <= 15; i++) {
      await page.click("Apply");
      await page.text(`Karma Earned ${5 + 5 * i}`);
    }
    await page.click("// Change Qualities");
    await qualities(page);
    const { infection } = await entries(page);
    await choose(page, infection);
    for (const point of ["physical point 1", "physical point 2", "mental point 1", "mental point 2"]) {
      await pick(page, point, 0);
    }
    await pick(page, "Free power", 0);
    await page.click("Add quality");
    await page.click("⚔ Play");
    await page.text("Augmentations and the virus");
    await scrollTo(page, "Augmentations and the virus");
    await shot("sr6arts-virus");
    // The first may be kept or not; the other gets worse, whatever the dice say.
    await page.text("Loses a point of rating");
    await page.until("both to be settled", () => {
      const open = document.querySelector('button[aria-label^="Virus: "]:not([disabled])');
      open?.click();
      return !document.querySelector('button[aria-label^="Virus: "]');
    });
    await page.click("Boost it");
    await page.text("Essence: 0.00");
    await page.text("Dies in ");
    // Body and Willpower against the craving: a boosted Body counts, and so does what weakens it.
    const dice = (n) =>
      page.until(`${n} dice`, (wanted) =>
        [...document.querySelectorAll('button[aria-label^="Use "]')].some((b) => b.innerText === `${wanted} dice`), n);
    const boxes = () => page.evaluate(() => document.querySelectorAll('button[aria-label^="Physical damage box"]').length);
    const state = (part) => page.until(`a state with ${part}`, (p) => {
      const row = [...document.querySelectorAll("label")].find((l) => l.parentElement.innerText.includes(p) && l.querySelector('input[type="checkbox"]'));
      row?.querySelector("input").click();
      return !!row;
    }, part);
    await dice(7);
    await page.click("End of the boosts");
    await page.until("no boost", () => !document.querySelector('button[aria-label="End of the boosts"]'));
    await dice(6);
    const healthy = await boxes();
    await state("no Edge for BOD");
    await dice(2);
    await page.text("No Edge for BOD");
    await scrollTo(page, "// Now");
    await shot("sr6arts-allergy");
    await state("no Edge for BOD");
    await dice(6);
    // Two days of hunger: 4 dice and 2 points of Body.
    await state("BOD -1");
    await dice(3);
    await page.evaluate(() => [...document.querySelectorAll('button[aria-label^="Raise "]')].find((b) => b.closest("div.flex").innerText.includes("BOD -1")).click());
    await dice(0);
    await page.until("a box less", (n) => document.querySelectorAll('button[aria-label^="Physical damage box"]').length === n - 1, healthy);
    await scrollTo(page, "// Now");
    await shot("sr6arts-hunger");
  },
});
