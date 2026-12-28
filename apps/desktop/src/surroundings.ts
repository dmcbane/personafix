// What a place does to the dice of those in it. docs/game-master.md
import type { Barrier, Edition, Senses, SightRow, Surroundings } from "./store/types";

export const NOWHERE: Surroundings = { light: "", air: 0, thermal: false, wind: 0, noise: 0, background: 0, others: [], barriers: [], people: {} };
export const PLAIN: Senses = { aids: null, spared: [] };

/** "sight" is noticing something; "drain" is resisting it; "casting" needs to see and is magic; "astral"
 *  is perceiving and fighting there. */
export type Kind = "ranged" | "melee" | "sight" | "casting" | "magic" | "drain" | "astral" | "matrix" | "defense" | "other";

export interface Modifier {
  dice: number;
  /** "sight" and "background" have a name on the screen; others were named by the game master. */
  kind: "sight" | "background" | "other";
  what: string;
  source: string;
  page: string;
}

export const diceOf = (all: Modifier[]) => all.reduce((sum, m) => sum + m.dice, 0);

/** SR5: how bad it is, and whether there is too much of it. */
export const LIGHT: Record<string, { step: number; bright: boolean }> = {
  partial: { step: 1, bright: false }, dim: { step: 2, bright: false }, dark: { step: 3, bright: false },
  weak: { step: 1, bright: true }, glare: { step: 2, bright: true }, blinding: { step: 3, bright: true },
};

const within = (step: number) => Math.min(3, Math.max(0, step));

/** SR5 p. 175, what compensates. */
function lightStep(light: string, aids: string[]): number {
  const found = LIGHT[light];
  if (!found || aids.includes("ultrasound")) return 0;
  let { step } = found;
  if (!found.bright && step < 3 && aids.includes("lowlight")) return 0;
  if (found.bright && aids.includes("flare")) step -= 2;
  if (aids.includes("sunglasses")) step += found.bright ? -1 : 1;
  if (aids.includes("thermographic")) step -= 1;
  return within(step);
}

/** SR5 p. 173: only the worst condition counts, and two that are as bad count as the next step. */
function stepOf(scene: Surroundings, aids: string[], shot: boolean, range: number): number {
  const has = (...some: string[]) => some.some((a) => aids.includes(a));
  const steps = [
    lightStep(scene.light, aids),
    // SR5 p. 174: thermographic vision sees through all but thermal smoke.
    within(scene.air - (has("ultrasound") ? 1 : 0) - (has("thermographic") && !scene.thermal ? 1 : 0)),
  ];
  if (shot) steps.push(within(scene.wind - (has("smartlink") ? 1 : 0)), within(range - (has("magnification") ? 1 : 0)));
  const worst = Math.max(...steps);
  return worst > 0 && steps.filter((s) => s === worst).length > 1 ? worst + 1 : worst;
}

const NEEDS_EYES: Kind[] = ["ranged", "melee", "sight", "casting"];
const IS_MAGIC: Kind[] = ["casting", "magic", "drain", "astral"];
/** SR4 lowers Magic itself (Street Magic p. 118), which isn't in these. */
const WITHOUT_MAGIC: Kind[] = ["drain", "astral"];

function sight(edition: Edition, scene: Surroundings, table: SightRow[], aids: string[], test: Kind, range: number): Modifier[] {
  const from = ({ source, page }: SightRow, dice: number): Modifier[] => (dice === 0 ? [] : [{ dice, kind: "sight", what: "", source, page }]);
  if (edition === "SR4") {
    const row = table.find((r) => r.id === scene.light);
    // SR4A p. 333: no modifiers for glare.
    if (!row || !NEEDS_EYES.includes(test) || (row.id === "glare" && aids.includes("flare"))) return [];
    const ways = ["lowlight", "thermographic", "ultrasound"].flatMap((way, i) => (aids.includes(way) ? [row.dice[i + 1]] : []));
    return from(row, Math.max(row.dice[0], ...ways));
  }
  const steps = table.find((r) => r.id === "steps");
  // SR5 p. 173: those of the place count for whoever defends, too.
  if (edition !== "SR5" || !steps || !(test === "defense" || NEEDS_EYES.includes(test))) return [];
  return from(steps, steps.dice[stepOf(scene, aids, test === "ranged", range)]);
}

/** What changes the dice of a test of this kind. Noise is counted with the devices: `noiseFor`. */
export function modifiers(edition: Edition, scene: Surroundings, table: SightRow[], { aids, spared }: Senses, test: Kind, { range = 0 } = {}): Modifier[] {
  const out = spared.includes("sight") ? [] : sight(edition, scene, table, aids ?? [], test, range);
  const magic = IS_MAGIC.includes(test) && !(edition === "SR4" && WITHOUT_MAGIC.includes(test));
  if (edition !== "SR6" && magic && scene.background !== 0 && !spared.includes("background")) {
    const [source, page] = edition === "SR4" ? ["SM", "118"] : ["SG", "32"];
    out.push({ dice: -Math.abs(scene.background), kind: "background", what: "", source, page });
  }
  if (!spared.includes("others")) {
    for (const { what, dice, tests } of scene.others) {
      const meant = tests === "" || tests === test || (tests === "magic" && IS_MAGIC.includes(test)) || (tests === "attack" && (test === "ranged" || test === "melee"));
      if (meant && dice !== 0) out.push({ dice, kind: "other", what, source: "", page: "" });
    }
  }
  return out;
}

/** SR4 has other rules for it. */
export const noiseFor = (edition: Edition, scene: Surroundings, { spared }: Senses) => (edition === "SR4" || spared.includes("noise") ? 0 : scene.noise);

export const isQuiet = (s: Surroundings) =>
  s.light === "" && s.air === 0 && !s.thermal && s.wind === 0 && s.noise === 0 && s.background === 0 && s.others.length === 0 && s.barriers.length === 0;

/** Not worth keeping. */
export const isNothing = (s: Surroundings) => isQuiet(s) && Object.values(s.people).every((p) => p.aids === null && p.spared.length === 0);

/** Takes all away but how each one sees, which has nothing to do with the place. */
export const cleared = ({ people }: Surroundings): Surroundings => ({
  ...NOWHERE,
  people: Object.fromEntries(Object.entries(people).filter(([, p]) => p.aids !== null).map(([id, p]) => [id, { ...p, spared: [] }])),
});

const AIDS: [string, RegExp][] = [
  ["lowlight", /low.?light/i], ["thermographic", /thermographic/i], ["ultrasound", /ultrasound/i], ["flare", /flare compensation/i],
  ["sunglasses", /sunglasses/i], ["smartlink", /smartlink/i], ["magnification", /(vision|image) magnification/i],
];
export const ALL_AIDS = AIDS.map(([id]) => id);

/** What the names of somebody's belongings and qualities say about how they see. */
export function aidsIn(names: string[]): string[] {
  const own = names.filter((n) => !/flash.?(light|pak)|grenade|smoke|auditory/i.test(n));
  return AIDS.filter(([, is]) => own.some((n) => is.test(n))).map(([id]) => id);
}

const RANGED = ["Firearms", "Archery", "Automatics", "Heavy Weapons", "Longarms", "Pistols", "Throwing Weapons", "Thrown Weapons", "Gunnery", "Exotic Ranged Weapon", "Exotic Weapons"];
const MELEE = ["Close Combat", "Blades", "Clubs", "Unarmed Combat", "Exotic Melee Weapon"];
const MATRIX = ["Cracking", "Electronics", "Computer", "Cybercombat", "Data Search", "Electronic Warfare", "Hacking", "Software", "Compiling", "Decompiling", "Registering", "Tasking"];

/** A skill as the catalogue calls it, or two of them: "Pistols or Automatics". */
export function kindOf({ name, attribute }: { name: string; attribute: string }): Kind {
  const is = (all: string[]) => all.some((s) => name === s || name.startsWith(`${s} `));
  if (is(RANGED)) return "ranged";
  if (is(MELEE)) return "melee";
  if (is(MATRIX)) return "matrix";
  if (name === "Perception") return "sight";
  if (name === "Assensing" || name.startsWith("Astral")) return "astral";
  if (name === "Spellcasting" || name === "Sorcery") return "casting";
  return attribute === "MAG" ? "magic" : "other";
}

/** A test that is no skill. null: resisting something, which the place leaves alone as wounds do. */
export function kindOfTest({ name, unhurt }: { name: string; unhurt: boolean }): Kind | null {
  if (name === "Drain") return "drain";
  if (unhurt) return null;
  if (name === "Defense") return "defense";
  return kindOf({ name, attribute: "" });
}

/** What a shot through a barrier meets. SR4A p. 166, SR5 p. 197, SR6 core p. 111. */
export function behind(edition: Edition, { structure, armor, transparent }: Barrier) {
  if (edition === "SR6") return { armor: 0, dice: 0, holds: 0, less: Math.ceil(structure / 2), boxes: 0 };
  return {
    /** Added to that of the target. */
    armor: edition === "SR4" ? armor : 0,
    dice: transparent ? 0 : -6,
    /** Damage up to this, with the weapon's AP, doesn't come through. */
    holds: armor,
    less: 0,
    boxes: structure,
  };
}
