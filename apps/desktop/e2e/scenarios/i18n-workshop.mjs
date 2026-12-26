// The data editor, house rules, plugins and bonuses by hand in other languages: all of it can be
// translated, and nothing is cut off in German. The same tour runs in both.
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { inPictures } from "../pictures.mjs";
import { inWords, words } from "../words.mjs";

/** What the plugins of tests/e2e.rs say themselves. */
const PLUGIN = ["Nuyen", "Runs", "Run", "Karma", "A new run", "Name of the run", "How it went", "Someone got hurt", "Write it down", "Milk run", "Milk", "<b>None</b> yet", /^its answer can't be read/];
const ENTRY = `<name>Our own thing</name><category>Tools</category><avail>2</avail><cost>5</cost><source>SR5</source><page>1</page>`;
const FILES = {
  "manifest.xml": "<manifest><version>1.0</version><name>Our things</name></manifest>",
  "custom_gear.xml": `<chummer><gears><gear>${ENTRY}<rating>0</rating><bonus><composure>1</composure><laserveins>1</laserveins></bonus></gear></gears></chummer>`,
  "amend_gear.xml": `<chummer><gears><gear><name>Not there</name><cost>5</cost></gear></gears></chummer>`,
  "odd.txt.xml": "<chummer />",
};

export default ({ page, shot, home, temp }) => {
  const { create, expectMarked } = inWords(page);
  const pictures = inPictures(page, shot);

  /** Chooses in the list of this name: one of these values, or the first there is. */
  const choose = (name, ...values) =>
    page.until(`${values} in ${name}`, (name, values) => {
      const list = [...document.querySelectorAll("select")].find((s) => s.ariaLabel === name);
      const wanted = [...(list?.options ?? [])].find((o) => o.value && (values.length === 0 || values.includes(o.value)));
      if (!wanted) return false;
      Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(list, wanted.value);
      list.dispatchEvent(new Event("change", { bubbles: true }));
      return true;
    }, name, values);
  const type = (label, value) =>
    page.until(`field ${label}`, (label, value) => {
      const named = [...document.querySelectorAll("label")].find((l) => l.innerText.trim().startsWith(label));
      const input = named?.querySelector("input") ?? document.querySelector(`:is(input, textarea)[aria-label="${label}"]`);
      if (!input) return false;
      Object.getOwnPropertyDescriptor(Object.getPrototypeOf(input), "value").set.call(input, value);
      input.dispatchEvent(new Event("input", { bubbles: true }));
      return true;
    }, label, value);
  const press = (label) =>
    page.until(`button ${label}`, (label) => {
      const button = document.querySelector(`[aria-label="${label}"]`);
      if (!button || button.disabled) return false;
      button.click();
      return true;
    }, label);
  const unfold = () => page.evaluate(() => document.querySelectorAll("details").forEach((d) => (d.open = true)));

  /** What the files have, as it is written there. */
  const written = () => page.evaluate(() => [
    ...[...document.querySelectorAll("pre, textarea")].flatMap((e) => [e.textContent, e.value ?? ""]),
    // Lists for the app and tags without a guide are called as the files call them.
    ...[...document.querySelectorAll("option")].flatMap((e) => e.value.split("/")),
    ...[...document.querySelectorAll("dd, datalist option")].map((e) => e.innerText || e.value),
    ...[...document.querySelectorAll("input")].flatMap((e) => [e.value, e.placeholder.replace(/^such as /, "")]),
  ].map((t) => t.replace(/\s+/g, " ").trim()));
  const OWN = [
    "Fluffy the Third", "Luckier Spanner", // Of editor.mjs.
    ...PLUGIN,
    /^Remove( |$)/, // Of components/sr6/ui.tsx.
    "Our things", "Our things 1.0", "Our own thing", "personafix", "SR4 campaign", "SR5 campaign", "SR6 campaign", "Log", "Broken",
    /game_data\.db/, /personafix\//, /\.(srx|xml|json)\b/, /^\(?[A-Z0-9]{2,5}( \d+)?\)?$/, /^SR[456]\b/, /(^|· )Our (table|zoo)$/, /^· \w+ \d+$/, "karma", /^\/tmp\//,
  ];
  /** `inside`: how the only part of the page starts that is looked at. */
  const marked = async (where, inside) => {
    const others = !inside ? [] : await page.evaluate((inside) => {
      const part = [...document.querySelectorAll("section, div.rounded-lg")].filter((e) => e.innerText.startsWith(inside)).at(-1);
      const words = [part, ...part.querySelectorAll("*")].flatMap((e) => [
        ...[...e.childNodes].filter((n) => n.nodeType === 3).map((n) => n.nodeValue),
        ...[...e.attributes].map((a) => a.value),
      ]);
      return window.unmarked().filter((text) => !words.some((w) => w.includes(text)));
    }, inside);
    const sets = await page.evaluate(() => window.__TAURI_INTERNALS__.invoke("list_rule_sets", { edition: "SR4" }));
    await expectMarked(`on ${where}`, [...OWN, ...sets.map((s) => s.name), ...others, ...(await written())]);
  };

  /** Writes the first name that the last field of this label offers, and gives it back. */
  const suggest = (label) =>
    page.until(`names for ${label}`, (label) => {
      const input = [...document.querySelectorAll("input[list]")].filter((i) => i.placeholder === label).at(-1);
      const offered = input && document.getElementById(input.getAttribute("list"))?.options[0]?.value;
      if (!offered) return false;
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(input, offered);
      input.dispatchEvent(new Event("input", { bubbles: true }));
      return offered;
    }, label);
  /** What each edition stored in the marked language, which has the English names. */
  const stored = {};

  const editor = (edition) => async (w, look) => {
    // Folders are there for all campaigns, so the next language finds what this one made.
    const NAME = w === words.de ? "Unser eigenes Ding" : "Our own thing";
    await create(edition, w);
    await page.click(w("Look up and edit data"));
    await page.text(w("Game data"));
    await page.click(w("My folders"));
    await page.fill(w("Name of a new folder"), "Our table");
    await page.click(w("Make folder"));
    await page.text(w("Nothing is in it yet."));
    await page.click(w("Look up"));
    // Who can have it is only asked for some kinds.
    await choose(w("Kind"), edition === "SR6" ? "gear/gears" : "qualities/qualities");
    await page.click(w("New entry: {label}").split(" {")[0]);
    await page.text(w("Give it a name"));
    await look(`${edition}-empty`);
    await type(w("Name"), NAME);
    if (edition === "SR6") {
      await page.click(w("Add an effect"));
      for (const part of ["defenseRating", "skills", "attributes"]) await choose(w("Add to the effect"), part);
    } else {
      for (const tag of ["composure", "specificattribute", "skillcategory", "selectskill"]) {
        await choose(w("Add to {title}").replace("{title}", w("What it does")), tag);
      }
      await choose(w("It needs all of"), "quality");
      await choose(w("It can't be had with any of"), "metatype");
    }
    await choose(w("Add a field"));
    await page.text(w("What the app leaves to you").slice(0, 3));
    await look(`${edition}-form`);
    await page.until("the check", (words) => words.some((x) => document.body.innerText.includes(x)), [w("It can be used"), w("It can't be saved yet")]);
    await page.click(w("Cancel"));

    // One that can be saved and tried.
    await choose(w("Kind"), "gear/gears");
    await page.click(w("New entry: {label}").split(" {")[0]);
    await type(w("Name"), NAME);
    if (edition === "SR6") {
      await page.click(w("Add an effect"));
      await choose(w("Add to the effect"), "defenseRating");
      await choose(w("Add to the effect"), "skills");
      await suggest(w("Which"));
    } else {
      await choose(w("Add to {title}").replace("{title}", w("What it does")), "composure");
      await type(w("Dice"), "2");
      await choose(w("Add to {title}").replace("{title}", w("What it does")), "skillcategory");
      await suggest(w("Name"));
    }
    await page.text(w("It can be used"));
    await page.click(w("Try"));
    await page.until("what changes", (label) => !!document.querySelector(`ul[aria-label="${label}"] li`), w("What changes"));
    await look(`${edition}-tried`);
    await page.click(w("Save"));
    await page.text(w("What the app does with it"));
    await page.text(w("Added by your custom data \"{from}\"").split("„")[0].split("\"")[0]);
    await look(`${edition}-entry`);
    const raw = await page.evaluate(() => document.querySelector("pre").textContent);
    const { id: _, name: __, ...data } = JSON.parse(raw);
    const now = JSON.stringify(data);
    stored[edition] ??= now;
    if (now !== stored[edition]) throw new Error(`German stored ${now}, English ${stored[edition]}`);
    await page.click(w("My folders"));
    await page.click("▸");
    await press(w("Edit {data}").replace("{data}", NAME));
    await page.text(w("It can be used"));
    await page.click(w("Cancel"));
    await page.text(w("Characters use it when their house rules do:"));
    await look(`${edition}-folders`);
  };

  const rules = async (w, look) => {
    const dir = mkdtempSync(join(tmpdir(), "personafix-e2e-"));
    try {
      mkdirSync(join(dir, "ours"));
      for (const [name, text] of Object.entries(FILES)) writeFileSync(join(dir, "ours", name), text);
      for (const edition of ["SR5", "SR4"]) {
        await home(w === words.de ? "de" : "x-marked");
        await create(edition, w);
        await page.click(w("New rules…"));
        await page.fill(w("Name of these rules"), "Ours");
        await page.text(w("Karma prices"));
        if (edition === "SR5") {
          await page.fill(w("Path of a folder"), join(dir, "ours"));
          await page.click(w("Add folder"));
          await page.text("Our things");
        }
        await unfold();
        await look(`rules-${edition}`);
        await page.evaluate(() => [...document.querySelectorAll("[role=dialog] section")].at(-1).scrollIntoView());
        await look(`rules-end-${edition}`);
        await page.click(w("Cancel"));
      }
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  };

  const plugins = async (w, look) => {
    await create("SR5", w);
    await page.click(w("Plugins…"));
    for (const [id, name] of [["log", "Log"], ["broken", "Broken"]]) {
      await page.fill(w("Path of a folder or zip file"), join(temp, "plugins", id));
      await page.click(w("Look at it"));
      await page.text(w("Shows a panel on the character"));
      await look(`plugins-offer-${id}`);
      await page.click(w("Install"));
      await page.text(w("{name} is installed.").replace("{name}", name));
      await press(w("Use {name}").replace("{name}", name));
    }
    await press(w("Remove {name}").replace("{name}", "Log"));
    await look("plugins-list");
    await page.click(`← ${w("Back")}`);
    await page.fill(w("Character name"), "Runner");
    await page.click(w("Start Building"));
    await page.click(w("Save Character"));
    await page.text(w("Plugin: {name}").replace("{name}", "Log"));
    await page.click("Write it down");
    await page.text(w("Make these changes"));
    await page.evaluate(() => document.querySelector("[role=alertdialog]").scrollIntoView({ block: "center" }));
    await look("plugins-panel", `// ${w("Plugins")}`);
  };

  const byHand = async (w, look) => {
    await create("SR5", w);
    await page.click(w("Start Building"));
    await page.click(w("Gear"));
    await page.click(w("New bonus by hand"));
    await type(w("What the bonus is from"), "Our own thing");
    for (const tag of ["initiative", "skillcategory", "armor"]) {
      await choose(w("Add to {title}").replace("{title}", w("What it does")), tag);
    }
    await look("by-hand", w("Bonuses by hand"));
  };

  const tours = { "the data editor in SR4": editor("SR4"), "the data editor in SR5": editor("SR5"), "the data editor in SR6": editor("SR6"), "house rules": rules, plugins, "bonuses by hand": byHand };
  return Object.fromEntries(
    Object.entries(tours).flatMap(([name, tour]) => [
      [`${name} can be translated`, async () => {
        await home("x-marked");
        await tour(words.en, marked);
      }],
      [`${name}: German fits`, async () => {
        await home("de");
        await tour(words.de, pictures);
      }],
    ]),
  );
};
