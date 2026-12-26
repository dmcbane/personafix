// Compares the languages' files with the texts in the code. docs/translations.md
//   node tools/i18n/check.mjs                      what is wrong, and how far each language is
//   node tools/i18n/check.mjs --missing de [path]  the texts still to be translated, as JSON
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { collect, counted, frontend, placesIn } from "./collect.mjs";

const forms = (language) => new Intl.PluralRules(language).resolvedOptions().pluralCategories;

/** What is wrong with a language: `areas` are its files by name. */
export function check(language, areas, keys) {
  const problems = [];
  const known = new Map();
  for (const [area, words] of Object.entries(areas))
    for (const [key, value] of Object.entries(words)) {
      const wrong = (text) => problems.push(`${language}/${area}: ${text}: "${key}"`);
      const same = JSON.stringify(value);
      if (known.has(key) && known.get(key) !== same) wrong("another file has another translation");
      known.set(key, same);
      if (!keys.has(key)) wrong("no code uses this");
      if (typeof value === "object" !== counted.has(key)) {
        wrong(counted.has(key) ? "needs a text for each form" : "needs one text");
        continue;
      }
      const texts = typeof value === "object" ? Object.values(value) : [value];
      if (texts.some((t) => typeof t !== "string" || t.trim() === "")) wrong("has no text");
      else if (typeof value === "object") {
        const wanted = forms(language);
        if (Object.keys(value).sort().join() !== [...wanted].sort().join()) wrong(`needs the forms ${wanted.join(", ")}`);
        const places = placesIn(key.replace("{n}", "")).filter((p) => p !== "n");
        for (const text of texts)
          if (placesIn(text).filter((p) => p !== "n").join() !== places.join()) wrong("has other {places}");
      } else if (placesIn(value).join() !== placesIn(key).join()) wrong("has other {places}");
    }
  return { problems, missing: [...keys.keys()].filter((key) => !known.has(key)) };
}

export function read(language) {
  const folder = join(frontend, "lang", language);
  if (!existsSync(folder)) return {};
  const names = readdirSync(folder);
  return Object.fromEntries(names.map((name) => [name, JSON.parse(readFileSync(join(folder, name), "utf8"))]));
}

/** "apps/desktop/src/components/house" */
const folderOf = (use) => use.slice(0, use.lastIndexOf("/"));

function main([mode, language, ...paths]) {
  const { keys, problems, untranslated } = collect();
  const all = JSON.parse(readFileSync(join(frontend, "lang/languages.json"), "utf8"));
  if (mode === "--missing") {
    const { missing } = check(language, read(language), keys);
    const wanted = (key) => paths.length === 0 || keys.get(key).some((use) => paths.some((p) => use.startsWith(p)));
    const empty = (key) => (counted.has(key) ? Object.fromEntries(forms(language).map((f) => [f, ""])) : "");
    console.log(JSON.stringify(Object.fromEntries(missing.filter(wanted).map((key) => [key, empty(key)])), null, 2));
    return;
  }
  console.log(`${keys.size} texts can be translated. ${untranslated} places in Rust still give English sentences.`);
  for (const { code, complete } of all) {
    const found = check(code, read(code), keys);
    problems.push(...found.problems);
    const done = keys.size - found.missing.length;
    console.log(`  ${code}: ${done} of ${keys.size} (${Math.floor((done / keys.size) * 100)} %)`);
    if (complete && found.missing.length > 0) problems.push(`${code} is called complete, but ${found.missing.length} texts are missing`);
    if (done === 0) continue;
    const folders = {};
    for (const key of found.missing) folders[folderOf(keys.get(key)[0])] = (folders[folderOf(keys.get(key)[0])] ?? 0) + 1;
    for (const [folder, n] of Object.entries(folders).sort()) console.log(`    ${n} missing for ${folder}`);
  }
  const listed = all.map((l) => l.code);
  for (const f of readdirSync(join(frontend, "lang"), { withFileTypes: true }))
    if (f.isDirectory() && !listed.includes(f.name)) problems.push(`lang/${f.name} isn't in languages.json`);
  for (const problem of problems) console.error(problem);
  if (problems.length > 0) process.exitCode = 1;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) main(process.argv.slice(2));
