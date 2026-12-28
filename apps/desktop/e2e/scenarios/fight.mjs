// The game master's screen: a fight of two characters and two opponents in each edition. What is
// invented here is no entry of any book.
import { labelled } from "./houserules.mjs";
import { spend } from "./sr6char.mjs";

export default ({ page, shot, newCampaign }) => {
  const invoke = (cmd, args) => page.evaluate((c, a) => window.__TAURI_INTERNALS__.invoke(c, a), cmd, args);
  const same = (what, found, wanted) => {
    const [a, b] = [found, wanted].map((v) => JSON.stringify(v));
    if (a !== b) throw new Error(`${what}: ${a} instead of ${b}`);
  };
  /** Says what someone rolled. */
  const score = (name, value) =>
    page.until(`the score of ${name}`, (n, v) => {
      const input = document.querySelector(`input[aria-label="Score of ${n}"]`);
      if (!input) return false;
      if (input.value === v) return true;
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(input, v);
      input.dispatchEvent(new Event("input", { bubbles: true }));
      input.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
      return false;
    }, name, String(value));
  const next = (name) =>
    page.until(`${name} to be next`, (n) => document.querySelector("[data-next]")?.getAttribute("data-fighter") === n, name);
  const state = (name, text) =>
    page.until(`${name}: ${text}`, (n, x) => document.querySelector(`[data-fighter="${n}"]`)?.innerText.includes(x), name, text);
  const round = (text) => page.until(`"${text}"`, (x) => document.querySelector("[data-round]")?.innerText === x, text);
  /** Everybody in this order acts. */
  const act = async (names) => {
    for (const name of names) {
      await next(name);
      await page.click("Has acted");
    }
  };

  /** `build`: fills in a new character. `turn`: who acts until the next turn, and what it is called. */
  async function fight(edition, build, turn, second) {
    await newCampaign(edition);
    for (const name of ["Ann", "Ben"]) {
      await page.fill("Character name", name);
      await build();
      await page.click("Save Character");
      await page.text("// Derived Stats");
      await page.click("← Characters");
      await page.text("New Character");
    }
    const campaigns = await invoke("get_recent_campaigns", {});
    const campaign = await invoke("open_campaign", { path: campaigns[0].path });
    const people = await invoke("list_characters", { campaignId: campaign.id });
    const [ann, ben] = ["Ann", "Ben"].map((n) => people.find((p) => p.name === n).id);
    const sheet = async (id) => (await invoke("get_character", { id })).base;
    const ledger = (id) => invoke("get_ledger", { characterId: id });
    const before = { ann: await sheet(ann), ben: await sheet(ben), events: [await ledger(ann), await ledger(ben)] };

    await page.click("Game master…");
    await page.text("Nobody is in it yet.");
    await page.until("both characters", () => document.querySelectorAll("[data-member]").length === 2);
    await page.click("The whole group joins");
    await page.click("New opponent…");
    await page.fill("Name of the opponent", "Goose");
    await labelled(page, "How many", 2);
    await labelled(page, "Initiative", 3);
    await labelled(page, edition === "SR4" ? "Initiative Passes" : "Initiative Dice", 2);
    await page.click("Add to the fight");
    await page.click("Begin, and roll for everybody");
    await page.until("everybody's score", () =>
      [...document.querySelectorAll('input[aria-label^="Score of"]')].filter((i) => i.value !== "").length === 4);
    for (const [name, value] of [["Goose 1", 22], ["Ann", 12], ["Ben", 5], ["Goose 2", 2]]) await score(name, value);
    await round(edition === "SR6" ? "Combat round 1" : "Combat Turn 1, pass 1");
    await shot(`fight-${edition.toLowerCase()}`);

    await act(turn);
    await round(second);
    // Only the turn is taken back, not what happened since.
    const box = (name, n) => page.click(`${name}: ${edition === "SR6" ? "Damage" : "Physical"} box ${n}`);
    const hurt = (n) => page.until(`${n} boxes of the goose`, (n) => document.querySelectorAll('[data-fighter="Goose 1"] button.border-cyber-red').length === n, n);
    await box("Goose 1", 2);
    await hurt(2);
    await page.click("Take back the last turn");
    await next(turn.at(-1));
    await hurt(2);
    await box("Goose 1", 2);
    await box("Goose 1", 1);
    await hurt(0);
    await page.click("Has acted");
    await round(second);

    // An opponent goes down, and is taken away.
    await box("Goose 2", 10);
    await state("Goose 2", "down");
    await page.click("Remove Goose 2");
    await page.until("the goose to go", () => !document.querySelector('[data-fighter="Goose 2"]'));
    await box("Goose 1", 4);
    // Damage of a character is its own: both places show it.
    await page.evaluate(() => {
      const tauri = window.__TAURI_INTERNALS__;
      const asked = tauri.invoke;
      window.diskBack = () => (tauri.invoke = asked);
      tauri.invoke = async (cmd, args) => {
        if (cmd === "record_condition") throw "the disk is full";
        return asked(cmd, args);
      };
    });
    await page.click("Ann: Physical box 3");
    await page.until("three boxes twice", () => (document.body.innerText.match(/Physical 3\//g) ?? []).length === 2);

    // Nothing is lost silently: the screen stays until it is saved.
    await page.click("← Back");
    await page.text("The last change couldn't be saved: the disk is full");
    await page.text("Leave without saving it");
    await page.evaluate(() => void window.diskBack());
    await page.click("← Back");
    await page.text("New Character");
    await page.click("Game master…");
    await page.until("the group", () => document.querySelectorAll("[data-member]").length === 2);
    await round(second);
    await hurt(4);
    await shot(`fight-${edition.toLowerCase()}-later`);

    same("Ann's sheet", await sheet(ann), before.ann);
    same("Ben's sheet", await sheet(ben), before.ben);
    const events = [await ledger(ann), await ledger(ben)];
    same("Ann's history", events[0].length, before.events[0].length + 1);
    same("Ben's history", events[1], before.events[1]);
    same("Ann's damage", (await invoke("get_character", { id: ann })).condition.physical, 3);

    await page.click("End the fight…");
    await page.click("End it");
    await page.text("Nobody is in it yet.");
    await page.click("Open Ann");
    await page.text("// Derived Stats");
    same("the fight", await invoke("get_fight", { campaignId: campaign.id }), null);
    same("Ann's damage afterwards", (await invoke("get_character", { id: ann })).condition.physical, 3);
  }

  return {
    "SR4 fight: passes, opponents and damage": () =>
      fight("SR4", () => page.click("Start Building"), ["Goose 1", "Ann", "Ben", "Goose 2", "Goose 1", "Goose 2"], "Combat Turn 2, pass 1"),
    "SR5 fight: 10 less each pass, opponents and damage": () =>
      fight("SR5", async () => {
        await page.select("Point Buy");
        await page.click("Start Building");
      }, ["Goose 1", "Ann", "Ben", "Goose 2", "Goose 1", "Ann", "Goose 1"], "Combat Turn 2, pass 1"),
    "SR6 fight: the order stands, opponents and damage": () =>
      fight("SR6", async () => {
        await page.click("Start Building");
        await page.text("Each letter is used once");
        await page.click("Gear");
        await spend(page);
      }, ["Goose 1", "Ann", "Ben", "Goose 2"], "Combat round 2"),
  };
};
