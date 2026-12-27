// Runs on the reader's own game data: entries are picked by category and position, and none is named
// here.
import { followTradition, pick, spend, type } from "./sr6char.mjs";

/** Picks the first option that has this in its text or value; returns its text. */
const about = (page, label, text) =>
  page.until(`"…${text}…" in "${label}"`, (l, t) => {
    const select = document.querySelector(`select[aria-label="${l}"]`);
    const found = [...(select?.options ?? [])].find((o) => o.text.includes(t) || o.value === t);
    if (!found) return "";
    Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(select, found.value);
    select.dispatchEvent(new Event("change", { bubbles: true }));
    return found.text;
  }, label, text);

/** Clicks the first enabled button whose name starts like this; returns the name. */
const press = (page, start) =>
  page.until(`a button "${start}…"`, (s) => {
    const name = (b) => b.getAttribute("aria-label") ?? b.innerText;
    const found = [...document.querySelectorAll("button")].find((b) => name(b).startsWith(s) && !b.disabled);
    found?.scrollIntoView({ block: "center" });
    found?.click();
    return found && name(found);
  }, start);

/** Opens a list of the shop, which can have the name of a tab. */
const kind = (page, name) =>
  page.until(`the list of ${name}`, (n) => {
    [...document.querySelectorAll("button")].filter((b) => b.innerText === n).at(-1)?.click();
    return !!document.querySelector(`select[aria-label="${n}"]`);
  }, name);

async function buy(page, list, category, nth, quantity) {
  await kind(page, list);
  await about(page, "Category", category);
  const name = await pick(page, list, nth);
  if (quantity) await type(page, "Quantity", String(quantity));
  await page.until("an offer", () => /Cost:\s*[\d,]+¥/.test(document.body.innerText));
  const spent = await page.until("the nuyen used", () => document.body.innerText.match(/Nuyen: ([\d,]+)\//)?.[1]);
  await page.click("Add");
  await page.until("more nuyen used", (b) => document.body.innerText.match(/Nuyen: ([\d,]+)\//)?.[1] !== b, spent);
  return name;
}

/** Answers "For which one?" with the first choice that fits; "" if nothing does. */
const decide = (page, like = "") =>
  page.evaluate((s) => {
    const label = [...document.querySelectorAll("label")].find((l) => l.innerText.startsWith("For which one?"));
    const field = label?.querySelector("select, input");
    const options = [...(field?.tagName === "SELECT" ? field.options : field?.list.options ?? [])];
    const found = options.find((o) => o.value && o.value.startsWith(s));
    if (!found) return "";
    Object.getOwnPropertyDescriptor(Object.getPrototypeOf(field), "value").set.call(field, found.value);
    field.dispatchEvent(new Event(field.tagName === "SELECT" ? "change" : "input", { bubbles: true }));
    return found.value;
  }, like);

async function train(page, skill, ranks) {
  await about(page, "Skill to add", skill);
  await page.click("Add skill");
  for (let i = 1; i < ranks; i++) await page.click(`Raise ${skill}: points`);
}

async function earn(page, times) {
  for (let i = 1; i <= times; i++) {
    await page.click("Apply");
    await page.until("more karma", (n) => new RegExp(`Karma Earned\\s*${n}\\b`, "i").test(document.body.innerText), 5 * i);
  }
}

const edge = (page, wanted = null) =>
  page.until(`Edge ${wanted ?? ""}`, (w) => {
    const now = document.querySelector("[data-edge]")?.innerText;
    return now !== undefined && (w === null || Number(now) === w) && `${now} `;
  }, wanted).then(Number);

const disabled = (page, label) =>
  page.until(`"${label}" to be out of reach`, (l) => document.querySelector(`button[aria-label="${l}"]`)?.disabled, label);

const reopen = async (page) => {
  await page.click("← Sheet");
  await page.click("← Characters");
  await page.click("Open");
  await page.click("⚔ Play");
};

export default ({ page, shot, newCampaign }) => ({
  async "SR6 leftovers: Edge, reagents, a focus made by enchanting and a hurt spirit"() {
    await newCampaign("SR6");
    await page.fill("Character name", "Saltbox");
    await page.click("Start Building");
    await page.text("Each letter is used once");
    for (const row of ["Magic/Resonance A", "Skills B", "Resources C"]) await page.click(row);
    await page.click("Magician");
    await page.click("Skills");
    for (const skill of ["Conjuring", "Enchanting", "Sorcery"]) await train(page, skill, 4);
    await page.click("Gear");
    await buy(page, "Gear", "Magical Supplies", 1, 60);
    await spend(page);
    await followTradition(page);
    await page.click("Save Character");
    await page.text("// Derived Stats");
    await earn(page, 3);

    await page.click("⚔ Play");
    // Edge: two a round, none above the most, and the price of what it buys.
    const start = await edge(page);
    await page.click("Gain Edge");
    await edge(page, start + 1);
    await page.click("Gain Edge");
    await edge(page, start + 2);
    await disabled(page, "Gain Edge");
    await page.click("End of confrontation");
    await edge(page, start);
    await page.click("Gain Edge");
    await page.click("Gain Edge");
    await page.click("Stun damage box 2");
    await page.click("Roll Initiative");
    await page.text("score");
    await page.click("▼ What to spend it on");
    await page.text("Boosts");
    await page.text("Burning Edge");
    await shot("sr6net-edge");
    const uses = () => document.querySelectorAll("[data-edge-use]").length;
    const all = await page.evaluate(uses);
    await page.fill("Search uses of Edge", "Stun");
    await page.until("fewer uses", (n) => {
      const left = document.querySelectorAll("[data-edge-use]").length;
      return left > 0 && left < n;
    }, all);
    await page.fill("Search uses of Edge", "");
    await page.until("all uses", (n) => document.querySelectorAll("[data-edge-use]").length === n, all);
    const paid = await press(page, "Spend 1 Edge");
    await edge(page, start + 2 - Number(paid.match(/\d+/)[0]));
    await page.click("New session");
    await edge(page, start);

    await page.text("Reagents (60 drams)");
    await page.click("Raise Drams");
    await page.click("Use reagents");
    await page.text("Reagents (58 drams)");

    await page.until("the formulas", () => document.querySelector('select[aria-label="Focus to make"]')?.options.length > 1);
    await pick(page, "Focus to make", 0);
    await page.until("a formula that can be used", () => {
      const label = [...document.querySelectorAll("label")].find((l) => l.innerText.startsWith("For which one?"));
      return !!label;
    });
    await decide(page);
    await disabled(page, "Craft the focus");
    await pick(page, "What the focus is made of", 0);
    await page.click("Raise Force of the formula");
    await disabled(page, "Craft the focus");
    await page.evaluate(() =>
      [...document.querySelectorAll("label")].find((l) => l.innerText.startsWith("I have it from")).querySelector("input").click());
    await page.click("Craft the focus");
    await page.text("Drain of making ");
    await page.until("fewer drams", () => {
      const left = document.body.innerText.match(/Reagents \((\d+) drams\)/)?.[1];
      return left && Number(left) < 58;
    });
    await page.click("Close drain");
    await page.until("Force 2", () => {
      const up = document.querySelector('button[aria-label="Raise Force reached"]');
      if (up.previousElementSibling.innerText === "2") return true;
      up.click();
      return false;
    });
    await page.evaluate(() => document.querySelector('button[aria-label="Finish the focus"]').scrollIntoView({ block: "center" }));
    await shot("sr6net-focus");
    await page.click("Finish the focus");
    await page.until("the form to be empty", () => document.querySelector('select[aria-label="Focus to make"]').value === "");

    await page.until("the spirits", () => document.querySelector('select[aria-label="Spirit"]')?.options.length > 1);
    await pick(page, "Spirit", 0);
    await page.click("Reagents for summoning");
    await edge(page, start + 1);
    await page.until("a service", () => {
      const button = document.querySelector('button[aria-label="Raise Services"]');
      button.click();
      return Number(button.previousElementSibling.innerText) > 0;
    });
    await page.click("It arrives");
    const hurt = await press(page, `${await page.until("a box of the spirit", () =>
      [...document.querySelectorAll('button[aria-label$=" damage 3"]')].at(-1)?.getAttribute("aria-label").replace(/ damage 3$/, ""))} damage 3`);
    const filled = (l) => page.until(`"${l}" to be filled`, (x) =>
      document.querySelector(`button[aria-label="${x}"]`)?.className.includes("bg-cyber-red"), l);
    await filled(hurt);
    await shot("sr6net-spirit");
    await reopen(page);
    await filled(hurt);
    await edge(page, start + 1);
    await page.click("▼ What to spend it on");
    await press(page, "Burn Edge: ");
    await press(page, "Really burn Edge: ");
    await edge(page, 0);
    await page.text(`of ${start - 1}`);
    await page.click("← Sheet");
    await press(page, "// Career Timeline");
    await page.text("Burned Edge");
    // What was made is his to bond.
    await press(page, "// Magic");
    await press(page, "Bond ");
    await shot("sr6net-sheet");
  },

  async "SR6 leftovers: tests with one limb"() {
    await newCampaign("SR6");
    await page.fill("Character name", "Halfsteel");
    await page.click("Start Building");
    await page.text("Each letter is used once");
    await page.click("Resources A");
    await page.click("Attributes");
    for (let i = 0; i < 3; i++) await page.click("Raise agility: points");
    await page.click("Skills");
    await train(page, "Stealth", 3);
    await page.click("Augs");
    const arm = await buy(page, "Cyberware", "Cyberlimbs", 0);
    await page.click("Gear");
    await spend(page);
    await page.click("Save Character");
    await page.text("// Derived Stats");
    await page.click("⚔ Play");
    await page.until("the limb", () => !!document.querySelector('select[aria-label="Limb used"]'));
    // Agility 4 of the character, 2 of the limb. The lowest counts, unless a natural limb does it.
    await page.until("the lowest for the weapon", () => document.querySelector('button[aria-label="Roll Unarmed"]')?.innerText === "1 dice");
    await page.evaluate(() => {
      const list = document.querySelector('select[aria-label="Limb used"]');
      list.value = "a natural limb";
      list.dispatchEvent(new Event("change", { bubbles: true }));
    });
    await page.until("the natural limb", () => document.querySelector('button[aria-label="Roll Unarmed"]')?.innerText === "3 dice");
    await pick(page, "Limb used", 0);
    await page.until(`fewer dice with ${arm}`, () =>
      [...document.querySelectorAll('button[aria-label^="Roll Stealth with "]')].some((b) => b.innerText === "Stealth 5"));
    // So does the weapon that it holds: 1 less for no skill, and 2 less for the limb.
    await page.until("fewer dice for the weapon", () => document.querySelector('button[aria-label="Roll Unarmed"]')?.innerText === "1 dice");
    await press(page, "Roll Stealth with ");
    await page.evaluate(() => document.querySelector('select[aria-label="Limb used"]').scrollIntoView({ block: "center" }));
    await shot("sr6net-limb");
  },

  async "SR6 leftovers: a complex form runs an autosoft for a drone"() {
    await newCampaign("SR6");
    await page.fill("Character name", "Hearsay");
    await page.click("Start Building");
    await page.text("Each letter is used once");
    for (const row of ["Magic/Resonance B", "Resources C"]) await page.click(row);
    await page.click("Technomancer");
    await page.click("Attributes");
    for (let i = 0; i < 2; i++) await page.click("Raise logic: points");
    await page.click("Skills");
    await train(page, "Tasking", 3);
    await page.click("Gear");
    const drone = await buy(page, "Vehicles", "Drones", 0);
    await spend(page);
    await page.click("Magic");
    await page.text("0 of ");
    let soft = "";
    for (let i = 0; !soft; i++) {
      await pick(page, "Complex form", i);
      await new Promise((r) => setTimeout(r, 150));
      soft = await decide(page, "Autosoft: ");
    }
    await page.click("Learn complex form");
    await page.text("1 of ");
    await page.click("Save Character");
    await page.text("// Derived Stats");
    await page.click("⚔ Play");
    await page.text("Living persona");
    await pick(page, "Connected with", 0);
    await about(page, `Console of ${drone}`, "your living persona");
    await page.text("It uses what runs on your living persona.");
    const dice = () => page.evaluate((d) =>
      [...document.querySelectorAll(`button[aria-label^="Roll "][aria-label$=" for ${d}"]`)].map((b) => b.innerText).join(" "), drone);
    const before = await dice();
    await press(page, "Sustain ");
    await page.until("a better drone", (d, b) =>
      [...document.querySelectorAll(`button[aria-label^="Roll "][aria-label$=" for ${d}"]`)].map((x) => x.innerText).join(" ") !== b, drone, before);
    await page.evaluate((d) => document.querySelector(`select[aria-label="Console of ${d}"]`).scrollIntoView({ block: "center" }), drone);
    await shot("sr6net-drone");
    await reopen(page);
    await page.text("It uses what runs on your living persona.");
  },

  async "SR6 tactical network: bought in play, linked, and an app that runs on it"() {
    await newCampaign("SR6");
    await page.fill("Character name", "Choirboy");
    await page.click("Start Building");
    await page.text("Each letter is used once");
    await page.click("Resources C");
    await page.text("/150,000");
    await page.click("Gear");
    await spend(page);
    await page.click("Save Character");
    await page.text("// Derived Stats");
    // No one starts with such a thing: it is too hard to get.
    await page.until("the nuyen to be there", () => {
      const label = [...document.querySelectorAll("label")].find((l) => l.innerText === "Nuyen +");
      const [input, button] = ["input", "button"].map((of) => label.parentElement.parentElement.querySelector(of));
      if (input.value !== "50000") {
        Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(input, "50000");
        input.dispatchEvent(new Event("input", { bubbles: true }));
        return false;
      }
      button.click();
      return true;
    });
    await page.until("more nuyen", () => Number(document.body.innerText.match(/Nuyen\s*¥([\d,]+)/i)?.[1].replaceAll(",", "")) > 50000);
    await page.click("// Belongings");
    await kind(page, "Gear");
    await about(page, "Category", "Tactical Networks");
    const network = await pick(page, "Gear", 0);
    await page.text("Cost: ");
    await page.click("Add");
    await page.click(`Add a part to ${network}`);
    // Nothing else goes on it.
    await page.until("the apps only", () => {
      const list = document.querySelector('select[aria-label="Gear"]');
      return list && !document.querySelector('select[aria-label="Category"]') && list.options.length < 12;
    });
    const app = await pick(page, "Gear", 0);
    await page.until("the price of the app", () => /Cost: \d{2,3}¥/.test(document.body.innerText));
    await page.click("Add");
    await page.until("the app on the network", (a) => !!document.querySelector(`button[aria-label="Change ${a}"]`), app);
    await page.click("⚔ Play");
    const tick = (label) => page.until(`the box "${label}"`, (l) => {
      const box = document.querySelector(`input[aria-label="${l}"]`);
      if (!box || box.disabled) return false;
      box.click();
      return true;
    }, label);
    await tick(`Run ${app}`);
    await page.text("Running 1 of 2");
    // What it does is remembered while it is linked, and gone with the link.
    const linked = (on) => page.until(`linked: ${on}`, (l, o) => document.querySelector(`input[aria-label="${l}"]`)?.checked === o, `Linked to ${network}`, on);
    const named = () => page.evaluate((n) => document.body.innerText.split(n).length, network);
    await linked(true);
    const before = await named();
    await page.evaluate((l) => document.querySelector(`input[aria-label="${l}"]`).scrollIntoView({ block: "center" }), `Linked to ${network}`);
    await shot("sr6net-network");
    await tick(`Linked to ${network}`);
    await linked(false);
    if ((await named()) >= before) throw new Error("it still helps");
  },
});
