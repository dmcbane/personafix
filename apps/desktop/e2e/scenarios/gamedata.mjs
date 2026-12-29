import { copyFileSync, renameSync, writeFileSync } from "node:fs";
import { join } from "node:path";

export default ({ page, shot, newCampaign, temp, gameData }) => ({
  async "Game data: the file chosen is found again after a restart, and can be changed"() {
    await newCampaign("SR5");
    // Nothing in between answers for the app from here on, see run.mjs.
    await page.evaluate(() => { sessionStorage.gameData = "find"; });
    const choose = async (path) => {
      await page.evaluate((path) => {
        const tauri = window.__TAURI_INTERNALS__;
        tauri.asked ??= tauri.invoke;
        tauri.invoke = async (cmd, args) => (cmd.startsWith("plugin:dialog|") ? path : tauri.asked(cmd, args));
      }, path);
      await page.click("Use another file…");
    };
    const [first, second, bad] = ["first.db", "second.db", "bad.db"].map((name) => join(temp, name));
    copyFileSync(gameData, first);
    copyFileSync(gameData, second);
    writeFileSync(bad, "Not game data");

    for (const file of [first, second]) {
      await choose(file);
      await page.text(`Loaded game data from ${file}`);
      await page.select("Elf");
      await newCampaign("SR5");
      await page.text(`Loaded game data from ${file}`);
    }
    // One that doesn't load changes nothing, and it says why.
    await choose(bad);
    await page.text(`Failed to open ${bad}`);
    await page.text(`Loaded game data from ${second}`);
    await page.select("Elf");
    await shot("game-data-file");
    await newCampaign("SR5");
    await page.text(`Loaded game data from ${second}`);
    // While it is gone, the one in the source folder does.
    renameSync(second, `${second}.away`);
    await newCampaign("SR5");
    if (await page.evaluate((file) => document.body.innerText.includes(file), second)) throw new Error("It is still in use");
    await page.click("Start Building");
    await page.text("Save Character");
  },
});
