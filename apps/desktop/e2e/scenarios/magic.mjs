import { allow } from "./houserules.mjs";

import { type } from "./sr6char.mjs";

export default ({ page, shot, newCampaign }) => {
  const show = (title) =>
    page.until(`heading "${title}"`, (t) => {
      const found = [...document.querySelectorAll("h2, h3, button")].find((h) => h.innerText.startsWith(t));
      found?.scrollIntoView();
      return !!found;
    }, title);
  /** From a list that adds what is chosen: by its place, or the start of its text. */
  const add = (label, which) =>
    page.until(`${label}: ${which}`, (l, w) => {
      const select = document.querySelector(`select[aria-label="${l}"]`);
      const options = [...(select?.options ?? [])].filter((o) => o.value);
      const found = typeof w === "number" ? options[w] : options.find((o) => o.text.startsWith(w));
      if (!found) return false;
      Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(select, found.value);
      select.dispatchEvent(new Event("change", { bubbles: true }));
      return true;
    }, label, which);
  return {
  async "SR5 magic: a pixie has some by nature"() {
    await newCampaign("SR5");
    await page.select("Point Buy");
    await page.select("Pixie");
    await page.click("Start Building");
    await page.click("Attributes");
    await page.text("1-6");
    await page.click("+", 9); // Magic 1 to 2
    await shot("magic-natural");
    await page.click("Save Character");
    await page.text("Magic");
    await shot("magic-natural-sheet");
  },

  async "SR4: a Way that takes over the powers of another"() {
    await newCampaign("SR4");
    await page.click("Start Building");
    await page.click("Qualities");
    await page.select("+ Adept");
    await page.click("Add");
    await page.select("+ The Totem's Way");
    await page.select("The Warrior's Way");
    await page.click("Add");
    await page.text("The Totem's Way (The Warrior's Way)");
    await page.click("Attributes");
    for (let i = 0; i < 2; i++) await page.click("+", 9);
    await page.click("Magic");
    for (const power of ["Quick Draw", "Rooting", "Killing Hands"]) {
      await page.select(power);
      await page.click("Add power");
    }
    // One of the first list, one that no list has, and one more than Magic 3 allows.
    await page.until("a discount for two powers", () => [...document.querySelectorAll("label")].filter((l) => l.innerText.trim() === "Way").length === 2);
    await page.until("the first Way", () => {
      const box = [...document.querySelectorAll("label")].find((l) => l.innerText.trim() === "Way")?.querySelector("input");
      if (box && !box.checked) box.click();
      return box?.checked;
    });
    await page.until("no second discount", () => [...document.querySelectorAll("label")].filter((l) => l.innerText.trim() === "Way").length === 1);
    await shot("sr4-way");
  },

  async "SR5: what needs something else is refused, unless the table allows it"() {
    const reason = (of, why) =>
      page.until(`"${of}" to be refused`, (o, w) =>
        [...document.querySelectorAll("option")].some((x) => x.disabled && x.text.startsWith(o) && x.text.includes(w)), of, why);
    const start = async () => {
      await page.select("Point Buy");
      await page.click("Start Building");
      await page.click("Qualities");
      await page.select("+ Magician");
      await page.click("Add");
    };
    await newCampaign("SR5");
    await start();
    await page.click("Magic");
    await reason("Ally Conjuration", "Needs Invocation");
    await shot("refused-spell");
    await page.click("Augs");
    await page.click("Bioware");
    await page.select("Adrenaline Pump Optimization");
    await page.text("Needs Adrenaline Pump");
    await page.until("no way to add it", () => [...document.querySelectorAll("button")].find((b) => b.innerText === "Add")?.disabled);
    await shot("refused-ware");
    await page.select("Adrenaline Pump");
    await page.click("Add");
    await page.select("Adrenaline Pump Optimization");
    await page.click("Add");
    await page.text("Adrenaline Pump Optimization");
    await newCampaign("SR5");
    await allow(page, "Anything can be taken, whatever it needs, rules out or how often");
    await start();
    await page.click("Magic");
    await page.select("Ally Conjuration");
    await page.click("Learn");
    await page.text("1 known");
  },

  async "SR5 magic: an art brings one of its lessons along"() {
    await newCampaign("SR5");
    await allow(page, "New characters can initiate or submerge");
    await page.select("Point Buy");
    await page.click("Start Building");
    await page.click("Qualities");
    await page.select("+ Magician");
    await page.click("Add");
    await page.click("Attributes");
    await page.click("+", 9); // Magic 2
    await page.click("Magic");
    await page.text("Initiation");
    await page.select("Arts");
    await page.select("Geomancy");
    await page.click("Initiate to grade 1 and learn Geomancy (13 karma)");
    await page.text("Geomancy brings one of its metamagics, rituals or enchantments along");
    const karma = await page.evaluate(() => document.body.innerText.match(/Karma: (\d+)\/800/)[1]);
    const along = async (art, lesson) => {
      const list = `select[aria-label="lessons of ${art}"]`;
      await page.until(lesson, (l, n) => [...document.querySelectorAll(`${l} option`)].some((o) => o.value === n), list, lesson);
      await page.evaluate((l, n) => {
        const select = document.querySelector(l);
        select.value = n;
        select.dispatchEvent(new Event("change", { bubbles: true }));
      }, list, lesson);
    };
    await along("Geomancy", "Ley Sight");
    await shot("magic-sr5-art");
    await page.click("Learn it with the art");
    const gone = () => page.until("no more lessons", () => !document.querySelector('[data-testid="art-lesson"]'));
    await gone();
    await page.text(`Karma: ${karma}/800`);
    await page.text("1 known");
    // Without the grade the art is gone, and what came with it.
    await page.click("Undo grade 1");
    await page.text("0 known");
    await page.select("Geomancy");
    await page.click("Initiate to grade 1 and learn Geomancy (13 karma)");
    await along("Geomancy", "Ley Sight");
    await page.click("Learn it with the art");
    await gone();
    await page.click("Save Character");

    // The same in play, with a metamagic, which would cost a grade of its own.
    await page.click("// Magic");
    await page.text("Available: ");
    const start = await page.evaluate(() => Number(document.body.innerText.match(/Available: (\d+) karma/)[1]));
    for (let i = 0; i < 4; i++) {
      await page.click("Apply", 0);
      await page.text(`Available: ${start + 5 * (i + 1)} karma`);
    }
    await page.select("Arts");
    await page.select("Apotropaic Magic");
    await page.click("Initiate to grade 2 and learn Apotropaic Magic (16 karma)");
    await page.text(`Available: ${start + 4} karma`);
    await along("Apotropaic Magic", "Shielding");
    await page.click("Learn it with the art");
    await gone();
    await page.text(`Available: ${start + 4} karma`);
    await page.click("// Career Timeline");
    await page.text("+ Shielding free");
    await shot("magic-sr5-art-play");
  },

  async "SR5 magic: aspected magicians have one group of skills"() {
    await newCampaign("SR5");
    await page.click("Start Building");
    await page.click("Aspected Magician: Sorcery");
    await page.click("Skills");
    await page.select("Sorcery (");
    await page.click("Add group");
    await page.until("checkbox for the free group", () => {
      const box = document.querySelector('input[aria-label="Sorcery free with priority"]');
      box?.click();
      return !!box;
    });
    await page.text("Free groups: 1/1");
    await page.text("Groups: 0/0");
    await page.click("Magic");
    await page.text("Learn");
    await shot("magic-aspected");
    await page.click("Priority");
    await page.click("Aspected Magician: Conjuring");
    await page.click("Magic");
    await page.text("The tradition decides which spirits come.");
    await page.text("Free groups: 0/1");
    await page.text("Groups: 2/0");
    await shot("magic-aspected-conjuring");
  },

  async "SR5 magic: talents of other books come with a priority"() {
    const groups = (...wanted) =>
      page.until(`the groups ${wanted.join(", ") || "none"}`, (wanted) => {
        const names = [...document.querySelectorAll("option")].filter((o) => !o.disabled).map((o) => o.innerText);
        const has = (name) => names.some((n) => n.startsWith(`${name} (`));
        return has("Stealth") && ["Sorcery", "Conjuring", "Enchanting"].every((name) => has(name) === wanted.includes(name));
      }, wanted);
    const free = (name) =>
      page.until(`checkbox for ${name}`, (name) => {
        const box = document.querySelector(`input[aria-label="${name} free with priority"]`);
        box?.click();
        return !!box;
      }, name);
    const none = (what, text) => page.until(`no ${what}`, (text) => !document.body.innerText.includes(text), text);
    await newCampaign("SR5");
    await page.click("Start Building");
    await page.click("Magician (3)");
    await page.click("Magic");
    await page.select("Heal");
    await page.click("Learn");
    await page.text("1 known");
    await page.click("Priority");
    await page.click("Apprentice (3)");
    await page.text("An apprentice has to choose a kind of spell and a kind of spirit");
    await shot("magic-apprentice");
    await page.click("Qualities");
    await page.text("free");
    await page.select("Health");
    await page.select("Spirit of Air");
    await none("missing choice", "An apprentice has to choose");
    await page.text("Apprentice (Health");
    await page.click("Skills");
    await groups("Sorcery", "Conjuring");
    await page.select("Conjuring (");
    await page.click("Add group");
    await free("Conjuring");
    await page.text("Free groups: 1/1");
    await shot("magic-apprentice-skills");
    await page.click("Priority");
    await page.click("Explorer (5)");
    await none("free group", "Free groups");
    await page.text("Free skills: 0/2");
    await page.click("Skills");
    await groups();
    await page.select("Assensing");
    await page.click("Add");
    await free("Assensing");
    await page.text("Free skills: 1/2");
    await shot("magic-explorer-skills");
    await page.click("Magic");
    await page.text("[Explorer]");
    await none("spells", "Spells");
    await page.click("Qualities");
    await page.text("Explorer");
    await none("apprentice", "Apprentice (Health");
    await page.click("Priority");
    await page.click("Magician (3)");
    await page.click("Qualities");
    await page.text("No qualities selected.");
    await page.click("Magic");
    await page.text("[Magician]");
    await none("spell of before", "1 known");
    // One is made, saved and goes on learning.
    await page.click("Priority");
    await page.text("Apprentice (3), Enchanter (5)");
    await page.click("Apprentice (3)");
    await page.click("Qualities");
    await page.select("Health");
    await page.select("Spirit of Air");
    await page.text("Apprentice (Health");
    await page.click("Skills");
    await free("Conjuring");
    await page.text("Free groups: 1/1");
    await page.click("Save Character");
    await page.text("SR5 Human");
    await page.click("// Magic");
    await page.text("Available:");
    await page.until("only spells for health", () => {
      const open = [...document.querySelectorAll("option")].filter((o) => !o.disabled).map((o) => o.innerText);
      return open.some((o) => o.startsWith("Heal")) && !open.some((o) => o.startsWith("Fireball"));
    });
    await shot("magic-apprentice-play");
  },

  async "SR5 magic: with karma, a quality makes an aspected magician"() {
    for (const method of ["Point Buy", "Life Modules"]) {
      await newCampaign("SR5");
      await page.select(method);
      await page.click("Start Building");
      await page.click("Qualities");
      await page.select("+ Aspected Magician");
      await page.select("Enchanting");
      await page.click("Add");
      await page.click("Skills");
      await page.until("only its own group", () => {
        const names = [...document.querySelectorAll("option")].filter((o) => !o.disabled).map((o) => o.innerText);
        const has = (name) => names.some((n) => n.startsWith(`${name} (`));
        return has("Enchanting") && !has("Sorcery") && !has("Conjuring");
      });
      await shot(`magic-aspected-${method === "Point Buy" ? "karma" : "modules"}`);
      await page.click("Save Character");
      await page.text("SR5 Human");
    }
  },

  async "SR5 magic: a mystic adept is built, saved and initiated"() {
    await newCampaign("SR5");
    await allow(page, "New characters can initiate or submerge");
    await page.select("Point Buy");
    await page.click("Start Building");
    await page.click("Qualities");
    await page.select("+ Mystic Adept");
    await page.click("Add");
    await page.select("+ Mentor Spirit");
    await page.click("Add");
    await page.click("Attributes");
    await page.click("+", 9); // Magic 1 to 2
    await page.click("+", 9);
    await page.click("+", 9);
    await page.click("+", 4); // Willpower
    await page.click("Skills");
    await page.select("Spellcasting");
    await page.click("Add");
    await page.click("Gear");
    await page.click("Gear", 1);
    await page.select("Spellcasting Focus, Combat");
    await page.click("Add");
    await page.click("Magic");
    await page.text("Which mentor spirit isn't chosen");
    await page.select("Hermetic");
    await page.click("Follow tradition");
    await page.text("drain WIL + LOG");
    await page.select("Bear");
    await page.select("Magician:");
    await page.click("Follow mentor spirit");
    await page.select("Fireball");
    await page.click("Learn");
    await page.text("Spellcasting 5"); // Magic 4 and 1
    await page.text("drain F-1");
    await page.click("Bond Spellcasting Focus, Combat");
    await page.text("Spellcasting 6");
    await page.select("Combat Sense");
    await page.click("Add power");
    await page.text("0.50 of 1.00 power points");
    await page.click("Raise Combat Sense");
    await page.click("Raise Combat Sense");
    await page.text("1.50 of 2.00 power points");
    await page.select("Spirit of Fire");
    await page.click("Add spirit");
    await page.text("Force 1");
    await page.select("Centering");
    await page.click("Initiate to grade 1 and learn Centering (13 karma)");
    await page.text("Initiation Grade 1");
    await show("Spells");
    await shot("magic-sr5-builder-end");
    await show("// Magic");
    await shot("magic-sr5-builder");
    await page.click("Save Character");
    await page.click("// Magic");
    await page.text("Spellcasting 6");
    for (let i = 1; i <= 6; i++) {
      await page.click("Apply", 0);
      await page.text(`Available: ${7 + 5 * i} karma`);
    }
    await page.select("Manabolt");
    await page.click("Learn (5 karma)");
    await page.text("Available: 32 karma");
    await page.click("Raise Combat Sense");
    await page.text("2.00 of 2.00 power points");
    await page.select("Quickening");
    await page.click("Initiate to grade 2 and learn Quickening (16 karma)");
    await page.text("Available: 16 karma");
    await page.text("Grade 2");
    await page.click("Raise services of Spirit of Fire");
    await show("// Magic");
    await shot("magic-sr5-play");
    await page.click("// Career Timeline");
    await page.text("Initiated Grade 2 16k");
    await page.text("+ Quickening free");
    await page.text("Learned Manabolt 5k");
    await page.click("// Karma Improvements");
    await page.text("MAG 4");
    await page.click("// Character Sheet");
    await page.text("Combat Sense");
    await show("// Character Sheet");
    await shot("magic-sr5-sheet");
    await page.click("⚔ Play");
    await page.click("Resist drain (");
    await page.click("Spellcasting: Fireball (6)");
    await show("// Magic");
    await shot("magic-sr5-table");

    // Quickening: up to the Force in karma, and the spell keeps itself up.
    await page.click("← Sheet");
    await page.click("// Magic");
    await page.select("Invisibility");
    await page.click("Learn (5 karma)");
    await page.text("Available: 11 karma");
    await page.click("⚔ Play");
    await page.click("Keep up Invisibility");
    await page.text("-2 dice from every test");
    await page.evaluate(() => {
      const karma = document.querySelector('[aria-label="Karma for Invisibility"]');
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(karma, "3");
      karma.dispatchEvent(new Event("input", { bubbles: true }));
    });
    await show("// Kept up");
    await shot("magic-sr5-quicken");
    await page.click("Quicken Invisibility");
    await page.text("dice against dispelling");
    await page.until("no penalty", () => !document.body.innerText.includes("dice from every test"));
    await show("// Kept up");
    await shot("magic-sr5-quickened");
    await page.click("← Sheet");
    await page.click("// Career Timeline");
    await page.text("Quickened Invisibility 3k");
    await page.click("⚔ Play");
    await page.click("End Invisibility");
    await page.until("it ended", () => !document.body.innerText.includes("dice against dispelling"));
  },

  async "SR5 magic: a tradition of one's own, and reagents of another one"() {
    await newCampaign("SR5");
    await page.click("Start Building");
    await page.click("Skills");
    await page.select("Alchemy");
    await page.click("Add");
    await page.click("Gear");
    await page.click("Gear", 1);
    await page.select("Reagents, per dram");
    await page.select("Shamanic");
    await type(page, "Quantity", "4");
    await page.click("Add");
    await page.click("Magic");
    await page.select("Custom");
    await page.until("what resists drain", () => {
      const select = [...document.querySelectorAll("select")].find((s) => [...s.options].some((o) => o.value === "{WIL} + {LOG}"));
      if (!select) return false;
      Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(select, "{WIL} + {LOG}");
      select.dispatchEvent(new Event("change", { bubbles: true }));
      return true;
    });
    await page.text("It can call one spirit for each kind of spell");
    await page.evaluate(() => {
      const pick = document.querySelector('[aria-label="Spirit for Combat"]');
      Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(pick, "Spirit of Beasts");
      pick.dispatchEvent(new Event("change", { bubbles: true }));
    });
    await shot("magic-sr5-own-tradition-choices");
    await page.click("Follow tradition");
    await page.text("Combat: Spirit of Beasts");
    await page.select("Fireball");
    await page.until("a choice to learn it as a preparation", () => {
      const label = [...document.querySelectorAll("label")].find((l) => l.innerText.includes("As a preparation"));
      label?.querySelector("input").click();
      return !!label;
    });
    await page.click("Learn");
    await page.click("Save Character");
    await page.click("// Magic");
    await page.text("Combat: Spirit of Beasts");
    await page.click("⚔ Play");
    await page.text("they are for another tradition and count as 2");
    await show("// Magic");
    await shot("magic-sr5-own-tradition");

    // An alchemical preparation, with the foreign reagents as its limit.
    await page.text("Drain ");
    await page.click("Raise Drams of reagents");
    await page.click("Raise Drams of reagents");
    await page.click("Raise Drams of reagents");
    await page.click("Raise Drams of reagents");
    await page.text("limit 2");
    await page.click("Make the preparation");
    await page.text("Hits against it");
    await page.until("reagents are gone", () => !document.body.innerText.includes("they are for another tradition"));
    for (let i = 0; i < 12; i++) await page.evaluate(() => document.querySelector('[aria-label="Lower Hits against it"]')?.click());
    for (let i = 0; i < 3; i++) await page.click("Raise Hits");
    await show("// Preparations");
    await shot("magic-sr5-preparing");
    await page.click("Keep the preparation");
    await page.text("On command");
    await page.click("Raise Hours since");
    await show("// Preparations");
    await shot("magic-sr5-prepared");
    await page.click("Set off Fireball");
    await page.until("it is gone", () => !document.body.innerText.includes("Set off ("));
  },

  async "SR4 magic: a mystic adept divides Magic"() {
    await newCampaign("SR4");
    await page.select("Karma");
    await page.click("Start Building");
    await page.click("Qualities");
    await page.select("+ Mystic Adept");
    await page.click("Add");
    await page.select("+ Mentor Spirit");
    await page.click("Add");
    await page.click("Attributes");
    await page.click("+", 9);
    await page.click("+", 9);
    await page.click("+", 9);
    await page.click("Skills");
    await page.select("Spellcasting");
    await page.click("Add");
    await page.click("Magic");
    await page.select("Hermetic");
    await page.click("Follow tradition");
    await page.select("Cat");
    await page.select("+2 dice to Infiltration Tests");
    await page.click("Follow mentor spirit");
    await page.select("Invisibility");
    await page.click("Learn");
    await page.text("Spellcasting 7"); // Magic 4, 1 and the mentor's 2
    await page.select("Critical Strike");
    await page.click("Add power");
    await page.text("Magic for spells: 3");
    await page.text("Spellcasting 6");
    await page.click("Initiate to grade 1 (13 karma)");
    await page.text("1 free to learn from your grades");
    await shot("magic-sr4-builder");
    await page.click("Save Character");
    await page.click("// Magic");
    await page.click("Raise power points");
    await page.text("Magic for spells: 2");
    await page.text("Spellcasting 5");
    await show("// Magic");
    await shot("magic-sr4-play");
    await page.select("Ally Conjuration");
    await page.click("Only learn Ally Conjuration (0 karma)");
    await page.click("Plan an ally spirit");
    await page.fill("Name of the ally", "Fluff");
    await page.select("Inhabitation");
    await page.fill("What the next power is for", "Wool");
    await add("Add a power", 0);
    await page.text("(Wool)");
    await add("Add a power", 0);
    await add("Add a skill", 0);
    await add("Add a spell", "Invisibility (3 karma)");
    // Force 1 for 8, a second power for 5, a skill for 5 and the spell.
    await page.text("The ally is bound (21 karma)");
    await show("Ally spirits");
    await shot("magic-sr4-ally-plan");
    for (let i = 0; i < 6; i++) await page.click("Apply", 0);
    await page.click("Bind the ally");
    await page.text("Banishing Resistance");
    await page.click("Change Fluff");
    await page.click("Raise Force");
    // The second power comes with the Force now.
    await page.text("The ritual worked (16 karma)");
    await show("Ally spirits");
    await shot("magic-sr4-ally");
    await page.click("Never mind");
    await page.click("Lose Fluff");
    await page.until("it is gone", () => !document.querySelector("[data-ally]"));
    await page.click("// Career Timeline");
    await page.text("Ally spirit lost: Fluff");
  },

  async "SR5 magic: a mentor asks what its gifts are for, and a new talent drops the old one's"() {
    await newCampaign("SR5");
    await allow(page, "New characters can initiate or submerge");
    await page.click("Start Building");
    await page.click("Qualities");
    await page.select("+ Mentor Spirit");
    await page.click("Add");
    await page.click("Magic");
    await page.text("Tradition");
    await new Promise((r) => setTimeout(r, 1500));
    await page.text("Qual +: 5/25");
    await page.click("Magic");
    await page.select("Hermetic");
    await page.click("Follow tradition");
    await page.select("Fireball");
    await page.click("Learn");
    await page.select("Spirit of Fire");
    await page.click("Add spirit");
    await page.click("Initiate to grade 1");
    await page.text("Karma: 19/25");
    await page.select("Lion");
    await page.select("Survival");
    await page.select("Magician:");
    await page.click("Follow mentor spirit");
    await page.text("Lion (Survival)");
    await page.click("Remove Lion");

    await page.click("Priority");
    await page.click("Adept (4) Channels");
    await page.click("Magic");
    await page.text("Adept Powers");
    await page.select("Dog");
    await page.select("Adept: 2 free");
    await page.click("Follow mentor spirit");
    await page.fill("Your choice", "Low-Light Vision");
    await page.click("Choose for Improved Sense");
    await page.text("Low-Light Vision · free");
    await page.fill("Your choice", "Thermographic Vision");
    await page.click("Choose for Improved Sense");
    await page.text("Thermographic Vision · free");
    await shot("magic-sr5-adept");
    await page.click("Save Character");
    await page.click("// Character Sheet");
    await page.text("Improved Sense (Low-Light Vision)");
    await page.until("no spells", () => !document.body.innerText.includes("Fireball"));
  },
};
};
