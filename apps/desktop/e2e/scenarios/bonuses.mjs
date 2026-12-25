export default ({ page, shot, newCampaign }) => {
  const show = (title) =>
    page.until(`heading "${title}"`, (t) => {
      const found = [...document.querySelectorAll("h2, h3, button")].find((h) => h.innerText.startsWith(t));
      found?.scrollIntoView();
      return !!found;
    }, title);
  /** The box whose label is given shows that it is filled, or that it isn't. */
  const box = (label, filled) =>
    page.until(`${label} ${filled ? "filled" : "empty"}`, (l, f) => {
      const found = document.querySelector(`button[aria-label="${l}"]`);
      return !!found && (found.innerText.trim() === "✕") === f;
    }, label, filled);
  const choose = (label, option) =>
    page.until(`${label}: ${option}`, (l, o) => {
      const select = document.querySelector(`select[aria-label="${l}"]`);
      const found = [...(select?.options ?? [])].find((x) => x.text.startsWith(o));
      if (!found) return false;
      Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(select, found.value);
      select.dispatchEvent(new Event("change", { bubbles: true }));
      return true;
    }, label, option);
  const pause = () => new Promise((r) => setTimeout(r, 300));
  return {
  async "SR5 bonuses: an infected has powers and speed, and stays hurt"() {
    await newCampaign("SR5");
    await page.select("Point Buy");
    await page.click("Start Building");
    await page.click("Qualities");
    await page.select("+ Infected: Vampire (Human)");
    for (const [i, attribute] of ["STR", "REA", "WIL", "CHA", "Enhanced Senses"].entries()) {
      await choose(`Choice ${i + 1}`, attribute);
      await pause();
    }
    await page.click("Add");
    await page.text("Critter Powers");
    await page.text("Dual Natured");
    await choose("critter powers", "Mimicry");
    await page.click("Take power");
    await page.click("Remove Mimicry");
    await choose("critter powers", "Mimicry");
    await page.click("Take power");
    await page.text("Karma: 36/800");
    await show("Critter Powers");
    await shot("bonuses-sr5-powers");
    await page.click("Save Character");
    await page.click("// Character Sheet");
    await page.text("Movement per combat turn");
    await show("// Character Sheet");
    await shot("bonuses-sr5-sheet");

    await page.click("⚔ Play");
    await page.text("Movement per combat turn");
    await page.click("Physical damage box 3");
    await page.click("Stun damage box 2");
    await page.click("Edge 1");
    await box("Physical damage box 3", true);
    await show("// Physical");
    await shot("bonuses-sr5-hurt");
    await page.click("← Sheet");
    await page.click("⚔ Play");
    await box("Physical damage box 3", true);
    await box("Physical damage box 4", false);
    await box("Stun damage box 2", true);
    await page.click("Physical damage box 3");
    await box("Physical damage box 3", false);
    await box("Physical damage box 2", true);
    await page.click("← Sheet");
    await pause();
    await page.click("⚔ Play");
    await box("Physical damage box 3", false);
    await box("Physical damage box 2", true);
  },

  async "SR4 bonuses: a skill group isn't broken without a question"() {
    await newCampaign("SR4");
    await page.select("Human");
    await page.click("Start Building");
    await page.click("Skills");
    await page.select("Firearms");
    await page.click("Add group");
    await page.click("Save Character");
    for (let i = 0; i < 4; i++) {
      await page.click("Apply");
      await page.text(`Karma Earned ${5 * (i + 1)}`);
    }
    await page.click("// Karma Improvements");
    await page.text("Available: 20 karma");
    await page.click("Raise Pistols in play");
    await page.text("This breaks the Firearms group for good");
    await page.click("Keep the group");
    await page.text("Available: 20 karma");
    await page.click("Raise Pistols in play");
    await show("Skills");
    await shot("bonuses-sr4-group");
    await page.click("Raise Pistols alone");
    await page.text("Broken: its skills are raised one by one");
  },
  };
};
