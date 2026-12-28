// What the game master says about the place changes the dice of everybody in it, and nothing else.
// The values of the books are read from the game data: none of them is in here.
import { labelled } from "./houserules.mjs";
import { spend } from "./sr6char.mjs";

export default ({ page, shot, newCampaign }) => {
  const invoke = (cmd, args) => page.evaluate((c, a) => window.__TAURI_INTERNALS__.invoke(c, a), cmd, args);
  const same = (what, found, wanted) => {
    const [a, b] = [found, wanted].map((v) => JSON.stringify(v));
    if (a !== b) throw new Error(`${what}: ${a} instead of ${b}`);
  };
  const choose = (label, value) =>
    page.until(`${label}: ${value}`, (l, v) => {
      const select = document.querySelector(`select[aria-label="${l}"]`);
      if (!select || ![...select.options].some((o) => o.value === v)) return false;
      if (select.value !== v) {
        select.value = v;
        select.dispatchEvent(new Event("change", { bubbles: true }));
      }
      return true;
    }, label, value);
  const tick = (label, on = true) =>
    page.until(`${label}: ${on}`, (l, v) => {
      const box = document.querySelector(`input[type="checkbox"][aria-label="${l}"]`);
      if (!box) return false;
      if (box.checked !== v) box.click();
      return box.checked === v;
    }, label, on);
  const unfold = () => page.until("the parts to unfold", () => {
    const all = [...document.querySelectorAll("details")];
    all.forEach((d) => (d.open = true));
    return all.length > 0;
  });
  /** The dice of the goose with a skill, as the screen shows them. */
  const goose = (skill, dice) =>
    page.until(`${dice} dice for ${skill}`, (s, n) => {
      const block = document.querySelector('[data-fighter="Goose"] details');
      if (block) block.open = true;
      return !!block && [...block.querySelectorAll("[data-skills] > span")].some((e) => e.innerText === `${s} ${n} dice`);
    }, skill, dice);
  const shown = (test, text) => page.until(`"${text}" for ${test}`, (x, y) => [...document.querySelectorAll(`[data-why="${x}"]`)].some((e) => e.innerText.includes(y)), test, text);
  const unsaid = (test) => page.until(`nothing said for ${test}`, (x) => !document.querySelector(`[data-why="${x}"]`), test);
  /** The number in brackets on a button of the play screen. */
  const pool = (label) =>
    page.evaluate((l) => {
      const b = [...document.querySelectorAll("button")].find((x) => x.innerText.startsWith(l));
      return b ? Number(/\((-?\d+)\)/.exec(b.innerText)?.[1]) : null;
    }, label);
  /** Every button to roll with, and its dice. */
  const pools = () =>
    page.evaluate(() => {
      const all = {};
      for (const b of document.querySelectorAll("button")) {
        const label = b.getAttribute("aria-label")?.startsWith("Roll ") ? b.getAttribute("aria-label") : b.innerText.replace(/ ?\(-?\d+\).*/s, "");
        const dice = /\((-?\d+)\)/.exec(b.innerText) ?? /^(\d+) dice/.exec(b.innerText);
        if (dice) all[label] = Number(dice[1]);
      }
      return all;
    });
  const perception = () =>
    page.evaluate(() => Number([...document.querySelectorAll("[data-member] span")].find((e) => /^Perception \d+$/.test(e.innerText))?.innerText.split(" ")[1]));

  const BUILD = {
    SR4: () => page.click("Start Building"),
    SR5: async () => {
      await page.click("Start Building");
      await page.click("Skills");
      await page.select("Automatics");
      await page.click("Add");
      await page.click("Gear");
      await page.select("Ares Alpha");
      await page.click("Add");
    },
    SR6: async () => {
      await page.click("Start Building");
      await page.text("Each letter is used once");
      await page.click("Gear");
      await spend(page);
    },
  };

  /** A campaign with Ann, and with a goose that shoots, honks and casts. */
  async function begin(edition) {
    await newCampaign(edition);
    await page.fill("Character name", "Ann");
    await BUILD[edition]();
    await page.click("Save Character");
    await page.text("// Derived Stats");
    const [recent] = await invoke("get_recent_campaigns", {});
    const campaign = await invoke("open_campaign", { path: recent.path });
    const [{ id }] = await invoke("list_characters", { campaignId: campaign.id });
    await page.click("← Characters");
    await master();
    await page.click("New opponent…");
    await page.fill("Name of the opponent", "Goose");
    await labelled(page, "Agility", 6);
    for (const skill of ["Pistols", "Honking"]) {
      await page.fill("Another skill", skill);
      await choose("Attribute of the skill", "AGI");
      await page.click("Add the skill");
      await page.until(`the rating of ${skill}`, (s) => {
        const input = document.querySelector(`input[aria-label="Rating of ${s}"]`);
        if (!input) return false;
        Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(input, "9");
        input.dispatchEvent(new Event("input", { bubbles: true }));
        return true;
      }, skill);
    }
    await page.click("Add to the fight");
    await goose("Pistols", 15);
    const state = async () => JSON.stringify([await invoke("get_ledger", { characterId: id }), (await invoke("get_character", { id })).base]);
    return { id, campaign: campaign.id, state, before: await state() };
  }
  const master = async () => {
    await page.click("Game master…");
    await page.text("The place");
    await page.until("Ann", () => !!document.querySelector("[data-member]"));
  };
  const play = async () => {
    await page.click("Open Ann");
    await page.click("⚔ Play");
    await page.text("← Sheet");
  };
  const back = async () => {
    await page.click("← Sheet");
    await page.click("← Characters");
    await master();
  };
  const finish = async ({ campaign, state, before }) => {
    await page.click("Nothing special any more");
    await goose("Pistols", 15);
    const quiet = (now) => !now || !(now.light || now.air || now.wind || now.noise || now.background || now.others.length || now.barriers.length || Object.values(now.people).some((p) => p.spared.length));
    for (let i = 0; !quiet((await invoke("get_surroundings", { campaignId: campaign, edition: "SR5", house: {} })).now); i++) {
      if (i > 50) throw new Error("the surroundings stay in the file");
      await new Promise((r) => setTimeout(r, 100));
    }
    same("Ann's sheet and history", await state(), before);
  };

  /** Without any book. */
  async function typed(edition) {
    const all = await begin(edition);
    const free = await perception();
    await page.click("Another modifier");
    await page.fill("What it is", "Mud");
    await labelled(page, "Dice, + or −", -2);
    await choose("For", "ranged");
    await goose("Pistols", 13);
    await shown("skills", "Mud −2");
    await goose("Honking", 15);
    await choose("For", "sight");
    await goose("Pistols", 15);
    await shown("sight", "Mud −2");
    same("noticing something", await perception(), Math.max(0, free - 2));

    await page.click("A barrier");
    await labelled(page, "Structure", 5);
    if (edition === "SR6") {
      await page.text("takes 3 less damage");
    } else {
      await page.text("Shooting blind through it costs 6 dice.");
      await page.until("five boxes", () => document.querySelectorAll('[data-barrier] button[aria-label^="Barrier: "]').length === 5);
    }
    if (edition !== "SR4") await labelled(page, "Noise", 2);
    await labelled(page, "Dice, + or −", 4);
    await choose("For", "");
    await goose("Pistols", 19);
    await shot(`surroundings-${edition.toLowerCase()}`);

    // The player's screen says the same, and can say that it doesn't concern Ann.
    await play();
    await page.text("// Surroundings");
    await shown("other", "Mud +4");
    const more = await pools();
    await tick("Other modifiers doesn't affect Ann");
    await unsaid("other");
    const plain = await pools();
    if (edition === "SR5") same("the rifle has it", more["Roll Ares Alpha"] - plain["Roll Ares Alpha"], 4);
    // Each pool has it once, or not at all: that is for resisting damage and what isn't a test.
    const by = Object.keys(plain).map((label) => [label, more[label] - plain[label]]);
    same("changed otherwise", by.filter(([, n]) => n !== 0 && n !== 4), []);
    const once = by.filter(([, n]) => n === 4).map(([label]) => label);
    for (const label of edition === "SR6" ? ["Roll Defense", "Roll Surprise"] : ["Defense", "Surprise", "Roll Unarmed Attack"]) same(`${label} has it`, once.includes(label), true);
    await back();
    await unfold();
    await page.until("Ann isn't affected", () => document.querySelector(`[aria-label="Other modifiers doesn't affect Ann"]`)?.checked === true);
    same("noticing something as before", await perception(), free);
    await finish(all);
    await play();
    await page.until("no surroundings", () => !document.body.innerText.includes("Mud"));
  }

  /** An elf who casts and summons: each kind of test has its own dice, and each pool has them once. */
  async function kinds(edition) {
    await newCampaign(edition);
    await page.select("Elf");
    await page.fill("Character name", "Ann");
    await page.select(edition === "SR4" ? "Karma" : "Point Buy");
    await page.click("Start Building");
    await page.click("Qualities");
    await page.select("+ Magician");
    await page.click("Add");
    await page.click("Attributes");
    for (let i = 0; i < 2; i++) await page.click("+", 9);
    await page.click("Skills");
    for (const skill of ["Assensing", "Automatics", "Spellcasting", "Summoning"]) {
      await page.select(skill);
      await page.click("Add");
    }
    await page.click("Magic");
    await page.select("Hermetic");
    await page.click("Follow tradition");
    await page.select("Invisibility");
    await page.click("Learn");
    await page.click("Save Character");
    await page.text("// Derived Stats");
    const [recent] = await invoke("get_recent_campaigns", {});
    const { id } = await invoke("open_campaign", { path: recent.path });
    const [ann] = await invoke("list_characters", { campaignId: id });
    /** The dice in play with these surroundings. */
    const dice = async (now) => {
      await invoke("save_surroundings", { campaignId: id, now });
      await page.click("⚔ Play");
      if (now) await page.text("// Surroundings");
      const all = await pools();
      await page.click("← Sheet");
      return all;
    };
    const free = await dice(null);
    const changed = {};
    for (const tests of ["ranged", "melee", "defense", "sight", "magic", "matrix"]) {
      const now = await dice({ others: [{ what: "Mud", dice: 4, tests }] });
      const by = Object.keys(free).map((label) => [label, now[label] - free[label]]).filter(([, n]) => n !== 0);
      same(`${tests}: not once`, by.filter(([, n]) => n !== 4), []);
      changed[tests] = by.map(([label]) => label).sort();
    }
    const count = await dice({ background: 1 });
    changed.background = Object.keys(free).filter((label) => count[label] < free[label]).sort();
    const sr5 = edition === "SR5";
    const spells = ["Spellcasting: Invisibility", "Summoning"];
    same("what changes", changed, {
      ranged: [],
      melee: ["Roll Unarmed Attack", ...(sr5 ? ["Unarmed Attack"] : [])],
      defense: ["Defense", ...(sr5 ? ["Defense against shots", "Defense in close combat"] : [])],
      sight: ["Perception"],
      magic: ["Assensing", "Drain", "Resist drain", ...spells],
      matrix: [],
      // SR4 lowers Magic itself.
      background: sr5 ? ["Assensing", "Drain", "Resist drain", ...spells] : spells,
    });

    // The game master sees the same drain, and resisting damage as it was.
    await page.click("← Characters");
    await master();
    const { pools: own } = await invoke("get_character", { id: ann.id });
    const drain = own.tests.find((x) => x.name === "Drain").value;
    await page.until("the drain on the game master's screen", (n) => [...document.querySelectorAll("[data-member] span")].some((e) => e.innerText === `Drain ${n}`), drain - (sr5 ? 1 : 0));
    // An elf sees in the dark without anybody saying so.
    await unfold();
    await page.until("low-light vision", () => document.querySelector('[aria-label="Ann: Low-light vision"]')?.checked === true);
    await invoke("save_surroundings", { campaignId: id, now: null });
  }

  const table = async (all, edition) => (await invoke("get_surroundings", { campaignId: all.campaign, edition, house: {} })).sight;

  return {
    "SR4 surroundings: a modifier and a barrier of one's own": () => typed("SR4"),
    "SR5 surroundings: a modifier, noise and a barrier of one's own": () => typed("SR5"),
    "SR6 surroundings: a modifier, noise and a barrier of one's own": () => typed("SR6"),

    "SR4 surroundings: an elf who does magic, kind by kind": () => kinds("SR4"),
    "SR5 surroundings: an elf who does magic, kind by kind": () => kinds("SR5"),

    "SR4 surroundings: light from the book, and magic": async () => {
      const all = await begin("SR4");
      const dark = (await table(all, "SR4")).find((r) => r.id === "dark");
      await choose("Light", "dark");
      await goose("Pistols", 15 + dark.dice[0]);
      await goose("Honking", 15);
      await unfold();
      await tick("Goose: Thermographic vision");
      await goose("Pistols", 15 + dark.dice[2]);
      await labelled(page, "Background count", -3);
      await page.text("Magic is 3 lower");
      await play();
      await shown("melee", `Sight −${-dark.dice[0]}`);
      await shown("melee", `p. ${dark.page}`);
      await tick("Ann: Thermographic vision");
      await shown("melee", `Sight −${-dark.dice[2]}`);
      await shot("surroundings-sr4-play");
      await back();
      await finish(all);
    },

    "SR5 surroundings: the worst of light, weather and range counts": async () => {
      const all = await begin("SR5");
      const [{ dice, page: printed }] = await table(all, "SR5");
      await choose("Light", "partial");
      await goose("Pistols", 15 + dice[1]);
      await choose("Wind", "2");
      await goose("Pistols", 15 + dice[2]);
      await choose("Rain, fog or smoke", "2");
      await goose("Pistols", 15 + dice[3]);
      await goose("Honking", 15);
      await play();
      await shown("ranged", `Sight −${-dice[3]}`);
      await shown("defense", `Sight −${-dice[2]}`);
      await shown("defense", `p. ${printed}`);
      await choose("Range of the next shot", "3");
      await shown("ranged", `Sight −${-dice[3]}`);
      await shot("surroundings-sr5-play");
      const less = await pool("Defense in close combat");
      const shot3 = (await pools())["Roll Ares Alpha"];
      await tick("Light and weather doesn't affect Ann");
      await unsaid("defense");
      const free = await pool("Defense in close combat");
      same("dice for a shot", shot3, Math.max(0, (await pools())["Roll Ares Alpha"] + dice[3]));
      same("dice for defense", less, Math.max(0, free + dice[2]));
      await back();
      await finish(all);
    },
  };
};
