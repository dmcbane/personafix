// Lets FoundryVTT's system shadowrun6-eden work out characters of ours, without FoundryVTT.
//
//   node tools/tabletop/eden.mjs SYSTEM_FOLDER FILE.json...
//
// SYSTEM_FOLDER has template.json and module/. Prints a JSON object: for each file what the system
// makes of it, and what doesn't fit. Only the parts of FoundryVTT that this needs are imitated.
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

const [, , folder, ...files] = process.argv;
const template = JSON.parse(readFileSync(join(folder, "template.json"), "utf8"));

const clone = (x) => structuredClone(x);
const plain = (x) => x !== null && typeof x === "object" && !Array.isArray(x);
const merge = (into, more) => {
  for (const [k, v] of Object.entries(more)) into[k] = plain(v) && plain(into[k]) ? merge(into[k], v) : v;
  return into;
};
const utils = {
  deepClone: clone,
  getProperty: (o, path) => path.split(".").reduce((at, k) => at?.[k], o),
  // Only for what effects change, and our files have none.
  expandObject: (o) => {
    if (Object.keys(o).length) throw new Error("an effect");
    return {};
  },
  mergeObject: (a, b, { inplace = true } = {}) => merge(inplace ? a : { ...a }, b),
};

/** Stands for any class that is only there to be extended, or never used here. */
class Nothing {
  initialize(data) {
    return data;
  }
}
const anything = (own = {}) =>
  new Proxy(class extends Nothing {}, {
    get: (target, name) => (name in own ? own[name] : name in target || typeof name === "symbol" ? target[name] : anything()),
  });

class DataModel {}
class TypeDataModel extends DataModel {}
class Document {
  static migrateData(source) {
    return source;
  }
  constructor(source) {
    Object.assign(this, source, { overrides: {}, statuses: new Set(), flags: {}, _source: source });
  }
  get id() {
    return this._id;
  }
  get uuid() {
    return this._id ?? this.name;
  }
  prepareBaseData() {}
  prepareEmbeddedDocuments() {
    this.items?.forEach((i) => i.prepareData());
  }
  prepareDerivedData() {}
  prepareData() {
    this.prepareBaseData();
    this.prepareEmbeddedDocuments();
    this.prepareDerivedData();
  }
}

let problems = [];
globalThis.foundry = anything({
  utils,
  CONST: { DOCUMENT_OWNERSHIP_LEVELS: {} },
  abstract: anything({ DataModel, TypeDataModel }),
});
globalThis.Actor = class Actor extends Document {};
globalThis.Item = class Item extends Document {};
for (const name of ["Roll", "Dialog", "FormApplication", "Application", "ChatMessage", "Hooks"]) globalThis[name] ??= anything();
globalThis.ui = anything();
globalThis.game = {
  release: { generation: 13, build: 0 },
  settings: { get: () => false },
  i18n: { localize: (key) => key, format: (key) => key },
  user: { targets: new Set() },
  system: { id: "shadowrun6-eden" },
};
const print = console.log;
console.log = console.debug = (...what) => {
  // It swallows its own errors into the log.
  if (/\| Error /.test(String(what[0]))) problems.push(what.join(" "));
};

const load = (path) => import(pathToFileURL(resolve(folder, "module", path)));
const { SR6Config } = await load("config.js");
globalThis.CONFIG = { SR6: new SR6Config() };
const { default: SR6Actor } = await load("documents/actor.js");
const { default: SR6Item } = await load("documents/item.mjs");

const config = CONFIG.SR6;
game.sr6 = { config };
const defaults = (kind, type) => {
  const own = template[kind][type];
  const all = (own.templates ?? []).map((t) => template[kind].templates[t]).filter(Boolean);
  const { templates: _, ...rest } = own;
  return [...all, rest].reduce((sum, one) => merge(sum, clone(one)), {});
};

/**
 * Fields that the system reads although its template doesn't have them. FoundryVTT keeps such
 * fields, as system.json doesn't ask for `strictDataCleaning`.
 */
const READ_TOO = /^system\.(defensepool\.(drain|fading)|edge|attackrating|skills\.\w+\.expandedSpecializations)\b/;

/** What FoundryVTT would refuse, or the system never look at. */
function fits(given, wanted, path) {
  for (const [name, value] of Object.entries(given)) {
    const at = `${path}.${name}`;
    const other = wanted[name];
    if (other === undefined) {
      if (!READ_TOO.test(at)) problems.push(`${at}: unknown`);
    } else if (value === null || (other !== null && Array.isArray(value) !== Array.isArray(other))) {
      problems.push(`${at}: ${JSON.stringify(value)}`);
    } else if (plain(value)) fits(value, other, at);
    // A quality's level is a yes or no in the template and a number everywhere else.
    else if (other !== null && typeof value !== typeof other && !(name === "level" || name === "quality")) {
      problems.push(`${at}: ${JSON.stringify(value)} is no ${typeof other}`);
    }
    if (typeof value === "number" && !Number.isFinite(value)) problems.push(`${at}: ${value}`);
  }
}

const choice = (what, value, list) => {
  if (!(value in (list ?? {}))) problems.push(`${what}: ${JSON.stringify(value)} isn't a choice`);
};

function check(item) {
  const { type, system: s, name } = item;
  const at = (field) => `${type} "${name}" ${field}`;
  if (!/^[A-Za-z0-9]{16}$/.test(item._id)) problems.push(`${at("_id")}: ${item._id}`);
  if (!name?.trim()) problems.push(`${at("name")}: empty`);
  if (!template.Item.types.includes(type)) return problems.push(`${at("type")}: unknown`);
  fits(s, defaults("Item", type), "system");
  if (type === "gear") {
    choice(at("type"), s.type, config.GEAR_TYPES);
    if (s.subtype) choice(at("subtype"), s.subtype, config.GEAR_SUBTYPES[s.type]);
    if (s.skill && s.skill !== "piloting") choice(at("skill"), s.skill, config.SKILLS_WEAPON);
    if (s.skillSpec) choice(at("skillSpec"), s.skillSpec, config.skill_special[s.skill]);
  }
  if (type === "spell") {
    choice(at("category"), s.category, config.spell_category);
    choice(at("range"), s.range, config.spell_range);
    choice(at("damage"), s.damage, config.spell_damage);
    choice(at("combatSpellType"), s.combatSpellType, config.combat_spell_type);
  }
  if (type === "spell" || type === "complexform") choice(at("duration"), s.duration, config.spell_duration);
  if (type === "adeptpower") choice(at("activation"), s.activation, config.adeptpower_activation);
  if (type === "sin") choice(at("quality"), s.quality, config.SIN_QUALITY);
  if (type === "lifestyle") choice(at("type"), s.type, config.LIFESTYLE_TYPE);
  if (type === "quality") choice(at("category"), s.category, config.QUALITY_CATEGORIES);
}

const pools = (all) => Object.fromEntries(Object.entries(all).map(([k, v]) => [k, v?.pool]));

const out = {};
for (const file of files) {
  problems = [];
  const source = JSON.parse(readFileSync(file, "utf8"));
  if (source.type !== "Player") problems.push(`type ${source.type}`);
  fits(source.system, defaults("Actor", "Player"), "system");
  choice("mortype", source.system.mortype, config.MOR_TYPES);
  choice("tradition", source.system.tradition.attribute, config.tradition_attributes);
  for (const [id, skill] of Object.entries(source.system.skills)) {
    for (const one of [skill.specialization, skill.expertise, ...skill.expandedSpecializations]) {
      if (one) choice(`specialization of ${id}`, one, config.skill_special[id]);
    }
  }
  source.items.forEach(check);
  if (new Set(source.items.map((i) => i._id)).size !== source.items.length) problems.push("an _id twice");

  // What is stored; each change makes the actor anew from it, as in FoundryVTT.
  const stored = merge(defaults("Actor", "Player"), clone(source.system));
  const make = () => {
    const made = new SR6Actor({ ...source, system: clone(stored) });
    made._source = { ...source, system: clone(stored) };
    made.isOwner = true;
    made.update = async (changes) => {
      for (const [path, value] of Object.entries(changes)) {
        const steps = path.replace(/^system\./, "").split(".");
        const last = steps.pop();
        steps.reduce((at, k) => (at[k] ??= {}), stored)[last] = value;
      }
    };
    made.items = source.items.map((i) => {
      const item = new SR6Item(SR6Item.migrateData({ ...i, system: merge(defaults("Item", i.type), clone(i.system)) }));
      item.actor = item.parent = made;
      return item;
    });
    made.items.get = (id) => made.items.find((i) => i.id === id);
    made.prepareData();
    return made;
  };
  // "Import Data" is an update with the whole file, and the system answers it with changes.
  await make()._checkPersonaChanges({ system: clone(source.system) });
  const actor = make();
  const s = actor.system;
  out[file] = {
    problems,
    attributes: pools(s.attributes),
    essence: Number(s.essence),
    skills: Object.fromEntries(Object.entries(s.skills).map(([k, v]) => [k, [v.pool, v.poolS, v.poolE]])),
    initiative: pools(s.initiative),
    initiativeDice: s.initiative.physical.dicePool,
    monitors: [s.physical.max, s.stun.max],
    damage: [s.physical.dmg, s.stun.dmg],
    edge: [s.edge.max, s.edge.value],
    karma: [s.karma, s.karma_total],
    nuyen: s.nuyen,
    notes: s.notes,
    defenseRating: pools(s.defenserating),
    attackRating: pools(s.attackrating),
    defense: pools(s.defensepool),
    derived: pools(s.derived),
    persona: s.persona.used,
    items: actor.items.map((i) => ({
      type: i.type,
      kind: i.system.type ?? "",
      name: i.name,
      pool: i.system.pool ?? null,
      damage: [i.system.dmg ?? null, i.system.stun ?? null],
      ratings: i.system.attackRating ? i.calculatedAttackRating : [],
      text: JSON.stringify(i.system),
    })),
  };
}
print(JSON.stringify(out));
