// SR5 in the Matrix: noise, Overwatch Score, marks, and drones on a console (core p. 230-232 and 267-270).

const load = (page, ...dice) =>
  page.evaluate((next) => {
    window.__next = next;
    Math.random = () => ((window.__next.shift() ?? 3) - 0.5) / 6;
  }, dice);

/** What a button that rolls says, by its whole name. */
const rolls = (page, label, wanted) =>
  page.until(`"${wanted}" on ${label}`, (l, w) =>
    document.querySelector(`button[aria-label="${l}"]`)?.innerText.trim() === w, label, wanted);

const shows = (page, where, wanted) =>
  page.until(`"${wanted}" in ${where}`, (w, text) =>
    document.querySelector(w)?.innerText.replace(/\s+/g, " ").includes(text), where, wanted);

/** Sets a field or a list by its label. In a list the text of the option is given. */
const set = (page, label, value) =>
  page.until(`field "${label}"`, (l, v) => {
    const fields = [...document.querySelectorAll('input:not([type="checkbox"]), select')];
    const field = fields.find((f) => f.ariaLabel === l || f.labels?.[0]?.innerText.trim() === l);
    if (!field || field.disabled) return false;
    const list = field.tagName === "SELECT";
    const next = list ? [...field.options].find((o) => o.text === v)?.value : v;
    if (next === undefined) return false;
    const proto = list ? HTMLSelectElement.prototype : HTMLInputElement.prototype;
    Object.getOwnPropertyDescriptor(proto, "value").set.call(field, next);
    field.dispatchEvent(new Event(list ? "change" : "input", { bubbles: true }));
    return true;
  }, label, value);

/** Noise of the place, as if the game master had set it. */
export const around = (page, noise) =>
  page.evaluate(async (n) => {
    const { invoke } = window.__TAURI_INTERNALS__;
    const [{ path }] = await invoke("get_recent_campaigns", {});
    const { id } = await invoke("open_campaign", { path });
    await invoke("save_surroundings", { campaignId: id, now: n ? { noise: n } : null });
  }, noise);

const rigged = async (page) => {
  await page.click("Start Building");
  await page.click("275,000¥");
  await page.click("Gear");
  await page.click("Vehicles");
  await page.select("MCT-Nissan Roto-drone");
  await page.click("Add");
  await page.click("Gear", 1);
  await page.select("Scratch-Built Junk");
  await page.click("Add");
};

export default ({ page, shot, newCampaign }) => ({
  async "SR5 console: a drone uses its software, and noise its rating"() {
    await newCampaign("SR5");
    await rigged(page);
    await page.click("Add a part to Scratch-Built Junk");
    await page.select("Clearsight Autosoft");
    await page.click("Add");
    await page.click("Done");
    await page.click("Save Character");
    await page.text("SR5 Human");
    await page.click("⚔ Play");
    const notice = "Roll Notice, by itself for MCT-Nissan Roto-drone (Medium)";
    await rolls(page, notice, "4 dice"); // Sensor 3 and the autosoft
    await set(page, "Console of MCT-Nissan Roto-drone (Medium)", "nothing");
    await rolls(page, notice, "2 dice"); // one less without the right autosoft
    await shot("matrix5-drone");
    await load(page, 1, 2, 3, 4);
    await page.click("Roll Initiative of MCT-Nissan Roto-drone (Medium)");
    await shows(page, "[data-flying]", "16"); // twice Pilot 3, and the dice
    await page.click("MCT-Nissan Roto-drone (Medium): Matrix damage box 2");
    await page.text("2/10");
  },

  async "SR5 Matrix: noise, Overwatch Score and marks in play"() {
    await newCampaign("SR5");
    await rigged(page);
    await page.click("Skills");
    await page.select("Computer");
    await page.click("Add");
    await page.click("Save Character");
    await page.text("SR5 Human");
    await page.click("⚔ Play");
    await set(page, "Noise", "2");
    await load(page, 6, 5);
    await page.click("15 minutes: +2D6");
    await shows(page, "[data-overwatch]", "11/40");
    await page.fill("What is marked", "Host");
    await page.click("Add a mark");
    await page.click("Host: one mark more (Your marks)");
    await shows(page, "[data-online]", "Your marks 2/3");
    await page.evaluate(() => document.querySelector("[data-online]").scrollIntoView());
    await shot("matrix5-online");
    for (let n = 14; n <= 41; n += 3) {
      await page.click("Overwatch Score +3");
      await shows(page, "[data-overwatch]", `${n}/40`);
    }
    await page.text("Convergence: resist 12 boxes");
    await page.click("Reboot");
    await shows(page, "[data-overwatch]", "0/40");
    await page.until("no marks", () => !document.querySelector("[data-online]").innerText.includes("Your marks"));

    // The noise of the place comes on top.
    await set(page, "Noise", "0");
    await page.until("no noise of one's own", () => document.querySelector('[data-online] input[type="number"]').value === "0");
    // Actions in the Matrix lose dice, and what the drone does by itself doesn't.
    const dice = () => page.evaluate(() => {
      const all = [...document.querySelectorAll('button[aria-label^="Roll "]')].map((b) => [b.getAttribute("aria-label"), parseInt(b.innerText)]);
      const sum = (own) => all.filter(([label]) => own === label.includes(", by itself")).reduce((n, [, d]) => n + (d || 0), 0);
      return { acting: sum(false), alone: sum(true) };
    });
    const by = {};
    for (const noise of [0, 5]) {
      await page.click("← Sheet");
      await around(page, noise);
      await page.click("⚔ Play");
      await shows(page, "[data-online]", noise ? "+ 5 (Surroundings)" : "Noise");
      by[noise] = await dice();
    }
    const [free, less] = [by[0], by[5]];
    if (!(less.acting < free.acting && less.alone === free.alone)) throw new Error(`${JSON.stringify(less)} with noise, ${JSON.stringify(free)} without`);
  },
});
