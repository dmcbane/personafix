// Opponents of the game master: from the books, changed, copied, saved and used again. Those of the
// books are picked by their rating: no name of them is in here.
import { labelled } from "./houserules.mjs";

export default ({ page, shot, newCampaign }) => {
  const invoke = (cmd, args) => page.evaluate((c, a) => window.__TAURI_INTERNALS__.invoke(c, a), cmd, args);
  const same = (what, found, wanted) => {
    const [a, b] = [found, wanted].map((v) => JSON.stringify(v));
    if (a !== b) throw new Error(`${what}: ${a} instead of ${b}`);
  };
  const campaign = async () => {
    const [recent] = await invoke("get_recent_campaigns", {});
    return (await invoke("open_campaign", { path: recent.path })).id;
  };
  const kept = async (id) => (await invoke("get_fight", { campaignId: id })) ?? { fighters: [], squads: [] };
  /** Waits until the file has what the screen shows. */
  const saved = async (id, what, fits) => {
    for (let i = 0; i < 100; i++) {
      const fight = await kept(id);
      if (fits(fight)) return fight;
      await new Promise((r) => setTimeout(r, 100));
    }
    throw new Error(`the file never has ${what}: ${JSON.stringify(await kept(id)).slice(0, 600)}`);
  };
  const begin = (value) =>
    page.until("someone to begin with", (v) => {
      const select = document.querySelector('select[aria-label="Begin with"]');
      if (!select || ![...select.options].some((o) => o.value === v)) return false;
      select.value = v;
      select.dispatchEvent(new Event("change", { bubbles: true }));
      return true;
    }, value);
  const open = (name) =>
    page.until(`the numbers of ${name}`, (n) => {
      const block = document.querySelector(`[data-fighter="${n}"] details`);
      if (block) block.open = true;
      return !!block;
    }, name);
  const master = async () => {
    await page.click("Game master…");
    await page.text("The fight");
  };

  async function fromBooks(edition, rating) {
    await newCampaign(edition);
    const id = await campaign();
    const { books } = await invoke("list_opponents", { campaignId: id, edition, house: {} });
    // Not every book has lieutenants.
    const lead = books.find((o) => o.rating === rating && o.lieutenant);
    if (!lead) throw new Error(`no lieutenant of rating ${rating}`);
    const grunt = books.find((o) => o.rating === rating && !o.lieutenant && o.category === lead.category);
    await master();

    // Two of a kind, tougher than in the book, and who leads them.
    await page.click("New opponent…");
    await begin(grunt.id);
    await page.text("Add to the fight");
    await labelled(page, "Damage boxes", grunt.boxes + 2);
    await labelled(page, "How many", 2);
    await shot(`opponents-${edition.toLowerCase()}-pick`);
    await page.click("Add to the fight");
    await page.click("New opponent…");
    await begin(lead.id);
    await page.click("Add to the fight");
    let fight = await saved(id, "three opponents", (f) => f.fighters.length === 3);
    same("the group", fight.squads.map((s) => [s.name, s.rating, s.size]), [[grunt.category, rating, 3]]);
    same("the boxes", fight.fighters.map((f) => f.physical_boxes), [grunt.boxes + 2, grunt.boxes + 2, lead.boxes]);

    // One roll for the group; its Edge is shared.
    await page.click("Begin, and roll for everybody");
    fight = await saved(id, "scores", (f) => f.fighters.every((x) => x.rolled !== null));
    same("one roll", fight.fighters[0].rolled, fight.fighters[1].rolled);
    await page.click(`Lower ${grunt.category}: Edge`);
    fight = await saved(id, "Edge spent", (f) => f.squads[0].edge_spent === 1);
    if (edition === "SR6") {
      await page.text("used Edge in this round");
    }

    // One is changed, and one more like it comes.
    const [first, second] = fight.fighters.map((f) => f.name);
    await open(first);
    await page.click(`Change ${first}`);
    await labelled(page, "Damage boxes", 5);
    await saved(id, "the change", (f) => f.fighters[0].physical_boxes === 5 && f.fighters[1].physical_boxes === grunt.boxes + 2);
    await page.click(`Finish changing ${first}`);
    await shot(`opponents-${edition.toLowerCase()}`);
    await page.click(`One more like ${first}`);
    fight = await saved(id, "one more", (f) => f.fighters.length === 4);
    same("the copy", [fight.fighters[3].physical_boxes, fight.squads[0].size], [5, 4]);
    await page.click(`Save ${first} for later`);
    await page.text("is saved.");

    // They keep to it after the screen was left; a weak group runs.
    await page.click("← Back");
    await master();
    await page.text("4 of 4 left");
    for (const name of [first, second, fight.fighters[3].name]) await page.click(`${name} leaves the fight`);
    await page.text("1 of 4 left");
    await page.text("So many are lost that the others give up");

    await page.click("End the fight…");
    await page.click("End it");
    const { own } = await invoke("list_opponents", { campaignId: id, edition, house: {} });
    same("the saved one", own.map((o) => [o.name, o.boxes, o.source]), [[grunt.name, 5, ""]]);
    await page.click("New opponent…");
    await begin(own[0].id);
    await page.click("Add to the fight");
    await saved(id, "the saved one", (f) => f.fighters.length === 1 && f.fighters[0].physical_boxes === 5);
  }

  /** Somebody from the books, who comes back as a character that the players don't know of. */
  async function comesBack(edition) {
    await newCampaign(edition);
    const id = await campaign();
    const { books } = await invoke("list_opponents", { campaignId: id, edition, house: {} });
    // With implants, so that there is something to add up.
    const one = books.find((o) => o.lines.some((l) => l.label === "Augmentations") && o.attributes.some((a) => a.value > a.natural));
    if (!one) throw new Error("no opponent with implants");
    await master();
    await page.click("New opponent…");
    await begin(one.id);
    await page.click("Make a character of them…");
    await page.text(`Make a character of ${one.name}?`);
    await page.until("the metatypes", () => document.querySelector('dialog select[aria-label="Metatype"]')?.options.length > 1);
    await shot(`opponents-${edition.toLowerCase()}-comes-back`);
    await page.click("Make the character");
    await page.text(`${one.name} is a character of this campaign now`);
    await shot(`opponents-${edition.toLowerCase()}-came-back`);
    const [made] = await invoke("list_characters", { campaignId: id });
    same("the mark", [made.name, made.gm_only], [one.name, true]);
    await page.click("Close");
    // It is on the screen, on the other side, and doesn't come with the group.
    await page.until("it among the characters", (n) => [...document.querySelectorAll("section")].some((s) => s.innerText.includes("Game master only") && s.innerText.includes(n)), one.name);
    if (await page.evaluate(() => [...document.querySelectorAll("button")].some((b) => b.innerText.includes("The whole group joins")))) throw new Error("the group has somebody");
    await page.click("← Back");
    await page.text("// Game master only");
    await page.click("Open");
    await page.text("⚔ Play");
    const sheet = await invoke("get_character", { id: made.id });
    same("the Essence", sheet.computed_attributes.essence, Math.round(Number(one.essence) * 100));
    if (!sheet.base.notes.includes(one.lines[0].texts[0])) throw new Error("the block isn't in the notes");
  }

  return {
    async "Opponents: one of SR4 comes back as a character"() {
      await comesBack("SR4");
    },

    async "Opponents: one of SR5 comes back as a character"() {
      await comesBack("SR5");
    },

    async "Opponents: one of SR6 comes back as a character"() {
      await comesBack("SR6");
    },

    "SR4 opponents: a group from the books and its lieutenant": () => fromBooks("SR4", 2),
    "SR5 opponents: a group from the books and its lieutenant": () => fromBooks("SR5", 2),
    "SR6 opponents: a group from the books and its lieutenant": () => fromBooks("SR6", 2),

    "SR5 opponents: made without any book, and a character against the group": async () => {
      await newCampaign("SR5");
      const id = await campaign();
      await page.fill("Character name", "Ann");
      await page.select("Point Buy");
      await page.click("Start Building");
      await page.click("Save Character");
      await page.text("// Derived Stats");
      // As if the game data had none, and the list of characters came late.
      await page.evaluate(() => {
        const tauri = window.__TAURI_INTERNALS__;
        const asked = tauri.invoke;
        tauri.invoke = async (cmd, args) => {
          const answer = await asked(cmd, args);
          if (cmd === "list_characters") await new Promise((r) => setTimeout(r, 2000));
          return cmd === "list_opponents" ? { ...answer, books: [] } : answer;
        };
      });
      await page.click("← Characters");
      await master();
      await page.until("Ann against the group", () => {
        const box = document.querySelector('input[aria-label="Ann is on the other side"]');
        if (box && !box.checked) box.click();
        return box?.checked;
      });
      await page.click("Ann joins");
      const fight = await saved(id, "Ann", (f) => f.fighters.length === 1);
      same("Ann's side", [fight.fighters[0].against, fight.foes.length], [true, 1]);

      await page.click("New opponent…");
      await page.text("The game data has no opponents from books.");
      await page.fill("Name of the opponent", "Goose");
      await page.fill("Name of the group", "Pond");
      await labelled(page, "Professional Rating", 3);
      await labelled(page, "Body", 6);
      await page.fill("Another skill", "Honking");
      await page.click("Add the skill");
      await page.until("the rating of Honking", () => {
        const input = document.querySelector('input[aria-label="Rating of Honking"]');
        if (!input) return false;
        Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(input, "4");
        input.dispatchEvent(new Event("input", { bubbles: true }));
        return true;
      });
      await page.click("Save for later");
      await page.text("Goose is saved.");
      const { own } = await invoke("list_opponents", { campaignId: id, edition: "SR5", house: {} });
      // 8 and half of Body; Honking with the attribute that stands first.
      same("the goose", [own[0].boxes, own[0].skills[0].rating, own[0].skills[0].attribute], [11, 4, "BOD"]);
      await page.click("Add to the fight");
      await open("Goose");
      await page.text("10 dice");
      // Someone invented can help the group, too.
      await page.until("the goose to change sides", () => {
        const box = document.querySelector('input[aria-label="Goose is on the other side in this fight"]');
        if (box?.checked) box.click();
        return box && !box.checked;
      });
      await saved(id, "the goose's side", (f) => f.fighters.some((x) => x.name === "Goose" && !x.against));
      await page.click("New opponent…");
      await begin(own[0].id);
      await page.click("Delete it");
      await page.text("Goose is deleted.");
      same("nobody is saved", (await invoke("list_opponents", { campaignId: id, edition: "SR5", house: {} })).own, []);
      // The one in the fight has its own copy. Ann stays on the other side after it.
      await saved(id, "the goose", (f) => f.fighters.some((x) => x.block?.name === "Goose"));
      await page.click("End the fight…");
      await page.click("End it");
      same("who is against", (await saved(id, "nobody", (f) => f.fighters.length === 0)).foes.length, 1);
    },
  };
};
