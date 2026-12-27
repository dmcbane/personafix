import { labelled } from "./houserules.mjs";

/** Scrolls to the heading, so that the shot shows what is under it. */
const scrollTo = (page, heading) =>
  page.until(heading, (h) => {
    const found = [...document.querySelectorAll("h3, button")].find((e) => e.innerText.startsWith(h));
    found?.scrollIntoView();
    return !!found;
  }, heading);

export default ({ page, shot, newCampaign }) => ({
  async "SR4 martial arts and learning in play"() {
    await newCampaign("SR4");
    await page.select("Human");
    await page.click("Start Building");
    await page.click("Skills");
    await page.select("Exotic Ranged Weapon");
    await page.fill("For which one", "Lasers");
    await page.click("Add");
    await page.text("Exotic Ranged Weapon (Lasers)");
    await page.select("Firearms");
    await page.click("Add group");
    await page.select("Aikido");
    await page.click("Confirm: Learn a martial art");
    await page.select("+1 die on Attacks to Knockdown");
    await page.click("Confirm: Advantage of Aikido");
    await page.text("Raise it to choose another advantage.");
    await page.select("Ground Fighting");
    await page.click("Confirm: Learn a maneuver");
    await page.text("Maneuver: Ground Fighting");
    await page.text("BP: 21/400"); // skill 4, group 10, art 5, maneuver 2
    await shot("skills-sr4-draft");
    await page.click("Save Character");
    for (let i = 0; i < 8; i++) {
      await page.click("Apply");
      await page.text(`Karma Earned ${5 * (i + 1)}`);
    }
    await page.click("// Karma Improvements");
    await page.text("Available: 40 karma");
    await page.click("Raise Firearms in play");
    await page.text("Available: 30 karma");
    await page.click("Specialize Pistols in play");
    await page.fill("Specialization", "Hold-Outs");
    await page.click("Learn for 2k");
    await page.text("Available: 28 karma");
    await page.text("Hold-Outs");
    await page.click("Raise Aikido");
    await page.text("Available: 18 karma");
    await page.fill("New knowledge or language", "Bars");
    await page.select("Street (");
    await page.click("Learn the knowledge");
    await page.text("Available: 16 karma");
    await scrollTo(page, "Attributes");
    await shot("skills-sr4-play");
    await page.click("// Career Timeline");
    await page.text("+ Knowledge: Bars");
    await page.click("// Character Sheet");
    await page.text("// Martial Arts");
    await scrollTo(page, "// Character Sheet");
    await shot("skills-sr4-sheet");
  },

  async "SR5 styles, native languages and exotic skills"() {
    await newCampaign("SR5");
    await page.click("Start Building");
    await page.click("Skills");
    await page.select("Aikido");
    await page.click("Confirm: Learn a martial art");
    await page.text("Karma: 7/25");
    await page.select("Constrictor's Crush");
    await page.click("Confirm: Technique of Aikido");
    await page.text("Constrictor's Crush");
    await page.select("Language");
    await page.text("Native (0 of 1)");
    await shot("skills-sr5-draft");
    await page.select("Unarmed Combat");
    await page.click("Add");
    await page.until("Aikido among the specializations", () =>
      [...document.querySelectorAll("datalist option")].some((o) => o.value === "Aikido"));
    await page.click("Save Character");
    await page.click("// Karma Improvements");
    await page.text("Available: 7 karma");
    await page.text("Needs the talent for it");
    await page.select("Automatics (2k, 1 day)");
    await page.click("Learn the skill");
    await page.text("Available: 5 karma");
    await scrollTo(page, "Attributes");
    await shot("skills-sr5-play");
  },

  async "SR5 bioware ignores boxes of damage, on both monitors together"() {
    await newCampaign("SR5");
    await page.click("Start Building");
    await page.click("Augs");
    await page.click("Bioware");
    await page.select("Damage Compensators");
    await labelled(page, "Rating", 3);
    await page.click("Add");
    await page.click("Save Character");
    await page.click("⚔ Play");
    const lost = (dice) =>
      page.until(`wound modifier ${dice}`, (d) => {
        const shown = document.body.innerText.match(/(-\d+)\s+wound modifier/)?.[1] ?? "0";
        return shown === d;
      }, dice);
    await page.click("Physical damage box 3");
    await lost("0");
    await page.click("Stun damage box 4");
    await lost("0"); // one off the first and two off the second leave 2 and 2
    await page.click("Physical damage box 5");
    await page.click("Stun damage box 5");
    await lost("-1"); // three on each monitor would make it 0
    await shot("skills-sr5-compensators");
  },
});
