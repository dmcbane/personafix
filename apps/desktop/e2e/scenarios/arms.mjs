export default ({ page, shot, newCampaign }) => ({
  async "SR5 rifle is fitted, loaded and fired"() {
    await newCampaign("SR5");
    await page.click("Start Building");
    await page.click("Skills");
    await page.select("Automatics");
    await page.click("Add");
    await page.click("Augs");
    await page.select("Smartlink");
    await page.click("Add");
    await page.click("Gear");
    await page.select("Ares Alpha");
    await page.text("Cost: 2,650¥");
    await page.click("Add");
    await page.click("Add a part to Ares Alpha");
    await page.select("Laser Sight");
    await page.text("Mount");
    await page.select("Top");
    await page.click("Add");
    await page.text("Laser SightTop");
    await page.select("Imaging Scope");
    await page.text("Ares Alpha has no free mount for Imaging Scope, which goes on Top");
    await shot("arms-sr5-mounts");
    await page.click("Done");
    await page.click("Gear", 1);
    await page.select("Ammo: APDS");
    await page.text("Cost:");
    await page.select("Assault Rifles");
    await page.click("Add");
    await page.text("Ammo: APDSAssault Rifles");
    await shot("arms-sr5-shop");
    await page.click("Save Character");
    await page.click("// Character Sheet");
    await page.text("Unarmed Attack");
    await page.text("Damage 11P AP -2 Accuracy 7");
    await page.text("0-25 26-150 151-350 351-550");
    await page.select("Ammo: APDS");
    await page.text("Damage 11P AP -6");
    await page.click("Roll Ares Alpha");
    await page.text("Ares Alpha (4)"); // Agility 1, Automatics 1, smartlink 2
    await page.evaluate(() => document.querySelector("select[aria-label='Ammunition in Ares Alpha']").scrollIntoView({ block: "center" }));
    await shot("arms-sr5-sheet");
    await page.click("⚔ Play");
    await page.text("// Weapons");
    await page.click("Roll Ares Alpha");
    await page.text("Ares Alpha (4)");
    await page.select("Plain rounds");
    await page.text("Damage 11P AP -2");
    // The box only changes once the character has.
    const hand = async (off) => {
      const box = "[aria-label='Ares Alpha in the off hand']";
      await page.until("the box for the hand", (box) => !!document.querySelector(box), box);
      await page.evaluate((box) => document.querySelector(box).click(), box);
      await page.until("the other hand", (box, off) => document.querySelector(box).checked === off, box, off);
    };
    await hand(true);
    await page.click("Roll Ares Alpha");
    await page.text("Ares Alpha (2)");
    await page.evaluate(() => document.querySelector("[aria-label='Ares Alpha in the off hand']").scrollIntoView({ block: "center" }));
    await shot("arms-sr5-play");
    await hand(false);
    await page.click("Roll Ares Alpha");
    await page.until("four dice again", () => (document.body.innerText.match(/Ares Alpha \(4\)/g) ?? []).length > 1);
  },

  async "SR4 rifle runs out of modification slots"() {
    await newCampaign("SR4");
    await page.click("Start Building");
    await page.click("Gear");
    await page.select("Ares Alpha");
    await page.click("Add");
    await page.click("Add a part to Ares Alpha");
    await page.click("Weapon mods");
    await page.select("Underbarrel Weight, Auto-Adjusting");
    await page.click("Add");
    await page.select("Gas Vent 3");
    await page.click("Add");
    await page.select("Personalized Grip");
    await page.text("Ares Alpha has 6 modification slots, but its mods take 7");
    await shot("arms-sr4-slots");
    await page.click("Done");
    await page.click("Save Character");
    await page.click("// Character Sheet");
    await page.text("Unarmed Attack");
    await page.text("Damage 1S"); // half of Strength 1, rounded up
    await page.evaluate(() => document.querySelector("[aria-label='Roll Unarmed Attack']").scrollIntoView({ block: "end" }));
    await shot("arms-sr4-sheet");
  },

  async "SR5 armor shows what its mods protect against"() {
    await newCampaign("SR5");
    await page.click("Start Building");
    await page.click("Gear");
    await page.click("Armor");
    await page.select("Armor Jacket");
    await page.click("Add");
    await page.click("Add a part to Armor Jacket");
    await page.select("Fire Resistance");
    await page.text("Cost:");
    await page.click("Add");
    await page.text("Fire ResistanceRating 1");
    await page.click("Save Character");
    await page.text("Armor vs Fire 13"); // 12 and the rating
    await shot("arms-sr5-armor");
  },
});
