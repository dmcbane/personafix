// The dice here are invented: those of the books come from the user's own data.
import { test } from "node:test";
import assert from "node:assert/strict";
import { aidsIn, behind, cleared, diceOf, isNothing, isQuiet, kindOf, kindOfTest, modifiers, noiseFor, NOWHERE } from "../src/surroundings.ts";

const steps = [{ id: "steps", name: "Steps", source: "XX", page: "7", dice: [0, -2, -5, -7, -20] }];
const four = [
  { id: "dark", name: "Darkness", source: "XX", page: "8", dice: [-9, -8, -4, -5] },
  { id: "glare", name: "Glare", source: "XX", page: "8", dice: [-3, -3, -2, -1] },
];
const here = (more) => ({ ...NOWHERE, ...more });
const eyes = (...aids) => ({ aids, spared: [] });
const five = (scene, test, senses = eyes(), range = 0) => diceOf(modifiers("SR5", here(scene), steps, senses, test, { range }));

test("only the worst of what is around counts in SR5", () => {
  assert.equal(five({}, "ranged"), 0);
  assert.equal(five({ light: "dim", air: 1 }, "ranged"), -5);
  // Two that are as bad count as the next step, but not two that are nothing.
  assert.equal(five({ light: "dim", air: 2 }, "ranged"), -7);
  assert.equal(five({ light: "dark", air: 3, wind: 3 }, "ranged"), -20);
  assert.equal(five({ light: "dim" }, "ranged", eyes(), 2), -7);
  assert.equal(five({ wind: 3 }, "ranged"), -7);
});

test("wind and range are only for shots, and nothing of it is for other tests", () => {
  const scene = { light: "partial", wind: 3 };
  assert.equal(five(scene, "ranged"), -7);
  for (const test of ["melee", "sight", "casting", "defense"]) assert.equal(five(scene, test, eyes(), 3), -2, test);
  for (const test of ["matrix", "magic", "other"]) assert.equal(five(scene, test), 0, test);
});

test("what helps the eyes is counted for each condition before the worst is taken", () => {
  const seen = (light, ...aids) => five({ light }, "ranged", eyes(...aids));
  assert.deepEqual([seen("dim", "lowlight"), seen("dark", "lowlight"), seen("dark", "thermographic"), seen("dark", "ultrasound")], [0, -7, -5, 0]);
  assert.deepEqual([seen("glare", "lowlight"), seen("blinding", "flare"), seen("blinding", "sunglasses"), seen("dim", "sunglasses")], [-5, -2, -5, -7]);
  assert.equal(seen("dim", "flare"), -5);
  assert.equal(five({ air: 3 }, "ranged", eyes("thermographic")), -5);
  assert.equal(five({ air: 3, thermal: true }, "ranged", eyes("thermographic")), -7);
  assert.equal(five({ air: 3, thermal: true }, "ranged", eyes("ultrasound")), -5);
  assert.equal(five({ wind: 2 }, "ranged", eyes("smartlink")), -2);
  assert.equal(five({}, "ranged", eyes("magnification"), 2), -2);
  // They were as bad as each other before the eyes were helped.
  assert.equal(five({ light: "dim", air: 2 }, "ranged", eyes("lowlight")), -5);
});

test("SR4 looks at the way of seeing that helps most", () => {
  const dice = (light, test, ...aids) => diceOf(modifiers("SR4", here({ light }), four, eyes(...aids), test));
  assert.deepEqual([dice("dark", "ranged"), dice("dark", "melee", "lowlight"), dice("dark", "casting", "thermographic", "ultrasound")], [-9, -8, -4]);
  assert.deepEqual([dice("glare", "sight"), dice("glare", "sight", "flare"), dice("dark", "sight", "flare")], [-3, 0, -9]);
  assert.deepEqual([dice("dark", "defense"), dice("dark", "matrix")], [0, 0]);
});

test("light takes no dice in SR6, and none without the table", () => {
  assert.deepEqual(modifiers("SR6", here({ light: "dark", air: 3 }), [], eyes(), "ranged"), []);
  assert.deepEqual(modifiers("SR5", here({ light: "dark" }), [], eyes(), "ranged"), []);
});

test("a background count takes dice from magic, above or below nothing", () => {
  const dice = (edition, background, test, spared = []) => diceOf(modifiers(edition, here({ background }), [], { aids: [], spared }, test));
  for (const edition of ["SR4", "SR5"]) {
    assert.deepEqual([dice(edition, 3, "magic"), dice(edition, -3, "casting"), dice(edition, 3, "ranged"), dice(edition, 3, "magic", ["background"])], [-3, -3, 0, 0]);
  }
  // Magic itself is lower in SR4, so drain is resisted with all dice.
  assert.deepEqual([dice("SR4", 3, "drain"), dice("SR5", 3, "drain")], [0, -3]);
  assert.equal(dice("SR6", 3, "magic"), 0);
  // Astral skills don't use Magic, which is what SR4 lowers; SR5 names them (Street Grimoire p. 32).
  assert.deepEqual([dice("SR4", 3, "astral"), dice("SR5", 3, "astral")], [0, -3]);
});

test("other modifiers count for their tests, with what they are for", () => {
  const scene = here({ others: [{ what: "Mud", dice: -2, tests: "" }, { what: "Hill", dice: 1, tests: "ranged" }, { what: "", dice: 0, tests: "" }] });
  assert.deepEqual(modifiers("SR6", scene, [], eyes(), "ranged").map((m) => [m.what, m.dice]), [["Mud", -2], ["Hill", 1]]);
  assert.equal(diceOf(modifiers("SR4", scene, [], eyes(), "other")), -2);
  // Spells are magic as well.
  const magic = here({ others: [{ what: "Song", dice: -1, tests: "magic" }] });
  assert.deepEqual(["casting", "drain", "magic", "astral", "matrix"].map((x) => diceOf(modifiers("SR5", magic, [], eyes(), x))), [-1, -1, -1, -1, 0]);
  assert.equal(diceOf(modifiers("SR5", scene, [], { aids: [], spared: ["others"] }, "ranged")), 0);
});

test("noise is only added where the edition has it", () => {
  assert.deepEqual([noiseFor("SR5", here({ noise: 3 }), eyes()), noiseFor("SR6", here({ noise: 3 }), eyes()), noiseFor("SR4", here({ noise: 3 }), eyes())], [3, 3, 0]);
  assert.equal(noiseFor("SR5", here({ noise: 3 }), { aids: [], spared: ["noise"] }), 0);
});

test("a place where nothing is special isn't kept", () => {
  assert.ok(isNothing(NOWHERE) && isNothing(here({ people: { a: { aids: null, spared: [] } } })));
  for (const part of [{ light: "dim" }, { air: 1 }, { noise: 1 }, { background: -1 }, { people: { a: eyes("flare") } }, { barriers: [{}] }, { others: [{}] }]) assert.ok(!isNothing(here(part)), JSON.stringify(part));
});

test("taking everything away leaves how somebody sees", () => {
  const people = { a: { aids: ["flare"], spared: ["noise"] }, b: { aids: null, spared: ["sight"] } };
  const now = cleared(here({ light: "dim", noise: 2, people }));
  assert.deepEqual(now, { ...NOWHERE, people: { a: { aids: ["flare"], spared: [] } } });
  assert.deepEqual([isQuiet(now), isNothing(now), isQuiet(here({ wind: 1 }))], [true, false, false]);
});

test("resisting is left alone, apart from drain", () => {
  const kind = (name, unhurt = false) => kindOfTest({ name, unhurt });
  assert.deepEqual([kind("Resist damage: impact", true), kind("Fading", true), kind("Drain", true)], [null, null, "drain"]);
  assert.deepEqual([kind("Defense"), kind("Perception"), kind("Composure"), kind("Assensing")], ["defense", "sight", "other", "astral"]);
});

test("what somebody has says how they see", () => {
  assert.deepEqual(aidsIn(["Goggles", "Flare Compensation", "Low Light", "Smartlink"]), ["lowlight", "flare", "smartlink"]);
  assert.deepEqual(aidsIn(["Cybereyes [Rating 2, w/ flare compensation, low-light vision, thermographic vision]"]), ["lowlight", "thermographic", "flare"]);
  // A lamp isn't an eye.
  assert.deepEqual(aidsIn(["Goose Flashlight with low-light", "Thermographic Goose Flash-Pak", "Smoke Grenade, Thermographic", "Broad Auditory System (Ultrasound)", "Thermographic Smoke Grenades (2)"]), []);
});

test("a skill says what kind of test it is", () => {
  const kind = (name, attribute = "AGI") => kindOf({ name, attribute });
  assert.deepEqual([kind("Pistols"), kind("Close Combat"), kind("Perception", "INT"), kind("Spellcasting", "MAG"), kind("Summoning", "MAG"), kind("Hacking", "LOG"), kind("Assensing", "INT"), kind("Astral Combat", "WIL"), kind("Honking")], ["ranged", "melee", "sight", "casting", "magic", "matrix", "astral", "astral", "other"]);
  assert.equal(kind("Pistols or Automatics"), "ranged");
});

test("a barrier takes from a shot what the edition says", () => {
  const wall = { id: "w", name: "Wall", structure: 5, armor: 7, damage: 0, transparent: false };
  assert.deepEqual(behind("SR4", wall), { armor: 7, dice: -6, holds: 7, less: 0, boxes: 5 });
  assert.deepEqual(behind("SR5", { ...wall, transparent: true }), { armor: 0, dice: 0, holds: 7, less: 0, boxes: 5 });
  assert.deepEqual(behind("SR6", wall), { armor: 0, dice: 0, holds: 0, less: 3, boxes: 0 });
});
