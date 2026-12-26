// The SR6 screens for creation, the life path, magic, the Matrix and sprites in German: the words are
// found through the language file, and nothing is cut off. Entries of the reader's own game data are
// picked by position and none is named here.
import { OTHER, inWords, words } from "../words.mjs";
import { pick, type } from "./sr6char.mjs";
import { chooseMethod } from "./sr6create.mjs";

const w = words.de;
/** A word of a screen that may not be translated yet: then it is still shown in English. */
const theirs = (text) => {
  try {
    return w(text);
  } catch {
    return text;
  }
};
/** A German text with its places filled in. */
const say = (text, values) => Object.entries(values).reduce((all, [name, value]) => all.replace(`{${name}}`, value), w(text));

export default ({ page, shot, home }) => {
  const { create } = inWords(page);

  const size = (width) =>
    page.send("Emulation.setDeviceMetricsOverride", { width, height: 1400, deviceScaleFactor: 1, mobile: false });
  /** Pictures of a screen from this text on, wide and narrow; nothing may be wider than its place. */
  const pictures = async (name, from) => {
    for (const [kind, width] of [["wide", 1280], ["narrow", 800]]) {
      await size(width);
      await page.until(`"${from}" on the screen`, (text) => {
        const found = [...document.querySelectorAll("h2, h3, button, span, p")].find((e) => e.innerText.includes(text));
        found?.scrollIntoView();
        return !!found;
      }, from);
      await shot(`${OTHER}-sr6-${name}-${kind}`);
      const cut = await page.evaluate(() => {
        const seen = (e) => e.offsetParent && !e.closest(".sr-only, .truncate, .overflow-x-auto");
        const pen = document.createElement("canvas").getContext("2d");
        const boxes = [...document.querySelectorAll("button, label, p, h2, h3, td, span")]
          .filter((e) => seen(e) && e.scrollWidth > e.clientWidth + 1 && getComputedStyle(e).display !== "inline")
          .map((e) => e.innerText.trim().slice(0, 80));
        const fields = [...document.querySelectorAll("select, input[type=text], input:not([type])")].filter(seen).filter((e) => {
          const style = getComputedStyle(e);
          pen.font = style.font;
          const text = e.tagName === "SELECT" ? (e.selectedOptions[0]?.text ?? "") : e.value || e.placeholder;
          return pen.measureText(text).width > e.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight) + 1;
        }).map((e) => `the field "${e.ariaLabel ?? e.placeholder}"`);
        const wide = document.documentElement.scrollWidth - document.documentElement.clientWidth;
        return [...boxes, ...fields, ...(wide > 0 ? [`the page, by ${wide} pixels`] : [])];
      });
      if (cut.length) throw new Error(`Too long in ${name}, ${kind}:\n${cut.join("\n")}`);
    }
    await page.send("Emulation.clearDeviceMetricsOverride");
  };

  const start = async (name) => {
    await home("de");
    await create("SR6", w);
    await page.fill(w("Character name"), name);
  };
  /** Clicks a button of the parts of this screen that may still be in English. */
  const either = (german, english) =>
    page.until(`the button "${german}"`, (names) => {
      const found = [...document.querySelectorAll("button")].find((b) => names.some((n) => b.ariaLabel === n || b.innerText.startsWith(`${n} (`)));
      found?.click();
      return !!found;
    }, [german, english]);
  const priority = (table, letter) => either(`${w(table)} ${letter}`, `${table} ${letter}`);
  /** A new character can only keep a little nuyen: buys as much ammunition as it takes. */
  const spend = async () => {
    const amount = (before) =>
      page.until(`a number after "${before}"`, (b) => document.body.innerText.split(b)[1]?.match(/^\s*([\d.,\u202f]+)¥/)?.[1].replace(/[.,\u202f]/g, ""), before).then(Number);
    const left = w("Nuyen left: {left}").split("{")[0].trim();
    await page.click(w("Gear"));
    const before = await amount(left);
    await page.click(w("Ammunition"));
    await pick(page, w("Ammunition"), 0);
    const cost = await amount(`${w("Cost")}:`);
    await type(page, w("Quantity"), String(Math.floor((before - 1000) / cost) * 10));
    await page.until("a higher price", (b, c) => /^\s*\d/.test(document.body.innerText.split(b)[1]) && !document.body.innerText.split(b)[1].trim().startsWith(`${c}¥`), `${w("Cost")}:`, cost);
    await page.click(w("Add"));
    await page.until("less nuyen", (b, n) => !document.body.innerText.replace(/[.,\u202f]/g, "").split(b)[1]?.trim().startsWith(`${n}¥`), left, before);
  };
  const raise = async (name, unit, times) => {
    for (let i = 0; i < times; i++) await page.click(say("Raise {name}: {unit}", { name, unit: w(unit) }));
  };
  const learn = async (skill) => {
    await page.click(w("Skills"));
    await page.until(`the skill ${skill}`, (l, value) => {
      const select = document.querySelector(`select[aria-label="${l}"]`);
      const found = [...(select?.options ?? [])].find((o) => o.value === value);
      if (!found) return false;
      Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(select, found.value);
      select.dispatchEvent(new Event("change", { bubbles: true }));
      return true;
    }, theirs("Skill to add"), skill);
    await page.click(theirs("Add skill"));
  };
  const save = async () => {
    await spend();
    await page.click(w("Save Character"));
    await page.text(`// ${theirs("Derived Stats")}`);
  };

  return {
    async "SR6 in German: a mystic adept is made and stored as in English"() {
      await start("Teeblatt");
      await page.click(w("Start Building"));
      await priority("Resources", "E");
      await priority("Magic/Resonance", "A");
      await priority("Attributes", "B");
      await either(w("Mystic Adept"), "Mystic Adept");
      await pictures("talent", w("Adept"));
      await page.click(w("Attributes"));
      await raise(w("Body"), "points", 2);
      await raise(w("Charisma"), "points", 1);
      await pictures("attributes", w("Attributes"));
      await page.click(w("Gear"));
      await page.text(w("Nuyen left: {left}").split("{")[0]);
      await pictures("gear", w("Nuyen left: {left}").split("{")[0]);

      await learn("Sorcery");
      await page.click(w("Magic"));
      await pick(page, w("tradition"), 0);
      await page.click(w("Follow tradition"));
      await pick(page, w("Kind of spell"), 0);
      await pick(page, w("spells"), 0);
      await page.click(w("Learn spell"));
      await page.text(w("{used} of {available} to start with").replace("{used}", 1).split("{")[0]);
      await pictures("magic", w("Tradition"));
      await page.evaluate(() => {
        const { invoke } = window.__TAURI_INTERNALS__;
        window.__TAURI_INTERNALS__.invoke = (command, args) => {
          if (command === "save_new_character") window.saved = JSON.stringify(args);
          return invoke(command, args);
        };
      });
      await save();
      const stored = await page.evaluate(() => window.saved);
      if (!stored || /Magie|Konstitution|Mystischer|Kampf|[\u3040-\u30ff\u4e00-\u9fff]/.test(stored)) throw new Error(`Stored in German: ${stored?.slice(0, 500)}`);

      await page.click(theirs("⚔ Play"));
      await page.text(w("Cast a spell"));
      await pick(page, w("Spell to cast"), 0);
      await page.click(w("Cast"));
      await page.until("its drain", (l) => !!document.querySelector(`[aria-label="${l}"]`), w("Drain"));
      await pictures("cast", w("Drain"));
      await pictures("edge", theirs("Edge"));
    },

    async "SR6 in German: a life path"() {
      await start("Gelebt");
      await chooseMethod(page, 3, [w("Priority"), "Priority"]);
      await page.click(w("Start Building"));
      await page.text(w("Life Path"));
      await either(w("Technomancer"), "Technomancer");
      await pick(page, say("Best attribute, +{n}", { n: await page.until("the best attribute", (l) =>
        [...document.querySelectorAll("select")].find((s) => s.ariaLabel?.startsWith(l))?.ariaLabel.slice(l.length), w("Best attribute, +{n}").split("{")[0]) }), 0);
      await page.click(say("Childhood: {name}", { name: await page.until("a childhood skill", (l) =>
        [...document.querySelectorAll("button")].find((b) => b.ariaLabel?.startsWith(l))?.innerText, w("Childhood: {name}").split("{")[0]) }));
      await pictures("early-life", w("Birth"));
      for (const nth of [7, 14]) {
        await pick(page, w("Module to add"), nth);
        await page.click(w("Add module"));
      }
      await page.until("two modules", (l) => !!document.querySelector(`[aria-label="${l}"]`), say("Earlier: {place}", { place: say("module {n}", { n: 2 }) }));
      await pictures("modules", w("Adult life: {taken} of {most} modules").split("{")[0]);
      await page.click(w("Attributes"));
      await page.text(w("{n} from the life path").split(/\{n\} ?/).sort((a, b) => b.length - a.length)[0]);
      await pictures("life-attributes", w("Attributes"));
      await page.click(w("Contacts"));
      await pictures("life-contacts", w("Contacts"));
    },

    async "SR6 in German: the Matrix and sprites"() {
      await start("Flüstern");
      await page.click(w("Start Building"));
      await priority("Resources", "E");
      await priority("Magic/Resonance", "B");
      await either(w("Technomancer"), "Technomancer");
      await learn("Tasking");
      await page.click(w("Magic"));
      await pick(page, theirs("Complex form"), 0);
      await page.click(theirs("Learn complex form"));
      await save();
      await page.click(theirs("⚔ Play"));
      await pick(page, w("Kind of sprite"), 0);
      await page.click(w("Finish compiling"));
      await pictures("sprites", w("Sprites"));
      await page.click(w("Illegal actions"));
      await page.click(w("Legal actions"));
      await pictures("matrix", "Matrix");
    },
  };
};
