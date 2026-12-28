import { mkdirSync, symlinkSync } from "node:fs";
import { join, resolve } from "node:path";
import { DatabaseSync } from "node:sqlite";

const MARK = "Honkmarked chrome, invented for this test.";
const DECK = "Erika MCD-1";

export default ({ page, shot, newCampaign, temp, gameData }) => {
  /** The same game data at another place, with these texts beside it or without any. */
  const beside = async (folder, texts) => {
    const at = join(temp, folder);
    mkdirSync(join(at, "vendor/book-text"), { recursive: true });
    const file = join(at, "game_data.db");
    symlinkSync(resolve(gameData), file);
    if (texts) {
      const db = new DatabaseSync(join(at, "vendor/book-text/texts.db"));
      db.exec("CREATE TABLE texts (edition text, kind text, id text, heading text, exact integer, source text, page text, text text)");
      db.exec("CREATE TABLE no_pdf (edition, source)");
      const add = db.prepare("INSERT INTO texts VALUES (?, ?, ?, ?, ?, ?, ?, ?)");
      for (const t of texts) add.run(...t);
      db.close();
    }
    // From here on until the end of the scenario, see run.mjs.
    await page.evaluate(async (path) => {
      sessionStorage.gameData = path;
      await window.__TAURI_INTERNALS__.invoke("load_game_data", { path });
    }, file);
  };
  const ask = (cmd, args) => page.evaluate((cmd, args) => window.__TAURI_INTERNALS__.invoke(cmd, args), cmd, args);
  const gone = () => page.until("the dialog to close", () => !document.querySelector('[role="dialog"]'));

  return {
    async "SR5 book texts: read while building and playing, and kept out of the sheet"() {
      await newCampaign("SR5");
      const { id, source } = (await ask("list_items", { edition: "SR5", kind: "gear/gears" })).find((i) => i.name === DECK);
      await beside("with-texts", [["SR5", "gear/gears", id, "HONKDECKS", 0, source, "999", `${MARK}\nA second paragraph.`]]);
      await page.click("Start Building");
      await page.click("275,000¥");
      await page.click("Gear");
      await page.click("Gear", 1);
      await page.select(DECK);
      await page.text("Cost: 49,500¥");
      await page.click(`What the book says about ${DECK}`);
      await page.text(MARK);
      await page.text("text on p. 999");
      await page.text("From the text under “HONKDECKS”, which it belongs to.");
      await shot("book-text");
      await page.click("Close");
      await gone();
      await page.click("Add");
      await page.click("Drugs");
      await page.select("Jazz");
      await page.text("Cost: 75¥");
      await page.click("What the book says about Jazz");
      await page.text("The book has no text of its own about it, or it wasn't found.");
      await page.click("Close");
      await gone();
      await page.click("Add");
      await page.click("Save Character");
      await page.click("// Character Sheet");
      await page.text(DECK);
      await shot("book-text-sheet");
      await page.click(`What the book says about ${DECK}`);
      await page.text(MARK);
      // While it is on the screen: neither what is kept of the character nor its sheet has it.
      const kept = await page.evaluate(() => JSON.stringify({ ...localStorage }));
      const [campaign] = await ask("get_recent_campaigns", {});
      const listed = await ask("list_characters", { campaignId: (await ask("open_campaign", { path: campaign.path })).id });
      const character = await ask("get_character", { id: listed[0].id });
      const sheet = await ask("preview_sheet", { wanted: { characters: [listed[0].id] } });
      for (const [what, content] of Object.entries({ kept, character: JSON.stringify(character), sheet: JSON.stringify(sheet) }))
        if (content.includes("Honkmarked")) throw new Error(`The text is in ${what}`);
      if (!JSON.stringify(character).includes(DECK)) throw new Error("The character has no deck");
      await page.click("Close");
      await gone();
      await page.click("⚔ Play");
      await page.click("What the book says about Jazz");
      await page.text("The book has no text of its own about it, or it wasn't found.");
      await shot("book-text-play");
      await page.click("Close");
    },

    async "SR5 book texts: also where no character is open"() {
      await newCampaign("SR5");
      await page.select("Elf");
      await page.click("What the book says about Elf");
      await page.until("its page", () => /, p\. \d+/.test(document.querySelector('[role="dialog"]').innerText));
      await page.click("Close");
      await gone();
    },

    async "SR4 book texts: without any there are the book and the page"() {
      await newCampaign("SR4");
      await beside("without-texts", null);
      await page.click("Start Building");
      await page.click("Gear");
      await page.select("Ares Predator IV");
      await page.click("What the book says about Ares Predator IV");
      await page.text("No texts were read from your own books yet.");
      await page.until("book and page", () => /, p\. \d+/.test(document.querySelector('[role="dialog"]').innerText));
      await page.click("Close");
      await gone();
    },
  };
};
