// SR5 actions and what they cost in Initiative (core p. 163-168 and 188-192).

const load = (page, ...dice) =>
  page.evaluate((next) => {
    window.__next = next;
    Math.random = () => ((window.__next.shift() ?? 3) - 0.5) / 6;
  }, dice);

/** One click at a time: the next needs what the last one changed. */
const raise = (page, short, to) =>
  page.until(`${short} ${to}`, (s, n) => {
    const cell = [...document.querySelectorAll("span")].find((x) => x.innerText === s)?.parentElement;
    if (!cell) return false;
    if (cell.innerText.replace(/\s+/g, " ").includes(` ${n} `)) return true;
    [...cell.querySelectorAll("button")].at(-1).click();
    return false;
  }, short, to);

const score = (page, wanted) =>
  page.until(`a score of ${wanted}`, (n) => document.querySelector("[data-initiative]")?.innerText === String(n), wanted);

const card = (page, text, there = true) =>
  page.until(`${there ? "" : "no "}"${text}" among the actions`, (wanted, is) =>
    document.querySelector("[data-actions]")?.innerText.replace(/\s+/g, " ").includes(wanted) === is, text, there);

/** Whether an action can be done, by the start of its button's name. */
const able = (page, label, can) =>
  page.until(`${label} ${can ? "can" : "can't"} be done`, (l, is) => {
    const found = [...document.querySelectorAll("[data-actions] button")].find((b) => (b.ariaLabel ?? b.innerText).startsWith(l));
    return !!found && !found.disabled === is;
  }, label, can);

const spent = (page, wanted) =>
  page.until(`${wanted} Edge spent`, (n) =>
    [...document.querySelectorAll('button[aria-label^="Edge "]')].filter((b) => b.innerText.trim() === "✕").length === n, wanted);

export default ({ page, shot, newCampaign }) => ({
  async "SR5 actions: interrupts cost Initiative and add to a defense"() {
    await newCampaign("SR5");
    await page.select("Point Buy");
    await page.click("Start Building");
    await page.click("Attributes");
    // Reaction 4, Intuition 4, Willpower 3, Edge 2.
    for (const [short, to] of [["REA", 4], ["INT", 4], ["WIL", 3]]) await raise(page, short, to);
    await page.click("Save Character");
    await page.click("⚔ Play");
    await card(page, "Full Defense −10 Initiative");
    await card(page, "Defense in close combat (8)");
    // Nothing was learned that a block could use.
    await card(page, "Block −5 Initiative", false);

    await load(page, 6);
    await page.click("Roll Initiative");
    await score(page, 14);
    await page.click("Full Defense: +3 dice");
    await score(page, 4);
    await card(page, "Full Defense: +3 dice, for the whole turn");
    await card(page, "Defense in close combat (11)");
    await card(page, "Defense against shots (11)");
    await able(page, "Hit the Dirt: ", false);
    await able(page, "Pay 5 Initiative", false);
    await page.evaluate(() => document.querySelector("[data-actions]").scrollIntoView());
    await shot("actions");

    await page.click("Take back the last action");
    await score(page, 14);
    await card(page, "Defense in close combat (8)");
    await page.click("Pay 5 Initiative");
    await score(page, 9);
    await able(page, "Full Defense: ", false);
    await page.click("Hit the Dirt: −5 Initiative");
    await score(page, 4);
    await card(page, "Hit the Dirt: Prone from now on");

    // A new turn, and Edge that is paid with Initiative.
    await load(page, 6);
    await page.click("Roll Initiative");
    await score(page, 14);
    await card(page, "Prone from now on", false);
    await page.click("Protecting the Principle: −5 Initiative, 1 Edge");
    await score(page, 9);
    await spent(page, 1);
    await able(page, "Protecting the Principle: ", false);
    await page.click("Take back the last action");
    await spent(page, 0);
    await able(page, "Protecting the Principle: ", true);

    await page.click("▼ Other actions");
    await card(page, "Take Cover");
    await card(page, "Block −5 Initiative for one defense, the skill or weapon for it is missing");
    // A technique that wasn't learned takes luck.
    await able(page, "Counterstrike: ", true);
    await page.evaluate(() => document.querySelector("[data-actions]").scrollIntoView());
    await shot("actions-all");
    await page.click("End the turn");
    await page.until("no score", () => !document.querySelector("[data-initiative]"));
    // Without a score nothing is refused.
    await able(page, "Full Defense: ", true);
  },
});
