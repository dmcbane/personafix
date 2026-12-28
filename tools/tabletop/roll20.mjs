// Runs the import of a Roll20 sheet on files of ours, outside of Roll20, and prints what the sheet
// would then hold. The sheets themselves aren't part of this repository:
// docs/parity/virtual-tabletops.md says where they are.
//
//   node tools/tabletop/roll20.mjs a5|c5 SHEET.html FILE.json...
//
// Prints {"FILE.json": {"values": {...}, "problems": [...]}}.
import { readFileSync } from "node:fs";
import vm from "node:vm";

const [, , sheet, page, ...files] = process.argv;

// How each sheet is told to import.
const STARTS = {
  a5: { event: "clicked:import", values: () => ({}) },
  c5: {
    event: "change:chummercheckbox",
    values: (text) => ({ chummertext: text, chummercheckbox: "on", experimental: "on" }),
  },
};

const html = readFileSync(page, "utf8");
const start = html.indexOf('<script type="text/worker">');
const code = html.slice(html.indexOf(">", start) + 1, html.indexOf("</script>", start));

/** What fields hold before anybody has typed anything, which Roll20 gives the sheet too. */
const PRESET = {};
for (const [tag] of html.slice(0, start).matchAll(/<(?:input|select|textarea)\b[^>]*>/g)) {
  const name = /\bname="attr_([^"]+)"/.exec(tag)?.[1];
  const value = /\bvalue="([^"]*)"/.exec(tag)?.[1];
  const choice = /type="(?:checkbox|radio)"/.test(tag) && !/\bchecked\b/.test(tag);
  if (name && value !== undefined && !choice && !(name in PRESET)) PRESET[name] = value;
}

/** The parts of Underscore that the sheets use while they import. Any other is an error. */
const underscore = new Proxy(
  {
    each: (list, f) => (Array.isArray(list) ? list.forEach(f) : Object.entries(list).forEach(([k, v]) => f(v, k))),
    map: (list, f) => (Array.isArray(list) ? list.map(f) : Object.entries(list).map(([k, v]) => f(v, k))),
    find: (list, f) => list.find(f),
    has: (o, k) => Object.hasOwn(o, k),
    contains: (list, x) => list.includes(x),
    difference: (a, b) => a.filter((x) => !b.includes(x)),
    uniq: (list) => [...new Set(list)],
    range: (n) => [...Array(n).keys()],
    reduce: (list, f, first) => list.reduce(f, first),
    defaults: (a, b) => ({ ...b, ...a }),
    bind: (f, to, ...args) => f.bind(to, ...args),
    now: () => 0,
    rest: (list, n = 1) => list.slice(n),
  },
  {
    get(all, name) {
      if (name in all) return all[name];
      throw new Error(`Underscore's ${String(name)} is missing in this script`);
    },
  },
);

async function run(text) {
  const { event, values: first } = STARTS[sheet];
  const values = first(text);
  const problems = [];
  const listeners = [];
  const problem = (...what) => problems.push(what.map((w) => w?.stack ?? String(w)).join(" "));
  let last = 0;
  const world = {
    on: (names, f) => names.split(/\s+/).forEach((name) => listeners.push([name, f])),
    getAttrs: (names, then) => then(Object.fromEntries(names.map((n) => [n, values[n] ?? PRESET[n]]))),
    setAttrs(what, options, then) {
      for (const [name, value] of Object.entries(what)) {
        // Roll20 has no such values: they show up as the word.
        if (value === undefined || Number.isNaN(value)) problem(`${name} is ${value}`);
        values[name] = value;
      }
      const done = typeof options === "function" ? options : then;
      done?.();
    },
    getSectionIDs: (_, then) => then([]),
    generateRowID: () => `-row${String(++last).padStart(4, "0")}`,
    removeRepeatingRow: () => {},
    getTranslationByKey: (key) => key,
    getTranslationLanguage: () => "en",
    getActiveCharacterId: () => "one",
    getCharmancerData: () => ({ importer: { values: { jsonData: text, builder: "Chummer" } } }),
    setCharmancerText: () => {},
    setCharmancerOptions: () => {},
    showChooseSheet: () => {},
    startRoll: async () => ({ rollId: "0", results: {} }),
    finishRoll: () => {},
    dispatchEvent: () => {},
    CustomEvent: class {},
    console: { log() {}, info() {}, warn() {}, table() {}, error: problem },
    setTimeout,
    clearTimeout,
    _: underscore,
  };
  world.self = world;
  const rejected = (e) => problem(e);
  process.on("unhandledRejection", rejected);
  try {
    vm.runInContext(code, vm.createContext(world), { filename: page });
    const mine = listeners.filter(([name]) => name === event);
    if (mine.length === 0) problem(`nothing listens to ${event}`);
    for (const [, f] of mine) await f({ newValue: "on" });
  } catch (e) {
    problem(e);
  }
  // What it leaves to promises.
  await new Promise((done) => setTimeout(done, 50));
  process.off("unhandledRejection", rejected);
  const report = sheet === "c5" ? String(values.chummertext) : "";
  if (/error/i.test(report)) problems.push(report);
  if (values.chummertext) delete values.chummertext;
  return { values, problems };
}

const out = {};
// The names of the skills that the sheet has lines for.
const lines = Object.entries(PRESET).filter(([name]) => /^skillname\d+$/.test(name));
for (const file of files) {
  out[file] = await run(readFileSync(file, "utf8"));
  if (lines.length) out[file].skills = Object.fromEntries(lines);
}
process.stdout.write(JSON.stringify(out));
