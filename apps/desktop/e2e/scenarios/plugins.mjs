// The plugins with modules are made by src-tauri/tests/e2e.rs; the one without is a sample.
import { readdirSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { drawn } from "./sheets.mjs";

const root = fileURLToPath(new URL("../../../../", import.meta.url));
const saves = join(root, "vendor/chummer5a/Chummer.Tests/TestFiles");

const toggle = (page, label) =>
  page.until(`"${label}"`, (l) => {
    const box = document.querySelector(`[aria-label="${l}"]`);
    if (!box || box.disabled) return false;
    box.click();
    return true;
  }, label);

const has = (page, what, on) =>
  page.until(`${what}${on ? "" : " to go"}`, (w, on) => document.body.innerText.includes(w) === on, what, on);

const karma = (page) =>
  page.evaluate(() => /Karma left: (-?\d+) → (-?\d+)/.exec(document.body.innerText)?.slice(1).map(Number));

export default ({ page, shot, newCampaign, temp }) => {
  const install = async (path, name) => {
    await page.fill("Path of a folder or zip file", path);
    await page.click("Look at it");
    await page.click("Install");
    await page.text(`${name} is installed.`);
  };
  const check = (ok, what) => {
    if (!ok) throw new Error(what);
  };

  return {
    async "Plugins are looked at, switched on, and change nothing by themselves"() {
      await newCampaign("SR5");
      // Other scenarios leave theirs.
      await page.evaluate(async () => {
        const { invoke } = window.__TAURI_INTERNALS__;
        for (const { id } of await invoke("list_plugins")) await invoke("remove_plugin", { id });
      });
      await page.click("Plugins…");
      await page.text("No plugins are installed.");
      await page.fill("Path of a folder or zip file", join(root, "docs"));
      await page.click("Look at it");
      await page.text("There is no plugin.json in it");
      await page.fill("Path of a folder or zip file", join(temp, "plugins/log"));
      await page.click("Look at it");
      await page.text("Wants to propose changes to a character");
      await shot("plugins-offer");
      await page.click("Don't install");
      await install(join(temp, "plugins/log"), "Log");
      await install(join(temp, "plugins/broken"), "Broken");
      await install(join(root, "plugins/homemade"), "Homemade things");
      for (const name of ["Log", "Broken", "Homemade things"]) {
        await toggle(page, `Use ${name}`);
        await page.until(`${name} to be on`, (l) => document.querySelector(`[aria-label="${l}"]`)?.checked, `Use ${name}`);
      }
      await shot("plugins-list");
      await page.click("← Back");
      // Nothing is said about them before they are known.
      await page.evaluate(() => {
        const tauri = window.__TAURI_INTERNALS__;
        const asked = tauri.invoke;
        tauri.invoke = async (cmd, args) => {
          if (cmd === "list_plugins") {
            await new Promise((known) => { window.pluginsKnown = known; });
            tauri.invoke = asked;
          }
          return asked(cmd, args);
        };
      });
      await page.click("Plugins…");
      await page.until("the plugins to be asked for", () => !!window.pluginsKnown);
      check(!(await page.evaluate(() => document.body.innerText.includes("No plugins are installed."))), "no plugins, before they are known");
      await page.evaluate(() => window.pluginsKnown());
      await page.text("Homemade things");
      await page.click("← Back");

      const file = join(saves, readdirSync(saves).filter((f) => f.endsWith(".chum5")).sort()[0]);
      await page.evaluate((p) => {
        const tauri = window.__TAURI_INTERNALS__;
        const asked = tauri.invoke;
        tauri.invoke = async (cmd, args) => (cmd.startsWith("plugin:dialog|") ? p : asked(cmd, args));
      }, file);
      await page.click("Import Chummer…");
      await page.click("Import with the rulebook's rules");
      await page.click("Open");
      await page.text("Log: The log is empty");
      await page.text("Switched off, because its answer can't be read");
      // Texts stay texts.
      await page.text("<b>None</b> yet");

      const write = async () => {
        await page.click("Write it down");
        await page.text("Log wants to change the character:");
      };
      await write();
      await page.text("+777 karma");
      // At the app's price, whatever the plugin thinks.
      await page.text("Buy 1 × Flashlight, for 25 nuyen");
      await page.text("Damage: 0 physical, +1 stun");
      const [before, after] = await karma(page);
      check(after === before + 777, "the karma before and after");
      await page.evaluate(() => document.querySelector('[role="alertdialog"]').scrollIntoView({ block: "center" }));
      await shot("plugins-changes");
      await page.click("Change nothing");
      await has(page, "wants to change", false);
      await write();
      check((await karma(page))[0] === before, "nothing has changed yet");
      await page.click("Make these changes");
      await has(page, "wants to change", false);
      await page.text("Log: The log is empty");
      await write();
      check((await karma(page))[0] === after, "the karma has come");
      await page.click("Change nothing");
      await page.click("// Belongings");
      await page.text("Flashlight");

      await page.click("⎙ Sheets");
      await drawn(page);
      const old = await page.evaluate(() => document.querySelector('img[alt="Page 1"]').src);
      await page.select("Homemade things: At the table");
      await drawn(page, old);
      await shot("plugins-sheet");
      await page.click("← Back");

      // Without the plugin its data stays until the player deletes it.
      await page.click("← Characters");
      await page.click("Plugins…");
      await toggle(page, "Remove Log");
      await page.click("Remove it");
      await page.until("Log to go", () => !document.querySelector('[aria-label="Use Log"]'));
      await page.text("It was switched off, because its answer can't be read");
      await page.click("← Back");
      await page.click("Open");
      await page.text("has kept data about this character");
      await page.click("Delete its data");
      await has(page, "has kept data", false);
    },

    async "a plugin helps to make a character"() {
      await newCampaign("SR5");
      await page.click("Plugins…");
      await install(join(temp, "plugins/helper"), "Helper");
      await install(join(temp, "plugins/log"), "Log");
      for (const name of ["Helper", "Log"]) {
        await toggle(page, `Use ${name}`);
        await page.until(`${name} to be on`, (l) => document.querySelector(`[aria-label="${l}"]`)?.checked, `Use ${name}`);
      }
      await page.text("Also runs while a character is being made");
      await page.click("← Back");
      await page.click("Start Building");
      await page.text("Priority Selection");
      await page.click("Plugins");
      await page.text("Helper: Nothing to see by");
      check(!(await page.evaluate(() => document.body.innerText.includes("Plugin: Log"))), "the log only runs in play");
      const propose = async () => {
        await page.click("Help me");
        await page.text("Helper wants to change the character:");
      };
      await propose();
      await page.text("Buy 2 × Flashlight, for 50 nuyen");
      await page.text("Quality: Ambidextrous");
      await page.until("the budget", () => /¥: 0 → 50\/6,000/.test(document.body.innerText));
      await shot("plugins-draft");
      // Changed in between, so it is no longer what was looked at.
      await page.click("Attributes");
      await page.until("Body to go up", () => {
        const plus = [...document.querySelectorAll("button")].find((b) => b.innerText.trim() === "+" && !b.disabled);
        plus?.click();
        return !!plus;
      });
      await page.click("Plugins");
      await page.click("Make these changes");
      await page.text("That was proposed before something else changed");
      await propose();
      await page.click("Make these changes");
      await has(page, "wants to change", false);
      await page.click("Qualities");
      await page.text("Ambidextrous");
      await page.click("Gear");
      await page.text("Flashlight");
      await page.click("Save Character");
      await page.click("// Belongings");
      await page.text("Flashlight");
    },
  };
};
