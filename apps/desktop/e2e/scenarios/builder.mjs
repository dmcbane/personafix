const earn = async (page, times) => {
  for (let i = 1; i <= times; i++) {
    await page.click("Apply", 0);
    await page.text(`Available: ${5 * i} karma`);
  }
};
/** Out to the list of characters, and in again. */
const reopen = async (page) => {
  await page.click("← Characters");
  await page.click("Open");
};
/** The Magic that the priorities gave: whatever the book says. */
const pointsOf = (page, more = 0) =>
  page.until("power points", (least) => {
    const all = document.body.innerText.match(/of (\d+\.\d+) power points/);
    return all && Number(all[1]) >= least ? Number(all[1]) : null;
  }, more);

export default ({ page, shot, newCampaign }) => ({
  async "SR4 character is built, saved and reopened"() {
    await newCampaign("SR4");
    await page.text("89 powers, 71 complex forms, for SR4");
    await page.select("Ork");
    await page.click("Start Building");
    await page.text("BP: 20/400");
    await page.click("+", 0);
    await page.text("BP: 30/400");
    await page.click("Augs");
    await page.select("Wired Reflexes");
    await page.text("Cost: 11,000¥");
    await page.click("Add");
    await page.text("BP: 33/400"); // 3 × 5,000¥
    await page.text("Essence: 4.00");
    await page.click("Gear");
    await page.click("Armor");
    await page.select("Armor Jacket");
    await page.click("Add");
    await page.click("Add a part to Armor Jacket");
    await page.select("Nonconductivity");
    await page.click("Add");
    await page.click("Done");
    await page.click("Remove Nonconductivity");
    await page.click("Remove Armor Jacket");
    await page.text("¥: 11,000/15,000");
    await page.click("Vehicles");
    await page.select("Suzuki Mirage");
    await page.click("Add");
    await page.text("¥: 17,500/20,000");
    await shot("sr4-gear");
    await shot("sr4-builder");
    await page.click("Save Character");
    await page.text("Street Samurai");
    await page.text("SR4 Ork");
    await shot("sr4-sheet");
  },

  async "SR4 karma character with a skill group and complex forms"() {
    await newCampaign("SR4");
    await page.select("Karma");
    await page.click("Start Building");
    await page.text("Karma: 0/750");
    await page.click("Qualities");
    await page.select("+ Technomancer");
    await page.click("Add");
    await page.text("Karma: 10/750");
    await page.click("Skills");
    await page.select("Cracking");
    await page.click("Add group");
    await page.text("Karma: 20/750");
    await page.click("Raise Cracking");
    await page.text("Karma: 30/750");
    await page.click("Magic");
    await page.select("Analyze");
    await page.click("Learn");
    await page.text("Karma: 32/750");
    await shot("sr4-karma");
    await page.click("Save Character");
    await shot("sr4-karma-sheet");
    await page.click("// Dice Roller");
    await page.text("Hacking (3)"); // Logic 1 and the group at 2
    await page.text("Electronic Warfare (3)");
    await page.click("▼ untrained skills and other tests");
    await page.text("Composure (2)");
    await page.text("Computer (0)");
    await shot("sr4-pools");
  },

  // What the letters give is only in the reader's own data, so no number of it is here.
  async "SR4 priorities: a magician with spells goes on learning in play"() {
    await newCampaign("SR4");
    await page.select("Priority");
    await page.click("Start Building");
    await page.text("Priority Selection");
    await page.click("Magician (");
    const chosen = () => page.until("a magician", () =>
      [...document.querySelectorAll("button")].some((b) => b.innerText.startsWith("Magician (") && b.className.includes("shadow-glow") && b.innerText.includes("Casts spells")));
    await chosen();
    for (const account of ["Attr: 0/", "Special: 0/", "Skills: 0/", "Contacts: 0/", "Spells: 0/"]) await page.text(account);
    if (await page.evaluate(() => /\bBP: /.test(document.body.innerText))) throw new Error("build points beside the priorities");
    await shot("sr4-priority");
    await page.click("Attributes");
    await page.text("Attribute points: 0 /");
    await page.click("+", 0);
    await page.text("Attr: 1/");
    await page.click("+", 9);
    await page.text("Special: 1/");
    await shot("sr4-priority-attributes");
    await page.click("Skills");
    await page.select("Spellcasting");
    await page.click("Add");
    await page.text("Skills: 1/");
    await page.click("Magic");
    await page.select("Hermetic");
    await page.click("Follow tradition");
    await page.select("Invisibility");
    await page.click("Learn");
    await page.text("Spells: 1/");
    await page.click("Save Character");
    await page.text("SR4 Human");
    // Its talent is no quality: in play it counts all the same.
    await reopen(page);
    await earn(page, 6);
    await page.click("// Magic");
    await page.select("Manabolt");
    await page.click("Learn (5 karma)");
    await page.text("Available: 25 karma");
    await page.click("Initiate to grade 1 (13 karma)");
    await page.text("Available: 12 karma");
    await shot("sr4-priority-sheet");
  },

  async "SR4 priorities: an adept grows, and can follow a Way"() {
    await newCampaign("SR4");
    await page.select("Priority");
    await page.click("Start Building");
    // One letter has adepts first.
    await page.click("Adept (");
    await page.click("Qualities");
    // It needs an adept, which here is no quality.
    const open = () => page.until("the Way to be offered", () => [...document.querySelectorAll("option")].some((o) => o.text.includes("The Warrior's Way") && !o.disabled));
    await open();
    await page.click("Magic");
    await page.select("Rooting");
    await page.click("Add power");
    const before = await pointsOf(page);
    await page.click("Save Character");
    await page.text("SR4 Human");
    await reopen(page);
    await earn(page, 12);
    await page.click("// Karma Improvements");
    await page.click("Raise magic in play");
    await page.click("// Magic");
    await pointsOf(page, before + 1);
    await shot("sr4-priority-adept");
  },

  async "SR4 priorities: a mystic adept has both kinds of Magic"() {
    await newCampaign("SR4");
    await page.select("Priority");
    await page.click("Start Building");
    await page.click("Magician (");
    await page.click("Mystic Adept (");
    await page.click("Skills");
    await page.select("Spellcasting");
    await page.click("Add");
    await page.click("Magic");
    await page.select("Hermetic");
    await page.click("Follow tradition");
    await page.select("Invisibility");
    await page.click("Learn");
    await page.select("Rooting");
    await page.click("Add power");
    await page.text("Magic for spells: ");
    await page.click("Save Character");
    await page.text("SR4 Human");
    await reopen(page);
    await earn(page, 3);
    await page.click("// Magic");
    await page.text("Magic for spells: ");
    await page.select("Manabolt");
    await page.click("Learn (5 karma)");
    await page.text("Available: 10 karma");
    await shot("sr4-priority-mystic");
  },

  async "SR4 priorities: a technomancer, and someone with only a knack"() {
    await newCampaign("SR4");
    await page.select("Priority");
    await page.click("Start Building");
    await page.click("Magician (");
    await page.click("Technomancer (");
    await page.text("Forms: 0/");
    await page.click("Attributes");
    for (let i = 0; i < 2; i++) await page.click("+", 5);
    await page.click("Magic");
    await page.select("Analyze");
    await page.click("Learn");
    await page.text("Forms: 1/");
    await page.click("Save Character");
    await page.click("// Resonance");
    await page.text("Analyze");
    await shot("sr4-priority-technomancer");
    await reopen(page);
    await earn(page, 2);
    await page.click("// Resonance");
    await page.click("Raise Analyze");
    await page.until("karma spent on the form", () => /Available: [0-9] karma/.test(document.body.innerText));

    await newCampaign("SR4");
    await page.select("Priority");
    await page.click("Start Building");
    // The letter of a knack is the last one with a talent.
    await page.until("the letter of a knack", () => {
      const cells = [...document.querySelectorAll("tbody tr:nth-child(3) button")];
      cells.filter((b) => b.innerText !== "Mundane").at(-1)?.click();
      return cells.length === 5;
    });
    await page.click("Only a knack");
    await page.click("Qualities");
    await page.select("+ Spell Knack");
    await page.click("Add");
    await page.text("Qual: 0/0");
    await page.click("Attributes");
    await page.text("1-1");
    await shot("sr4-priority-knack");
    await page.click("Save Character");
    await page.text("SR4 Human");
  },

  async "SR5 priorities trade places"() {
    await newCampaign("SR5");
    await page.select("Elf");
    await page.click("Start Building");
    await page.text("Attr: 0/20");
    await page.text("Special: 0/8");
    await page.click("24"); // attributes A; metatype takes B
    await page.text("Attr: 0/24");
    await page.text("Special: 0/6");
    await shot("sr5-priority");
  },

  async "SR5 points and karma are spent side by side"() {
    await newCampaign("SR5");
    await page.click("Start Building");
    await page.click("Attributes");
    await page.click("+", 0);
    await page.text("Attr: 1/20");
    await page.text("Karma: 0/25");
    await page.click("Raise BOD with karma"); // 2 to 3
    await page.text("Karma: 15/25");
    await page.text("Attr: 1/20");
    await shot("sr5-karma-on-points");
  },

  async "SR5 bonuses from a quality and a customized arm reach the sheet"() {
    await newCampaign("SR5");
    await page.click("Start Building");
    await page.click("Qualities");
    await page.select("+ Exceptional Attribute");
    await page.select("BOD");
    await page.click("Add");
    await page.text("Exceptional Attribute (BOD)");
    await page.click("Augs");
    await page.select("Obvious Full Arm");
    await page.text("Cost: 15,000¥ Availability: 4 Essence: 1.00");
    await page.select("Left");
    await page.click("Add");
    await page.click("Add a part to Obvious Full Arm");
    await page.select("Customized Strength");
    await page.text("Cost: 5,000¥");
    await page.click("Add");
    await page.click("Done");
    await page.text("20,000¥");
    await page.text("Essence: 5.00");
    await shot("sr5-arm");
    await page.click("Save Character");
    await page.click("// Character Sheet");
    await page.text("Obvious Full Arm (Left) with Customized Strength 4");
    await shot("sr5-arm-sheet");

    // In play: starting money, then buying, taking off and selling.
    await page.click("// Career Timeline");
    await page.text("Starting nuyen: Street lifestyle");
    await page.click("// Belongings");
    await page.click("Gear");
    await page.select("Apple");
    await page.click("Add");
    await page.text("+ Apple");
    await page.click("Remove Apple");
    await page.click("Remove", 0);
    await page.text("− Apple");
    await page.click("// Karma Improvements");
    await page.text("STR 1"); // the arm doesn't count
    await shot("sr5-career");
  },

  async "SR5 racial qualities come free and others can be repeated or changed in play"() {
    await newCampaign("SR5");
    await page.select("Elf");
    await page.click("Start Building");
    await page.click("Qualities");
    await page.text("+ Low-Light Vision free");
    await page.select("+ Will to Live");
    await page.click("Add");
    await page.select("+ Will to Live");
    await page.click("Add");
    await page.text("Positive: 6/25 karma");
    await shot("sr5-qualities");
    await page.click("Save Character");
    await page.click("// Change Qualities");
    await page.text("Available: 7 karma");
    await page.select("+ Will to Live (6 karma)");
    await page.click("Add");
    await page.text("Available: 1 karma");
    await page.select("+ Agile Defender");
    await page.text("Not enough karma");
    await page.until("Add to be off", () => [...document.querySelectorAll("button")].some((b) => b.innerText === "Add" && b.disabled));
    await page.click("Remove Low-Light Vision");
    await page.click("Remove", 0);
    await page.click("// Career Timeline");
    await page.text("− Low-Light Vision");
    await page.text("+ Will to Live 6k");
    await shot("sr5-qualities-career");
  },

  async "SR5 shapeshifters have attributes for both forms"() {
    await newCampaign("SR5");
    await page.select("Point Buy");
    await page.select("Shapeshifter: Canine (Human)");
    await page.click("Start Building");
    await page.click("Attributes");
    await page.text("Animal: 2 (2-7)"); // Reaction
    await page.click("+", 2);
    await page.text("Animal: 3 (2-7)");
    await shot("sr5-shapeshifter-builder");
    await page.click("Save Character");
    await page.text("Animal form");
    await page.click("// Karma Improvements");
    await page.text("Attributes: animal form");
    await shot("sr5-shapeshifter-sheet");
  },

  async "SR5 shapeshifters change their form in play"() {
    await newCampaign("SR5");
    await page.select("Point Buy");
    await page.select("Shapeshifter: Canine (Human)");
    await page.click("Start Building");
    await page.click("Attributes");
    await page.click("+", 4); // Willpower: 2, and 3 as the animal
    await page.text("Animal: 3 (2-7)");
    await page.click("Save Character");
    await page.text("Bite (Canine Form)");
    await page.click("⚔ Play");
    await page.text("// Metahuman form");
    const has = (text) => page.evaluate((t) => document.body.innerText.includes(t), text);
    if (await has("Bite (Canine Form)")) throw new Error("the metahuman bites");
    // Composure: Charisma 1 and Willpower 2, or 2 and 3 as the animal.
    await page.text("Composure (3)");
    await page.click("Stun damage box 3");
    await page.text("3/9");
    await page.click("Become the animal");
    await page.text("// Animal form");
    await page.text("3/10");
    await page.text("Composure (4)"); // one less for the wounds
    await page.text("Bite (Canine Form)");
    await shot("sr5-shapeshifter-animal");
    // It is saved with the damage.
    await page.click("← Sheet");
    await page.click("← Characters");
    await page.click("Open");
    await page.click("⚔ Play");
    await page.text("// Animal form");
    await page.text("3/10");
    await page.click("Become the metahuman");
    await page.text("3/9");
    if (await has("Bite (Canine Form)")) throw new Error("the metahuman still bites");
    // The game master can do it as well.
    await page.click("← Sheet");
    await page.click("← Characters");
    await page.click("Game master…");
    const stun = (n) => page.until(`${n} boxes of Stun`, (n) => document.querySelectorAll('[data-member] button[aria-label*=": Stun box"]').length === n, n);
    const hurt = () => page.evaluate(() => document.querySelectorAll("[data-member] button.border-cyber-red").length);
    await stun(9);
    await page.evaluate(() => [...document.querySelectorAll("[data-member] label")].find((l) => l.innerText.includes("Animal form")).querySelector("input").click());
    await stun(10);
    if ((await hurt()) !== 3) throw new Error("the damage didn't stay");
    await shot("sr5-shapeshifter-group");
  },

  async "SR5 karma build pays for a magician"() {
    await newCampaign("SR5");
    await page.select("Point Buy");
    await page.click("Start Building");
    await page.text("Karma: 0/800");
    await page.click("Qualities");
    await page.select("+ Magician");
    await page.click("Add");
    await page.text("Karma: 30/800");
    await page.text("Qual +: 0/25"); // outside the limit
    await page.click("Attributes");
    await page.click("+", 0);
    await page.text("Karma: 40/800");
    await page.click("Skills");
    await page.select("Spellcasting");
    await page.click("Add");
    await page.text("Karma: 42/800");
    await shot("sr5-karma");
    await page.click("Save Character");
    await page.text("SR5 Human");
  },

  async "SR5 life modules give levels that stay when others are bought"() {
    await newCampaign("SR5");
    await page.select("Life Modules");
    await page.click("Start Building");
    await page.text("Karma: 0/750");
    await page.select("United Canadian American States");
    await page.select("General UCAS");
    await page.text("English (native)");
    await page.select("French"); // the same choice in the module and its version
    await page.text("French +3");
    await shot("sr5-life-choices");
    await page.click("Add");
    await page.text("Karma: 15/750");
    await page.select("Farm Living"); // the next stage opened by itself
    await page.click("Add");
    await page.text("Karma: 55/750");
    await shot("sr5-life-modules");
    await page.click("Qualities");
    await page.text("Uneducated");
    await page.click("Skills");
    await page.text("Etiquette");
    await shot("sr5-life-skills");
    await page.click("Life");
    await page.click("Remove Farm Living");
    await page.text("Karma: 15/750");
    await page.click("Save Character");
    await page.text("SINner (National)");
    await shot("sr5-life-sheet");
  },

  async "SR5 Sum-to-Ten allows repeated levels and checks the total"() {
    await newCampaign("SR5");
    await page.select("Sum-to-Ten");
    await page.click("Start Building");
    await page.text("Total: 10");
    await page.click("24"); // attributes A as well
    await page.text("Total: 11");
    await page.text("Priorities add up to 11, not 10");
    await page.click("5 special"); // metatype C
    await page.text("Priorities add up to 9, not 10");
    await page.click("50,000¥");
    await page.text("Total: 10");
    await page.text("¥: 0/50,000");
    await shot("sr5-sum-to-ten");
    await page.click("Save Character");
    await page.text("SR5 Human");
  },
});
