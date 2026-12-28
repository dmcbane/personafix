// Runs on the reader's own game data, so entries are picked by position and none is named here.
import { allow } from "./houserules.mjs";
import { followTradition, pick, spend, type } from "./sr6char.mjs";

const filled = (page, label) =>
  page.until(`the list "${label}"`, (l) => document.querySelector(`select[aria-label="${l}"]`)?.options.length > 1, label);

/** Presses the first enabled button whose name starts with this; returns the name. */
const press = (page, start) =>
  page.until(`a button "${start}…"`, (s) => {
    const name = (b) => b.getAttribute("aria-label") ?? b.innerText;
    const found = [...document.querySelectorAll("button")].find((b) => name(b).startsWith(s) && !b.disabled);
    found?.scrollIntoView({ block: "center" });
    found?.click();
    return found && name(found);
  }, start);

/** Chooses what something is for, if it asks. */
const decide = (page, nth = 0) =>
  page.evaluate((n) => {
    const label = [...document.querySelectorAll("label")].find((l) => l.innerText.startsWith("For which one?"));
    const field = label?.querySelector("select, input");
    if (!field) return;
    const options = field.tagName === "SELECT" ? field.options : field.list.options;
    const value = [...options].filter((o) => o.value)[n].value;
    Object.getOwnPropertyDescriptor(Object.getPrototypeOf(field), "value").set.call(field, value);
    field.dispatchEvent(new Event(field.tagName === "SELECT" ? "change" : "input", { bubbles: true }));
  }, nth);

const available = (page) =>
  page.until("the karma left", () => document.body.innerText.match(/Available:\s*(\d+)\s*karma/)?.[1]).then(Number);

async function priorities(page, letters, talent) {
  await page.text("Each letter is used once");
  for (const [table, letter] of Object.entries(letters)) await page.click(`${table} ${letter}`);
  await page.text("// Talent");
  await page.click(talent);
}

async function train(page, skill, ranks) {
  await page.until(skill, (s) =>
    [...document.querySelectorAll('select[aria-label="Skill to add"] option')].find((o) => o.text.startsWith(s))?.value, skill);
  await page.select(skill);
  await page.click("Add skill");
  for (let i = 1; i < ranks; i++) await page.click(`Raise ${skill}: points`);
}

/** Buys the first focus that the shop has for whatever comes first, at Force 1. */
async function buyFocus(page, nth) {
  await page.click("Gear");
  // The tab has the same name.
  await page.click("Gear", 1);
  await filled(page, "Gear");
  await page.until("the foci", () => {
    const select = document.querySelector('select[aria-label="Category"]');
    const foci = [...select.options].find((o) => o.text.startsWith("Foci"));
    if (!foci) return false;
    Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(select, foci.value);
    select.dispatchEvent(new Event("change", { bubbles: true }));
    return true;
  });
  await pick(page, "Gear", nth);
  await page.text("For which one?");
  await decide(page);
  const left = () => document.body.innerText.match(/Nuyen left:\s*(-?[\d,]+)¥/)?.[1];
  const before = await page.until("the nuyen left", left);
  await page.click("Add");
  await page.until("less nuyen", (b) =>
    document.body.innerText.match(/Nuyen left:\s*(-?[\d,]+)¥/)?.[1] !== b, before);
}

async function earn(page, times) {
  for (let i = 1; i <= times; i++) {
    const before = await page.until("the karma", () => document.body.innerText.replace(/\s+/g, " ").match(/Karma Earned (\d+)/i)?.[1]);
    await page.click("Apply");
    await page.until("more karma", (b) =>
      Number(document.body.innerText.replace(/\s+/g, " ").match(/Karma Earned (\d+)/i)?.[1]) > b, Number(before));
  }
}

export default ({ page, shot, newCampaign }) => ({
  async "SR6 optional rules: aspected magicians make preparations in batches, or spend a dram on drain"() {
    for (const [talent, skill] of [["Enchanting", "Enchanting"], ["Sorcery", "Sorcery"]]) {
      await newCampaign("SR6");
      await allow(page, "Aspected magicians can do more");
      await page.fill("Character name", talent);
      await page.click("Start Building");
      await priorities(page, { "Magic/Resonance": "A", Resources: "C" }, `Aspected Magician: ${talent}`);
      await page.click("Skills");
      await train(page, skill, 1);
      await page.click("Gear");
      await page.click("Gear", 1);
      await filled(page, "Gear");
      await page.until("the reagents", () => {
        const select = document.querySelector('select[aria-label="Category"]');
        const found = [...select.options].find((o) => o.text.startsWith("Magical Supplies"));
        if (!found) return false;
        Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(select, found.value);
        select.dispatchEvent(new Event("change", { bubbles: true }));
        return true;
      });
      await pick(page, "Gear", 1);
      await type(page, "Quantity", "20");
      await page.click("Add");
      await spend(page);
      await followTradition(page);
      await filled(page, "spells");
      await pick(page, "spells", 0);
      await page.click("Learn spell");
      await page.click("Save Character");
      await page.text("// Derived Stats");
      await page.click("⚔ Play");
      const drams = () => page.until("the drams", () => document.body.innerText.match(/Reagents \((\d+) drams?\)/)?.[1]).then(Number);
      const had = await drams();
      const spent = (n) => page.until(`${n} drams less`, (left) =>
        Number(document.body.innerText.match(/Reagents \((\d+) drams?\)/)?.[1]) === left, had - n);
      if (talent === "Enchanting") {
        await pick(page, "Spell to prepare", 0);
        await page.click("Raise Reagents for each");
        await page.click("Raise Preparations at once");
        await page.click("Prepare");
        await spent(2);
        await page.text("Drain of preparing");
        await page.click("Drain of the next, 1 left");
        await page.click("Close drain");
        await page.click("Raise Potency");
        await page.click("Keep the preparation");
        await page.until("two of them", () => document.querySelectorAll('button[aria-label^="Trigger "]').length === 2);
        await shot("sr6-batch");
      } else {
        await pick(page, "Spell to cast", 0);
        await page.click("Cast");
        await page.evaluate(() => [...document.querySelectorAll("label")].find((l) => /A dram of reagents for a hit/.test(l.innerText)).click());
        await press(page, "Resist with ");
        await spent(1);
        await shot("sr6-dram");
      }
      await page.click("← Sheet");
      await page.click("← Characters");
    }
  },

  async "SR6 magic: a magician learns, bonds, casts, summons, prepares and initiates"() {
    await newCampaign("SR6");
    await page.fill("Character name", "Tealeaf");
    await page.click("Start Building");
    await priorities(page, { "Magic/Resonance": "A", Skills: "B", Resources: "C" }, "Magician");
    await page.click("Skills");
    for (const skill of ["Sorcery", "Conjuring", "Enchanting", "Astral"]) await train(page, skill, 4);
    await buyFocus(page, 5);
    await spend(page);
    await followTradition(page);
    for (let i = 0; i < 3; i++) {
      await filled(page, "spells");
      await pick(page, "Kind of spell", i);
      await pick(page, "spells", 0);
      await page.click("Learn spell");
      await page.text(`${i + 1} of `);
    }
    await press(page, "Bond ");
    await page.text("1 of ");
    await shot("sr6magic-builder");
    await page.click("Save Character");
    await page.text("// Derived Stats");

    await page.click("← Characters");
    await page.click("Open");
    await page.text("// Derived Stats");
    await page.click("// Character Sheet");
    await page.text("Astral Plane");
    await page.evaluate(() => [...document.querySelectorAll("button")].find((b) => b.innerText.startsWith("// Character Sheet")).scrollIntoView());
    await shot("sr6magic-sheet");

    await earn(page, 10);
    await press(page, "// Magic");
    let left = await available(page);
    const now = (price) => page.until(`${price} karma less`, (n) =>
      document.body.innerText.replace(/\s+/g, " ").includes(`Available: ${n} karma`), (left -= price));
    await filled(page, "spells");
    await pick(page, "spells", 0);
    await page.click("Learn spell");
    await now(5);
    await press(page, "Initiate to grade 1");
    await now(11);
    await filled(page, "metamagic");
    // Some are only for adepts.
    for (let i = 0; ; i++) {
      await pick(page, "metamagic", i);
      const can = await page.until("whether it can be learned", () =>
        document.body.innerText.includes("Only adepts can learn this.") ? "no"
          : !document.querySelector('button[aria-label="Learn metamagic"]').disabled && "yes");
      if (can === "yes") break;
    }
    await page.click("Learn metamagic");
    await page.until("nothing left to learn", () => !document.querySelector('select[aria-label="metamagic"]'));
    await shot("sr6magic-advance");

    await page.click("⚔ Play");
    await page.text("Cast a spell");
    await pick(page, "Spell to cast", 0);
    await page.until("what the spell does", () => document.querySelector("[data-told]")?.innerText.length > 20);
    await page.click("Cast");
    await page.text("Drain of ");
    await page.evaluate(() => document.querySelector('[aria-label="Drain"]').scrollIntoView({ block: "center" }));
    await shot("sr6magic-cast");
    // More than anyone resists.
    for (let i = 0; i < 30; i++) await page.click("Raise Drain");
    await press(page, "Resist with ");
    await press(page, "Take ");
    await page.until("a full box", () =>
      document.querySelector('button[aria-label="Physical damage box 1"] span').className.includes("bg-cyber-red"));
    await page.click("Clear");
    // One that lasts can be kept up.
    await page.until("a spell that lasts", () => {
      if (document.querySelector('button[aria-label="Sustain"]')) return true;
      const select = document.querySelector('select[aria-label="Spell to cast"]');
      const at = (select.selectedIndex + 1) % select.options.length || 1;
      Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(select, select.options[at].value);
      select.dispatchEvent(new Event("change", { bubbles: true }));
      return false;
    });
    await page.click("Sustain");
    await page.text("-2 dice for sustained spells");
    await press(page, "Drop ");
    await page.until("no dice lost", () => !document.body.innerText.includes("dice for sustained spells"));
    await page.click("Sustain");
    await page.text("Sustained spells");

    await filled(page, "Spirit");
    await pick(page, "Spirit", 0);
    for (let i = 0; i < 2; i++) await page.click("Raise Force");
    await page.until("an optional power", () => {
      const more = [...document.querySelectorAll("span")].find((x) => x.innerText.startsWith("1 more power"));
      const box = more?.parentElement.querySelector("input");
      box?.click();
      return !!box;
    });
    await page.click("Roll to summon");
    await page.text("Drain of summoning");
    await page.click("Close drain");
    await page.until("a service", () => {
      const button = document.querySelector('button[aria-label="Raise Services"]');
      button.click();
      return Number(button.previousElementSibling.innerText) > 0;
    });
    await page.click("It arrives");
    await press(page, "Lower services of ");
    await press(page, "Raise services of ");

    await pick(page, "Spell to prepare", 0);
    await page.click("Raise Reagents");
    await page.click("Prepare");
    await page.text("Drain of preparing");
    await page.click("Close drain");
    await page.click("Raise Potency");
    await page.click("Keep the preparation");
    await page.text("hours at full power");
    await shot("sr6magic-play");
    await press(page, "Trigger ");
    await page.until("it is used up", () => !document.body.innerText.includes("hours at full power"));
    await pick(page, "Where initiative is rolled", 0);
    await page.click("Roll Initiative");
    await page.text("Astral initiative");

    await page.click("← Sheet");
    await page.click("⚔ Play");
    await page.text("Sustained spells");
    await press(page, "Send ");
    await page.until("no spirit", () => ![...document.querySelectorAll("button")].some((b) => b.innerText === "Send away"));
  },

  async "SR6 optional rules: another kind of mystic adept, kinds of SIN, and specializations"() {
    const talents = () => page.evaluate(() => [...document.querySelectorAll("button")].filter((b) => /mystic adept/i.test(b.innerText)).length);
    const offered = async (wanted) => {
      await page.click("Qualities");
      await filled(page, "Quality");
      const kinds = await page.evaluate(() =>
        [...document.querySelector('select[aria-label="Quality"]').options].filter((o) => /^(National|Corporate|Criminal) SIN/.test(o.text)).length);
      if (kinds !== wanted) throw new Error(`${kinds} kinds of SIN, not ${wanted}`);
    };
    await newCampaign("SR6");
    await page.click("Start Building");
    await priorities(page, { "Magic/Resonance": "A" }, "Mystic Adept");
    if ((await talents()) !== 1) throw new Error("the other mystic adept is there without its rule");
    await offered(0);

    await newCampaign("SR6");
    await allow(page, "There is another kind of mystic adept", "SINs are national", "A skill can have any number of spec", "Karma can be turned into nuyen in play");
    await page.fill("Character name", "Greywillow");
    await page.click("Start Building");
    await priorities(page, { "Magic/Resonance": "A" }, "Alternate mystic adept");
    await offered(3);
    await page.click("Gear");
    await spend(page);
    await followTradition(page);
    for (let i = 0; i < 2; i++) await page.click("Raise power points");
    await page.text("of 1.00 power points");
    await page.text("Each gives half a power point");
    await shot("sr6-other-mystic");
    await page.click("Save Character");
    await page.text("Alternate mystic adept");
    await page.text("A skill can have any number of specializations, without an expertise first: yes");
    await page.click("// Accounts");
    await page.text("Work for the Man for 2,000¥");
  },

  async "SR6 magic: a mystic adept divides Magic and follows a mentor"() {
    await newCampaign("SR6");
    await page.fill("Character name", "Halfleaf");
    await page.click("Start Building");
    await priorities(page, { "Magic/Resonance": "A" }, "Mystic Adept");
    await page.click("Qualities");
    await filled(page, "Quality");
    await page.until("the quality for mentors", () => {
      const select = document.querySelector('select[aria-label="Quality"]');
      const found = [...select.options].find((o) => o.text.startsWith("Mentor"));
      Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(select, found.value);
      select.dispatchEvent(new Event("change", { bubbles: true }));
      return true;
    });
    await page.click("Add quality");
    await page.click("Gear");
    await spend(page);
    await followTradition(page);
    const allowed = () => page.until("the free spells", () => document.body.innerText.match(/of (\d+) to start with/)?.[1]).then(Number);
    const before = await allowed();
    for (let i = 0; i < 2; i++) await page.click("Raise power points");
    await page.until("four spells less", (n) => document.body.innerText.includes(`of ${n} to start with`), before - 4);
    await filled(page, "mentor spirit");
    await pick(page, "mentor spirit", 0);
    await page.text("For which one?");
    await page.until("the way of an adept", () => {
      const label = [...document.querySelectorAll("label")].find((l) => l.innerText.startsWith("For which one?"));
      const select = label?.querySelector("select");
      const found = [...(select?.options ?? [])].find((o) => o.text.includes("as adept"));
      if (!found) return false;
      Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(select, found.value);
      select.dispatchEvent(new Event("change", { bubbles: true }));
      return true;
    });
    await page.click("Follow mentor spirit");
    await page.text("from a focus or mentor");
    await pick(page, "powers", 0);
    await page.until("the power", () => {
      const button = document.querySelector('button[aria-label="Add power"]');
      const label = [...document.querySelectorAll("label")].find((l) => l.innerText.startsWith("For which one?"));
      const select = label?.querySelector("select");
      if (select && !select.value) {
        Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(select, select.options[1].value);
        select.dispatchEvent(new Event("change", { bubbles: true }));
      }
      if (button.disabled) return false;
      button.click();
      return true;
    });
    await page.text(" PP");
    await shot("sr6magic-adept");
    await page.click("Save Character");
    await page.text("// Derived Stats");
    await page.click("// Character Sheet");
    await page.text("Adept Powers");
  },
});
