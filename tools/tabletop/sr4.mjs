// Lets FoundryVTT's module sr4-chummer-import and its system shadowrun4e take SR4 characters of
// ours, without FoundryVTT.
//
//   node tools/tabletop/sr4.mjs MODULE_FOLDER SYSTEM_FOLDER FILE.xml...
//
// Prints a JSON object: for each file the actor that they make of it, and what they refused. Only
// the parts of a browser and of FoundryVTT that this needs are imitated.
import { existsSync, readFileSync, realpathSync, statSync } from "node:fs";
import { registerHooks } from "node:module";
import { join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const [, , moduleFolder, systemFolder, ...files] = process.argv;
// As modules name them, wherever a link points.
const own = realpathSync(resolve(moduleFolder, "src"));
const system = realpathSync(resolve(systemFolder, "src"));

// Both use names with "@" for their own folders, and leave out endings.
registerHooks({
  resolve(name, context, next) {
    const from = context.parentURL?.startsWith("file:") ? fileURLToPath(context.parentURL) : "";
    const home = from.startsWith(own) ? own : system;
    const alias = name.match(/^@(\w+)(\/.*)?$/);
    if (!alias && !name.startsWith(".")) return next(name, context);
    const path = alias ? join(home, alias[1] === "module" ? "" : alias[1], alias[2] ?? "") : resolve(from, "..", name);
    const found = [path, `${path}.js`, join(path, "index.js")].find((p) => existsSync(p) && statSync(p).isFile());
    return found ? { url: pathToFileURL(found).href, shortCircuit: true } : next(name, context);
  },
  load(url, context, next) {
    if (/\.(js|mjs)$/.test(url) && url.startsWith("file:")) {
      return { format: "module", source: readFileSync(fileURLToPath(url), "utf8"), shortCircuit: true };
    }
    return next(url, context);
  },
});

// The part of an XML document that they look at.
const ENTITIES = { lt: "<", gt: ">", amp: "&", quot: '"', apos: "'" };
const plain = (text) =>
  text.replace(/&(#x[\da-f]+|#\d+|\w+);/gi, (all, name) => {
    if (name[0] !== "#") return ENTITIES[name] ?? all;
    return String.fromCodePoint(name[1] === "x" ? parseInt(name.slice(2), 16) : Number(name.slice(1)));
  });
class Element {
  constructor(tagName, attributes, parent) {
    Object.assign(this, { tagName, attributes, parent, children: [], own: "" });
  }
  get textContent() {
    return this.own + this.children.map((c) => c.textContent).join("");
  }
  getAttribute(name) {
    return this.attributes.find((a) => a.name === name)?.value ?? null;
  }
  remove() {
    this.parent.children = this.parent.children.filter((c) => c !== this);
  }
  below() {
    return this.children.flatMap((c) => [c, ...c.below()]);
  }
  querySelectorAll(selector) {
    const steps = selector.split(">").map((s) => s.trim());
    if (steps[0] !== ":scope") {
      if (steps.length > 1) throw new Error(`not imitated: ${selector}`);
      return this.below().filter((e) => e.tagName === steps[0]);
    }
    const down = (all, tag) => all.flatMap((e) => e.children.filter((c) => tag === "*" || c.tagName === tag));
    return steps.slice(1).reduce(down, [this]);
  }
  querySelector(selector) {
    return this.querySelectorAll(selector)[0] ?? null;
  }
}
globalThis.DOMParser = class {
  parseFromString(text) {
    const root = new Element("#document", [], null);
    let at = root;
    for (const [, close, tag, attributes, empty, words] of text.replace(/<\?.*?\?>|<!--.*?-->/gs, "").matchAll(
      /<(\/?)([\w:.-]+)((?:\s+[\w:.-]+="[^"]*")*)\s*(\/?)>|([^<]+)/g,
    )) {
      if (words !== undefined) at.own += plain(words);
      else if (close) {
        if (at.tagName !== tag) throw new Error(`</${tag}> ends <${at.tagName}>`);
        at = at.parent;
      } else {
        const all = [...attributes.matchAll(/([\w:.-]+)="([^"]*)"/g)].map(([, name, value]) => ({ name, value: plain(value) }));
        const one = new Element(tag, all, at);
        at.children.push(one);
        if (!empty) at = one;
      }
    }
    if (at !== root) throw new Error(`<${at.tagName}> has no end`);
    root.documentElement = root.children[0];
    return root;
  }
};

// FoundryVTT's fields, as strict as they are there.
class Field {
  constructor(options = {}) {
    this.options = options;
  }
  get initial() {
    const { initial } = this.options;
    return typeof initial === "function" ? initial() : initial;
  }
  take(value, path) {
    const { nullable, required, choices } = this.options;
    if (value === undefined) {
      if (this.initial === undefined && required) throw new Error(`${path}: may not be undefined`);
      return this.initial;
    }
    if (value === null) {
      if (nullable) return null;
      throw new Error(`${path}: may not be null`);
    }
    const taken = this.cast(value, path);
    if (choices && !(taken === "" && this.options.blank) && !(Array.isArray(choices) ? choices : Object.keys(choices)).includes(taken)) {
      throw new Error(`${path}: ${JSON.stringify(taken)} is not a valid choice`);
    }
    return taken;
  }
  cast(value) {
    return value;
  }
}
class StringField extends Field {
  cast(value, path) {
    const text = String(value).trim();
    if (text === "" && this.options.blank === false) throw new Error(`${path}: may not be a blank string`);
    return text;
  }
}
class BooleanField extends Field {
  cast(value) {
    return value === true || value === "true";
  }
}
class NumberField extends Field {
  cast(value, path) {
    const { integer, min, max } = this.options;
    const number = Number(value);
    if (!Number.isFinite(number)) throw new Error(`${path}: ${value} is no number`);
    if (integer && !Number.isInteger(number)) throw new Error(`${path}: ${number} is not an integer`);
    if (number < (min ?? -Infinity) || number > (max ?? Infinity)) throw new Error(`${path}: ${number} is out of range`);
    return number;
  }
}
class ArrayField extends Field {
  constructor(element, options) {
    super({ initial: () => [], ...options });
    this.element = element;
  }
  cast(value, path) {
    if (!Array.isArray(value)) throw new Error(`${path}: is no list`);
    return value.map((one, n) => this.element.take(one, `${path}.${n}`));
  }
}
class SchemaField extends Field {
  constructor(fields, options) {
    super({ initial: () => this.cast({}, ""), ...options });
    this.fields = fields;
  }
  cast(value, path) {
    const all = Object.entries(this.fields).map(([name, field]) => [name, field.take(value[name], `${path}.${name}`)]);
    return Object.fromEntries(all);
  }
}
class DataModel {
  constructor(source = {}) {
    Object.assign(this, new SchemaField(this.constructor.defineSchema()).cast(source, ""));
  }
}

/** Stands for whatever is only there to be extended, or never used here. */
const anything = (known = {}) =>
  new Proxy(class {}, {
    get: (target, name) => (name in known ? known[name] : name in target || typeof name === "symbol" ? target[name] : anything()),
  });
const fields = anything({ StringField, BooleanField, NumberField, ArrayField, SchemaField });
class Game {}
globalThis.foundry = anything({
  Game,
  data: anything({ fields }),
  abstract: anything({ DataModel, TypeDataModel: class extends DataModel {} }),
});
for (const name of ["Hooks", "ui", "CONFIG", "CONST", "Actor", "Item", "ActiveEffect", "ChatMessage", "Roll", "Dialog"]) {
  globalThis[name] ??= anything();
}
globalThis.window ??= globalThis;
let problems = [];
const print = console.log;
console.warn = console.error = (...what) => problems.push(what.map(String).join(" "));

globalThis.game = Object.assign(new Game(), { items: [], settings: { get: () => false }, i18n: { localize: (key) => key } });
const load = (folder, path) => import(pathToFileURL(join(folder, path)));
const { SKILL_KEYS } = await load(system, "effects/SR4EffectTargets.js");
// Its skills are in a database that only FoundryVTT reads; here each has its key for a name.
const skills = SKILL_KEYS.map((key) => ({ _id: key, name: key, type: "Skill", system: { rating: 0, type: "active" } }));
const skillPack = {
  getIndex: async () => skills,
  getDocument: async (id) => {
    const skill = skills.find((s) => s._id === id);
    return { ...skill, toObject: () => structuredClone(skill) };
  },
};
game.packs = Object.assign([], { get: () => skillPack });
const { IMPORT_VOCABULARY } = await load(system, "domains/import/vocabulary.js");
game.system = { api: { import: { vocabulary: IMPORT_VOCABULARY } } };
const { buildImportedActor } = await load(system, "domains/import/create-actor.js");
const { applyMetatypeLimits } = await load(system, "models/actor/metatype-limits.js");
const { computeImplantEssenceLoss } = await load(system, "models/actor/essence.js");
const { implantGradeMultiplier } = await load(system, "models/items/implant.model.js");
const { computeMonitorMax } = await load(system, "models/actor/derived-stats-helpers.js");
const { computeArmorStacking } = await load(system, "models/actor/armor-stacking.js");
const { computeMagicSplit } = await load(system, "domains/magic/split.js");
const { extractCharacter } = await load(own, "importer/character/parse-character.js");
const { buildImportCharacter } = await load(own, "importer/character/build-character.js");

const out = {};
for (const file of files) {
  problems = [];
  const parsed = extractCharacter(readFileSync(file, "utf8"));
  const made = await buildImportedActor(buildImportCharacter(parsed), { module: "sr4-chummer-import" });
  const { actorData } = made;
  const now = { _source: { sheetStats: actorData.system.sheetStats }, sheetStats: { ...actorData.system.sheetStats }, derivedStats: {} };
  const metatype = actorData.items.find((i) => i.type === "Metatype");
  if (metatype) applyMetatypeLimits(now, metatype.system.attributes);
  const implants = actorData.items.filter((i) => i.type === "Implant").map(({ system: s }) => ({
    system: { ...s, essenceActual: s.essence * implantGradeMultiplier(s.grade, s.adapsin) },
  }));
  const loss = computeImplantEssenceLoss(implants, actorData.system);
  // It arrives taken off. This puts on what the character wears here.
  const worn = new DOMParser().parseFromString(readFileSync(file, "utf8")).documentElement;
  const on = worn.querySelectorAll(":scope > armors > armor").map((a) => a.querySelector(":scope > equipped")?.textContent === "True");
  const armor = actorData.items.filter((i) => i.type === "Armor").filter((_, n) => on[n]);
  // Which weapons it gives the dice of a smartlink.
  const keyOf = (i) => i.flags?.shadowrun4e?.importedBy?.key;
  const smart = new Set(actorData.items.filter((i) => i.system.grantsSmartlink).map(keyOf));
  const linked = new Set(made.modLinks.filter((l) => l.modKeys.some((k) => smart.has(k))).map((l) => l.hostKey));
  const split = computeMagicSplit(actorData.system);
  out[file] = {
    powerPoints: split.powerPoints,
    spellpower: split.spellpower,
    armor: computeArmorStacking(armor, { ballistic: 0, impact: 0 }, now.sheetStats.BODY, now.sheetStats.STRENGTH),
    // The lower of both counts half.
    essence: 6 - Math.max(loss.cyber, loss.bio) - Math.min(loss.cyber, loss.bio) / 2,
    monitors: [computeMonitorMax(now.sheetStats.BODY), computeMonitorMax(now.sheetStats.WILLPOWER)],
    problems,
    refused: [made.invalidItems, made.linkProblems, made.linkedActorProblems].flat(),
    name: actorData.name,
    attributes: now.sheetStats,
    system: actorData.system,
    items: actorData.items.map((i) => ({ name: i.name, type: i.type, system: i.system, smart: linked.has(keyOf(i)) })),
    linked: made.linkedActors,
  };
}
print(JSON.stringify(out));
