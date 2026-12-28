// Statuses of the core rules (p. 51-53) in play: what they do to dice, scores, ratings and movement.
import { spend } from "./sr6char.mjs";

const choose = (page, name) =>
  page.until(`the status ${name}`, (n) => {
    const select = document.querySelector('select[aria-label="Add a status"]');
    const found = [...(select?.options ?? [])].find((o) => o.text === n && !o.disabled);
    if (!found) return false;
    Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(select, found.value);
    select.dispatchEvent(new Event("change", { bubbles: true }));
    return true;
  }, name);

const on = (page) => page.evaluate(() => [...document.querySelectorAll("[data-status]")].map((e) => e.dataset.status).sort().join());

/** Waits until exactly these are on. */
const only = (page, ...ids) =>
  page.until(`only ${ids}`, (wanted) =>
    [...document.querySelectorAll("[data-status]")].map((e) => e.dataset.status).sort().join() === wanted, ids.sort().join());

const add = async (page, name, id) => {
  await choose(page, name);
  await page.until(`${name} to be on`, (i) => !!document.querySelector(`[data-status="${i}"]`), id);
};

const dice = (page, name) =>
  page.evaluate((n) => parseInt(document.querySelector(`button[aria-label="Roll ${n}"]`).innerText), name);

const becomes = (page, name, wanted) =>
  page.until(`${name} with ${wanted} dice`, (n, w) =>
    parseInt(document.querySelector(`button[aria-label="Roll ${n}"]`)?.innerText) === w, name, wanted);

/** Ticks or unticks what depends on the situation, below a test. */
const tick = (page, test, text) =>
  page.until(`"${text}" below ${test}`, (n, part) => {
    let card = document.querySelector(`button[aria-label="Roll ${n}"]`);
    for (let i = 0; i < 2; i++) card = card.parentElement;
    const label = [...card.querySelectorAll("label")].find((l) => l.innerText.includes(part));
    label?.querySelector("input").click();
    return !!label;
  }, test, text);

/** Ticks a box by the text beside it. */
const tickBox = (page, text) =>
  page.until(`the box "${text}"`, (t) => {
    const label = [...document.querySelectorAll("label")].find((l) => l.innerText.trim() === t);
    label?.querySelector("input").click();
    return !!label;
  }, text);

const healing = (page, left) =>
  page.until(`${left} to heal`, (n) => document.querySelector("[data-healing]")?.dataset.healing === String(n), left);

const metres = (page, walk, sprint) =>
  page.until(`${walk} m and "${sprint}"`, (w, s) => {
    const line = document.querySelector("[data-on-foot]");
    return line?.dataset.onFoot === String(w) && line.innerText.includes(s);
  }, walk, sprint);

/** A number in one of the boxes of the combat card. */
const box = (page, label) =>
  page.evaluate((l) => {
    const heading = [...document.querySelectorAll("h2")].find((h) => h.innerText === "// Combat");
    const text = heading.parentElement.innerText;
    return Number(text.match(new RegExp(`${l}\\s*(\\d+)`, "i"))[1]);
  }, label);

const same = (what, is, wanted) => {
  if (is !== wanted) throw new Error(`${what} is ${is}, not ${wanted}`);
};

export default ({ page, shot, newCampaign }) => ({
  async "SR6 statuses: dice, scores, ratings, movement and damage while they last"() {
    await newCampaign("SR6");
    await page.fill("Character name", "Sta");
    await page.click("Start Building");
    await page.text("Each letter is used once");
    await page.click("Attributes A");
    await page.click("Resources C");
    await page.text("/150,000");
    await page.click("Attributes");
    for (const name of ["agility", "reaction", "body"]) {
      for (let i = 0; i < 4; i++) await page.click(`Raise ${name}: points`);
    }
    await page.click("Gear");
    await spend(page);
    await page.click("Save Character");
    await page.text("// Derived Stats");
    await page.click("⚔ Play");
    await page.text("// Now");

    const [body, defense, unarmed, soak] = [
      await dice(page, "Healing: Physical"), await dice(page, "Defense"), await dice(page, "Unarmed"), await dice(page, "Resist damage"),
    ];
    const [armor, attack] = [await box(page, "Defense Rating"), await box(page, "Unarmed Attack Rating")];
    await metres(page, 10, "Sprint: 15 m");

    // Two targets share the dice, and each attack is rolled.
    await page.click("Raise Targets at once (p. 111)");
    const [half, rest] = [Math.ceil(unarmed / 2), Math.floor(unarmed / 2)];
    await page.until("shared dice", (n) => document.querySelector('button[aria-label="Roll Unarmed"]').innerText === n, `${half} + ${rest} dice`);
    await tickBox(page, "The next roll has a wild die (p. 48)");
    await page.click("Roll Unarmed");
    await page.text(`Unarmed, target 1 (${half})`);
    if (rest > 0) await page.text(`Unarmed, target 2 (${rest})`);
    await page.until("a wild die in each", (n) => document.querySelectorAll('[title="Wild die"]').length === n, rest > 0 ? 2 : 1);
    await page.click("Lower Targets at once (p. 111)");
    await becomes(page, "Unarmed", unarmed);

    // Someone else treats the character: nothing was ever put in, which is a hit more.
    await page.click("Physical damage box 3");
    await page.click("Stun damage box 1");
    await page.evaluate(() => [...document.querySelectorAll("summary")].forEach((s) => s.click()));
    for (let i = 0; i < 2; i++) await page.click("Raise Hits of the treatment");
    await healing(page, 3);
    await page.click("Heal a box of Stun");
    await healing(page, 2);
    await page.click("Heal a box of Physical");
    await healing(page, 0);
    await page.until("a box of each less", () => /2\/\d+/.test(document.body.innerText) && !document.querySelector('button[aria-label="Raise Hits of the treatment"]').disabled);
    await page.click("Raise Net hits of the grab");
    await page.text("Get a hold (");
    await page.evaluate(() => document.querySelector("[data-healing]").scrollIntoView({ block: "center" }));
    await shot("sr6status-healing");
    await page.evaluate(() => [...document.querySelectorAll("summary")].find((s) => s.innerText.startsWith("Grapple")).scrollIntoView({ block: "center" }));
    await shot("sr6status-grapple");
    await page.click("Physical damage box 1");
    await page.click("Physical damage box 1");

    // A score that was rolled before falls too.
    await page.click("Roll Initiative");
    const score = await page.until("a score", () => document.querySelector("[data-initiative]")?.innerText);
    await add(page, "Chilled", "chilled");
    await page.until("a lower score", (s) => Number(document.querySelector("[data-initiative]").innerText) === Math.max(0, s - 4), Number(score));
    await becomes(page, "Defense", defense - 1);
    await becomes(page, "Resist damage", soak);

    // Fire ends the cold, and water the fire.
    await add(page, "Burning", "burning");
    await only(page, "burning");
    await add(page, "Wet", "wet");
    await only(page, "wet");
    await tick(page, "Resist damage", "against cold and electricity");
    await becomes(page, "Resist damage", Math.max(0, soak - 6));
    await tick(page, "Resist damage", "against cold and electricity");
    await page.click("End Wet");

    // The shortest way counts, then half of it.
    await add(page, "Fatigued", "fatigued");
    await metres(page, 5, "Sprint: 10 m");
    await page.click("Raise Fatigued");
    await becomes(page, "Defense", Math.max(0, defense - 4));
    await add(page, "Hobbled", "hobbled");
    await metres(page, 3, "half of 10 m");
    await page.evaluate(() => document.querySelector("[data-status]").scrollIntoView({ block: "center" }));
    await shot("sr6status-on");
    await page.click("End Fatigued");
    await page.click("End Hobbled");

    // Without Reaction, which is 5, and with worse attacks.
    await add(page, "Immobilized", "immobilized");
    await becomes(page, "Defense", defense - 5);
    await becomes(page, "Unarmed", Math.max(0, unarmed - 3));
    same("the Attack Rating", await box(page, "Unarmed Attack Rating"), Math.max(0, attack - 3));
    await metres(page, 0, "no Sprint");
    await page.click("End Immobilized");

    await add(page, "Cover", "cover");
    await page.click("Raise Cover");
    await becomes(page, "Defense", defense + 2);
    same("the Defense Rating", await box(page, "Defense Rating"), armor + 2);
    await page.click("End Cover");

    // What depends on the situation is asked; the third level fails.
    await add(page, "Blinded", "blinded");
    await tick(page, "Defense", "if it takes sight");
    await becomes(page, "Defense", Math.max(0, defense - 3));
    await page.click("Raise Blinded");
    await page.click("Raise Blinded");
    await becomes(page, "Defense", 0);
    await page.click("End Blinded");
    await becomes(page, "Defense", defense);

    // Poison does its number and falls by one.
    await add(page, "Poisoned, Physical", "poisoned");
    await page.click("Raise Poisoned, Physical");
    await page.click("Raise Poisoned, Physical");
    await page.click("Resist what the statuses do");
    await page.text("Poisoned, Physical: Physical");
    await page.evaluate(() => document.querySelector('button[aria-label="Resist what the statuses do"]').scrollIntoView({ block: "center" }));
    await shot("sr6status-round");
    await page.click("Take it and start the next round");
    await page.text("2 Physical at the end of each round");
    // Whoever is still can't go on being poisoned, or catch fire.
    await add(page, "Stilled", "stilled");
    await only(page, "stilled");
    await page.until("no burning while stilled", () =>
      [...document.querySelectorAll("option")].some((o) => o.disabled && o.text === "Burning: not while Stilled"));
    await becomes(page, "Defense", 0);
    same("the Defense Rating", await box(page, "Defense Rating"), Math.max(0, armor - 10));

    // What is on stays on.
    await page.click("← Sheet");
    await page.text("// Derived Stats");
    await page.click("← Characters");
    await page.click("Open");
    await page.click("⚔ Play");
    await page.text("// Now");
    await only(page, "stilled");
    await page.click("End Stilled");
    await page.until("nothing on", () => !document.querySelector("[data-status]"));
    if (await on(page)) throw new Error("something is still on");
    same("Body twice", body, 10);
  },
});
