// Magic and resonance in other languages: all of it can be translated, and nothing is cut off in
// German. The same tour runs in both, so the bonuses, conditions and numbers are looked at too.
import { inPictures } from "../pictures.mjs";
import { inWords, words } from "../words.mjs";

// Places in the books, names that players gave.
// "[paragon]" tells where a problem is.
const OWN = ["Street Samurai", /^\(?[A-Z0-9]{2,5}( \d+)?\)?$/, /^SR[45]\b/, "personafix", /\.srx?$/, /game_data\.db/, /personafix\//];

export default ({ page, shot, home }) => {
  const { create, expectMarked } = inWords(page);
  const pictures = inPictures(page, shot);

  /** Chooses the first of a list, so that no entry of the books is named here. */
  const first = (label) =>
    page.until(`something in "${label}"`, (label) => {
      const select = [...document.querySelectorAll("select")].find((s) => s.ariaLabel?.startsWith(label));
      const found = [...(select?.options ?? [])].find((o) => o.value && !o.disabled);
      if (!found) return false;
      Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(select, found.value);
      select.dispatchEvent(new Event("change", { bubbles: true }));
      return true;
    }, label);

  const start = async (edition, w, n, quality) => {
    if (edition === "SR5") {
      await page.evaluate(() => window.__TAURI_INTERNALS__.invoke("save_rule_set", {
        set: { name: "Ours", edition: "SR5", house: { name: "Ours", books: null, rules: { initiation_at_creation: 1 }, data: [] } },
      }));
    }
    await create(edition, w);
    if (edition === "SR5") await page.select("Ours");
    await page.select(n("settings/settings", edition === "SR5" ? "Point Buy" : "Karma"));
    await page.click(w("Start Building"));
    await page.click(w("Qualities"));
    for (const one of quality) {
      await page.select(`+ ${n("qualities/qualities", one)}`);
      await page.click(w("Add"));
    }
    await page.click(w("Attributes"));
    for (let i = 0; i < 3; i++) await page.click("+", 9);
  };
  /** Opens a part of a saved character. */
  const open = (...titles) =>
    page.until(`the part "${titles[0]}"`, (titles) => {
      const found = [...document.querySelectorAll("button")].find((b) => titles.some((t) => b.innerText.startsWith(`// ${t}`)));
      found?.click();
      return !!found;
    }, titles);
  /** What mentors and paragons say is only there in English. */
  const says = () => page.evaluate(() =>
    [...document.querySelectorAll("section")]
      .filter((s) => ["Mentor Spirit", "Paragon"].includes(s.querySelector("h3")?.innerText))
      .flatMap((s) => [...s.querySelectorAll("p")].map((p) => p.innerText)));
  const marked = async (where) => expectMarked(`on ${where}`, [...OWN, ...(await says())]);
  /** `w` gives the words of the language, `n` the names of its game data. */
  const mage = (edition) => async (w, n, look) => {
    await start(edition, w, n, ["Mystic Adept", "Mentor Spirit"]);
    await page.click(w("Skills"));
    for (const skill of ["Spellcasting", "Summoning"]) {
      await page.select(n("skills/skills", skill));
      await page.click(w("Add"));
    }
    await page.click(w("Magic"));
    await page.text(w("Adept Powers"));
    await look(`${edition}-mage-empty`);
    await page.select(n("traditions/traditions", "Hermetic"));
    await page.click(w("Follow tradition"));
    await page.select(n("mentors/mentors", edition === "SR5" ? "Bear" : "Cat"));
    await first(w("Bonus {n}").split("{")[0]);
    await look(`${edition}-mage-mentor`);
    await page.click(w("Follow mentor spirit"));
    for (const spell of ["Fireball", "Invisibility"]) {
      await page.select(n("spells/spells", spell));
      await page.click(w("Learn spell"));
      await page.text(n("spells/spells", spell));
    }
    await page.select(n("powers/powers", "Combat Sense"));
    await page.click(w("Add power"));
    await page.select(n(["traditions/spirits", "critters/metatypes"], "Spirit of Fire"));
    await page.click(w("Add spirit"));
    await page.click(w("Join a magical group"));
    await page.click(w("Initiate to grade {grade} ({total} karma)").split("{")[0]);
    await page.text(w("Belongs to a magical group."));
    await look(`${edition}-mage`);
    await page.click(w("Save Character"));
    await open("Magic", w("Magic"));
    await page.text(w("Adept Powers"));
    await page.text(w("services"));
    await page.click(`// ${w("Notes on Qualities and Magic")}`);
    await page.text(n("spells/spells", "Fireball"));
    if (w === words.de) await look(`${edition}-mage-saved`);
    await page.click("⚔");
    await page.click(w("Keep up {name}").replace("{name}", n("spells/spells", "Invisibility")));
    await page.text(w("Kept up"));
    if (w === words.de) await look(`${edition}-mage-table`);
  };
  const technomancer = (edition) => async (w, n, look) => {
    await start(edition, w, n, ["Technomancer", "Paragon"]);
    await page.click(w("Skills"));
    for (const skill of ["Software", "Compiling"]) {
      await page.select(n("skills/skills", skill));
      await page.click(w("Add"));
    }
    await page.click(w("Magic"));
    await page.text(w("Paragon"));
    await first(w("streams"));
    await page.click(w("Follow stream"));
    await page.select(n("paragons/mentors", edition === "SR5" ? "Architect (The Builder)" : "Alias"));
    if (edition === "SR4") await first(w("Bonus {n}").split("{")[0]);
    await page.click(w("Follow paragon"));
    await page.select(edition === "SR5" ? n("complexforms/complexforms", "Cleaner") : n("programs/programs", "Analyze"));
    await page.click(w("Learn complex form"));
    await page.text(edition === "SR5" ? w("{n} of {most} known").replace("{n}", 1).split(/ ?\{\w+\}/).sort((a, b) => b.length - a.length)[0] : w("rating {n}").replace("{n}", 1));
    await first(w("Kind of sprite"));
    await page.click(w("Add sprite"));
    // Not the first one: that needs another, which the app only knows a moment later.
    if (edition === "SR4") await page.select(n("echoes/echoes", "Amplification"));
    else await first(w("echoes"));
    await page.click(w("Submerge to grade {grade} and learn {name} ({total} karma)").split("{")[0]);
    await page.text(w("Submersion"));
    await look(`${edition}-technomancer`);
    await page.click(w("Save Character"));
    await open("Resonance", w("Resonance"));
    await page.text(w("Living Persona"));
    if (w === words.de) await look(`${edition}-technomancer-saved`);
    await page.click("⚔");
    await page.text(w("Resist fading"));
    if (w === words.de) await look(`${edition}-technomancer-table`);
  };
  const tours = { "SR5 mage": mage("SR5"), "SR4 mage": mage("SR4"), "SR5 technomancer": technomancer("SR5"), "SR4 technomancer": technomancer("SR4") };

  return Object.fromEntries(
    Object.entries(tours).flatMap(([name, tour]) => [
      [`${name}: magic can be translated`, async () => {
        await home("x-marked");
        await tour(words.en, (_, x) => x, marked);
      }],
      [`${name}: magic fits in German`, async () => {
        await home("de");
        const names = await page.evaluate((edition) =>
          window.__TAURI_INTERNALS__.invoke("list_names", { edition, language: "de" }), name.slice(0, 3));
        await tour(words.de, (kinds, x) => [kinds].flat().map((kind) => names[kind]?.[x]).find(Boolean) ?? x, pictures);
      }],
    ]),
  );
};
