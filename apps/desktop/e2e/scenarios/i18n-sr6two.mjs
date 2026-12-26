// The SR6 screens for priorities, skills, qualities, weapons, vehicles, complex forms, powers and
// play in German: nothing is cut off. Entries of the reader's own game data are picked by position
// and none is named here.
import { OTHER, inWords, words } from "../words.mjs";
import { entries } from "./sr6arts.mjs";

const w = words.de;

export default ({ page, shot, home }) => {
  const { create } = inWords(page);

  /** The text in German, and in English for the parts of the page that aren't translated yet. */
  const both = (text) => {
    if (text.startsWith("// ")) return both(text.slice(3)).map((t) => `// ${t}`);
    try {
      return [w(text), text];
    } catch {
      return [text];
    }
  };
  const click = (text, end = "") =>
    page.until(`the button "${text}${end}"`, (all) => {
      const found = [...document.querySelectorAll("button")].find((b) =>
        !b.disabled && all.some((n) => [b.ariaLabel, b.innerText.trim()].includes(n) || b.innerText.startsWith(`${n} (`) || (n.startsWith("// ") && b.innerText.startsWith(n))));
      found?.scrollIntoView({ block: "center" });
      found?.click();
      return !!found;
    }, both(text).map((n) => n + end));
  /** Clicks the first button whose text has this template. */
  const press = (template) =>
    page.until(`a button "${template}"`, (all) => {
      const pattern = (t) => new RegExp(`^${t.replace(/[.*+?^$()|[\]\\]/g, "\\$&").replace(/\{\w+\}/g, ".+")}$`);
      const found = [...document.querySelectorAll("button")].find((b) =>
        !b.disabled && all.some((t) => pattern(t).test(b.ariaLabel ?? "") || pattern(t).test(b.innerText.trim())));
      found?.scrollIntoView({ block: "center" });
      found?.click();
      return !!found;
    }, both(template));
  /** Chooses the nth option of the list with this label, or the first with this word. */
  const pick = (label, nth = 0) =>
    page.until(`choice ${nth} of "${label}"`, (all, n) => {
      const pattern = (t) => new RegExp(`^${t.replace(/\{\w+\}/g, ".+")}$`);
      const select = [...document.querySelectorAll("select")].find((s) => all.some((t) => pattern(t).test(s.ariaLabel ?? "")));
      const found = [...(select?.options ?? [])].filter((o) => o.value && !o.disabled && (typeof n === "number" || o.text.includes(n) || o.value === n)).at(typeof n === "number" ? n : 0);
      if (!found) return "";
      Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(select, found.value);
      select.dispatchEvent(new Event("change", { bubbles: true }));
      return found.text;
    }, both(label), nth);
  const text = (english) =>
    page.until(`"${english}"`, (all) => all.some((t) => document.body.innerText.toLowerCase().includes(t.toLowerCase())), both(english));

  const size = (width) =>
    page.send("Emulation.setDeviceMetricsOverride", { width, height: 1400, deviceScaleFactor: 1, mobile: false });
  let tooLong = [];
  const allFits = () => {
    const found = tooLong;
    tooLong = [];
    if (found.length) throw new Error(`Too long:\n${found.join("\n")}`);
  };
  /** Pictures of a screen from this heading on, wide and narrow; notes what is wider than its
   *  place, but for `others`. */
  const pictures = async (name, from, others = []) => {
    for (const [kind, width] of [["wide", 1280], ["narrow", 800]]) {
      await size(width);
      await page.until(`"${from}" on the screen`, (all) => {
        const found = [...document.querySelectorAll("h2, h3, button, span, p")]
          .find((e) => all.some((t) => e.innerText.toLowerCase().replace("// ", "").startsWith(t.toLowerCase())));
        found?.scrollIntoView();
        return !!found;
      }, both(from));
      await shot(`${OTHER}-sr6two-${name}-${kind}`);
      const cut = await page.evaluate(() => {
        const seen = (e) => e.offsetParent && !e.closest(".sr-only, .truncate, .overflow-x-auto");
        const pen = document.createElement("canvas").getContext("2d");
        const boxes = [...document.querySelectorAll("button, label, p, h2, h3, td, span")]
          .filter((e) => seen(e) && e.scrollWidth > e.clientWidth + 1 && getComputedStyle(e).display !== "inline")
          .map((e) => e.innerText.trim().slice(0, 80));
        const fields = [...document.querySelectorAll("select, input[type=text], input:not([type])")].filter(seen).filter((e) => {
          const style = getComputedStyle(e);
          pen.font = style.font;
          const shown = e.tagName === "SELECT" ? (e.selectedOptions[0]?.text ?? "") : e.value || e.placeholder;
          return pen.measureText(shown).width > e.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight) + 1;
        }).map((e) => `the field "${e.ariaLabel ?? e.placeholder}"`);
        const wide = document.documentElement.scrollWidth - document.documentElement.clientWidth;
        return [...boxes, ...fields, ...(wide > 0 ? [`the page, by ${wide} pixels`] : [])];
      });
      tooLong.push(...cut.filter((what) => !others.some((o) => what.includes(o))).map((what) => `${name}, ${kind}: ${what}`));
    }
    await page.send("Emulation.clearDeviceMetricsOverride");
  };

  const start = async (name) => {
    tooLong = [];
    await home("de");
    await create("SR6", w);
    await page.fill(w("Character name"), name);
  };
  const number = (label) =>
    page.until(`a number after "${label}"`, (all) => all.map((l) =>
      document.body.innerText.split(l)[1]?.match(/^\s*[:：]?\s*([\d.,\u202f]+)¥/)?.[1].replace(/[.,\u202f]/g, "")).find(Boolean), both(label).map((t) => t.split(/(?:: |：)\{/)[0])).then(Number);
  const field = (label, value) =>
    page.until(`the field "${label}"`, (all, v) => {
      const found = [...document.querySelectorAll("label")].find((x) => all.some((l) => x.innerText.trim().startsWith(l)));
      const input = found?.querySelector("input");
      if (!input) return false;
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(input, v);
      input.dispatchEvent(new Event("input", { bubbles: true }));
      return true;
    }, both(label), String(value));
  const open = async (kind) => {
    // A list can have the name of a tab, which comes first.
    await page.until(`the button "${kind}"`, (all) => {
      const found = [...document.querySelectorAll("button")].filter((b) => all.includes(b.innerText.trim())).at(-1);
      found?.click();
      return !!found;
    }, both(kind));
    await page.until(`the list of ${kind}`, (all) =>
      all.some((l) => document.querySelector(`select[aria-label="${l}"]`)?.options.length > 1), both(kind));
  };
  /** Buys the first of a kind, or of the first in this category. */
  const buy = async (kind, category = null, nth = 0, quantity = 0) => {
    await open(kind);
    if (category !== null) await pick("Category", category);
    await pick(kind, nth);
    if (quantity) await field("Quantity", quantity);
    await number("Cost");
    const before = await number("Nuyen left: {left}");
    await click("Add");
    for (let i = 0; (await number("Nuyen left: {left}")) >= before; i++) {
      if (i > 100) throw new Error(`${kind} was not bought`);
      await new Promise((done) => setTimeout(done, 50));
    }
  };
  /** A new character can only keep a little nuyen: buys as much ammunition as it takes. */
  const spend = async () => {
    const left = await number("Nuyen left: {left}");
    await open("Ammunition");
    await pick("Ammunition");
    const cost = await number("Cost");
    await field("Quantity", Math.floor((left - 1000) / cost) * 10);
    await page.until("a higher price", (all, c) => all.some((l) => {
      const now = document.body.innerText.split(l)[1]?.match(/^\s*[:：]?\s*([\d.,\u202f]+)¥/)?.[1].replace(/[.,\u202f]/g, "");
      return Number(now) > c;
    }), both("Cost"), cost);
    await click("Add");
  };
  const save = async () => {
    await page.evaluate(() => {
      const { invoke } = window.__TAURI_INTERNALS__;
      window.__TAURI_INTERNALS__.invoke = (command, args) => {
        if (!/^(list|get|load|preview|validate|compute|review)_/.test(command)) window.sent.push(`${command} ${JSON.stringify(args)}`);
        return invoke(command, args);
      };
      window.sent = [];
    });
    await click("Save Character");
    await text("Derived Stats");
  };
  /** What was sent to be saved, at creation and in play, is in English. */
  const sentInEnglish = async (least) => {
    const sent = await page.evaluate(() => window.sent);
    if (sent.length < least) throw new Error(`Only ${sent.length} were sent:\n${sent.map((s) => s.slice(0, 60)).join("\n")}`);
    const german = sent.find((s) =>
      /[äöüßÄÖÜ\u3040-\u30ff\u4e00-\u9fff]|Konstitution|Geschick|Waffe|Fahrzeug|Eigenschaft|Wissen|Wandlung|Essenz|Verloren|Implantat|Kraft|Komplex|Zauber|Betäub/.test(s));
    if (german) throw new Error(`Sent in German: ${german.slice(0, 700)}`);
  };

  return {
    async "SR6 in German: a rigger is made, stored as in English, and drives and shoots"() {
      await start("Schrauber");
      await page.click(w("Start Building"));
      await text("Each letter is used once.");
      await click("Resources", " A");
      await pictures("priorities", "Priorities");
      await page.click(w("Skills"));
      // One of each that isn't for magic: at the end, someone who can drive and shoot.
      const skills = await page.until("the skills", (all) =>
        [...document.querySelectorAll("select")].find((s) => all.includes(s.ariaLabel))?.querySelectorAll("option:not([value='']):not(:disabled)").length, both("Skill to add"));
      for (let i = skills; i > 0; i--) {
        await pick("Skill to add");
        await click("Add skill");
      }
      await page.until("the exotic skill", (start) => {
        const input = [...document.querySelectorAll("input")].find((i) => i.placeholder.includes(start));
        if (!input) return false;
        Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(input, "Peitschen");
        input.dispatchEvent(new Event("input", { bubbles: true }));
        return true;
      }, w("Weapon for {name}").split(/\{name\}/).sort((a, b) => b.length - a.length)[0]);
      await press("Specialize {name}");
      await pick("Kind of knowledge");
      await pictures("skills", "Skills");
      await page.click(w("Qualities"));
      await pick("Quality", 1);
      await pictures("qualities", "Quality");
      await page.click(w("Gear"));
      await buy("Weapons", 3);
      await buy("Vehicles", 0);
      await buy("Vehicles", "Drone");
      await buy("Armor");
      await spend();
      await save();
      await pictures("sheet", "Derived Stats");
      await click("// Change Qualities");
      await pick("Quality", 1);
      await pictures("change-qualities", "Quality Paths");
      await page.until("the play view", (all) => {
        const found = [...document.querySelectorAll("button")].find((b) => all.some((t) => b.innerText.includes(t)));
        found?.click();
        return !!found;
      }, both("⚔ Play"));
      await pictures("combat", "Combat");
      await pictures("tests", "Tests");
      await press("Roll {what} for {name}");
      await pictures("vehicles", "Each speed interval you pass takes 1 die from handling and shooting. Every 3 boxes of damage add 1 to Handling.");
      allFits();
      await sentInEnglish(1);
    },

    async "SR6 in German: a technomancer learns and submerges"() {
      await start("Rauscher");
      await page.click(w("Start Building"));
      await click("Resources", " E");
      await click("Magic/Resonance", " A");
      await pictures("talent", "Talent");
      await click("Technomancer");
      await page.click(w("Magic"));
      await pick("Complex form");
      await click("Learn complex form");
      await pictures("forms", "Complex forms");
      await page.click(w("Gear"));
      await spend();
      await save();
      for (let i = 0; i < 6; i++) await click("Apply");
      await click("// Resonance");
      await click("Submerge");
      await pick("Echo");
      await pictures("submersion", w("Submersion: grade {grade}").split(/[:：]/)[0]);
      await click("Learn echo");
      allFits();
      await sentInEnglish(9);
    },

    async "SR6 in German: someone with an implant is infected"() {
      await start("Blass");
      await page.click(w("Start Building"));
      await click("Resources", " A");
      await page.click(w("Augs"));
      await pick("Cyberware");
      await number("Cost");
      await click("Add");
      await page.until("the implant to be paid", (nuyen) => !document.body.innerText.replace(/\s+/g, " ").includes(`${nuyen}: 0/`), w("nuyen").replace(/^n/, "N"));
      await page.click(w("Gear"));
      await spend();
      await save();
      for (let i = 1; i <= 15; i++) {
        await click("Apply");
        await page.until(`${5 + 5 * i} karma`, (n, all) =>
          all.some((l) => document.body.innerText.replace(/\s+/g, " ").includes(`${l} ${n}`)), 5 + 5 * i, both("Karma Earned"));
      }
      await click("// Change Qualities");
      await pick("Quality");
      const { infection } = await entries(page);
      await page.until("the infection", (all, id) => {
        const select = [...document.querySelectorAll("select")].find((s) => all.includes(s.ariaLabel));
        Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(select, id);
        select.dispatchEvent(new Event("change", { bubbles: true }));
        return select.value === id;
      }, both("Quality"), infection);
      for (const point of ["physical", "mental"])
        for (const n of [1, 2]) await page.until(`${point} point ${n}`, (all) => {
          const select = [...document.querySelectorAll("select")].find((s) => all.includes(s.ariaLabel));
          const found = [...(select?.options ?? [])].find((o) => o.value && !o.disabled);
          if (!found) return false;
          Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(select, found.value);
          select.dispatchEvent(new Event("change", { bubbles: true }));
          return true;
        }, both(`${point} point {n}`).map((l) => l.replace("{n}", n)));
      await pick("Free power");
      await pictures("infection", "Change Qualities");
      await click("Add quality");
      await click("// Reputation");
      // This field belongs to components/people.
      await pictures("reputation", "Reputation", both("With whom (empty: everyone)"));
      await page.until("the play view", (all) => {
        const found = [...document.querySelectorAll("button")].find((b) => all.some((t) => b.innerText.includes(t)));
        found?.click();
        return !!found;
      }, both("⚔ Play"));
      await text("Augmentations and the virus");
      await pictures("virus", "Powers");
      await click("Boost it");
      await text("12 hours are over");
      await pictures("states", "Now");
      await click("Drain a point");
      await press("Roll {dice} dice, {hits} hits keep it");
      await text("Essence: {now} of {most}".split(":")[0]);
      allFits();
      await sentInEnglish(20);
    },

    async "SR6 in German: a mage uses reagents and makes a focus"() {
      await start("Salz");
      await page.click(w("Start Building"));
      await click("Magic/Resonance", " A");
      await click("Resources", " C");
      await click("Magician");
      await page.click(w("Skills"));
      for (const skill of ["Sorcery", "Enchanting"]) {
        await pick("Skill to add", skill);
        await click("Add skill");
      }
      await page.click(w("Gear"));
      await buy("Gear", "Magical Supplies", 1, 60);
      await spend();
      await page.click(w("Magic"));
      await pick("tradition");
      await click("Follow tradition");
      await save();
      await page.until("the play view", (all) => {
        const found = [...document.querySelectorAll("button")].find((b) => all.some((t) => b.innerText.includes(t)));
        found?.click();
        return !!found;
      }, both("⚔ Play"));
      await pictures("reagents", w("Reagents ({n} drams)").split(/ \(|（/)[0]);
      await click("Use reagents");
      await pick("Focus to make");
      await pick("What the focus is made of");
      await pictures("focus", "Preparations");
      allFits();
      await sentInEnglish(2);
    },

    async "SR6 in German: character points"() {
      await start("Punkt");
      await page.until("the methods", (all) => {
        const select = [...document.querySelectorAll("select")].find((s) => all.includes(s.options[0]?.text));
        if (!select?.options[2]) return false;
        Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(select, "2");
        select.dispatchEvent(new Event("change", { bubbles: true }));
        return true;
      }, both("Priority"));
      await page.click(w("Start Building"));
      await click("Mystic Adept");
      await pictures("points", "Character Points");
      allFits();
    },
  };
};
