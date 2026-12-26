// Runs on the reader's own game data, so entries are found by what they do and none is named here.
import { pick, spend } from "./sr6char.mjs";
import { write } from "./sr6create.mjs";

const qualities = (page) =>
  page.until("the qualities", () => document.querySelectorAll('select[aria-label="Quality"] option').length > 1);

/** Ids of the first infection for humans that lives on Essence, and of two qualities that clash. */
const entries = (page) =>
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
    await page.text("// Qualities in Play");
    await page.text("Essence: 1.00");
    await page.click("Drain a point");
    await page.text("Essence: 2.00");
    await page.evaluate(() => document.querySelector("details").setAttribute("open", ""));
    await scrollTo(page, "// Qualities in Play");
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
    // What begins without another quality takes Heat.
    await page.text("No step can be taken now");
    await page.click("// Reputation");
    await pick(page, "What changes", 1);
    await write(page, "By how much", 20);
    await page.click("Change reputation");
    await page.text("Heat: 20");
    await pick(page, "Path step", 0);
    await page.click("Take the step");
    await page.until("the step to be over", () => !document.querySelector('button[aria-label="Take the step"]'));
    await pick(page, "Path step", 0);
    await scrollTo(page, "// Change Qualities");
    await shot("sr6arts-path");
    await page.click("// Career Timeline");
    await page.text("Essence: 2.00");
    await scrollTo(page, "// Career Timeline");
    await shot("sr6arts-timeline");
  },
});
