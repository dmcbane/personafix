import { copyFileSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { drawn } from "./sheets.mjs";

export default ({ page, shot, newCampaign }) => ({
  async "the lists are those of the rules chosen last, however slow they are"() {
    await newCampaign("SR5");
    await page.text("Loaded game data");
    await page.evaluate(() => {
      const tauri = window.__TAURI_INTERNALS__;
      const invoke = tauri.invoke;
      tauri.invoke = async (cmd, args) => {
        if (cmd === "use_house_rules") await new Promise((r) => setTimeout(r, 400));
        return invoke(cmd, args);
      };
    });
    await page.select("As the build method has them");
    await page.until("the core book's metatypes", () => document.querySelector("main select, select").options.length === 5);
    await page.select("The rulebook's own rules, with every book");
    await page.select("A.I.");
  },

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
    await page.text("Edit rules…");
    await page.click("Use for this campaign");
    await page.text("New characters of this campaign start with this build method and these rules.");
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

  async "a build method brings its books and folders"() {
    const folder = mkdtempSync(join(tmpdir(), "personafix-custom-"));
    try {
      await newCampaign("SR5");
      await page.select("As the build method has them");
      await page.text("Books in use: SR5");
      await page.select("Full House");
      await page.text("Books in use: 43");
      await page.text('The custom data "No Future Stealth Errata" isn\'t on this computer.');
      await shot("houserules-method");
      const mine = join(folder, "No Future Stealth Errata");
      mkdirSync(mine);
      writeFileSync(join(mine, "custom_qualities.xml"), `<chummer><qualities><quality>
        <id>e2e-2</id><name>Friend of the Method</name><karma>4</karma><category>Positive</category>
        <source>SR5</source><page>1</page></quality></qualities></chummer>`);
      await page.click("New rules…");
      await page.fill("Path of a folder", folder);
      await page.click("Add folder");
      await page.text("1 change");
      await page.click("Cancel");
      await page.select("Standard");
      await page.text("Books in use: SR5");
      await page.select("Full House");
      await page.until("the folder to be found", () => !document.body.innerText.includes('"No Future Stealth Errata" isn\'t'));
      await page.click("Start Building");
      await page.click("Qualities");
      await page.select("+ Friend of the Method");
      await page.click("Save Character");
      await page.text("Full House");
      await page.click("Change rules…");
      await page.click("Forget No Future Stealth Errata");
      await page.click("Cancel");
    } finally {
      rmSync(folder, { recursive: true, force: true });
    }
  },

  async "an imported character asks for its settings"() {
    const folder = mkdtempSync(join(tmpdir(), "personafix-settings-"));
    try {
      const file = join(folder, "mine.chum");
      writeFileSync(join(folder, "table.xml"), `<settings><name>Table Nine</name>
        <strengthaffectsrecoil>True</strengthaffectsrecoil><nuyenperbp>lots</nuyenperbp>
        <karmacost><karmaspell>7</karmaspell></karmacost></settings>`);
      copyFileSync(new URL("../../../../vendor/ChummerGenSR4/bin/saves/examples/Technomancer.chum", import.meta.url), file);
      await newCampaign("SR4");
      // The system's own window can't be used here.
      await page.evaluate((path) => {
        const own = window.__TAURI_INTERNALS__;
        const invoke = own.invoke;
        own.invoke = async (cmd, args) => (cmd === "plugin:dialog|open" ? path : invoke(cmd, args));
      }, file);
      await page.click("Import Chummer…");
      await page.text("This character was made with the settings default.xml");
      await page.fill("Path of default.xml, or of its folder", folder);
      await page.click("Import with these settings");
      await page.text("There is no default.xml in");
      await page.fill("Path of default.xml, or of its folder", join(folder, "table.xml"));
      await shot("houserules-import");
      await page.click("Import with these settings");
      await page.until("the question to go", () => !document.body.innerText.includes("This character was made"));
      await page.text("nuyenperbp is 'lots'");
      await page.click("Open");
      await page.text("Table Nine");
      await page.text("Strength of 6 or more helps against recoil");
    } finally {
      rmSync(folder, { recursive: true, force: true });
    }
  },

  async "a table's own rules show while a mystic adept is made and played"() {
    await newCampaign("SR5");
    await page.click("New rules…");
    await page.fill("Name of these rules", "Generous");
    await tick(page, "Mystic adepts have a second Magic");
    await tick(page, "Enemies give karma");
    await rule(page, "Dice taken from every test", 2);
    await scrollTo(page, "Carrying");
    await shot("houserules-rules");
    await keep(page);
    await page.select("Point Buy");
    await page.click("Start Building");
    await page.click("Qualities");
    await page.select("+ Mystic Adept");
    await page.click("Add");
    await page.click("Attributes");
    await page.click("+", 9);
    await page.click("+", 9);
    await page.text("Magic for powers");
    await page.click("Raise Magic for powers");
    await shot("houserules-second-magic");
    await page.click("Contacts");
    await page.text("enemies give karma");
    await tick(page, "Enemy");
    await page.fill("Contact name", "Old Rival");
    await page.click("Add Contact");
    await page.text("Old Rival");
    await shot("houserules-enemy");
    await page.click("Skills");
    await page.select("Spellcasting");
    await page.click("Add");
    await page.click("Gear");
    await page.select("Battering Ram, Standard");
    await page.click("Add");
    await page.click("Gear", 1);
    for (const focus of ["Spellcasting Focus, Combat", "Power Focus"]) {
      await page.select(focus);
      await page.click("Add");
      await page.text(focus);
    }
    await page.click("Magic");
    await page.select("Hermetic");
    await page.click("Follow tradition");
    await page.select("Levitate");
    await page.click("Learn");
    await choose(page, "First focus", "Spellcasting Focus");
    await choose(page, "Second focus", "Power Focus");
    await page.click("Stack foci");
    await page.text("Spellcasting Focus, Combat + Power Focus");
    await scrollTo(page, "Foci");
    await shot("houserules-stack");
    await page.click("Save Character");
    await page.click("⚔ Play");
    await page.text("Carries 20 kg of 10 kg");
    await page.text("-2 dice from every test");
    await page.click("Keep up Levitate");
    await page.text("Kept up");
    await page.text("Drop");
    await scrollTo(page, "Kept up");
    await shot("houserules-kept-up");
    await page.click("Drop Levitate");
    await page.until("nothing kept up", () => !document.body.innerText.includes("// Kept up"));
  },

  async "a table's own rules show in SR4"() {
    await newCampaign("SR4");
    await page.click("New rules…");
    await page.fill("Name of these rules", "Loose");
    await tick(page, "Augmentations can be bought with less Essence");
    await tick(page, "Bioware can be bought as transgenics");
    await tick(page, "Obsolescent vehicles can be modernized");
    await keep(page);
    await page.click("Start Building");
    await page.click("Augs");
    await page.click("Bioware");
    await page.select("Muscle Toner");
    await page.text("Essence: 0.20");
    await labelled(page, "Essence off, in %", 50);
    await page.text("Essence: 0.10");
    await tick(page, "As transgenics");
    await shot("houserules-less-essence");
    await page.click("Add");
    await page.click("Gear");
    await page.click("Vehicles");
    await page.select("Ares Air-Supply (Large)");
    await page.click("Add");
    await page.click("Change Obsolescent");
    await labelled(page, "Modernize the vehicle for", 50);
    await scrollTo(page, "Pay");
    await shot("houserules-modernize");
    await page.click("Save Character");
    await page.click("Apply", 1);
    await page.click("// Belongings");
    await page.click("Change Obsolescent");
    await labelled(page, "Modernize the vehicle for", 1);
    await page.click("Pay 85¥");
    await page.text("Retrofit");
    await scrollTo(page, "Belongings");
    await shot("houserules-modernize-play");
  },

  async "a table's own rules show in play in SR5"() {
    await newCampaign("SR5");
    await allow(page, "Armor can be damaged");
    await page.click("Start Building");
    await page.click("Gear");
    await page.click("Armor");
    await page.select("Armor Jacket");
    await page.click("Add");
    await page.click("Save Character");
    for (let i = 0; i < 2; i++) await page.click("Apply");
    await page.click("// Belongings");
    await labelled(page, "Damage", 2);
    await page.text("Armor 10");
    await scrollTo(page, "Belongings");
    await shot("houserules-armor");
    await page.click("// Accounts");
    await page.click("Work for the Man for 2,000¥");
    await page.click("// Career Timeline");
    await page.text("Working for the Man");
    await shot("houserules-the-man");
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
    await page.until("the new kit", () => !!document.querySelector('option[value="own:My things"]'));
    await kit(page, 1);
    await page.text("Delete kit");
    await shot("houserules-kits");
    await page.click("Add kit");
    await page.text("My things added.");
    await page.click("Save Character");
    await page.click("// Belongings");
    await page.text("Save what this character has as a kit");
    await page.evaluate(() => document.querySelectorAll("label").forEach((l) => l.innerText.trim() !== "Flashlight" && l.querySelector("input[type=checkbox]:checked") && l.closest(".grid") && l.querySelector("input").click()));
    await page.fill("Name of the kit", "Light");
    await page.click("Save kit");
    await page.text("Light is saved.");
    // The list is read anew after that. Until then the first is another, too dear to buy.
    await page.until("the new kit", () => !!document.querySelector('option[value="own:Light"]'));
    await kit(page, 1);
    await page.text("Buy kit");
    await scrollTo(page, "// Kits");
    await shot("houserules-kits-play");
    await page.click("Buy kit");
    await page.click("// Career Timeline");
    await page.text("Light added.");
    for (const name of ["Light", "My things"]) {
      await kit(page, 1);
      await page.click("Delete kit");
      await page.until(`${name} to go`, (n) => ![...document.querySelectorAll("option")].some((o) => o.value === `own:${n}`), name);
    }
    await newCampaign("SR4");
    await page.click("Start Building");
    await page.click("Kits");
    await page.until("a kit with a martial art", () => {
      const list = document.querySelector('select[aria-label="Kit"]');
      const at = [...(list?.options ?? [])].find((o) => o.text === "Black Belt");
      if (!at) return false;
      Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(list, at.value);
      list.dispatchEvent(new Event("change", { bubbles: true }));
      return true;
    });
    await page.text("Choose its martial art.");
    await page.until("an art", () => {
      const list = document.querySelector('select[aria-label="Martial art"]');
      if (!list?.options[1]) return false;
      Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(list, list.options[1].value);
      list.dispatchEvent(new Event("change", { bubbles: true }));
      return true;
    });
    await page.until("the kit to be ready", () => !document.body.innerText.includes("Choose its martial art."));
    await page.click("Add kit");
    await page.text("Black Belt added.");
    // Those of SR6 come from the reader's own book.
    await newCampaign("SR6");
    await page.click("Start Building");
    await page.click("Kits");
    await page.text("It has no belongings yet.");
    // Without the Companion there are none.
    await new Promise((done) => setTimeout(done, 1500));
    const some = await page.evaluate(() => document.querySelector('select[aria-label="Kit"]').options.length > 1);
    if (!some) {
      console.log("     no kits for SR6 in this game data: not checked");
      return;
    }
    await kit(page, 1);
    await scrollTo(page, "// Kits");
    await shot("houserules-kits-sr6");
    await page.click("Add kit");
    await page.text(" added.");
    await page.until("the nuyen to be spent", () => /Nuyen:\s*[1-9][\d,.]*\//.test(document.body.innerText));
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

/** Turns rules on or off for the campaign. */
export const allow = async (page, ...rules) => {
  await page.click("New rules…");
  await page.fill("Name of these rules", "Ours");
  for (const one of rules) await tick(page, one);
  await keep(page);
};

const keep = async (page) => {
  await page.click("Save rules");
  await page.until("the editor to close", () => !document.body.innerText.includes("Save rules"));
  await page.click("Use for this campaign");
};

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
    const box = [...document.querySelectorAll("label")].find((e) => (e.innerText.trim() || e.textContent).startsWith(l))?.querySelector("input[type=checkbox]");
    box?.click();
    return !!box;
  }, label);

/** Types in the input that has these words before it. */
export const labelled = (page, label, value) =>
  page.until(`input "${label}"`, (l, v) => {
    const input = [...document.querySelectorAll("label")].find((e) => e.innerText.trim().startsWith(l))?.querySelector("input");
    if (!input) return false;
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(input, v);
    input.dispatchEvent(new Event("input", { bubbles: true }));
    return true;
  }, label, String(value));

/** Chooses in the list with this name. */
const choose = (page, name, option) =>
  page.until(`"${option}" in "${name}"`, (n, o) => {
    const list = document.querySelector(`select[aria-label="${n}"]`);
    const found = [...(list?.options ?? [])].find((x) => x.text.startsWith(o));
    if (!found) return false;
    Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(list, found.value);
    list.dispatchEvent(new Event("change", { bubbles: true }));
    return true;
  }, name, option);
