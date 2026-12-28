import { chooseMethod } from "./sr6create.mjs";

/** Brings a button to the top of the window, for a picture. */
const show = (page, label) =>
  page.until(`"${label}"`, (l) => {
    const found = [...document.querySelectorAll("button")].find((b) => b.innerText.trim().startsWith(l));
    found?.scrollIntoView();
    return !!found;
  }, label);

/** Ticks the checkbox with this label. */
const tick = (page, label) =>
  page.until(`checkbox "${label}"`, (l) => {
    const found = [...document.querySelectorAll("label")].find((e) => e.innerText.trim() === l);
    found?.querySelector("input").click();
    return !!found;
  }, label);

const write = (page, placeholder, text) =>
  page.until(`text field "${placeholder}"`, (p, t) => {
    const area = [...document.querySelectorAll("textarea")].find((e) => e.placeholder.startsWith(p));
    if (!area) return false;
    Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, "value").set.call(area, t);
    area.dispatchEvent(new Event("input", { bubbles: true }));
    return true;
  }, placeholder, text);

/** What an SR6 lifestyle is made of, as the reader's data calls it. */
const parts = (page) =>
  page.until("the parts of a lifestyle", () => {
    const all = [...document.querySelectorAll("select")].filter((s) => / LP\)$/.test(s.options[0]?.text ?? ""));
    return all.length > 0 && all.map((s) => s.ariaLabel);
  });

/** Picks the option at a place in the select with this label. */
const pick = (page, label, at) =>
  page.until(`select "${label}"`, (l, n) => {
    const found = [...document.querySelectorAll("select")].find((e) => e.ariaLabel === l && e.options.length > n);
    if (!found) return false;
    Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(found, found.options[n].value);
    found.dispatchEvent(new Event("change", { bubbles: true }));
    return true;
  }, label, at);

/** Opens the saved character again, from the list. */
async function reopen(page) {
  await page.click("← Characters");
  await page.click("Open");
  await page.text("// Derived Stats");
}

export default ({ page, shot, newCampaign }) => ({
  async "SR5 contacts are described, kept and raised, with reputation, calendar and accounts"() {
    await newCampaign("SR5");
    await page.click("Start Building");
    await page.click("Contacts");
    await page.fill("Contact name", "Ada");
    await page.fill("What the contact does", "Fixer");
    await page.click("Raise Connection");
    await tick(page, "Family");
    await page.click("▼ more about the contact");
    await page.fill("How you know each other", "Cousin");
    await page.fill("Hobby or vice", "Chess");
    await write(page, "Notes about the contact", "Owes me one");
    await shot("people-form");
    await page.click("Add Contact");
    await page.text("CON 3");
    await page.text("6 points");
    // A quality that is taken for a contact, and one that brings its own.
    await page.click("Qualities");
    await page.select("+ Black Market Pipeline");
    await page.select("Ada");
    await page.click("Add");
    await page.text("Black Market Pipeline (Ada)");
    await page.select("+ Made Man");
    await page.click("Add");
    await page.click("Contacts");
    await page.text("comes with a quality");
    await page.click("Change Ada");
    await page.click("Lower Connection");
    await page.click("Save Contact");
    await page.text("5 points");
    await shot("people-builder");
    await page.click("Save Character");
    await page.text("// Derived Stats");

    await page.click("// Contacts");
    await page.text("Family · Cousin");
    await page.click("About Ada");
    await page.text("Hobby or vice: Chess");
    await page.click("Change Ada");
    await page.click("Raise Loyalty");
    await page.click("Save as a reward");
    await page.text("Loyalty 3");
    await show(page, "// Contacts");
    await shot("people-contacts");
    for (let i = 0; i < 6; i++) await page.click("Apply"); // 5 karma each
    await page.click("Change Ada");
    await page.click("Raise Connection");
    await page.click("Save for 1 karma");
    await page.text("Connection 3");

    await page.click("// Accounts");
    await page.text("Better contact: Ada");
    await page.click("Take back: Better contact: Ada");
    await page.text("Connection 2");
    await page.fill("What it was for", "Bonus");
    await page.click("// Reputation");
    await page.text("Street cred: ");
    await page.fill("What for", "Saved the block");
    await page.click("Change reputation");
    await page.text("From play +1");
    await show(page, "// Contacts");
    await shot("people-reputation");
    // A faction hears of twenty-one bargains, and pays back.
    await page.fill("Name of the faction", "The Mops");
    for (let i = 0; i < 20; i++) await page.click("Raise Times");
    await page.click("The word gets around (+21)");
    await page.text("Reputation: The Mops: 21");
    await page.text("Its members are 3 steps friendlier");
    await page.text("To spend with The Mops: 21");
    await pick(page, "Contact it vouches for", 1);
    await page.click("Connection +1 for 10");
    await page.text("Reputation: The Mops: 11");
    await page.click("Street cred +1 for 10");
    await page.text("Reputation: The Mops: 1");
    await page.text("From play +2");
    await page.until("no service for a single point", () =>
      [...document.querySelectorAll("button")].find((b) => b.innerText.startsWith("Ask for a service"))?.disabled);
    await show(page, "// Reputation");
    await shot("people-factions");
    await page.click("// Calendar");
    await write(page, "What happened that week", "Met the Johnson");
    await page.click("Add week");
    await page.text("Week 1 of 2075");
    await show(page, "// Calendar");
    await shot("people-calendar");

    await reopen(page);
    await page.click("// Calendar");
    await page.text("Met the Johnson");
    await page.click("// Reputation");
    await page.text("From play +1");
    await page.click("// Contacts");
    await page.text("Connection 3");
    await page.click("⚔ Play");
    await page.click("// Social maneuvers");
    await page.click("Lower Dice it costs");
    await page.text("most cost 4 dice");
    await show(page, "// Social maneuvers");
    await shot("people-maneuvers");
  },

  async "SR4: qualities bring a contact and money every month"() {
    await newCampaign("SR4");
    await page.click("Start Building");
    await page.click("Qualities");
    for (const [name, sign] of [["Made Man", "+"], ["Day Job (10 hrs/week)", "-"]]) {
      await page.select(`${sign} ${name}`);
      await page.click("Add");
    }
    // Which pact it is stands in no list, and what it does in no number.
    await page.select("+ Spirit Pact (1 EDG)");
    await page.fill("Your choice…", "A kind one");
    await page.click("Add");
    await page.click("Contacts");
    await page.text("Made Man");
    await page.click("Save Character");
    await show(page, "Receive the income of a month");
    await shot("sr4-income");
    await page.click("Receive the income of a month");
    await page.click("// Career Timeline");
    await page.text("Monthly income");
    await page.click("// Dice Roller");
    await page.click("▼ untrained skills and other tests");
    await page.text("Resist direct physical spells");
    await page.text("Surprise");
    await page.click("⚔ Play");
    await page.text("Resist direct physical spells");
    await page.text("Resist fear");
    await page.text("Not in these numbers; the book has the rest:");
    await page.text("Spirit Pact (1 EDG) (A kind one): ");
    await shot("sr4-look-up");
  },

  async "SR4 groups and enemies"() {
    await newCampaign("SR4");
    await page.click("Start Building");
    await page.click("Contacts");
    await page.fill("Contact name", "The Crew");
    await page.select("4");
    await page.text("Group, +4:");
    await page.click("Add Contact");
    await page.text("8 BP");
    await page.fill("Contact name", "Rat");
    await tick(page, "Enemy");
    await page.click("Add Contact");
    await page.text("-4 BP");
    await shot("people-sr4");
    await page.click("Save Character");
    await page.click("// Reputation");
    await page.text("Enemies +1");
  },

  async "SR5 lifestyle: built from parts, changed and paid in play"() {
    await newCampaign("SR5");
    await page.click("Start Building");
    await page.click("Gear");
    await page.click("Build a lifestyle");
    await page.fill("Name of the place", "The Loft");
    await pick(page, "Lifestyle", 3);
    await page.fill("City", "Seattle");
    await page.fill("District", "Auburn");
    await page.fill("Part of the district", "Covington");
    await page.text("Security rating B");
    await pick(page, "Comforts", 1);
    await page.select("Rough Neighborhood");
    await page.click("Add to the place");
    await page.text("Points 1/4");
    await page.text("2,200¥ a month");
    await page.click("Raise Room-mates");
    await tick(page, "They pay their share");
    await page.text("1,210¥ a month");
    await show(page, "Move in");
    await shot("people-home");
    await page.click("Move in");
    await page.text("paid for 1 month");
    await page.text("Covington, Auburn, Seattle");
    await page.click("Rebuild The Loft");
    await page.click("Lower Room-mates");
    await page.text("Points 1/4");
    await page.click("Save the lifestyle");
    await page.text("2,200¥ a month");
    await page.click("Save Character");
    await page.click("// Belongings");
    await page.click("Pay a month for The Loft");
    await page.text("paid for 2 months");
    await page.click("A month passes at The Loft");
    await page.text("paid for 1 month");
    await page.click("Rebuild The Loft");
    await pick(page, "Comforts", 0);
    await page.text("2,000¥ a month");
    await page.click("Save the lifestyle");
    await page.text("2,000¥ a month");
    await page.click("A month passes at The Loft");
    await page.text("paid for 0 months");
    await show(page, "// Belongings");
    await shot("people-home-play");
    // Rebuilding a place whose rent has run out costs nothing, and can be taken back.
    await page.click("Rebuild The Loft");
    await pick(page, "Comforts", 1);
    await page.text("2,200¥ a month");
    await page.click("Save the lifestyle for 0¥");
    await page.text("2,200¥ a month");
    await page.click("// Accounts");
    await page.click("Take back: Got The Loft");
    await page.text("2,000¥ a month");
    await reopen(page);
    await page.click("// Belongings");
    await page.text("The Loft");
    await page.text("2,000¥ a month");
  },

  async "SR4 lifestyle: points give the price"() {
    await newCampaign("SR4");
    await page.click("Start Building");
    await page.click("Gear");
    await page.click("Build a lifestyle");
    for (const part of ["Necessities", "Comforts", "Security", "Entertainment"]) await pick(page, part, 2);
    await page.text("Points 8");
    await page.text("Without a SIN it can have 7 points at most");
    await shot("people-home-sr4");
    await page.click("Move in");
    await page.text("paid for 1 month");
    // A part of it for good, and then all of it.
    await page.click("Rebuild Advanced");
    await page.until("the box for the comforts", () => {
      const box = document.querySelector("[aria-label='Comforts bought for good']");
      box?.click();
      return !!box;
    });
    await page.text("¥ once");
    await show(page, "Save the lifestyle");
    await shot("people-home-sr4-part");
    await page.click("Save the lifestyle");
    await page.click("Buy Advanced for good");
    await page.text("bought for good");
    await page.click("Rent Advanced again");
    await page.text("paid for 1 month");
  },

  async "SR6 contacts, lifestyle, favours, reputation and heat"() {
    await newCampaign("SR6");
    await page.click("Start Building");
    await page.click("Gear");
    await page.click("Build a lifestyle");
    // Dear enough to spend what a new character has.
    for (const part of await parts(page)) await pick(page, part, 4);
    for (let i = 0; i < 4; i++) await page.click("Raise Paid for (months)");
    await shot("people-home-sr6");
    await page.click("Move in");
    await page.text("paid for 5 months");
    await page.click("Contacts");
    await page.fill("Contact name", "Aunt");
    await page.click("▼ more about the contact");
    await page.click("Add Contact");
    await page.text("CON 1");
    await page.click("Save Character");
    await page.text("// Derived Stats");
    await page.click("Apply");
    await page.click("// Contacts");
    await page.click("Favour of Aunt for karma");
    await page.text("owes you 1");
    await page.click("Favour of Aunt for karma");
    await page.click("More Loyalty of Aunt");
    await page.text("Loyalty 2");
    // More Connection brings favours, and all of it goes back at once.
    await page.click("Help Aunt to more Connection");
    await page.text("Connection 2");
    await page.text("owes you 2");
    await page.click("// Accounts");
    await page.click("Take back: Better connected: Aunt");
    await page.text("Connection 1");
    await page.click("// Accounts");
    // A group is asked by its Loyalty, and asks for its dues.
    await page.click("New contact");
    await page.fill("Contact name", "Club");
    await tick(page, "Group");
    await pick(page, "Members", 2);
    for (let i = 0; i < 2; i++) await page.click("Raise Loyalty");
    await page.click("Save as a reward");
    await page.text("Every month: 100¥, days: 1");
    await page.click("Pay the dues of Club");
    await page.click("Obligations to Club not met");
    await page.text("Every month: 0¥, days: 1");
    await show(page, "// Contacts");
    await shot("people-group-sr6");
    await page.click("// Reputation");
    await pick(page, "What changes", 1);
    await page.click("Change reputation");
    await page.text("Heat: 1");
    await page.click("Lie low for a month");
    await page.text("Heat: 0");
    await page.click("Roll for heat");
    await page.text("Rolled");
    await pick(page, "What changes", 0);
    await page.click("Change reputation");
    await page.text("Reputation: 1");
    await show(page, "// Contacts");
    await shot("people-sr6");
    // Rent runs out and is paid again, and what was paid comes back when it is taken back.
    await page.click("// Belongings");
    for (let i = 4; i >= 0; i--) {
      await page.click("A month passes at Lifestyle");
      await page.text(`paid for ${i} month`);
    }
    await shot("people-rent-sr6");
    await page.click("// Accounts");
    await page.click("Take back: Lifestyle: paid for 0 ahead");
    await page.text("paid for 1 month");
    // What comes with the plainest parts is said in play.
    await page.click("Rebuild Lifestyle");
    for (const part of await parts(page)) await pick(page, part, 0);
    await page.click("Save the lifestyle");
    await page.click("⚔ Play");
    await page.text("At home:");
    await page.evaluate(() => [...document.querySelectorAll("p, li, span")].find((e) => e.innerText?.includes("At home:")).scrollIntoView({ block: "center" }));
    await shot("people-home-play-sr6");
  },

  async "SR6 contacts and a lifestyle with character points"() {
    await newCampaign("SR6");
    await chooseMethod(page, 2);
    await page.click("Start Building");
    await page.click("Contacts");
    await page.fill("Contact name", "Aunt");
    await page.click("Add Contact");
    await page.text("CON 1");
    await shot("people-points");
    await page.click("Gear");
    await page.click("Build a lifestyle");
    await page.click("Move in");
    await page.text("paid for 1 month");
    await shot("people-points-home");
  },

  async "SR6 contacts and a lifestyle with a life path"() {
    await newCampaign("SR6");
    await chooseMethod(page, 3);
    await page.click("Start Building");
    await page.fill("New contact", "Aunt");
    await page.click("Add contact, coming of age");
    await page.click("Contacts");
    await page.text("Contacts come with the life path");
    await page.text("Loyalty 1");
    await page.click("Gear");
    await page.click("Build a lifestyle");
    await page.click("Move in");
    await page.text("paid for 1 month");
    await shot("people-life-home");
  },
});
