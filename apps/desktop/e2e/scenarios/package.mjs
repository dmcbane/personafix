import { copyFileSync } from "node:fs";
import { join } from "node:path";

export default ({ page, shot, newCampaign, home, temp, gameData }) => {
  const invoke = (cmd, args = {}) => page.evaluate((c, a) => window.__TAURI_INTERNALS__.invoke(c, a), cmd, args);
  /** The system's own windows can't be used here: they answer with this path. */
  const dialogs = (path) =>
    page.evaluate((path) => {
      const tauri = window.__TAURI_INTERNALS__;
      tauri.asked ??= tauri.invoke;
      tauri.invoke = async (cmd, args) => (cmd.startsWith("plugin:dialog|") ? path : tauri.asked(cmd, args));
    }, path);
  const lastCampaign = async () => (await invoke("get_recent_campaigns"))[0].path;
  const reopen = async (path) => {
    await home("en");
    await dialogs(path);
    await page.click("Open...");
    await page.text("New Character");
  };
  const gone = (text) => page.until(`"${text}" to go`, (t) => !document.body.innerText.includes(t), text);
  const tick = (label) =>
    page.until(`box "${label}"`, (l) => {
      const all = [...document.querySelectorAll("input[type=checkbox]")];
      const box = all.find((b) => b.getAttribute("aria-label") === l || b.closest("label")?.innerText.trim().startsWith(l));
      if (!box || box.disabled) return false;
      box.click();
      return true;
    }, label);
  const character = async (name) => {
    await page.fill("Character name", name);
    await page.click("Start Building");
    await page.click("Save Character");
    await page.text("⚔ Play");
    await page.click("← Characters");
    await page.text(name);
  };

  return {
    async "Package: each campaign keeps its own game data"() {
      const [first, second] = ["campaign-a.db", "campaign-b.db"].map((name) => join(temp, name));
      const paths = [];
      for (const file of [first, second]) {
        copyFileSync(gameData, file);
        await newCampaign("SR5");
        await page.evaluate(() => { sessionStorage.gameData = "find"; });
        await dialogs(file);
        await page.click("Use another file…");
        await page.text(`Loaded game data from ${file}`);
        paths.push(await lastCampaign());
      }
      for (const [path, file] of [[paths[0], first], [paths[1], second], [paths[0], first]]) {
        await reopen(path);
        await page.text(`Loaded game data from ${file}`);
      }
    },

    async "Package: a player begins like the game master, who keeps a secret"() {
      await newCampaign("SR5");
      const master = await lastCampaign();
      await page.click("New rules…");
      await page.fill("Name of these rules", "Rainy");
      await page.click("Core book only");
      await page.click("Save rules");
      await page.text("Edit rules…");
      await page.select("Street Level");
      await page.click("Use for this campaign");
      await character("Known One");
      await character("Hidden One");
      await tick("Hidden One is for the game master only");
      await page.text("// Game master only");
      await shot("package-campaign");

      await page.click("Make a player package…");
      await page.text("Your characters, opponents, fights and notes are never in it.");
      await tick("Game data too");
      await shot("package-make");
      const file = join(temp, "rainy.personafix");
      await dialogs(file);
      await page.click("Save it…");
      await page.text(`Saved to ${file}`);

      // The mark and the build method are still there afterwards.
      await reopen(master);
      await page.text("// Game master only");
      await page.click("Sheets…");
      await page.text("Hidden One (Game master only)");
      const printed = await page.evaluate(() =>
        [...document.querySelectorAll("label")].filter((l) => l.querySelector("input:checked")).map((l) => l.innerText.trim()));
      if (!printed.includes("Known One") || printed.some((l) => l.startsWith("Hidden One"))) throw new Error(`On paper: ${printed}`);

      await home("en");
      await page.evaluate(() => { sessionStorage.gameData = "find"; });
      await dialogs(file);
      await page.click("Open a player package…");
      await page.text("Rainy");
      await page.text("Street Level");
      await shot("package-open");
      await page.click("Make my campaign");
      await page.text("New Character");
      await page.until("the game data of the package", () => /Loaded game data from \S+\/game_data\/[0-9a-f]{32}\.db/.test(document.body.innerText));
      await page.until("the rules and the build method", () => {
        const chosen = [...document.querySelectorAll("select")].map((s) => s.selectedOptions[0]?.text ?? "");
        return ["Rainy", "Street Level"].every((name) => chosen.some((c) => c.startsWith(name)));
      });
      if ((await lastCampaign()) === master) throw new Error("It is the game master's own campaign");
      await gone("Hidden One");
      await gone("Known One");
      await shot("package-player");
    },

    async "Package: another file is refused"() {
      await home("en");
      await dialogs(gameData);
      await page.click("Open a player package…");
      await page.text("This isn't a player package of this app");
    },
  };
};
