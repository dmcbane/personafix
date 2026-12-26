// Runs on the reader's own game data, so entries are picked by position and none is named here.
import { followTradition, pick } from "./sr6char.mjs";

/** Chooses the option whose text passes the test, in the select with this label. */
const choose = (page, label, part) =>
  page.until(`"${part}" in "${label}"`, (l, p) => {
    const select = document.querySelector(`select[aria-label="${l}"]`);
    const found = [...(select?.options ?? [])].find((o) => o.text.includes(p) && !o.disabled);
    if (!found) return false;
    Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(select, found.value);
    select.dispatchEvent(new Event("change", { bubbles: true }));
    return true;
  }, label, part);

/** Chooses the nth of the ways to make a character that are for another level of play. */
const level = (page, nth) =>
  page.until(`level ${nth}`, (n) => {
    const select = [...document.querySelectorAll("select")].find((s) => s.options[0]?.text === "Priority");
    const found = [...(select?.options ?? [])].filter((o) => o.text.startsWith("Priority, "))[n];
    if (!found) return false;
    Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(select, found.value);
    select.dispatchEvent(new Event("change", { bubbles: true }));
    return true;
  }, nth);

const show = (page, heading) =>
  page.evaluate((h) => {
    [...document.querySelectorAll("h2, h3, button")].find((e) => e.innerText.startsWith(h)).scrollIntoView();
  }, heading);

async function train(page, skill, ranks) {
  await choose(page, "Skill to add", skill);
  await page.click("Add skill");
  for (let i = 1; i < ranks; i++) await page.click(`Raise ${skill}: points`);
}

export default ({ page, shot, newCampaign }) => ({
  async "SR6 street level: letters twice, a focus of one's own, and dumpshock"() {
    await newCampaign("SR6");
    await page.fill("Character name", "Low");
    await level(page, 0);
    await page.click("Start Building");
    await page.text("The letters to use are");
    // The highest there is.
    await page.click("Magic/Resonance B");
    await page.text("// Talent");
    await page.click("Magician");
    await page.click("Resources E");
    await shot("sr6rest-street");
    await page.click("Skills");
    for (const skill of ["Sorcery", "Enchanting"]) await train(page, skill, 4);
    await page.click("Gear");
    await page.click("Gear", 1);
    await choose(page, "Category", "ommlink");
    // One that leaves enough for a formula, and no more than can be kept.
    for (let i = 0; ; i++) {
      await pick(page, "Gear", i);
      const [left, cost] = await page.until("an offer", () => {
        const number = (label) => document.body.innerText.match(new RegExp(`${label}:\\s*([\\d,]+)¥`))?.[1].replaceAll(",", "");
        return number("Cost") && [number("Nuyen left"), number("Cost")].map(Number);
      });
      if (left - cost > 4900 || left - cost < 1500) continue;
      await page.click("Add");
      await page.until("less nuyen", (l) => !document.body.innerText.includes(`${l.toLocaleString()}¥`), left);
      break;
    }
    await followTradition(page);
    await page.click("Save Character");
    await page.text("// Derived Stats");
    await page.click("← Characters");
    await page.click("Open");
    await page.text("// Derived Stats");

    await page.click("⚔ Play");
    await pick(page, "Focus to make", 1);
    await page.until("what it is for", () => {
      const label = [...document.querySelectorAll("label")].find((l) => l.innerText.startsWith("For which one?"));
      const field = label?.querySelector("select, input");
      if (!field) return !!document.querySelector('button[aria-label="Buy the formula"]:not([disabled])');
      const options = field.tagName === "SELECT" ? field.options : field.list.options;
      const value = [...options].filter((o) => o.value)[0].value;
      Object.getOwnPropertyDescriptor(Object.getPrototypeOf(field), "value").set.call(field, value);
      field.dispatchEvent(new Event(field.tagName === "SELECT" ? "change" : "input", { bubbles: true }));
      return true;
    });
    await pick(page, "What the focus is made of", 0);
    const crafts = () => !document.querySelector('button[aria-label="Craft the focus"]').disabled;
    if (await page.evaluate(crafts)) throw new Error("It takes a formula");
    await page.click("Buy the formula");
    await page.text("You have its formula");
    await page.until("the formula to be enough", crafts);
    await page.evaluate(() => document.querySelector('[aria-label="Craft the focus"]').scrollIntoView({ block: "center" }));
    await shot("sr6rest-enchant");
    await page.click("Craft the focus");
    await page.text("Drain of making");
    await page.click("Close drain");
    while (await page.evaluate(() => document.querySelector('button[aria-label="Lower Force reached"]').disabled)) {
      await page.click("Raise Force reached");
    }

    // Out of VR the hard way.
    await choose(page, "Where initiative is rolled", "hot");
    await page.click("Thrown out of VR");
    await page.text("Dumpshock: 3 Physical");
    await page.text("No Edge can be gained or spent: Dumpshock");
    await page.until("no Edge", () =>
      ["Gain Edge", "Spend Edge"].every((l) => document.querySelector(`button[aria-label="${l}"]`).disabled));
    await show(page, "// Edge");
    await shot("sr6rest-edge");
    await show(page, "// Matrix");
    await shot("sr6rest-dumpshock");
    await page.click("Close dumpshock");
    await page.until("the switch", () => {
      const box = [...document.querySelectorAll("label")].find((l) => l.innerText.trim() === "Dumpshock")?.querySelector("input");
      box?.click();
      return !!box;
    });
    await page.click("Spend Edge");
  },
});
