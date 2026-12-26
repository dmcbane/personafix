// The shops, skills, priorities, contacts, kits and play view in other languages: all of it can be
// translated, and nothing is cut off in German.
import { inPictures } from "../pictures.mjs";
import { OTHER, inWords, words } from "../words.mjs";

// Places in the books, what the game data asks for in life modules, and names that players gave.
const OWN = ["2 City", "actiondicepool", /^\(?[A-Z0-9]{2,5}( \d+)?\)?$/, /^SR[456]\b/, "personafix", "SR5 campaign", "SR4 campaign", "Street Samurai", "Night Shift", /\.srx?$/, /game_data\.db/, /personafix\//];

export default ({ page, shot, home }) => {
  const { create, expectMarked } = inWords(page);
  const pictures = inPictures(page, shot);

  /** Chooses the first of a list that can be chosen, so that no entry of the books is named here. */
  const first = (label) =>
    page.until(`something in "${label}"`, (l) => {
      const pattern = new RegExp(`^${l.replace("{name}", ".*")}…?$`);
      const select = [...document.querySelectorAll("select")].find((s) => pattern.test(s.ariaLabel ?? ""));
      const found = [...(select?.options ?? [])].find((o) => o.value && !o.disabled);
      if (!found) return false;
      Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(select, found.value);
      select.dispatchEvent(new Event("change", { bubbles: true }));
      return true;
    }, label);

  /** Goes through the screens; `w` gives the words of the language, `n` the names of its game data. */
  const tourSR5 = async (w, n, look) => {
    await create("SR5", w);
    await page.click(w("Start Building"));
    await look("priority");
    await page.click(`${new Intl.NumberFormat(w === words.de ? OTHER : "en").format(275000)}¥`);
    await page.click(w("Attributes"));
    await look("attributes");
    await page.click(w("Skills"));
    await page.select(n("skills/skills", "Pistols"));
    await page.click(w("Add"));
    await look("skills");
    await page.click(w("Augs"));
    await page.select(`${n("cyberware/cyberwares", "Wired Reflexes")}${w === words.de && OTHER === "de" ? " [Wired Reflexes]" : ""}`);
    await page.select(n("cyberware/grades", "Alphaware"));
    await page.text(w("Availability"));
    await look("augmentations");
    await page.click(w("Add"));
    await page.click(w("Change {name}").replace("{name}", n("cyberware/cyberwares", "Wired Reflexes")));
    await page.text(w("Written by hand"));
    // What is written by hand stays closed: its lists belong to components/editor.
    await look("change");
    await page.click(w("Gear"));
    await page.select(n("weapons/weapons", "Ares Predator V"));
    await page.click(w("Add"));
    await page.click(w("Add a part to {name}").replace("{name}", n("weapons/weapons", "Ares Predator V")));
    await page.select(n("weapons/accessories", "Laser Sight"));
    await look("part");
    await page.click(w("Add"));
    await page.click(w("Done"));
    await page.click(w("Gear"), 1);
    await page.select(n("gear/gears", "Erika MCD-1"));
    await page.click(w("Add"));
    await page.click(w("Vehicles"));
    await page.select(n("vehicles/vehicles", "Dodge Scoot (Scooter)"));
    await page.click(w("Add"));
    await page.click(w("Drugs"));
    await page.select(n("drugs/drugs", "Jazz"));
    await page.click(w("Add"));
    await page.click(w("Make your own"));
    await page.fill(w("Name of the drug"), "Night Shift");
    await page.select(n("drugcomponents/drugcomponents", "Genius"));
    await page.text(w("Made as"));
    await look("drugs");
    await page.click(w("Contacts"));
    await page.text(w("New contact"));
    await look("contacts");
    await page.click(w("Kits"));
    await page.text(w("Save kit"));
    await first(w("Kit"));
    await page.text(w("Add kit"));
    await look("kits");
    await page.click(w("Save Character"));
    await page.click("⚔");
    await page.text(w("Roll Initiative"));
    await page.click(w("Roll Initiative"));
    await look("play");
  };
  const tourSR4 = async (w, n, look) => {
    await create("SR4", w);
    await page.click(w("Start Building"));
    await page.click(w("Attributes"));
    await look("sr4-attributes");
    await page.click(w("Skills"));
    for (const label of ["Learn a martial art", "Advantage of {name}", "Learn a maneuver"]) {
      await first(w(label));
      await page.until(`button for "${label}"`, (start) => {
        const button = [...document.querySelectorAll("button")].find((b) => b.ariaLabel?.startsWith(start) && !b.disabled);
        button?.click();
        return !!button;
      }, w("Confirm: {label}").split("{")[0]);
    }
    await page.text(w("Maneuver: {name}").split("{")[0]);
    await look("sr4-skills");
  };
  const tourAi = async (w, n, look) => {
    await create("SR5", w);
    await page.select(n("metatypes/metatypes", "A.I."));
    await first(w("critters"));
    await look("new-critter");
    await page.click(w("Start Building"));
    await page.click(w("Attributes"));
    await page.text(w("the most Edge it can have"));
    await look("ai-attributes");
    await page.click(w("Qualities"));
    await page.text(w("A.I. Programs"));
    await look("ai-programs");
  };
  const tourLife = async (w, n, look) => {
    await create("SR5", w);
    await page.select(n("settings/settings", "Life Modules"));
    await page.click(w("Start Building"));
    await page.select(n("lifemodules/modules", "United Canadian American States"));
    await page.select(n(["lifemodules/versions"], "General UCAS"));
    await page.text(w("Gives: {what}").split("{")[0]);
    await look("life");
  };
  const tours = { SR5: tourSR5, SR4: tourSR4, "A.I. and critters": tourAi, "life modules": tourLife };

  return Object.fromEntries(
    Object.entries(tours).flatMap(([name, tour]) => [
      [`${name}: shared screens can be translated`, async () => {
        await home("x-marked");
        await tour(words.en, (_, x) => x, (where) => expectMarked(`on ${where}`, OWN));
      }],
      [`${name}: shared screens fit in German`, async () => {
        await home("de");
        const edition = name === "SR4" ? "SR4" : "SR5";
        const names = await page.evaluate((edition) =>
          window.__TAURI_INTERNALS__.invoke("list_names", { edition, language: "de" }), edition);
        const shown = (kinds, x) => [kinds].flat().map((kind) => names[kind]?.[x]).find(Boolean) ?? x;
        await tour(words.de, shown, pictures);
      }],
    ]),
  );
};
