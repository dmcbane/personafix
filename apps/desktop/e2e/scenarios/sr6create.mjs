// Runs on the reader's own game data, so entries are picked by position and none is named here.
import { allow } from "./houserules.mjs";
import { followTradition, pick, spend } from "./sr6char.mjs";

/** Chooses the nth way to build a character; `first`: what the list can call the first one. */
export const chooseMethod = (page, nth, first = ["Priority"]) =>
  page.until(`method ${nth}`, (n, first) => {
    const select = [...document.querySelectorAll("select")].find((s) => first.includes(s.options[0]?.text));
    if (!select?.options[n]) return false;
    Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(select, `${n}`);
    select.dispatchEvent(new Event("change", { bubbles: true }));
    return true;
  }, nth, first);

/** What a line of the accounts at the bottom says: used and available. */
const account = (page, label) =>
  page.until(`the account "${label}"`, (l) => {
    const text = document.body.innerText.replace(/\s+/g, " ");
    const found = text.slice(text.lastIndexOf(`${l}: `)).match(/^[^:]*: ([\d,]+)\/([\d,]+)/);
    return found && [found[1], found[2]].map((n) => Number(n.replaceAll(",", "")));
  }, label);

const accountIs = (page, label, used) =>
  page.until(`${used} used of "${label}"`, (l, u) =>
    document.body.innerText.replace(/\s+/g, " ").includes(`${l}: ${u.toLocaleString()}/`), label, used);

/** Clicks and waits until the account says so. */
async function pay(page, button, label, price) {
  const [used] = await account(page, label);
  await page.click(button);
  await accountIs(page, label, used + price);
}

/** Waits until the last check of the character finds no error, except one that says this. */
const noErrors = (page, except = "") =>
  page.until("a character without errors", (x) =>
    (document.body.innerText.match(/\[error\].*/g) ?? []).every((e) => x && e.includes(x)), except);

async function saveAndReopen(page) {
  await page.click("Save Character");
  await page.text("// Derived Stats");
  await page.click("← Characters");
  await page.click("Open");
  await page.text("// Derived Stats");
}

async function earn(page, times) {
  for (let i = 0; i < times; i++) {
    const karma = () => Number(document.body.innerText.replace(/\s+/g, " ").match(/Karma Earned (\d+)/i)?.[1]);
    const before = await page.evaluate(karma);
    await page.click("Apply");
    await page.until("more karma", (b) =>
      Number(document.body.innerText.replace(/\s+/g, " ").match(/Karma Earned (\d+)/i)?.[1]) > b, before);
  }
}

/** Writes in the field with this label or placeholder. */
export const write = (page, label, value) =>
  page.until(`the field "${label}"`, (l, v) => {
    const input = [...document.querySelectorAll("input")].find((i) => i.ariaLabel === l || (i.placeholder === l && !i.value));
    if (!input) return false;
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(input, v);
    input.dispatchEvent(new Event("input", { bubbles: true }));
    return true;
  }, label, value);

/** Makes every choice of a module that is still open, each time another option. */
async function choose(page, place) {
  for (let turn = place; ; turn++) {
    const open = await page.evaluate((p, t) => {
      const mine = [...document.querySelectorAll("select")].filter((s) => / of module /.test(s.ariaLabel ?? ""));
      const empty = mine.find((s) => s.ariaLabel.endsWith(` module ${p}`) && /^(Choice|Alignment)/.test(s.ariaLabel) && !s.value);
      if (!empty) return "";
      // The best attribute and skill are nearly at their highest already.
      const best = [...document.querySelectorAll('select[aria-label^="Best attribute"], select[aria-label^="Strongest skill"]')];
      const full = best.map((s) => s.selectedOptions[0].text);
      const options = [...empty.options].filter((o) => o.value && !o.disabled && !full.some((f) => o.text.startsWith(f)));
      Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(empty, options[t % options.length].value);
      empty.dispatchEvent(new Event("change", { bubbles: true }));
      return empty.ariaLabel;
    }, place, turn);
    if (!open) return;
    await page.until(`an answer to ${open}`, (l) => document.querySelector(`select[aria-label="${l}"]`)?.value, open);
  }
}

/** The contact points that a part of the life has left. */
const pointsLeft = (page, place) =>
  page.evaluate((p) => {
    const field = document.querySelector(`[aria-label="New contact, ${p}"], [aria-label="Contact to improve, ${p}"]`);
    const found = field?.closest("div").innerText.match(/Contact points: (\d+) of (\d+)/);
    return found ? Number(found[2]) - Number(found[1]) : 0;
  }, place);

export default ({ page, shot, newCampaign }) => ({
  async "SR6 optional rules: Edge for each test, a bank, and dice"() {
    await newCampaign("SR6");
    await allow(page, "Edge is back at the attribute with every scene", "Up to 3 Edge can be gained for each test", "Edge above what someone can gain", "Edge can be taken as a die", "There are more Edge actions");
    await page.fill("Character name", "Clover");
    await page.click("Start Building");
    await page.click("Gear");
    await spend(page);
    await saveAndReopen(page);
    await page.click("⚔ Play");
    await page.text("Gained for this test: 0 of 3");
    const bank = (n) => page.until(`${n} in the bank`, (x) => document.querySelector('button[aria-label="Lower Edge in the bank"]').nextSibling.innerText === String(x), n);
    for (let i = 0; i < 5; i++) await page.click("Gain Edge");
    await page.text("Gained for this test: 3 of 3");
    await page.until("the attribute and 3 more", () => document.querySelector("[data-edge]").innerText === "4");
    await bank(2);
    await page.click("New test");
    await page.click("A die instead of Edge");
    await page.text("Next roll: +1 dice");
    await page.text("Gained for this test: 1 of 3");
    await page.click("▼ What to spend it on");
    await page.text("One of these for each action");
    await page.evaluate(() => [...document.querySelectorAll("label")].find((l) => /Paid from the bank/.test(l.innerText)).click());
    await page.click("2 Edge");
    await bank(0);
    await page.until("its own Edge as it was", () => document.querySelector("[data-edge]").innerText === "4");
    await shot("sr6-edge-rules");
    await page.click("Roll Defense");
    await page.text(", +1 by Edge");
    await page.until("no dice left over", () => !document.querySelector("[data-next-dice]"));
    await page.click("New scene");
    await page.until("Edge at the attribute", () => document.querySelector("[data-edge]").innerText === "1");
  },

  async "SR6 optional rules: bleeding, dying and addiction tests"() {
    await newCampaign("SR6");
    await allow(page, "Who takes more Physical damage at once", "Overflow damage kills", "Drugs taken again within two weeks");
    await page.fill("Character name", "Rust");
    await page.click("Start Building");
    await page.click("Gear");
    await spend(page);
    await saveAndReopen(page);
    await earn(page, 2);
    await page.click("⚔ Play");
    const on = (id, is) => page.until(`${is ? "" : "no "}${id}`, (i, there) => !!document.querySelector(`[data-status="${i}"]`) === there, id, is);
    await page.click("Physical damage box 1");
    await on("bleeding", false);
    await page.click("Physical damage box 5");
    await on("bleeding", true);
    await page.click("Physical damage box 4");
    await on("bleeding", false);
    await page.click("Physical damage box 9");
    await on("bleeding", true);
    await on("deaths-door", false);
    // Nothing resists it.
    await page.click("Take it and start the next round");
    await on("deaths-door", true);
    // Body 1: one round is all there is.
    await page.text("Death comes with the end of this round");
    await page.evaluate(() => document.querySelector('[data-status="bleeding"]').scrollIntoView({ block: "center" }));
    await shot("sr6-bleeding");
    await page.click("Clear");
    await on("bleeding", false);
    await on("deaths-door", false);

    const habits = (text, there = true) => page.until(`${there ? "" : "no "}"${text}" with the addictions`, (wanted, is) =>
      document.querySelector("[data-habits]").innerText.replace(/\s+/g, " ").includes(wanted) === is, text, there);
    await page.evaluate(() => { document.querySelector("[data-habits]").open = true; });
    await page.click("Something else that is addictive…");
    await page.fill("What it is, such as hot-sim", "Glow");
    await page.click("Used it");
    await habits("No test is due.");
    await habits("Threshold 1");
    await page.click("Used Glow again");
    await habits("An Addiction Test is due as soon as it wears off.");
    await page.click("Addiction Test: Glow");
    await page.click("Failed: Glow");
    await habits("The lifestyle costs 5 % more a month, and at least 100¥ more.");
    await habits("No test is due.");
    await page.click("Failed: Glow");
    await habits("After 10 days without: rid of it for 8 karma");
    await page.evaluate(() => document.querySelector("[data-habits]").scrollIntoView({ block: "center" }));
    await shot("sr6-addiction");
    await page.click("One level less: Glow");
    await habits("After 5 days without: one level less for 4 karma");
    await habits("rid of it for", false);
    await page.click("One level less: Glow");
    await habits("The lifestyle costs", false);
  },

  async "SR6 optional rules: Strength in a fight, and healing"() {
    await newCampaign("SR6");
    await allow(page, "Close Combat can be rolled with Strength", "Armor turns part", "Skill with implants", "Bioware doesn't make healing harder");
    await page.fill("Character name", "Anvil");
    await page.click("Start Building");
    await page.click("Attributes");
    for (let i = 0; i < 3; i++) await page.click("Raise strength: points");
    await page.click("Skills");
    await page.evaluate(() => {
      const list = document.querySelector('select[aria-label="Skill to add"]');
      const at = [...list.options].findIndex((o) => o.text.startsWith("Close Combat"));
      Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "selectedIndex").set.call(list, at);
      list.dispatchEvent(new Event("change", { bubbles: true }));
    });
    await page.click("Add skill");
    await page.click("Raise Close Combat: points");
    await page.click("Gear");
    await spend(page);
    await saveAndReopen(page);
    await page.click("⚔ Play");
    await page.text("With Strength instead of Agility, in both hands");
    await page.text("Physical to Stun / from blasts");
    const dice = (label) => page.evaluate((l) => Number.parseInt(document.querySelector(`button[aria-label="${l}"]`).innerText), label);
    const [usual, strong] = [await dice("Roll Unarmed"), await dice("Roll Unarmed with Strength")];
    if (strong !== usual + 3) throw new Error(`${strong} dice with Strength, ${usual} without`);
    await page.click("Roll Unarmed with Strength");
    await shot("sr6-strong");
    await page.evaluate(() => [...document.querySelectorAll("details")].find((d) => /First aid/.test(d.innerText)).setAttribute("open", ""));
    await page.text("Threshold 0");
    await page.evaluate(() => [...document.querySelectorAll("label")].find((l) => /treating the implants/.test(l.innerText)).click());
    await page.text("Threshold 6");
    await page.evaluate(() => [...document.querySelectorAll("details")].find((d) => /First aid/.test(d.innerText)).scrollIntoView());
    await shot("sr6-ports");
  },

  async "SR6 optional rules: training for augmentations, or awakening late"() {
    await newCampaign("SR6");
    await allow(page, "The mundane can train", "The mundane can awaken", "Who loses the last");
    await page.fill("Character name", "Tinder");
    await page.click("Start Building");
    await page.click("Gear");
    await spend(page);
    await saveAndReopen(page);
    await earn(page, 6);
    await page.click("Train for grade 1 (11 karma)");
    await page.text("Train for grade 2 (12 karma)");
    if (await page.evaluate(() => document.body.innerText.includes("Awaken (25 karma)"))) {
      throw new Error("someone who trains for augmentations can still awaken");
    }
    await page.evaluate(() => [...document.querySelectorAll("button")].find((b) => /^(Train for|Initiate)/.test(b.innerText))?.scrollIntoView({ block: "center" }));
    await shot("sr6-transhuman");
    await page.click("// Accounts");
    await page.click("Take back: Transhumanism grade 1");
    await page.text("Train for grade 1 (11 karma)");
    await page.click("Awaken (25 karma)");
    await page.until("the training to be gone", () => !document.body.innerText.includes("Train for grade"));
    await page.text("Magician");
    await page.evaluate(() => [...document.querySelectorAll("button")].find((b) => /^(Train for|Initiate)/.test(b.innerText))?.scrollIntoView({ block: "center" }));
    await shot("sr6-awakened");
  },

  async "SR6 priorities whose values add up"() {
    await newCampaign("SR6");
    await page.fill("Character name", "Tally");
    await chooseMethod(page, 1);
    await page.click("Start Building");
    await page.text("Now they add up to 10.");
    await page.click("Magic/Resonance E");
    await page.click("Attributes A");
    await page.click("Skills A");
    await page.click("Resources E");
    await page.click("Metatype E");
    await page.text("add up to 8.");
    await page.text("Priorities add up to 8, not 10");
    await page.click("Resources C");
    await page.text("Now they add up to 10.");
    await page.until("nothing wrong with them", () => !document.body.innerText.includes("Priorities add up"));
    await shot("sr6create-sum");
    await page.click("Attributes");
    for (let i = 0; i < 4; i++) await page.click("Raise body: points");
    await page.click("Gear");
    await spend(page);
    await saveAndReopen(page);
    await earn(page, 6);
    await page.click("// Karma Improvements");
    await page.click("Raise body in play");
    await page.text("Karma Spent 30");
  },

  async "SR6 character points: a mystic adept from start to play"() {
    await newCampaign("SR6");
    await page.fill("Character name", "Barter");
    await chooseMethod(page, 2);
    await page.click("Start Building");
    await page.text("None can be left over");
    await page.click("Mystic Adept");
    await page.text("// Points");
    await page.click("Attributes");
    for (let i = 0; i < 4; i++) await page.click("Raise magic: adjustment");
    for (const name of ["body", "reaction", "logic", "willpower", "charisma"]) {
      for (let i = 0; i < 4; i++) await page.click(`Raise ${name}: points`);
    }
    await page.click("Skills");
    const skill = (await pick(page, "Skill to add", 1)).split(" (")[0];
    await page.click("Add skill");
    for (let i = 0; i < 5; i++) await page.click(`Raise ${skill}: points`);
    await followTradition(page);
    await pick(page, "spells", 0);
    const before = (await account(page, "Karma"))[0];
    await page.click("Learn spell");
    await accountIs(page, "Karma", before + 5);
    await pick(page, "spells", 0);
    await page.click("Learn spell");
    await accountIs(page, "Karma", before + 10);
    await shot("sr6create-points-magic");
    await page.click("Points");
    // One of the two is paid with character points instead.
    await page.click("Raise spells or rituals: of 2 spells or rituals");
    await accountIs(page, "Karma", before + 5);
    await page.click("Raise power points: of 5");
    await page.click("Raise power points: of 5");
    for (;;) {
      const [used, all] = await account(page, "CP");
      if (used >= all) break;
      const raised = await page.evaluate(() => {
        const more = document.querySelector('button[aria-label^="Raise nuyen"]');
        if (!more.disabled) more.click();
        return !more.disabled;
      });
      // More than nuyen can take.
      if (!raised) {
        await page.click("Attributes");
        await page.click("Raise agility: points");
        await page.click("Points");
      }
      await page.until("more used", (u) =>
        Number(document.body.innerText.replace(/\s+/g, " ").match(/CP: (\d+)\//)?.[1]) > u, used);
    }
    await shot("sr6create-points");
    await page.click("Gear");
    await spend(page);
    await noErrors(page);
    await saveAndReopen(page);
    await page.click("// Character Sheet");
    await shot("sr6create-points-sheet");
    await earn(page, 6);
    await page.click("// Karma Improvements");
    await page.click("Raise magic in play");
    await page.text("Karma Spent 30");
    await page.click("// Magic");
    await page.text("of 2.00 power points");
  },

  async "SR6 life path: from birth to play"() {
    await newCampaign("SR6");
    await page.fill("Character name", "Lived");
    await chooseMethod(page, 3);
    await page.click("Start Building");
    await page.text("// Life Path");
    await page.click("Technomancer");
    await write(page, "Nationality", "Below");
    await write(page, "Native language", "Molish");
    await write(page, "Grew up in", "Shaft 9");
    for (let i = 0; i < 4; i++) {
      await page.until("a childhood skill", (n) => {
        const all = [...document.querySelectorAll('button[aria-label^="Childhood: "]')];
        all[n].click();
        return true;
      }, i);
      await page.text(`${i + 1} of 4 skills`);
    }
    await page.until("the strongest skill", () => {
      const select = document.querySelector('select[aria-label^="Strongest skill"]');
      if (select.options.length < 5) return false;
      Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(select, select.options[4].value);
      select.dispatchEvent(new Event("change", { bubbles: true }));
      return true;
    });
    await page.until("the best attribute", () => {
      const select = document.querySelector('select[aria-label^="Best attribute"]');
      Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(select, "charisma");
      select.dispatchEvent(new Event("change", { bubbles: true }));
      return true;
    });
    await write(page, "New contact, coming of age", "Sal");
    await page.click("Add contact, coming of age");
    await page.click("Raise Sal: connection");
    await page.click("Raise Sal: loyalty");
    await page.text("Contact points: 4 of 4");
    await page.evaluate(() => document.querySelector('[aria-label="Nationality"]').scrollIntoView());
    await page.click("Qualities");
    await pick(page, "Quality", 1);
    await page.click("Add quality");
    await page.click("Life");
    const quality = (await pick(page, "Quality of birth", 0)).split(" (")[0];
    await page.until("where the quality is from", (q) =>
      !!document.querySelector(`button[aria-label^="Remove ${q}"][aria-label$="from birth"]`), quality);
    await page.until("no warning about it", () => !document.body.innerText.includes("At birth: choose"));
    await page.evaluate(() => document.querySelector('[aria-label="Nationality"]').scrollIntoView());
    await shot("sr6create-life-early");

    for (let i = 1; i <= 8; i++) {
      const place = `module ${i}`;
      // From all over the list, which ends with what happened to someone.
      await pick(page, "Module to add", i === 8 ? 64 : i * 7);
      await page.click("Add module");
      await page.text(`// Adult life: ${i} of 8`);
      await choose(page, i);
      for (let k = 0; await page.evaluate((p) => [...document.querySelectorAll("input")].some((f) =>
        (f.placeholder === `Knowledge or language, ${p}` || f.placeholder === "Language") && !f.value), place); k++) {
        const own = await page.evaluate((p) => [...document.querySelectorAll("input")].some((f) =>
          f.placeholder === `Knowledge or language, ${p}` && !f.value), place);
        await write(page, own ? `Knowledge or language, ${place}` : "Language", `Lore ${i}.${k}`);
        await page.text("Life Path");
      }
      if (await pointsLeft(page, place)) {
        const improve = await page.evaluate((p) => !document.querySelector(`[aria-label="New contact, ${p}"]`), place);
        if (improve) {
          await pick(page, `Contact to improve, ${place}`, 0);
          await page.click(`Improve contact, ${place}`);
        } else {
          await write(page, `New contact, ${place}`, `Pal ${i}`);
          await page.click(`Add contact, ${place}`);
        }
        const name = improve ? "Sal" : `Pal ${i}`;
        for (let n = 0; await pointsLeft(page, place); n++) {
          const before = await pointsLeft(page, place);
          await page.until(`a point for ${name}`, (l, p) => {
            const row = [...document.querySelectorAll("div")].findLast((d) => d.innerText.startsWith("Contact points") &&
              d.querySelector(`[aria-label$="from ${p}"], [aria-label$=", ${p}"]`));
            const more = [...row.querySelectorAll(`button[aria-label="${l}"]`)].find((b) => !b.disabled);
            more?.click();
            return !!more;
          }, `Raise ${name}: ${n % 2 ? "connection" : "loyalty"}`, place);
          await page.until("fewer points left", () => true);
          if ((await pointsLeft(page, place)) >= before) throw new Error(`No point went to ${name}`);
        }
      }
    }
    await page.evaluate(() => document.querySelector('[aria-label="Earlier: module 5"]').scrollIntoView());
    await shot("sr6create-life-modules");
    await noErrors(page, "nuyen left");
    await page.click("Attributes");
    await page.text("from the life path");
    await page.click("Skills");
    await page.text("Area Knowledge: Shaft 9");
    await shot("sr6create-life-skills");
    await page.click("Contacts");
    const [before] = await account(page, "Karma");
    await page.click("Raise Connection of Sal: karma");
    await accountIs(page, "Karma", before + 1);
    await page.click("Magic");
    await page.click("Gear");
    await spend(page);
    await shot("sr6create-life-gear");
    await saveAndReopen(page);
    await page.click("// Character Sheet");
    await page.text("Shaft 9");
    await page.text("Sal");
    await shot("sr6create-life-sheet");
    await earn(page, 6);
    await page.click("// Karma Improvements");
    await page.click("Raise resonance in play");
    await page.until("the karma spent", () => /Karma Spent [1-9]/i.test(document.body.innerText.replace(/\s+/g, " ")));
    // The contacts of a life can be changed in play as any other, and that can be taken back.
    await page.click("// Contacts");
    await page.click("Favour of Sal for karma");
    await page.text("owes you 1");
    await page.click("// Accounts");
    await page.click("Take back: ");
    await page.until("the favour gone", () => !document.body.innerText.includes("owes you 1"));
  },
});
