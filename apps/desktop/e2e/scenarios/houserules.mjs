import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { drawn } from "./sheets.mjs";

export default ({ page, shot, newCampaign }) => ({
  async "a table chooses its books"() {
    await newCampaign("SR5");
    await page.click("New rules…");
    await page.text("House rules for SR5");
    await page.fill("Name of these rules", "Core only");
    await page.click("Core book only");
    await page.text("Books (1 of");
    await page.evaluate(() => document.querySelectorAll("details").forEach((d, i) => (d.open = i === 0)));
    await rule(page, "Attribute, times the new rating", 3);
    await rule(page, "Highest active skill", 8);
    await page.text("Rules (2 changed)");
    await shot("houserules-editor");
    await page.click("Save rules");
    await page.click("Use for this campaign");
    await page.text("New characters of this campaign start with these.");
    await page.text("Attribute, times the new rating: 3 (usually 5)");
    await shot("houserules-picker");
    await page.click("Start Building");
    await page.click("Qualities");
    const offered = await options(page);
    if (offered < 20 || offered > 100) throw new Error(`${offered} qualities with the core book`);
    await page.click("Save Character");
    await page.text("// House rules");
    await page.text("Core only");
    await page.text("Highest active skill: 8 (usually 6)");
    await scrollTo(page, "// House rules");
    await shot("houserules-sheet");
    await page.click("⎙ Sheets");
    await drawn(page);
    await page.until("the rules on paper", () =>
      [...document.querySelectorAll("aside label")].some((l) => l.innerText.trim() === "House Rules"));
    await shot("houserules-paper");
    await page.click("← Back");
    await page.text("// House rules");
    await page.click("Change rules…");
    await page.click("All books");
    await rule(page, "Attribute, times the new rating", "");
    await rule(page, "Highest active skill", "");
    await page.click("Change from now on");
    await page.text("The rulebook's own rules");
    await page.click("// Career Timeline");
    await page.text("House rules changed");
  },

  async "a table brings its own entries"() {
    const folder = mkdtempSync(join(tmpdir(), "personafix-custom-"));
    try {
      const mine = join(folder, "Our own table");
      mkdirSync(mine);
      writeFileSync(join(mine, "custom_qualities.xml"), `<chummer><qualities><quality>
        <id>e2e-1</id><name>Friend of the Table</name><karma>4</karma><category>Positive</category>
        <source>SR5</source><page>1</page></quality></qualities></chummer>`);
      writeFileSync(join(mine, "amend_gear.xml"),
        "<chummer><gears><gear><name>Nothing Like It</name><cost>1</cost></gear></gears></chummer>");
      writeFileSync(join(mine, "custom_armor.xml"), "<chummer>");
      await newCampaign("SR5");
      await page.click("New rules…");
      await page.fill("Name of these rules", "With our own");
      await page.fill("Path of a folder", folder);
      await page.click("Add folder");
      await page.text("1 couldn't be used");
      await page.text("1 found nothing to change");
      await tick(page, "Our own table");
      await page.text("Custom data (1 in use)");
      await page.evaluate(() => document.querySelectorAll("details").forEach((d) => (d.open = d.innerText.includes("found nothing") || d.innerText.includes("couldn't"))));
      await scrollTo(page, "Custom data (1 in use)");
      await shot("houserules-custom");
      await page.click("Save rules");
      await page.text("Custom data: Our own table");
      await page.click("Start Building");
      await page.click("Qualities");
      await page.select("+ Friend of the Table");
      await page.click("Save Character");
      await page.text("Custom data: Our own table");
      // As on a computer without the folder.
      await page.click("Change rules…");
      await page.click("Forget Our own table");
      await page.text("Custom data (0 in use)");
      await page.click("Cancel");
    } finally {
      rmSync(folder, { recursive: true, force: true });
    }
  },

  async "a character takes a kit and leaves one"() {
    await newCampaign("SR5");
    await page.click("Start Building");
    await page.click("Kits");
    await page.text("Choose a kit…");
    await kit(page, 1);
    await page.click("Add kit");
    await page.text(" added.");
    await page.click("Gear");
    await page.click("Kits");
    await page.fill("Name of the kit", "My things");
    await page.click("Save kit");
    await page.text("My things is saved.");
    await kit(page, 1);
    await page.text("Delete kit");
    await shot("houserules-kits");
    await page.click("Add kit");
    await page.text("My things added.");
    await kit(page, 1);
    await page.click("Delete kit");
    await page.until("the kit to go", () => ![...document.querySelectorAll("option")].some((o) => o.value === "own:My things"));
    // SR6 has no kits of its own.
    await newCampaign("SR6");
    await page.click("Start Building");
    await page.click("Kits");
    await page.text("It has no belongings yet.");
  },
});

/** Chooses the nth kit and waits for what is in it. */
async function kit(page, n) {
  await page.until(`kit ${n}`, (at) => {
    const list = document.querySelector('select[aria-label="Kit"]');
    if (!list?.options[at]) return false;
    Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(list, list.options[at].value);
    list.dispatchEvent(new Event("change", { bubbles: true }));
    return true;
  }, n);
  await page.until("what is in it", () => !!document.querySelector('ul[aria-label="In the kit"] li'));
}

/** How many choices the longest list has. */
const options = (page) =>
  page.evaluate(() => Math.max(0, ...[...document.querySelectorAll("select")].map((s) => s.options.length)));

/** Types a value in the field of a rule. */
const rule = (page, label, value) =>
  page.until(`rule "${label}"`, (l, v) => {
    const input = [...document.querySelectorAll("label")].find((e) => e.innerText.trim() === l || e.textContent === l)?.querySelector("input");
    if (!input) return false;
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(input, v);
    input.dispatchEvent(new Event("input", { bubbles: true }));
    return true;
  }, label, String(value));

const scrollTo = (page, heading) =>
  page.evaluate((h) => {
    [...document.querySelectorAll("h2, h3, button")].find((e) => e.innerText.includes(h))?.scrollIntoView({ block: "center" });
  }, heading);

const tick = (page, label) =>
  page.until(`box "${label}"`, (l) => {
    const box = [...document.querySelectorAll("label")].find((e) => e.innerText.trim().startsWith(l))?.querySelector("input[type=checkbox]");
    box?.click();
    return !!box;
  }, label);
