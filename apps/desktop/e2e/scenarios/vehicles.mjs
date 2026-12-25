export default ({ page, shot, newCampaign }) => ({
  async "SR5 drone gets a mount, a weapon and software"() {
    await newCampaign("SR5");
    await page.click("Start Building");
    await page.click("275,000¥");
    await page.click("Gear");
    await page.click("Vehicles");
    await page.select("MCT-Nissan Roto-drone");
    await page.text("Cost: 5,000¥");
    await page.text("Availability: 6");
    await page.click("Add");
    await page.click("Add a part to MCT-Nissan Roto-drone (Medium)");
    await page.click("Weapon mounts");
    await page.select("Standard (Drone)");
    await page.text("Cost: 2,400¥");
    await page.text("Availability: 10F");
    await page.click("Add");
    await page.click("Add a part to Standard (Drone)");
    await page.select("Ares Crusader II");
    await page.click("Add");
    await page.click("Done");
    await page.click("Add a part to MCT-Nissan Roto-drone (Medium)");
    await page.click("Vehicle mods");
    await page.select("Handling (Drone)");
    await page.text("Cost:");
    await page.click("Add");
    await page.click("Gear", 1);
    await page.select("[Model] Evasion Autosoft");
    await page.text("For which one?");
    await page.fill("Your choice", "MCT-Nissan Roto-drone (Medium)");
    await page.click("Add");
    await shot("vehicles-sr5-shop");
    await page.click("Done");
    await page.click("Save Character");
    await page.text("SR5 Human");
    await page.click("// Character Sheet");
    await page.text("in Standard (Drone)");
    await page.text("Pilot 3 + Evasion 1 [Handling 5]");
    await page.text("Slots used: 3/7");
    await page.evaluate(() => {
      const heading = [...document.querySelectorAll("h3")].find((h) => h.textContent.includes("Vehicles"));
      heading.scrollIntoView();
    });
    await shot("vehicles-sr5-sheet");
  },

  async "SR5 van gets a mount built from its parts, and more in play"() {
    await newCampaign("SR5");
    await page.click("Start Building");
    await page.click("275,000¥");
    await page.click("Gear");
    await page.click("Vehicles");
    await page.select("GMC Bulldog");
    await page.click("Add");
    await page.click("Add a part to GMC Bulldog Step-Van (Van)");
    await page.click("Weapon mounts");
    await page.select("Light");
    await page.text("Availability: 6F");
    await page.select("Turret");
    await page.text("Availability: 12F");
    await page.text("Cost: 5,750¥");
    await shot("vehicles-sr5-mount");
    await page.click("Add");
    await page.click("Done");
    await page.click("Save Character");
    await page.text("SR5 Human");
    await page.click("// Character Sheet");
    await page.text("Weapons 3/16");
    await page.click("// Belongings");
    await page.click("Add a part to GMC Bulldog Step-Van (Van)");
    await page.select("Spoof Chips");
    await page.text("Cost: 500¥");
    await page.click("Add");
    await page.text("Spoof Chips");
    await page.click("Done");
    const fitted = () =>
      page.until("the Fitted box of the mount", () => {
        const label = [...document.querySelectorAll("label")].find((l) => l.innerText.includes("Fitted"));
        const box = label?.querySelector("input:enabled");
        box?.click();
        return !!box;
      });
    await fitted();
    await page.text("Weapons 0/16");
    await fitted();
    await page.text("Weapons 3/16");
    await page.click("Remove Light");
    await page.click("Remove"); // sold for nothing
    await page.text("Weapons 0/16");
    await shot("vehicles-sr5-play-shop");
    await page.click("⚔ Play");
    await page.text("// Vehicles");
    await page.click("GMC Bulldog Step-Van (Van): damage box 3");
    await page.text("3/20"); // 12, and half its Body of 16
    await page.click("Roll Resist damage for GMC Bulldog Step-Van (Van)");
    await page.text("GMC Bulldog Step-Van (Van): Resist damage");
    await page.evaluate(() => window.scrollTo(0, document.body.scrollHeight));
    await shot("vehicles-sr5-play");
  },

  async "SR4 bike gets an engine and a mount"() {
    await newCampaign("SR4");
    await page.click("Start Building");
    await page.click("Gear");
    await page.click("Vehicles");
    await page.select("Suzuki Mirage");
    await page.click("Add");
    await page.click("Add a part to Suzuki Mirage (Racing Bike)");
    await page.select("Engine Customization, Speed");
    await page.text("Availability: 6");
    await page.click("Add");
    await page.select("Weapon Mount (Normal, External, Fixed, Remote)");
    await page.click("Add");
    await page.click("Add a part to Weapon Mount (Normal, External, Fixed, Remote)");
    await page.select("Ares Alpha");
    await page.click("Add");
    await page.click("Done");
    await shot("vehicles-sr4-shop");
    await page.click("Save Character");
    await page.text("SR4 Human");
    await page.click("// Character Sheet");
    await page.text("in Weapon Mount (Normal, External, Fixed, Remote)");
    await page.text("Slots used: 3/");
    await page.evaluate(() => window.scrollTo(0, document.body.scrollHeight));
    await shot("vehicles-sr4-sheet");
  },
});
