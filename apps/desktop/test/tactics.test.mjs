// Maneuvers of a team. SR5: Run & Gun p. 98-102. SR6: Firing Squad p. 86-89. All entries are invented.
import assert from "node:assert/strict";
import test from "node:test";
import { diceOf, modifiers, NOWHERE, PLAIN } from "../src/surroundings.ts";
import { expire, forWhom, perform, restore } from "../src/tactics.ts";

const V = { name: "Honking", hits: 4, team: [{ on: "attack", by: 5, per: 0 }], enemy: [{ on: "all", by: -7, per: 0 }], note: "", source: "", page: "" };
const team = [{ id: "a", glitch: false }, { id: "b", glitch: false }];
const say = (edition, maneuver, hits, more = {}) => perform(edition, maneuver, { hits, critical: false, team, enemies: ["x"], round: 3, pass: 2, ...more });
const dice = (others, id, kind, edition = "SR5") => diceOf(modifiers(edition, forWhom({ ...NOWHERE, others }, id), [], PLAIN, kind));

test("a modifier can be for some of them only", () => {
  const { modifiers: all } = say("SR5", V, 4);
  assert.deepEqual(["ranged", "melee", "defense", "matrix"].map((k) => dice(all, "a", k)), [5, 5, 0, 0]);
  assert.deepEqual(["ranged", "defense"].map((k) => dice(all, "x", k)), [-7, -7]);
  assert.equal(dice(all, "z", "ranged"), 0);
  // Without a name it is for everybody, as before.
  assert.equal(dice([{ what: "", dice: -1, tests: "", who: [], until: null, note: "" }], "z", "ranged"), -1);
});

test("SR5: it lasts for the turn, and out of position for the pass", () => {
  const good = say("SR5", V, 4);
  assert.deepEqual([good.works, good.edge, good.modifiers[0].until], [true, false, { round: 3, pass: 0 }]);
  const bad = say("SR5", V, 3);
  assert.equal(bad.works, false);
  assert.deepEqual([dice(bad.modifiers, "a", "defense"), dice(bad.modifiers, "a", "ranged"), dice(bad.modifiers, "x", "ranged")], [-5, 0, 0]);
  assert.deepEqual(bad.modifiers[0].until, { round: 3, pass: 2 });
  const worst = say("SR5", V, 9, { critical: true });
  assert.deepEqual([worst.works, worst.modifiers[0].until], [false, { round: 3, pass: 0 }]);
});

test("SR5: whoever glitches is alone out of position", () => {
  const { works, modifiers: all } = say("SR5", V, 4, { team: [team[0], { id: "b", glitch: true }] });
  assert.equal(works, true);
  assert.deepEqual([dice(all, "a", "defense"), dice(all, "b", "defense"), dice(all, "b", "ranged")], [0, -5, 5]);
});

test("as much as there are hits", () => {
  const varies = { ...V, hits: 0, team: [{ on: "defense", by: 1, per: 3 }], enemy: [] };
  const by = (hits) => dice(say("SR5", varies, hits).modifiers, "a", "defense");
  assert.deepEqual([0, 2, 3, 7].map(by), [0, 0, 1, 2]);
  assert.deepEqual([0, 1].map((n) => say("SR5", varies, n).works), [false, true]);
});

test("SR6 changes ratings instead of dice, and gives Edge for two hits more", () => {
  const six = { ...V, team: [{ on: "ar", by: 6, per: 0 }], enemy: [{ on: "dr", by: -6, per: 0 }] };
  const good = say("SR6", six, 6);
  assert.deepEqual([good.works, good.edge], [true, true]);
  assert.equal(say("SR6", six, 5).edge, false);
  assert.deepEqual(good.modifiers.map((m) => [m.who, m.dice, m.note]), [[["a", "b"], 0, "ar 6"], [["x"], 0, "dr -6"]]);
  const bare = say("SR6", { ...V, team: [], enemy: [], note: "Feathers" }, 4).modifiers;
  assert.deepEqual(bare.map((m) => [m.who, m.note]), [[["a", "b"], "Feathers"]]);
  // Nobody is out of position there.
  assert.deepEqual(say("SR6", six, 3).modifiers, []);
});

test("they end by themselves, and come back when the turn is taken back", () => {
  const lasting = { what: "Rain", dice: -1, tests: "", who: [], until: null, note: "" };
  const turn = say("SR5", V, 4).modifiers;
  const pass = say("SR5", V, 0).modifiers;
  const all = [lasting, ...turn, ...pass];
  const at = (round, pass) => expire(all, { round, pass });
  assert.deepEqual(at(3, 2).gone, []);
  assert.deepEqual(at(3, 3).gone, pass);
  const next = at(4, 1);
  assert.deepEqual([next.left, next.gone.length], [[lasting], 3]);
  assert.deepEqual(restore(next.left, next.gone), all);
  // Without a fight nothing of it is left; what was prepared stays until the first turn is over.
  assert.deepEqual(expire(all, null).left, [lasting]);
  const early = say("SR5", V, 4, { round: 0, pass: 1 }).modifiers;
  assert.deepEqual(early[0].until, { round: 1, pass: 0 });
  assert.deepEqual([expire(early, { round: 0, pass: 1 }).gone, expire(early, { round: 1, pass: 3 }).gone, expire(early, { round: 2, pass: 1 }).left], [[], [], []]);
});
