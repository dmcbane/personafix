// Time between two runs: SR5 core p. 103-107, and favours by month in SR6 (Companion p. 173-174).

import { spend } from "./sr6char.mjs";

/** The summary above what karma can raise. */
const shows = (page, text, there = true) =>
  page.until(`${there ? "" : "no "}"${text}" since the last run`, (wanted, is) =>
    document.querySelector("[data-downtime]")?.innerText.replace(/\s+/g, " ").includes(wanted) === is, text, there);

/** A new character has some already, left over from creation. */
const earn = async (page, times) => {
  const had = await page.until("the karma earned", () => document.body.innerText.replace(/\s+/g, " ").match(/Karma Earned (\d+)/i)?.[1]);
  for (let i = 1; i <= times; i++) {
    await page.click("Apply");
    await page.text(`Karma Earned ${Number(had) + 5 * i}`);
  }
};

export default ({ page, shot, newCampaign }) => ({
  async "SR5 downtime: how long training takes since the last run"() {
    await newCampaign("SR5");
    await page.click("Start Building");
    await page.click("Save Character");
    await page.text("// Derived Stats");
    await earn(page, 8);
    await page.click("// Karma Improvements");
    await shows(page, "Write down a finished run in the calendar");
    await page.click("// Calendar");
    await page.fill("Name of a run", "The vault");
    await page.click("The run is over");
    await shows(page, "Since the run “The vault”");
    await shows(page, "Nothing learned yet.");
    await page.click("Raise body in play");
    await shows(page, "at least 2 weeks");
    await shows(page, "Between two runs there is time", false);
    await page.click("Raise strength in play");
    await shows(page, "one Physical and one Mental attribute");
    await page.evaluate(() => document.querySelector("[data-downtime]").scrollIntoView());
    await shot("downtime");
    // The next run starts it anew, and that can be taken back.
    await page.fill("Name of a run", "The train");
    await page.click("The run is over");
    await shows(page, "Since the run “The train”");
    await shows(page, "at least", false);
    await page.click("// Accounts");
    await page.click("Take back: ");
    await shows(page, "Since the run “The vault”: at least 2 weeks");
  },

  async "SR6 downtime: favours are counted by month"() {
    await newCampaign("SR6");
    await page.click("Start Building");
    await page.click("Contacts");
    await page.fill("Contact name", "Aunt");
    await page.fill("What the contact does", "Fixer");
    await page.click("Add Contact");
    await page.text("CON 1");
    await page.click("Gear");
    await spend(page);
    await page.click("Save Character");
    await page.text("// Derived Stats");
    await page.click("// Calendar");
    await page.click("Add week");
    await page.text("Week 1 of 2080");
    await page.click("// Contacts");
    await page.click("Ask Aunt for a favour");
    await page.text("Favours this month: 1 of 1");
    await page.click("Ask Aunt for a favour");
    await page.text("Favours this month: 2 of 1");
    await page.text("That is more than Loyalty");
    await page.evaluate(() => document.querySelector('[aria-label="Ask Aunt for a favour"]').scrollIntoView({ block: "center" }));
    await shot("downtime-favours");
  },
});
