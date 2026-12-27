import { allow } from "./houserules.mjs";

export default ({ page, shot, newCampaign }) => {
  const show = (title) =>
    page.until(`heading "${title}"`, (t) => {
      const found = [...document.querySelectorAll("h2, h3, button")].find((h) => h.innerText.startsWith(t));
      found?.scrollIntoView();
      return !!found;
    }, title);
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
