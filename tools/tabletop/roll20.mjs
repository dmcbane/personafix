// Runs the import of a Roll20 sheet on files of ours, outside of Roll20, and prints what the sheet
// would then hold. The sheets themselves aren't part of this repository:
// docs/parity/virtual-tabletops.md says where they are.
//
//   node tools/tabletop/roll20.mjs a5|c5|a6|b6 SHEET.html FILE.json...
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

STARTS.a6 = { event: "clicked:import", values: (text) => ({ import_data: text }) };
STARTS.b6 = { event: "clicked:jsonimport", values: (text) => ({ json: text }) };

// The two for SR6 work out some of what they were given once more.
const LISTENS = ["a6", "b6"].includes(sheet);

// A sheet looks for the rating of a device under a name that it doesn't use, whatever the file has.
const OWN_FAULT = /^repeating_devices_-row\d+_condition_monitor(_max)?$/;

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
  // The sheets for SR6 count on an empty text for a field of theirs that nobody has filled.
  else if (name && LISTENS && /^<select|type="text"/.test(tag)) PRESET[name] ??= "";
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
  // Attributes are found whatever their case.
  const spelled = new Map();
  // Sections of the row that a listener was called for: names without a row mean that one.
  let here = {};
  const ROW = /^(repeating_[^_]+)_(-[^_]+)_(.+)$/i;
  const full = (name) => {
    const [, section, field] = /^(repeating_[^_]+)_(?!-)(.+)$/i.exec(name) ?? [];
    const row = here[section?.toLowerCase()];
    return row ? `${section}_${row}_${field}` : name;
  };
  const get = (name) => {
    const wanted = full(name);
    const field = ROW.exec(wanted)?.[3];
    return values[spelled.get(wanted.toLowerCase()) ?? wanted] ?? PRESET[field ?? wanted];
  };
  const rows = (section) => {
    const start = `repeating_${section.replace(/^repeating_/, "")}_`.toLowerCase();
    const own = Object.keys(values).filter((k) => k.toLowerCase().startsWith(start));
    return [...new Set(own.map((k) => ROW.exec(k)?.[2]).filter(Boolean))];
  };
  let depth = 0;
  /** Tells the sheet that a field has another value, as Roll20 does. */
  const changed = (name, newValue, previousValue) => {
    if (depth > 20) return problem(`${name} never comes to rest`);
    const [, section, row, field] = ROW.exec(name) ?? [];
    const heard = section ? [`change:${section}`, `change:${section}:${field}`] : [`change:${name}`];
    const names = heard.map((h) => h.toLowerCase());
    const before = here;
    const info = { sourceAttribute: name.toLowerCase(), sourceType: "sheetworker", newValue, previousValue };
    info.triggerName = section ? `${section}_${row}` : name;
    for (const [event, f] of listeners.filter(([event]) => names.includes(event.toLowerCase()))) {
      here = section ? { [section.toLowerCase()]: row } : {};
      if (event.split(":").length > 2) info.triggerName = `${section}_${row}_${field}`;
      depth++;
      try {
        f({ ...info });
      } catch (e) {
        problem(event, e);
      }
      depth--;
    }
    here = before;
  };
  const problem = (...what) => problems.push(what.map((w) => w?.stack ?? String(w)).join(" "));
  let last = 0;
  const world = {
    on: (names, f) => names.split(/\s+/).forEach((name) => listeners.push([name, f])),
    getAttrs: (names, then) => then(Object.fromEntries(names.map((n) => [n, get(n)]))),
    setAttrs(what, options, then) {
      const news = [];
      for (const [given, value] of Object.entries(what)) {
        // Roll20 has no such values: they show up as the word.
        if (/undefined|NaN|\[object Object\]/.test(String(value)) && !OWN_FAULT.test(given)) problem(`${given} is ${value}`);
        const name = full(given);
        const old = get(name);
        const key = spelled.get(name.toLowerCase()) ?? name;
        spelled.set(name.toLowerCase(), key);
        values[key] = value;
        if (String(old ?? "") !== String(value ?? "")) news.push([key, value, old]);
      }
      if (LISTENS && !options?.silent) news.forEach((n) => changed(...n));
      const done = typeof options === "function" ? options : then;
      done?.();
    },
    getSectionIDs: (section, then) => then(LISTENS ? rows(String(section)) : []),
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
    log() {},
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
  if (/^Fehler/.test(values.json ?? "")) problems.push(values.json);
  if (values.import_feedback && !/successful/.test(values.import_feedback)) problems.push(values.import_feedback);
  delete values.json;
  delete values.import_data;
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
