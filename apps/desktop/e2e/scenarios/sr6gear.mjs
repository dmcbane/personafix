// Runs on the reader's own game data, so entries are picked by position and none is named here.
import { pick, spend, type } from "./sr6char.mjs";

/** The nth option of a select, or "" if there are fewer. */
const option = (page, label, nth) =>
  page.evaluate((l, n) => {
    const select = document.querySelector(`select[aria-label="${l}"]`);
    return [...select.options].filter((o) => o.value)[n]?.text ?? "";
  }, label, nth);

const offered = (page) =>
  page.until("an offer", () => /Cost:\s*-?[\d,.]+¥/.test(document.body.innerText));

/** Buys what is chosen, unless something is wrong with it. */
async function add(page) {
  await offered(page);
  // Some have to be of a type.
  await page.evaluate(() => {
    const label = [...document.querySelectorAll("label")].find((l) => l.innerText.startsWith("For which one?"));
    const field = label?.querySelector("input, select");
    if (!field) return;
    const value = field.tagName === "SELECT" ? [...field.options].find((o) => o.value).value : "Something";
    Object.getOwnPropertyDescriptor(Object.getPrototypeOf(field), "value").set.call(field, value);
    field.dispatchEvent(new Event(field.tagName === "SELECT" ? "change" : "input", { bubbles: true }));
  });
  // Not everything is for new characters, or cheap enough to have one of each.
  const wrong = await page.until("its price", () => {
    const text = document.body.innerText;
    const cost = text.match(/Cost:\s*(-?[\d,.]+)¥/)?.[1].replaceAll(",", "");
    return cost && (/availability \d+;/.test(text) || Number(cost) > 45000 ? "yes" : "no");
  }) === "yes";
  if (!wrong) await page.click("Add");
  return !wrong;
}

async function open(page, kind) {
  await page.click(kind);
  await page.until("the list", (k) =>
    (document.querySelector(`select[aria-label="${k}"]`)?.options.length ?? 0) > 1, kind);
}

/** One of each category that this kind of thing has. */
async function oneOfEach(page, kind) {
  await open(page, kind);
  for (let i = 0; await option(page, "Category", i); i++) {
    await pick(page, "Category", i);
    await pick(page, kind, 0);
    await add(page);
  }
}

/** Puts a part that can be set on the first weapon that takes one. False: the reader's books have none. */
async function modify(page) {
  const holders = await page.evaluate(() =>
    [...document.querySelectorAll('button[aria-label^="Add a part to "]')].map((b) => b.getAttribute("aria-label")));
  for (const holder of holders) {
    await page.click(holder);
    await page.text("Adding to");
    const tab = await page.evaluate(() => {
      const found = [...document.querySelectorAll("button")].find((b) => b.innerText === "Weapon mods");
      found?.click();
      return !!found;
    });
    if (tab) {
      await page.until("the modifications", () => !!document.querySelector('select[aria-label="Weapon mods"]'));
      await new Promise((done) => setTimeout(done, 300));
      for (let i = 0; await option(page, "Weapon mods", i); i++) {
        await pick(page, "Weapon mods", i);
        await offered(page);
        // Those that are set have two or three choices; others are for one of many things.
        const choices = await page.evaluate(() => {
          const label = [...document.querySelectorAll("label")].find((l) => l.innerText.startsWith("For which one?"));
          return [...(label?.querySelector("select")?.options ?? [])].filter((o) => o.value).length;
        });
        if (choices < 2 || choices > 3) continue;
        await add(page);
        await page.click("Done");
        return true;
      }
    }
    await page.click("Done");
  }
  return false;
}

const press = (page, start) =>
  page.until(`a button "${start}…"`, (s) => {
    const all = [...document.querySelectorAll("button[aria-label]")];
    const found = all.find((b) => b.getAttribute("aria-label").startsWith(s) && !b.disabled);
    found?.scrollIntoView({ block: "center" });
    found?.click();
    return found?.getAttribute("aria-label");
  }, start);

export default ({ page, shot, newCampaign }) => ({
  async "SR6 gear: buy, fit, save, reopen and use it in play"() {
    await newCampaign("SR6");
    await page.fill("Character name", "Packrat");
    await page.click("Start Building");
    await page.text("Each letter is used once");
    await page.click("Resources A");
    await page.click("Gear");
    await page.text("Nuyen left");

    await oneOfEach(page, "Weapons");
    await shot("sr6gear-weapons");
    await open(page, "Ammunition");
    // Without a type they are plain rounds.
    for (let i = 0; await option(page, "Ammunition", i); i++) {
      await pick(page, "Ammunition", i);
      await offered(page);
      const plain = await page.evaluate(() =>
        [...document.querySelectorAll("label option")].some((o) => !o.value && o.text === "Plain rounds"));
      if (!plain) continue;
      await type(page, "Quantity", "30");
      await offered(page);
      await page.click("Add");
      break;
    }
    for (let i = 0; await option(page, "Ammunition", i); i++) {
      await pick(page, "Ammunition", i);
      await type(page, "Quantity", "30");
      await add(page);
    }
    await shot("sr6gear-ammunition");
    // An accessory for the first weapon that takes one.
    await press(page, "Add a part to");
    await page.text("Adding to");
    await pick(page, "Accessories", 0);
    await offered(page);
    await page.click("Add");
    await shot("sr6gear-part");
    await page.click("Done");
    const changed = await modify(page);
    await shot("sr6gear-mod");
    await oneOfEach(page, "Armor");
    await oneOfEach(page, "Vehicles");
    await spend(page);
    await page.click("Save Character");
    await page.text("// Derived Stats");

    await page.click("← Characters");
    await page.click("Open");
    await page.text("// Derived Stats");
    await page.click("// Character Sheet");
    await page.text("Attack Rating");
    await shot("sr6gear-sheet");
    await page.click("⚔ Play");
    // How a part is set changes the attack ratings at once.
    const settings = (value) => page.evaluate((v) => {
      const select = document.querySelector('select[aria-label^="Setting of "]');
      if (!select) return null;
      const card = select.closest("div.bg-cyber-surface");
      if (v !== null) {
        select.scrollIntoView({ block: "center" });
        Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(select, v);
        select.dispatchEvent(new Event("change", { bubbles: true }));
      }
      return { now: select.value, all: [...select.options].map((o) => o.value), ratings: card.querySelector("tbody tr").innerText };
    }, value ?? null);
    if (changed) {
      await page.until("a part to set", () => !!document.querySelector('select[aria-label^="Setting of "]'));
      const before = await settings();
      await settings(before.all.find((o) => o !== before.now));
      await page.until("other attack ratings", (old) => {
        const card = document.querySelector('select[aria-label^="Setting of "]').closest("div.bg-cyber-surface");
        return card.querySelector("tbody tr").innerText !== old;
      }, before.ratings);
      await shot("sr6gear-setting");
    }
    const gun = await page.until("a weapon to load", () => {
      const select = [...document.querySelectorAll('select[aria-label^="Ammunition in "]')]
        .find((s) => s.closest("div.bg-cyber-surface").querySelector('button[aria-label$=" SA"]'));
      if (!select) return "";
      select.scrollIntoView({ block: "center" });
      Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(select, select.options[1].value);
      select.dispatchEvent(new Event("change", { bubbles: true }));
      return select.getAttribute("aria-label").replace("Ammunition in ", "");
    });
    /** Waits until the magazine holds that many; any number above 0 if none is given. */
    const holds = (rounds) => page.until(`${rounds ?? "some"} rounds`, (g, n) => {
      const card = document.querySelector(`select[aria-label="Ammunition in ${g}"]`).closest("div.bg-cyber-surface");
      const now = Number(card.innerText.match(/Loaded: (\d+)\//)[1]);
      return (n === null ? now > 0 : now === n) && now;
    }, gun, rounds ?? null);
    const full = await holds();
    await page.click(`Fire ${gun} SA`);
    await holds(full - 2);
    await shot("sr6gear-play");
    await page.click(`Reload ${gun}`);
    await holds(full);
    const thrown = (await press(page, "Throw ")).replace("Throw ", "");
    await page.until("none left", (w) => {
      const button = document.querySelector(`button[aria-label="Throw ${w}"]`);
      return button?.disabled && button.parentElement.innerText.startsWith("0 left");
    }, thrown);
    await press(page, "Roll Avoid attacks for ");
    await page.click("Gain Edge");
    const hurt = await page.until("a box of the last vehicle", () => {
      const boxes = [...document.querySelectorAll('button[aria-label$=" damage 3"]')];
      boxes.at(-1)?.click();
      return boxes.at(-1)?.getAttribute("aria-label");
    });
    await page.text("Handling is 1 harder");
    await shot("sr6gear-drone");
    await page.click("← Sheet");
    await page.click("⚔ Play");
    await page.until("the saved damage", (l) =>
      document.querySelector(`button[aria-label="${l}"]`)?.className.includes("bg-cyber-red"), hurt);
  },
});
