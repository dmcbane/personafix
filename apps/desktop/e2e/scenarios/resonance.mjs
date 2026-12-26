import { allow } from "./houserules.mjs";

export default ({ page, shot, newCampaign }) => {
  const show = (title) =>
    page.until(`heading "${title}"`, (t) => {
      const found = [...document.querySelectorAll("h2, h3, button")].find((h) => h.innerText.startsWith(t));
      found?.scrollIntoView();
      return !!found;
    }, title);
  const tick = (label) =>
    page.until(`checkbox "${label}"`, (l) => {
      const found = [...document.querySelectorAll("label")].find((e) => e.innerText.trim() === l);
      found?.click();
      return !!found;
    }, label);
  return {
  async "SR5 resonance: a technoshaman is built, saved and submerged"() {
    await newCampaign("SR5");
    await allow(page, "New characters can initiate or submerge");
    await page.select("Point Buy");
    await page.click("Start Building");
    await page.click("Qualities");
    for (const quality of ["Technomancer", "Resonant Stream: Technoshaman", "Paragon"]) {
      await page.select(`+ ${quality}`);
      await page.click("Add");
    }
    await page.click("Attributes");
    for (let i = 0; i < 3; i++) await page.click("+", 9); // Resonance 1 to 4
    await page.click("+", 5); // Logic
    await page.click("Skills");
    for (const skill of ["Software", "Compiling"]) {
      await page.select(skill);
      await page.click("Add");
    }
    await page.click("Magic");
    await page.text("Which paragon isn't chosen");
    await page.select("Default");
    await page.click("Follow stream");
    await page.text("fading WIL + RES");
    await page.select("Architect");
    await page.click("Follow paragon");
    await page.select("Infusion of");
    await page.fill("Your choice", "Firewall");
    await page.click("Learn");
    await page.text("Infusion of [Matrix Attribute] (Firewall)");
    await page.text("Software 5"); // Resonance 4 and 1
    await page.text("1 of 8 known");
    await page.select("Machine Sprite");
    await page.click("Add sprite");
    await page.text("Level 1");
    await tick("Fettered");
    await page.text("3 + 4d6"); // Intuition 1 and Data Processing 2
    await page.select("Firewall Upgrade");
    await page.click("Submerge to grade 1 and learn Firewall Upgrade (13 karma)");
    await page.text("Firewall (+1)");
    await show("Complex Forms");
    await shot("resonance-sr5-builder");
    await show("Living Persona");
    await shot("resonance-sr5-builder-end");
    await page.click("Save Character");
    await page.click("// Resonance");
    for (let i = 1; i <= 8; i++) {
      await page.click("Apply", 0);
      await page.text(`Available: ${7 + 5 * i} karma`);
    }
    await page.select("Cleaner");
    await page.click("Learn (4 karma)");
    await page.text("Available: 43 karma");
    await page.select("Overclocking");
    await tick("Task");
    await page.click("Submerge to grade 2 and learn Overclocking (13 karma)");
    await page.text("Available: 30 karma");
    await page.text("3 + 5d6"); // hot sim can't go higher
    await page.click("Raise tasks of Machine Sprite");
    await page.text("// Resonance");
    await show("// Resonance");
    await shot("resonance-sr5-play");
    await page.click("// Karma Improvements");
    await page.text("RES 4");
    await page.click("Raise resonance in play");
    await page.text("Available: 5 karma");
    await page.text("RES 5");
    await page.click("// Career Timeline");
    await page.text("Submerged Grade 2 13k");
    await page.text("Learned Cleaner (4k)");
    await page.click("// Character Sheet");
    await page.text("level 1 · 2 tasks owed");
    await show("// Derived Stats");
    await shot("resonance-sr5-stats");
    await show("// Character Sheet");
    await shot("resonance-sr5-sheet");
    await page.click("⚔ Play");
    await page.select("Matrix, hot sim");
    await page.text("3 + 5d6");
    await page.click("Roll Initiative");
    await page.text("Matrix initiative (5d6)");
    await page.click("Resist fading (");
    await page.click("Software: Cleaner (6)");
    await show("// Resonance");
    await shot("resonance-sr5-table");
  },

  async "SR4 resonance: complex forms have ratings, and sprites come by stream"() {
    await newCampaign("SR4");
    await page.select("Karma");
    await page.click("Start Building");
    await page.click("Qualities");
    await page.select("+ Technomancer");
    await page.click("Add");
    await page.select("+ Paragon");
    await page.click("Add");
    await page.click("Attributes");
    for (let i = 0; i < 3; i++) await page.click("+", 9);
    await page.click("Skills");
    await page.select("Computer");
    await page.click("Add");
    await page.click("Magic");
    await page.select("Dronomancers");
    await page.click("Follow stream");
    await page.select("Alias");
    await page.until("a bonus to choose", () => !!document.querySelector('select[aria-label^="Bonus"]')?.options[1]);
    await page.evaluate(() => {
      const bonus = document.querySelector('select[aria-label^="Bonus"]');
      const set = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set;
      set.call(bonus, bonus.options[1].value);
      bonus.dispatchEvent(new Event("change", { bubbles: true }));
    });
    await page.click("Follow paragon");
    await page.select("Analyze");
    await page.click("Learn");
    await page.text("Computer 2"); // skill 1 and rating 1
    await page.click("Raise Analyze");
    await page.text("Computer 3");
    await page.click("Submerge to grade 1 (13 karma)");
    await page.text("1 free to learn from your grades");
    await page.select("Machine Sprite");
    await page.click("Add sprite");
    await shot("resonance-sr4-builder");
    await page.click("Save Character");
    await page.click("// Resonance");
    await page.click("Apply", 0);
    await page.click("Raise Analyze");
    await page.text("Computer 4");
    await show("// Resonance");
    await shot("resonance-sr4-play");
    await page.click("⚔ Play");
    await page.click("Computer: Analyze (4)");
    await show("// Resonance");
    await shot("resonance-sr4-table");
  },
};
};
