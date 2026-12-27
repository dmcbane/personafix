// What a point of Edge does in play (SR4 p. 74-75 and 145, SR5 p. 56-57). The dice are loaded, so that hits are known.

/** The next dice, in this order. After them come ones that say nothing: threes. */
const load = (page, ...dice) =>
  page.evaluate((next) => {
    window.__next = next;
    Math.random = () => ((window.__next.shift() ?? 3) - 0.5) / 6;
  }, dice);

const spent = (page, wanted) =>
  page.until(`${wanted} Edge spent`, (n) =>
    [...document.querySelectorAll('button[aria-label^="Edge "]')].filter((b) => b.innerText.trim() === "✕").length === n, wanted);

/** The newest roll: its label and how it went. */
const last = (page, ...parts) =>
  page.until(`the last roll with ${parts.join(" and ")}`, (all) => {
    const heading = [...document.querySelectorAll("h2")].find((h) => h.innerText === "// Dice Roller");
    const roll = heading.parentElement.querySelector(".space-y-1");
    const text = roll?.innerText.replace(/\s+/g, " ") ?? "";
    return all.every((p) => text.includes(p));
  }, parts);

const score = (page, wanted) =>
  page.until(`a score of ${wanted}`, (n) => document.querySelector("[data-initiative]")?.innerText === String(n), wanted);

const rollPlain = async (page, dice) => {
  await page.until(`${dice} dice to roll`, (n) => {
    const heading = [...document.querySelectorAll("h2")].find((h) => h.innerText === "// Dice Roller");
    const input = heading.parentElement.querySelector("input[type=number]");
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(input, String(n));
    input.dispatchEvent(new Event("input", { bubbles: true }));
    return true;
  }, dice);
  await page.text(`${dice}`);
  await page.click("Roll");
};

const push = (page) =>
  page.until("Edge on the next roll", () => {
    const box = [...document.querySelectorAll("label")].find((l) => l.innerText.startsWith("Edge on the next roll"))?.querySelector("input");
    if (!box || box.disabled) return false;
    if (!box.checked) box.click();
    return box.checked;
  });

const raiseEdge = (page, to) =>
  page.until(`Edge ${to}`, (n) => {
    const cell = [...document.querySelectorAll("span")].find((s) => s.innerText === "EDG")?.parentElement;
    if (!cell) return false;
    if (cell.innerText.replace(/\s+/g, " ").includes(` ${n} `)) return true;
    [...cell.querySelectorAll("button")].at(-1).click();
    return false;
  }, to);

export default ({ page, shot, newCampaign }) => ({
  async "SR4 Edge: dice, misses, glitches, passes, and a point burned and taken back"() {
    await newCampaign("SR4");
    await page.select("Human");
    await page.click("Start Building");
    await page.click("Attributes");
    await raiseEdge(page, 5);
    await page.click("Save Character");
    await page.click("⚔ Play");
    await page.text("// Edge");
    await page.click("▼ What to spend it on");
    await spent(page, 0);

    // Half the dice are ones: a glitch, and nothing hits, so a critical one.
    await load(page, 1, 1, 2, 3);
    await rollPlain(page, 4);
    await last(page, "0h CG");
    await page.click("Edge: only a glitch");
    await last(page, "0h G");
    await spent(page, 1);
    await page.until("no second point for it", () => !document.querySelector("[data-edge-on-roll]"));

    // After the roll: five dice more, and their six goes on.
    await load(page, 5, 6, 2, 2, 6, 3, 3, 3, 3, 5);
    await rollPlain(page, 4);
    await last(page, "2h");
    await page.click("Edge: +5 dice");
    await last(page, "4h", "↻");
    await spent(page, 2);

    // Before it: also without any dice of one's own, but then sixes don't go on.
    await push(page);
    await load(page, 6, 6, 3, 3, 3);
    await rollPlain(page, 0);
    await last(page, "2h");
    await spent(page, 3);
    await shot("edge-sr4");

    // Initiative is a test in SR4, so misses can be rolled again. Then a pass more.
    await load(page, 5);
    await page.click("Roll Initiative");
    const before = Number(await page.until("a score", () => document.querySelector("[data-initiative]")?.innerText));
    await load(page, 5);
    await page.click("Edge: misses again");
    await score(page, before + 1);
    await spent(page, 4);
    await page.click("One more pass");
    await page.text("One more pass in this turn");
    await spent(page, 5);
    await page.until("nothing left to spend", () =>
      ["Go first", "Dead Man's Trigger"].every((l) => [...document.querySelectorAll("button")].find((b) => b.innerText === l).disabled));

    // Burned for good, and taken back in the accounts.
    await page.click("Burn Edge");
    await page.click("Lose a point for good");
    await page.until("four boxes", () => document.querySelectorAll('button[aria-label^="Edge "]').length === 4);
    await spent(page, 4);
    await page.click("← Sheet");
    await page.click("// Accounts");
    await page.click("Take back: ");
    await page.click("⚔ Play");
    await page.until("five boxes", () => document.querySelectorAll('button[aria-label^="Edge "]').length === 5);
  },

  async "SR5 Edge: a glitch stays, Blitz, and the last action"() {
    await newCampaign("SR5");
    await page.select("Point Buy");
    await page.click("Start Building");
    await page.click("Attributes");
    await raiseEdge(page, 5);
    await page.click("Save Character");
    await page.click("⚔ Play");
    await page.text("// Edge");
    await page.click("▼ What to spend it on");

    // Half isn't enough here.
    await load(page, 1, 1, 2, 3);
    await rollPlain(page, 4);
    await page.until("no glitch", () => !document.body.innerText.includes("0h CG"));
    await load(page, 1, 1, 1, 3);
    await rollPlain(page, 4);
    await last(page, "0h CG");
    await load(page, 5, 5, 5, 5);
    await page.click("Edge: misses again");
    await last(page, "4h CG");
    await spent(page, 1);

    await load(page, 6, 6, 6, 6, 6);
    await page.click("Blitz");
    await last(page, "(5d6)", "30");
    await spent(page, 2);
    await page.click("Go first");
    await page.text("Goes first in this turn");
    await spent(page, 3);
    await page.click("Dead Man's Trigger");
    await last(page, "Dead Man's Trigger (");
    await spent(page, 4);
    await shot("edge-sr5");
    await page.until("no passes to buy", () => !document.body.innerText.includes("One more pass"));
  },
});
