// Characters come from the reader's own copy of Chummer, so they are picked by position.
import { mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../../../../", import.meta.url));

function files(folder, ending) {
  const all = readdirSync(join(root, folder), { recursive: true });
  return all.filter((f) => f.endsWith(ending)).sort().map((f) => join(root, folder, f));
}

/** Answers the next windows that ask for a file with this path. */
export const choose = (page, path) =>
  page.evaluate((p) => {
    const tauri = window.__TAURI_INTERNALS__;
    tauri.asked ??= tauri.invoke;
    tauri.invoke = async (cmd, args) => (cmd.startsWith("plugin:dialog|") ? p : tauri.asked(cmd, args));
  }, path);

/** Waits until all pages are drawn, and the first isn't `old`. Returns their number. Marked texts
 *  take longer, as the marks come from other fonts. */
export async function drawn(page, old = "") {
  const patience = page.patience;
  page.patience = 30;
  const pages = await page.until("the pages", (o) => {
    const all = [...document.querySelectorAll('img[alt^="Page "]')];
    const ready = all.length > 0 && all.every((i) => i.complete && i.naturalWidth > 0);
    return document.querySelector('main[aria-busy="false"]') && ready && all[0].src !== o && all.length;
  }, old);
  page.patience = patience;
  return pages;
}

/** Does something that changes the pages. */
async function change(page, action) {
  const old = await page.evaluate(() => document.querySelector('img[alt="Page 1"]').src);
  await action();
  return drawn(page, old);
}

const tick = (page, label) =>
  page.until(`checkbox "${label}"`, (l) => {
    const found = [...document.querySelectorAll("aside label")].find((e) => e.innerText.trim() === l);
    found?.querySelector("input").click();
    return !!found;
  }, label);

const write = (page, label, text) =>
  page.until(`"${label}"`, (l, t) => {
    const field = document.querySelector(`[aria-label="${l}"]`);
    if (!field) return false;
    Object.getOwnPropertyDescriptor(Object.getPrototypeOf(field), "value").set.call(field, t);
    field.dispatchEvent(new Event("input", { bubbles: true }));
    return true;
  }, label, text);

export default ({ page, shot, newCampaign }) => {
  const temp = mkdtempSync(join(tmpdir(), "personafix-sheets-"));
  const saved = async (button, name) => {
    await choose(page, join(temp, name));
    await page.click(button);
    await page.text("Saved to");
    return readFileSync(join(temp, name));
  };
  const check = (ok, what) => {
    if (!ok) throw new Error(what);
  };

  return {
    async "Sheets of several characters are shown and saved as PDF, HTML and text"() {
      await newCampaign("SR4");
      const all = files("vendor/ChummerGenSR4/bin/saves", ".chum");
      for (const file of [all[5], all[60]]) {
        const before = await page.evaluate(() => document.querySelectorAll(".truncate.block").length);
        await choose(page, file);
        await page.click("Import Chummer…");
        await page.click("Import with the rulebook's rules");
        await page.until("the character", (n) => document.querySelectorAll(".truncate.block").length > n, before);
      }
      await page.click("Open");
      const table = join(temp, "tabletop.xml");
      writeFileSync(table, "");
      await choose(page, table);
      await page.click("↓ Tabletop");
      await page.text("sr4-chummer-import");
      const xml = readFileSync(table).toString();
      check(/<base>[1-9]\d*<\/base>[^]{0,99}<name>BOD<\/name>/.test(xml) && xml.includes("<skill>"), "attributes and skills for the tabletop");
      await shot("sheets-tabletop-sr4");
      await page.click("← Characters");

      await page.click("Sheets…");
      const count = await drawn(page);
      check(count >= 2, "each character has a page of its own");
      await shot("sheets-two");

      check((await saved("Save as PDF", "two.pdf")).subarray(0, 4).toString() === "%PDF", "a PDF");
      await shot("sheets-saved");
      const html = (await saved("Save as HTML", "two.html")).toString();
      check(html.startsWith("<!DOCTYPE html>") && html.split("<article>").length === 3, "two characters in the HTML");
      check((await saved("Save as Text", "two.txt")).toString().includes("ATTRIBUTES"), "a text");

      check((await change(page, () => page.select("Condition monitors"))) === 2, "a page for each");
      await change(page, () => page.select("Short sheet"));
      await change(page, () => tick(page, "Attributes"));
      // Which one is chosen at first depends on the computer's language.
      const other = await page.evaluate(() =>
        document.querySelector('select[aria-label="Paper"]').value === "a4" ? "Letter" : "A4");
      await change(page, () => page.select(other));
      await shot("sheets-short");
      const text = (await saved("Save as Text", "short.txt")).toString();
      check(!text.includes("ATTRIBUTES") && text.includes("SKILLS"), "without the attributes");

      // The player's own sheets, one of them with a mistake.
      writeFileSync(join(temp, "bad.sheet"), "name: Bad\n\n@section wepons\n");
      await page.until("own sheets", () => (document.querySelector("aside details").open = true));
      await choose(page, temp);
      await page.click("Choose folder…");
      await page.text('there is no part called "wepons"');
      await page.click("Add the example");
      await page.until("the example", () => [...document.querySelectorAll("option")].some((o) => o.text === "Own: Example"));
      await change(page, () => page.select("Own: Example"));
      await shot("sheets-own");
      check((await saved("Save as Text", "own.txt")).toString().includes("SKILLS"), "the own sheet as text");
      await page.click("Forget");
      await page.click("← Back");
      await page.text("New Character");
    },

    async "A character's description and picture are kept, printed and exported"() {
      await newCampaign("SR5");
      await choose(page, files("vendor/chummer5a/Chummer.Tests/TestFiles", ".chum5")[0]);
      await page.click("Import Chummer…");
      await page.click("Import with the rulebook's rules");
      await page.click("Open");
      await page.click("// Description and Pictures");
      await page.click("Add a picture…");
      // It was given a character file.
      await page.text("neither PNG nor JPEG");
      await choose(page, join(root, "apps/desktop/public/icon.png"));
      const pictures = () => document.querySelectorAll("figure img").length;
      const before = await page.evaluate(pictures);
      await page.click("Add a picture…");
      await page.until("the picture", (n) => document.querySelectorAll("figure img").length > n, before);
      await write(page, "Alias", "Paper Tiger");
      await page.click("Save Description");
      await page.until("it is saved", () => [...document.querySelectorAll("button")].some((b) => b.innerText === "Save Description" && b.disabled));
      await shot("sheets-details");
      await page.click("// Notes on Qualities and Magic");
      const called = await page.until("something to write about", () => {
        const button = document.querySelector('button[aria-label^="Write about "]');
        button?.click();
        return button?.ariaLabel.replace("Write about ", "");
      });
      await write(page, `Notes on ${called}`, "Learned it the hard way");
      await page.until("saving the note", () => {
        const save = [...document.querySelectorAll("li button")].find((b) => b.innerText === "Save");
        save?.click();
        return !!save;
      });
      await page.until("the note is there", () => [...document.querySelectorAll("li p")].some((p) => p.innerText === "Learned it the hard way"));
      await shot("sheets-thing-notes");

      const out = join(temp, "again.chum5");
      writeFileSync(out, "");
      await choose(page, out);
      await page.click("↓ Chummer");
      const file = () => readFileSync(out).toString();
      for (let i = 0; i < 100 && !file().includes("</character>"); i++) await new Promise((r) => setTimeout(r, 50));
      check(file().includes("<alias>Paper Tiger</alias>") && /<mugshot>\w{50}/.test(file()), "alias and picture in the file");
      check(file().includes("Learned it the hard way"), "the note on a thing in the file");

      const table = join(temp, "tabletop.json");
      writeFileSync(table, "");
      await choose(page, table);
      await page.click("↓ Tabletop");
      await page.text("Compare the dice pools once");
      const { character } = JSON.parse(readFileSync(table).toString()).characters;
      check(character.alias === "Paper Tiger" && character.mainmugshotbase64?.length > 50, "alias and picture for the tabletop");
      check(character.skills.skill.some((s) => Number(s.total) > 0), "dice pools for the tabletop");
      await shot("sheets-tabletop");

      await page.click("⎙ Sheets");
      await drawn(page);
      await shot("sheets-sr5");
      await change(page, () => page.select("Dossier without numbers"));
      await shot("sheets-dossier");
      check((await saved("Save as HTML", "dossier.html")).toString().includes("Paper Tiger"), "the alias on the sheet");
      rmSync(temp, { recursive: true });
    },
  };
};
