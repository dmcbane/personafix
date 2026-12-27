// Addiction in play: SR5 core p. 77-78 and 414-415, SR4A p. 93 and 256-257.

const shows = (page, text, there = true) =>
  page.until(`${there ? "" : "no "}"${text}" with the addictions`, (wanted, is) =>
    document.querySelector("[data-habits]")?.innerText.replace(/\s+/g, " ").includes(wanted) === is, text, there);

const addWeeks = async (page, from, to) => {
  await page.click("// Calendar");
  for (let week = from; week <= to; week++) {
    await page.click("Add week");
    await page.text(`Week ${week} of `);
  }
};

const addOther = async (page, called) => {
  await page.click("Something else that is addictive…");
  await page.fill("What it is, such as hot-sim", called);
  await page.click("Used it");
  await shows(page, called);
};

/** The dice that a button of the card offers. */
const dice = (page, label) =>
  page.until(`the dice of ${label}`, (l) => {
    const text = document.querySelector("[data-habits]")?.innerText.replace(/\s+/g, " ") ?? "";
    return text.match(new RegExp(`${l}: (\\d+) dice`))?.[1];
  }, label);

export default ({ page, shot, newCampaign }) => ({
  async "SR5 addiction: a drug starts the clock, and failed tests make it worse"() {
    await newCampaign("SR5");
    await page.click("Start Building");
    await page.click("Gear");
    await page.click("Drugs");
    await page.select("Jazz");
    await page.click("Add");
    await page.click("Save Character");
    await page.text("// Derived Stats");
    await addWeeks(page, 1, 1);
    await page.click("⚔ Play");
    await page.click("Take Jazz");
    await shows(page, "An Addiction Test is due in ");
    await page.click("Passed: Jazz");
    await shows(page, "Failed: Addiction (Mild)");
    await page.click("Failed: Jazz");
    await shows(page, "Failed: Addiction (Moderate)");
    await shows(page, "Cravings every 4 weeks");
    await page.click("Failed: Jazz");
    await shows(page, "Failed: Addiction (Severe)");
    await shows(page, "Cravings every 2 weeks");
    const before = Number(await dice(page, "Craving: physical"));
    await page.click("Withdrawal: Jazz");
    await shows(page, "−4 on tests with ");
    // The same dice: what withdrawal takes is what a craving takes.
    if (Number(await dice(page, "Craving: physical")) !== before) throw new Error("withdrawal counts twice");
    await page.evaluate(() => document.querySelector("[data-habits]").scrollIntoView({ block: "center" }));
    await shot("habits");
    // The next dose ends it.
    await page.click("Used Jazz again");
    await shows(page, "−4 on tests with ", false);
  },

  async "SR4 addiction: the gamemaster says when, and it can be taken back"() {
    await newCampaign("SR4");
    await page.click("Start Building");
    await page.click("Save Character");
    await page.text("// Derived Stats");
    await page.click("⚔ Play");
    await page.evaluate(() => { document.querySelector("[data-habits]").open = true; });
    await addOther(page, "Glow");
    await shows(page, "The gamemaster says when a test is due.");
    await shows(page, "Threshold 1");
    await page.click("Failed: Glow");
    await shows(page, "Failed: Addiction (Moderate)");
    await page.click("Withdrawal: Glow");
    await shows(page, "The gamemaster can take dice");
    await page.evaluate(() => document.querySelector("[data-habits]").scrollIntoView({ block: "center" }));
    await shot("habits-sr4");
    await page.click("Stop following Glow");
    await shows(page, "Glow", false);
  },
});
