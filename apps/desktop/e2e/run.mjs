// End-to-end checks of the app. Started by src-tauri/tests/e2e.rs, which serves the app.
// $E2E_PUBLIC leaves out what needs data from the books, see books.mjs.
// Screenshots go to $E2E_SHOTS if set. $E2E_LANGUAGE=x-marked runs everything in the made-up language.
import { readdirSync } from "node:fs";
import { join } from "node:path";
import books from "./books.mjs";
import { launch } from "./browser.mjs";
import { watchMarks } from "./marks.mjs";
import { OTHER } from "./words.mjs";

const [own, gameData, temp] = process.argv.slice(2);
const { page, close } = await launch(join(temp, "chrome"));

// Tauri's own API, answered by the test's HTTP server instead of a window.
await page.send("Page.addScriptToEvaluateOnNewDocument", {
  source: `window.__TAURI_INTERNALS__ = {
    invoke: async (cmd, args = {}) => {
      if (args.language === "de") args = { ...args, language: ${JSON.stringify(OTHER)} };
      // "find": the app looks for the file itself, see gamedata.mjs.
      if (cmd === "load_game_data" && sessionStorage.gameData !== "find") args = { ...args, path: sessionStorage.gameData ?? ${JSON.stringify(gameData)} };
      const reply = await fetch("/invoke", { method: "POST", body: JSON.stringify({ cmd, args }) });
      // The bytes of a file, as in the app.
      if (reply.headers.get("Content-Type") === "application/octet-stream") return await reply.arrayBuffer();
      const value = await reply.json();
      if (!reply.ok) throw value;
      return value;
    },
  };`,
});

await page.send("Page.addScriptToEvaluateOnNewDocument", { source: watchMarks });

const shot = async (name) => {
  if (process.env.E2E_SHOTS) await page.screenshot(join(process.env.E2E_SHOTS, `${name}.png`));
};

const LANGUAGE = process.env.E2E_LANGUAGE ?? "en";

/** Opens the home screen in a language. `url`: of whose app. */
async function home(language, url = own) {
  if (language === "de") language = OTHER;
  await page.send("Page.navigate", { url });
  await page.until("the home screen", () => !!document.querySelector("h1"));
  const changed = await page.evaluate((language) => {
    const kept = JSON.parse(localStorage.getItem("personafix-settings") ?? '{"state":{},"version":0}');
    if ((kept.state.language ?? "en") === language) return false;
    localStorage.setItem("personafix-settings", JSON.stringify({ ...kept, state: { ...kept.state, language } }));
    window.beforeLanguage = true;
    return true;
  }, language);
  if (!changed) return;
  await page.send("Page.navigate", { url });
  await page.until("the home screen", () => !window.beforeLanguage && !!document.querySelector("h1"));
}

async function newCampaign(edition) {
  await home(LANGUAGE);
  await page.click(edition);
  await page.fill("Campaign name", `${edition} campaign`);
  await page.click("Create");
  await page.text("New Character");
  await page.text("Loaded game data");
  // The first build method of SR5 only has the core book.
  await page.select("The rulebook's own rules, with every book");
}

// One file per area. $E2E_ONLY runs just the files whose name contains it.
const folder = new URL("./scenarios/", import.meta.url);
const files = readdirSync(folder).filter((f) => f.includes(process.env.E2E_ONLY ?? "")).sort();
const steps = [];
for (const file of files) {
  const { default: scenarios } = await import(new URL(file, folder));
  steps.push(...Object.entries(scenarios({ page, shot, newCampaign, home, temp, gameData })));
}
if (steps.length === 0) throw new Error("No scenarios to run");
// A name that is gone would leave out nothing, or hide that its scenario now runs.
const gone = process.env.E2E_ONLY ? [] : books.filter((b) => !steps.some(([name]) => name === b));
if (gone.length > 0) throw new Error(`books.mjs names scenarios that don't exist: ${gone.join("; ")}`);

let failed = 0;
for (const [name, step] of steps) {
  if (process.env.E2E_PUBLIC && books.includes(name)) {
    console.log(`left out, as it needs the books: ${name}`);
    continue;
  }
  try {
    await step();
    if (page.errors.length) throw new Error(`Console errors:\n${page.errors.join("\n")}`);
    console.log(`ok   ${name}`);
  } catch (error) {
    failed++;
    // A command that refuses throws a text or an object, not an Error.
    console.log(`FAIL ${name}\n${error?.message ?? JSON.stringify(error)}`);
  }
  // What a scenario put in place of the game data, see booktexts.mjs.
  await page.evaluate(() => { if (location.protocol.startsWith("http")) delete sessionStorage.gameData; });
  page.errors.length = 0;
}
await close();
process.exit(failed ? 1 : 0);
