// End-to-end checks of the builder. Started by src-tauri/tests/e2e.rs, which serves the app.
// Screenshots go to $E2E_SHOTS if set.
import { join } from "node:path";
import { launch } from "./browser.mjs";

const [url, gameData, temp] = process.argv.slice(2);
const { page, close } = await launch(join(temp, "chrome"));

// Tauri's own API, answered by the test's HTTP server instead of a window.
await page.send("Page.addScriptToEvaluateOnNewDocument", {
  source: `window.__TAURI_INTERNALS__ = {
    invoke: async (cmd, args = {}) => {
      if (cmd === "load_game_data") args = { ...args, path: ${JSON.stringify(gameData)} };
      const reply = await fetch("/invoke", { method: "POST", body: JSON.stringify({ cmd, args }) });
      const value = await reply.json();
      if (!reply.ok) throw value;
      return value;
    },
  };`,
});

const shot = async (name) => {
  if (process.env.E2E_SHOTS) await page.screenshot(join(process.env.E2E_SHOTS, `${name}.png`));
};

async function newCampaign(edition) {
  await page.send("Page.navigate", { url });
  await page.click(edition);
  await page.fill("Campaign name", `${edition} campaign`);
  await page.click("Create");
  await page.text("New Character");
  await page.text("Loaded game data");
}

const steps = {
  async "SR4 character is built, saved and reopened"() {
    await newCampaign("SR4");
    await page.text("89 powers, 71 complex forms, 482 vehicles for SR4");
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
    await page.click("Add");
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
    await page.text("Cost: 15,000¥ Essence: 1.00");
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
    await page.text("Obvious Full Arm with Customized Strength 4");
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
};

let failed = 0;
for (const [name, step] of Object.entries(steps)) {
  try {
    await step();
    if (page.errors.length) throw new Error(`Console errors:\n${page.errors.join("\n")}`);
    console.log(`ok   ${name}`);
  } catch (error) {
    failed++;
    console.log(`FAIL ${name}\n${error.message}`);
  }
  page.errors.length = 0;
}
await close();
process.exit(failed ? 1 : 0);
