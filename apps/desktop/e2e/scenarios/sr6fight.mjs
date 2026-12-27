// Runs on the reader's own game data: styles are picked by what they do, and none is named here.
import { spend } from "./sr6char.mjs";

const select = (page, label, value) =>
  page.until(`"${value}" in "${label}"`, (l, v) => {
    const found = document.querySelector(`select[aria-label="${l}"]`);
    if (![...(found?.options ?? [])].some((o) => o.value === v)) return false;
    Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(found, v);
    found.dispatchEvent(new Event("change", { bubbles: true }));
    return true;
  }, label, value);

const earned = (page, karma) =>
  page.until("more karma", (n) => new RegExp(`Karma Earned\\s*${n}\\b`, "i").test(document.body.innerText), karma);

export default ({ page, shot, newCampaign }) => ({
  async "SR6 martial arts: a style with its technique, cheaper Edge, and one more in play"() {
    await newCampaign("SR6");
    await page.fill("Character name", "Mat");
    await page.click("Start Building");
    await page.text("Each letter is used once");
    await page.click("Resources A");
    // A style that makes a use of Edge free, with something else to learn that needs nothing first.
    const style = await page.evaluate(async () => {
      const all = await window.__TAURI_INTERNALS__.invoke("list_martial_arts", { edition: "SR6" });
      const key = (i) => `${i.catalog_id}|${i.choice}`;
      const fits = (a) => a.item.children[0]?.data.art.freeEdge?.length;
      const found = all.arts.find((a) => fits(a));
      const own = found.item.children[0];
      const others = found.options.filter((o) => key(o) !== key(own) && !o.data.art.requires);
      return {
        key: key(found.item), name: found.item.name, own: own.name, use: own.data.art.freeEdge[0], karma: found.item.data.art.karma,
        others: others.slice(0, 2).map((o) => ({ key: key(o), name: o.name, karma: o.data.art.karma, nuyen: Number(o.data.cost) })),
      };
    });
    const [first, second] = style.others;
    await page.click("Skills");
    await select(page, "Learn a style", style.key);
    await page.text(`Comes with ${style.own}`);
    await page.click("Confirm: Learn a style");
    await page.text(`Karma: ${style.karma}/50`);
    await page.text("comes with the style");
    await select(page, `Technique of ${style.name}`, first.key);
    await page.click(`Confirm: Technique of ${style.name}`);
    await page.text(`Karma: ${style.karma + first.karma}/50`);
    await shot("sr6fight-create");
    await page.click("Gear");
    // What was learned isn't among the belongings.
    await page.until("no style in the gear", (n) => !document.body.innerText.includes(n), style.name);
    await spend(page);
    await page.click("Save Character");
    await page.text("// Derived Stats");

    // On top of the 5 that were kept.
    for (const karma of [10, 15]) {
      await page.click("Apply");
      await earned(page, karma);
    }
    // What is left from making the character doesn't pay a teacher.
    await page.until("the field for nuyen", (n) => {
      const label = [...document.querySelectorAll("label")].find((l) => l.innerText === "Nuyen +");
      const input = label?.parentElement.querySelector("input");
      if (!input) return false;
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(input, String(n));
      input.dispatchEvent(new Event("input", { bubbles: true }));
      return true;
    }, second.nuyen);
    await page.until("the nuyen earned", () => {
      const label = [...document.querySelectorAll("label")].find((l) => l.innerText === "Nuyen +");
      const button = label.parentElement.parentElement.querySelector("button");
      if (button.disabled) return false;
      button.click();
      return true;
    });
    await page.until("more nuyen", (n) => Number(document.body.innerText.match(/Nuyen\s*¥([\d,]+)/i)?.[1].replaceAll(",", "")) > n, second.nuyen);
    const about = `Technique of ${style.name}`;
    await page.click("// Karma Improvements");
    await page.text("Available: 15 karma");
    await select(page, about, second.key);
    await page.click(`Confirm: ${about}`);
    await page.text(`Available: ${15 - second.karma} karma`);
    await shot("sr6fight-learn");
    await page.click("// Character Sheet");
    await page.text(second.name);

    await page.click("⚔ Play");
    await page.click("▼ What to spend it on");
    await page.text("Boosts");
    const free = await page.until("something free", () =>
      document.querySelector('[data-edge-use="0"] button[aria-label^="Spend 0 Edge"]')?.innerText);
    if (free !== "0 Edge") throw new Error(`It says ${free}`);
    await page.text("cheaper by a martial arts technique");
    await page.evaluate(() => document.querySelector('[data-edge-use="0"] button[aria-label^="Spend 0 Edge"]').scrollIntoView({ block: "center" }));
    await shot("sr6fight-edge");
  },
});
