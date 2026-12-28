// The Infected drain Essence, lose it and use it (SR5 core p. 396-397 and 401, Run Faster p. 141; SR4A p. 294-298,
// Runner's Companion p. 77).

const pause = () => new Promise((r) => setTimeout(r, 300));

const choose = (page, label, option) =>
  page.until(`${label}: ${option}`, (l, o) => {
    const select = document.querySelector(`select[aria-label="${l}"]`);
    const found = [...(select?.options ?? [])].find((x) => x.text.startsWith(o));
    if (!found || select.disabled) return false;
    Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(select, found.value);
    select.dispatchEvent(new Event("change", { bubbles: true }));
    return true;
  }, label, option);

const shows = (page, text, there = true) =>
  page.until(`${there ? "" : "no "}"${text}" with the Essence`, (wanted, is) =>
    document.querySelector("[data-feeding]")?.innerText.replace(/\s+/g, " ").includes(wanted) === is, text, there);

export default ({ page, shot, newCampaign }) => ({
  async "SR5 infected: Essence is drained, used and lost, and Magic goes with it"() {
    await newCampaign("SR5");
    await page.select("Point Buy");
    await page.click("Start Building");
    await page.click("Qualities");
    await page.select("+ Infected: Vampire (Human)");
    for (const [i, attribute] of ["STR", "REA", "WIL", "CHA", "Enhanced Senses"].entries()) {
      await choose(page, `Choice ${i + 1}`, attribute);
      await pause();
    }
    await page.click("Add");
    await page.text("Dual Natured");
    await page.click("Save Character");
    await page.text("SR5 Human");
    await page.click("⚔ Play");
    await shows(page, "Essence: 6.00 of 12.00");
    await page.click("Drain a point");
    await shows(page, "Essence: 7.00 of 12.00");
    await choose(page, "Attribute to boost", "STR");
    await page.click("Boost it");
    await shows(page, "Essence: 6.00 of 12.00");
    await shows(page, "STR +1");
    await page.evaluate(() => document.querySelector("[data-feeding]").scrollIntoView());
    await shot("feeding");
    await page.click("End of the boosts");
    await shows(page, "STR +1", false);
    for (let left = 5; left >= 0; left--) {
      await page.click("Lose a point");
      await shows(page, `Essence: ${left}.00 of 12.00`);
    }
    await shows(page, "Magic out of reach: 1");
    await shows(page, "Dies in");
    await shows(page, "Without Magic no powers work");
    await shot("feeding-starved");
    await page.click("Drain a point");
    await shows(page, "Essence: 1.00 of 12.00");
    await page.click("Reconnect a point with a geas");
    await shows(page, "Magic out of reach", false);
    await shows(page, "Without Magic", false);
    await page.click("Lose a point for good");
    await shows(page, "Essence: 0.00 of 11.00");
  },

  async "SR4 infected: lost Magic is bought again, and boosts cost two points"() {
    await newCampaign("SR4");
    await page.click("Start Building");
    await page.click("Qualities");
    await page.select("+ Infected: Vampire");
    await page.click("Add");
    await page.text("Essence Drain");
    await page.click("Save Character");
    await page.text("SR4 Human");
    await page.click("⚔ Play");
    await shows(page, "Essence: 5.00 of 12.00");
    await page.click("Drain a point");
    await shows(page, "Essence: 6.00 of 12.00");
    await choose(page, "Attribute to boost", "STR");
    await page.click("Boost it");
    await shows(page, "STR +1");
    await shows(page, "Essence: 6.00 of 12.00");
    await page.evaluate(() => document.querySelector("[data-feeding]").scrollIntoView());
    await shot("feeding-sr4");
    await page.click("End of the boosts");
    await shows(page, "Essence: 5.00 of 12.00");
    for (let left = 4; left >= 0; left--) {
      await page.click("Lose a point");
      await shows(page, `Essence: ${left}.00 of 12.00`);
    }
    await shows(page, "Dies in");
    await shows(page, "Without Magic no powers work");
    await shows(page, "Magic out of reach", false);
    await page.click("Drain a point");
    await shows(page, "Essence: 1.00 of 12.00");
    await shows(page, "Without Magic no powers work");
    // Its Magic is bought anew.
    await page.click("← Sheet");
    await page.click("Apply");
    await page.text("Karma Earned 5");
    await page.click("// Karma Improvements");
    await page.click("Raise magic in play");
    await page.text("MAG 1");
    await page.click("⚔ Play");
    await shows(page, "Without Magic no powers work", false);
  },
});
