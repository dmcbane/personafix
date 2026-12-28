// Runs on the reader's own game data: gear is picked by category and position, and no entry is named
// here.
import { around } from "./matrix5.mjs";
import { pick, spend, type } from "./sr6char.mjs";

/** Picks the option that has this in its text. */
const about = async (page, label, text) =>
  choose(page, label, await page.until(`"…${text}…" in "${label}"`, (l, t) =>
    [...(document.querySelector(`select[aria-label="${l}"]`)?.options ?? [])].find((o) => o.text.includes(t))?.text, label, text));

/** Picks the option with this text. */
const choose = (page, label, text) =>
  page.until(`"${text}" in "${label}"`, (l, t) => {
    const select = document.querySelector(`select[aria-label="${l}"]`);
    const found = [...(select?.options ?? [])].find((o) => o.text === t || o.value === t);
    if (!found) return false;
    Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(select, found.value);
    select.dispatchEvent(new Event("change", { bubbles: true }));
    return true;
  }, label, text);

/** Clicks the first enabled button whose label starts like this, and says what it was. */
const press = (page, start) =>
  page.until(`a button "${start}…"`, (s) => {
    const all = [...document.querySelectorAll("button[aria-label]")];
    const found = all.find((b) => b.getAttribute("aria-label").startsWith(s) && !b.disabled);
    found?.scrollIntoView({ block: "center" });
    found?.click();
    return found?.getAttribute("aria-label");
  }, start);

/** Opens a list of the shop, which can have the name of a tab. */
const kind = (page, name) =>
  page.until(`the list of ${name}`, (n) => {
    const last = [...document.querySelectorAll("button")].filter((b) => b.innerText === n).at(-1);
    last?.click();
    return !!document.querySelector(`select[aria-label="${n}"]`);
  }, name);

const offered = (page) =>
  page.until("an offer", () => /Cost:\s*[\d,]+¥/.test(document.body.innerText));

/** Buys the nth entry of a category, and says what it is called. */
async function buy(page, category, nth, kind = "Gear") {
  await choose(page, "Category", category);
  const name = await pick(page, kind, nth);
  await offered(page);
  await page.click("Add");
  await page.text(name);
  return name;
}

/** Learns a skill at this rank. */
async function learn(page, skill, rank) {
  await choose(page, "Skill to add", skill);
  await page.click("Add skill");
  for (let i = 1; i < rank; i++) await page.click(`Raise ${skill}: points`);
}

/** The value of one of the persona's attributes. */
const persona = (page, name, wanted) =>
  page.until(`${name} ${wanted ?? ""}`, (n, w) => {
    const now = document.querySelector(`[data-attribute="${n}"]`)?.innerText;
    return now !== undefined && (w === null || Number(now) === w) && (Number(now) || "0");
  }, name, wanted ?? null);

export default ({ page, shot, newCampaign }) => ({
  async "SR6 decker: devices, programs and actions, saved and reopened"() {
    await newCampaign("SR6");
    await page.fill("Character name", "Glitch");
    await page.click("Start Building");
    await page.text("Each letter is used once");
    await page.click("Resources A");
    await page.click("Attributes");
    for (let i = 0; i < 3; i++) await page.click("Raise logic: points");
    await page.click("Skills");
    await learn(page, "Electronics", 3);
    await learn(page, "Cracking", 2);
    await page.click("Gear");
    await page.text("Nuyen left");
    await kind(page, "Gear");
    const deck = await buy(page, "Cyberdecks", 1);
    await buy(page, "Commlinks", 5);
    await press(page, `Add a part to ${deck}`);
    await page.text("Adding to");
    for (const nth of [6, 7]) {
      await choose(page, "Category", "Software");
      await pick(page, "Gear", 1);
      await page.until("its programs", (n) => {
        const label = [...document.querySelectorAll("label")].find((l) => l.innerText.startsWith("For which one?"));
        const select = label?.querySelector("select");
        if (!select) return false;
        Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(select, select.options[n].value);
        select.dispatchEvent(new Event("change", { bubbles: true }));
        return true;
      }, nth);
      await offered(page);
      await page.click("Add");
    }
    await shot("sr6matrix-gear");
    await page.click("Done");
    await spend(page);
    await page.click("Save Character");
    await page.text("// Derived Stats");
    await page.click("⚔ Play");
    await page.text("// Matrix");
    const attack = await persona(page, "Attack");
    const firewall = await persona(page, "Firewall");
    const processing = await persona(page, "Data Processing");
    await choose(page, "Swap Attack", "with Firewall");
    await persona(page, "Attack", firewall);
    await persona(page, "Firewall", attack);
    for (let i = 0; i < 2; i++) await page.until("a program to run", (n) => {
      const all = [...document.querySelectorAll('input[aria-label^="Run "]')];
      if (all.filter((p) => p.checked).length < n) return false;
      const next = all.find((p) => !p.checked && !p.disabled);
      next?.click();
      return !!next;
    }, i);
    await page.text("Running 2 of ");
    await persona(page, "Data Processing", processing + 1);
    await page.click("Illegal actions");
    await press(page, "Overwatch Score +3");
    await page.text("3/40");
    await shot("sr6matrix-play");
    await page.click("← Sheet");
    await page.click("← Characters");
    await page.click("Open");
    await page.click("⚔ Play");
    await persona(page, "Attack", firewall);
    await page.text("3/40");
    await page.text("Running 2 of ");
  },

  async "SR6 technomancer: forms, submersion, sprites and fading, saved and reopened"() {
    await newCampaign("SR6");
    await page.fill("Character name", "Whisper");
    await page.click("Start Building");
    await page.text("Each letter is used once");
    await page.click("Magic/Resonance B");
    await page.click("Technomancer");
    await page.click("Attributes");
    for (let i = 0; i < 2; i++) await page.click("Raise logic: points");
    await page.click("Raise charisma: points");
    await page.click("Raise willpower: points");
    await page.click("Skills");
    await learn(page, "Electronics", 2);
    await learn(page, "Tasking", 3);
    await page.click("Magic");
    await page.text("0 of ");
    // The first form needs no choice, the second does, and so does the fifth.
    await pick(page, "Complex form", 0);
    await page.click("Learn complex form");
    await page.text("1 of ");
    // Another talent gives them back.
    await page.click("Priority");
    await page.click("Adept");
    await page.click("Technomancer");
    await page.click("Magic");
    await page.text("0 of ");
    await pick(page, "Complex form", 0);
    await page.click("Learn complex form");
    await page.text("1 of ");
    await pick(page, "Complex form", 0);
    await page.text("Known already.");
    await pick(page, "Complex form", 4);
    await page.text("Choose what it is for.");
    await page.until("its attribute", () => {
      const label = [...document.querySelectorAll("label")].find((l) => l.innerText.startsWith("For which one?"));
      const select = label?.querySelector("select");
      if (!select) return false;
      Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(select, select.options[1].value);
      select.dispatchEvent(new Event("change", { bubbles: true }));
      return true;
    });
    await page.click("Learn complex form");
    await page.text("2 of ");
    await shot("sr6matrix-forms");
    await page.click("Gear");
    await spend(page);
    await page.click("Save Character");
    await page.text("// Derived Stats");

    for (let i = 1; i <= 6; i++) {
      await page.click("Apply");
      await page.until("more karma", (n) => new RegExp(`Karma Earned\\s*${n}\\b`, "i").test(document.body.innerText), 5 * i);
    }
    await page.click("// Resonance");
    await page.until("the forms", () => document.querySelectorAll('select[aria-label="Complex form"] option').length > 3);
    await pick(page, "Complex form", 8);
    await page.click("Learn complex form");
    await page.text("Available: 30 karma");
    await page.click("Submerge");
    await page.text("Submersion: grade 1");
    await page.text("Available: 19 karma");
    await page.text("Resonance can go to 7.");
    await pick(page, "Echo", 4);
    await page.click("Learn echo");
    await page.until("no more echoes to learn", () => !document.querySelector('select[aria-label="Echo"]'));
    await page.evaluate(() => [...document.querySelectorAll("button")].find((b) => b.innerText.startsWith("// Resonance")).scrollIntoView());
    await shot("sr6matrix-submersion");

    await page.click("⚔ Play");
    await page.text("Living persona");
    await pick(page, "Connected with", 0);
    await page.until("the initiative in VR", () => document.querySelector('select[aria-label="Where initiative is rolled"]')?.value);
    const attack = await persona(page, "Attack");
    await page.click("Raise Attack: on Attack");
    await persona(page, "Attack", attack + 1);
    await press(page, "Fading of ");
    await page.click("Take fading");
    await page.text("Sprites");
    await type(page, "Net hits", "1");
    await press(page, "Sustain ");
    await page.text("Sustained forms take 2 dice from every other test.");
    await persona(page, "Attack", attack + 2);
    await pick(page, "Kind of sprite", 0);
    await type(page, "Level", "2");
    await type(page, "Net hits of compiling", "2");
    await type(page, "Hits of the sprite against compiling", "1");
    await page.click("Finish compiling");
    await page.text(", level 2");
    await page.text("Fading 1 from compiling");
    await press(page, "Register ");
    await type(page, "Net hits of registering", "1");
    await page.until("the sprite's Overwatch Score", () => {
      const up = document.querySelector('button[aria-label^="Overwatch Score of "][aria-label$=" +1"]');
      if (document.body.innerText.includes("Overwatch 1")) return true;
      up.click();
      return false;
    });
    await page.click("Registered");
    await page.text("3 tasks");
    await page.text("Fading 2 from registering");
    await page.click("Take fading");
    await shot("sr6matrix-technomancer");

    await page.click("← Sheet");
    await page.click("← Characters");
    await page.click("Open");
    await page.click("⚔ Play");
    await persona(page, "Attack", attack + 2);
    await page.text("registered");
    await page.text("3 tasks");
    await page.text("Overwatch 0");
    await page.until("the same way of being connected", () => document.querySelector('select[aria-label="Connected with"]')?.value);
  },

  async "SR6 rigger: a console, a drone with an autosoft and a control rig"() {
    await newCampaign("SR6");
    await page.fill("Character name", "Throttle");
    await page.click("Start Building");
    await page.text("Each letter is used once");
    await page.click("Resources A");
    await page.click("Attributes");
    for (let i = 0; i < 3; i++) await page.click("Raise intuition: points");
    await page.click("Skills");
    await learn(page, "Piloting", 3);
    await page.click("Gear");
    await page.text("Nuyen left");
    await kind(page, "Vehicles");
    await about(page, "Category", "Drones");
    const drone = await pick(page, "Vehicles", 0);
    await offered(page);
    await page.click("Add");
    await page.text(drone);
    await kind(page, "Gear");
    await about(page, "Category", "Console");
    const desk = await pick(page, "Gear", 0);
    await offered(page);
    await page.click("Add");
    await press(page, `Add a part to ${desk}`);
    await page.text("Adding to");
    await choose(page, "Category", "Software");
    await pick(page, "Gear", 0);
    const soft = await page.until("an autosoft for the drone", (d) => {
      const label = [...document.querySelectorAll("label")].find((l) => l.innerText.startsWith("For which one?"));
      const mine = [...(label?.querySelectorAll("option") ?? [])].find((o) => o.value.endsWith(`: ${d}`));
      if (!mine) return "";
      const input = label.querySelector("input");
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(input, mine.value);
      input.dispatchEvent(new Event("input", { bubbles: true }));
      return mine.value;
    }, drone);
    await offered(page);
    await page.click("Add");
    await page.text(soft);
    await page.click("Done");
    await page.click("Augs");
    await kind(page, "Cyberware");
    await about(page, "Category", "Head");
    await pick(page, "Cyberware", 1);
    await offered(page);
    await page.click("Add");
    await page.text("Essence: 5.00");
    await page.click("Gear");
    await spend(page);
    await page.click("Save Character");
    await page.text("// Derived Stats");
    await page.click("⚔ Play");
    const dice = (test) =>
      page.until(`the dice for "${test}"`, (t, d) => {
        const button = document.querySelector(`button[aria-label="Roll ${t} for ${d}"]`);
        return button && Number(button.innerText.match(/(\d+) dice/)[1]);
      }, test, drone);
    const alone = await page.until("what the drone does alone", (d) =>
      [...document.querySelectorAll(`button[aria-label="Roll Handling for ${d}"]`)].at(-1)?.innerText.match(/(\d+) dice/)[1], drone);
    const remote = await dice("Handling, remote");
    if (await dice("Handling, jumped in") !== remote + 1) throw new Error("the control rig adds nothing");
    await type(page, "Noise", "99");
    await page.until("noise to take the dice", (d) =>
      document.querySelector(`button[aria-label="Roll Handling, remote for ${d}"]`)?.innerText.includes(" 0 dice"), drone);
    await type(page, "Noise", "0");
    // Noise of the place does the same.
    for (const [noise, wanted] of [[99, 0], [0, remote]]) {
      await page.click("← Sheet");
      await around(page, noise);
      await page.click("⚔ Play");
      await page.until(`${wanted} dice with noise ${noise}`, (d, n) =>
        document.querySelector(`button[aria-label="Roll Handling, remote for ${d}"]`)?.innerText.includes(` ${n} dice`), drone, wanted);
    }
    await page.until("the autosoft to run", () => {
      const box = document.querySelector('input[aria-label^="Run "]');
      box?.click();
      return !!box;
    });
    await page.text("Running 1 of ");
    await choose(page, `Console of ${drone}`, desk);
    await page.text("It uses what runs on the console.");
    await page.until("a better drone", (d, before) =>
      [...document.querySelectorAll(`button[aria-label="Roll Handling for ${d}"]`)].at(-1)?.innerText.includes(`${Number(before) + 1} dice`), drone, alone);
    await shot("sr6matrix-rigger");
    await page.click("← Sheet");
    await page.click("← Characters");
    await page.click("Open");
    await page.click("⚔ Play");
    await page.text("It uses what runs on the console.");
  },
});
