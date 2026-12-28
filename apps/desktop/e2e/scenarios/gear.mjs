import { labelled } from "./houserules.mjs";

export default ({ page, shot, newCampaign }) => {
  const see = (title) =>
    page.evaluate((t) => {
      const all = [...document.querySelectorAll("h2, h3")];
      all.find((h) => h.textContent.trim().endsWith(t)).scrollIntoView();
    }, title);
  return {
    async "SR5 decker sets up a deck, takes a drug and improves an implant"() {
      await newCampaign("SR5");
      await page.click("Start Building");
      await page.click("275,000¥");
      await page.click("Augs");
      await page.select("Wired Reflexes");
      await page.text("Essence: 2.00");
      await page.click("Add");
      await page.click("Gear");
      await page.click("Gear", 1);
      await page.select("Erika MCD-1");
      await page.text("Cost: 49,500¥");
      await page.click("Add");
      await page.click("Add a part to Erika MCD-1");
      await page.select("Decryption");
      await page.click("Add");
      await page.text("Decryption");
      await page.click("Done");
      await page.click("Drugs");
      await page.select("Jazz");
      await page.text("Cost: 75¥");
      await page.click("Add");
      await page.click("Make your own");
      await page.fill("Name of the drug", "Night Shift");
      await page.select("Genius");
      await page.select("Brute");
      await page.select("Level 2: BOD +2, LOG -1, Crash damage +2");
      await page.text("Cost: 95¥");
      await page.text("Availability: 5R");
      await shot("gear-sr5-lab");
      await page.click("Add");
      await page.text("Night Shift");
      await page.click("Change Erika MCD-1");
      await page.text("Left at");
      await shot("gear-sr5-change");
      await page.click("Save Character");
      await page.click("// Character Sheet");
      await page.text("Erika MCD-1");
      await page.text("Attack 4");
      await page.text("Running 1/1");
      await page.text("Cold sim initiative");
      await page.select("with Firewall");
      await page.text("Attack 1");
      await see("Matrix");
      await shot("gear-sr5-matrix");
      await page.click("Take Jazz");
      await page.text("working now");
      await page.text("AR initiative 3 + 3d6"); // the most dice of the two
      await see("Drugs");
      await shot("gear-sr5-drug");
      await page.click("⚔ Play");
      await page.text("// Matrix");
      await page.click("Erika MCD-1: Matrix damage box 3");
      await page.text("3/9");
      await page.click("Jazz wears off");
      await page.text("AR initiative 3 + 2d6");
      await see("Matrix");
      await shot("gear-sr5-play");
    },

    async "SR4 pirated program gets worse until it is patched"() {
      await newCampaign("SR4");
      await page.click("Start Building");
      await page.click("Gear");
      await page.click("Gear", 1);
      await page.select("CMT Clip");
      await page.click("Add");
      await page.click("Add a part to CMT Clip");
      await page.select("Exploit");
      await labelled(page, "Rating", 3);
      await page.click("Add");
      await page.click("Done");
      await page.click("Save Character");
      await page.click("// Calendar");
      await page.click("Add week");
      await page.text("Week 1 of 2072");
      await page.click("// Character Sheet");
      await page.click("▼ Pirated programs");
      await page.until("the box for a pirated copy", () => {
        const box = document.querySelector("[aria-label='Exploit 3 is pirated']");
        box?.click();
        return !!box;
      });
      await page.until("it is pirated", () => document.querySelector("[aria-label='Exploit 3 is pirated']").checked);
      await page.text("rating 3");
      for (let week = 2; week < 7; week++) {
        await page.click("Add week");
        await page.text(`Week ${week} of 2072`);
      }
      await page.text("rating 2 of 3");
      await see("Matrix");
      await shot("gear-sr4-pirated");
      await page.click("Patch Exploit 3");
      await page.until("it is as good as new", () => !document.body.innerText.includes("rating 2 of 3"));
      await page.text("rating 3");
    },

    async "SR5 implant is improved in play"() {
      await newCampaign("SR5");
      await page.click("Start Building");
      await page.click("275,000¥");
      await page.click("Augs");
      await page.select("Bone Lacing");
      await page.click("Add");
      await page.click("Save Character");
      await page.click("// Belongings");
      await page.click("Cyberware");
      await page.click("Change Bone Lacing (Aluminum)");
      await page.select("Alphaware");
      await page.text("Costs 3,600¥");
      await see("Shop");
      await shot("gear-sr5-improve");
      await page.click("Change Bone Lacing (Aluminum)", 1);
      await page.text("Alphaware");
      await page.text("5.00"); // what is lost stays lost
      await page.click("// Career Timeline");
      await page.text("grade Alphaware");
      await shot("gear-sr5-improved");
    },

    async "SR5 gear is taken off, put back and left at home"() {
      await newCampaign("SR5");
      await page.click("Start Building");
      await page.click("275,000¥");
      await page.click("Gear");
      await page.select("Ares Predator V");
      await page.text("Cost:");
      await page.click("Add");
      await page.click("Add a part to Ares Predator V");
      await page.select("Laser Sight");
      await page.text("Cost: 125¥");
      await page.click("Add");
      await page.click("Done");
      await page.click("Gear", 1);
      await page.select("Meta Link");
      await page.text("Cost: 100¥");
      await page.click("Add");
      await page.click("Save Character");
      await page.click("// Character Sheet");
      await page.text("Matrix damage boxes 9");
      await page.click("// Belongings");
      await page.click("Change Laser Sight");
      await page.select("On its own");
      await page.click("Move Laser Sight");
      await page.until("the sight off the gun", () => !document.body.innerText.includes("Internal, Laser Sight"));
      await see("Shop");
      await shot("gear-sr5-loose");
      await page.click("Armor"); // the shop would offer the gun too
      await page.click("Change Laser Sight");
      await page.select("Ares Predator V");
      await page.click("Move Laser Sight");
      await page.until("the sight on the gun", () => document.body.innerText.includes("Internal, Laser Sight"));
      await page.click("Change Meta Link");
      await page.fill("Carried; or home", "home");
      await page.click("Leave it there");
      await page.text("left at home");
      await page.until("no Matrix device", () => !document.body.innerText.includes("Matrix damage boxes"));
      await see("Shop");
      await shot("gear-sr5-left");
      await page.click("Change Meta Link");
      await page.fill("Carried; or home", "");
      await page.click("Carry it");
      await page.text("Matrix damage boxes 9");
    },

    async "SR4 suite is bought at once"() {
      await newCampaign("SR4");
      await page.click("Start Building");
      await page.click("Augs");
      await page.click("Suites");
      await page.select("Zeiss SenseSation Basic");
      await page.text("With ");
      await page.text("Essence:");
      await shot("gear-sr4-suite");
      await page.click("Add");
      await page.text("Cybereyes");
      await shot("gear-sr4-suite-added");
    },
  };
};
