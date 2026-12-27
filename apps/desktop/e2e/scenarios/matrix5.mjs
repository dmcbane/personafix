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
    const fields = [...document.querySelectorAll("input, select")];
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
  },
});
