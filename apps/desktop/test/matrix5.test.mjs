// The Matrix of SR5 in play. Pages are those of the SR5 core rulebook.
import assert from "node:assert/strict";
import test from "node:test";
import { defending, mark, marked, matrixDice, noiseLeft, rebooted, vehicleDice } from "../src/matrix5.ts";
import { NEW_TURN } from "../src/turn.ts";

test("p. 230-231: reduction adds up, and noise takes no dice from defenses", () => {
  assert.equal(noiseLeft(5, 2), 3);
  assert.equal(noiseLeft(1, 4), 0);
  const less = { wounds: -1, noise: 3, defending: 0 };
  assert.equal(matrixDice({ dice: 10 }, less), 6);
  assert.equal(matrixDice({ dice: 10, defense: true }, less), 9);
});

test("p. 240: Full Matrix Defense adds to defenses only", () => {
  const way = { with: "", quality: false, dice: 4, limit_name: "", limit: 0 };
  const boosts = [
    { name: "Full Matrix Defense", against: "Matrix", whole_turn: true, way },
    { name: "Full Defense", against: "Anything", whole_turn: true, way },
  ];
  const less = { wounds: 0, noise: 0, defending: defending({ ...NEW_TURN, boosts }) };
  assert.equal(matrixDice({ dice: 5, defense: true }, less), 9);
  assert.equal(matrixDice({ dice: 5, defense: false }, less), 5);
});

test("p. 231: noise and wounds count by who makes the test", () => {
  const dice = (by, defense = false) => vehicleDice({ dice: 8, by, defense }, -1, 3);
  assert.equal(dice("Itself"), 8);
  assert.equal(dice("Driver"), 7);
  assert.equal(dice("Remote"), 4);
  assert.equal(dice("Remote", true), 7);
  assert.equal(vehicleDice({ dice: null, by: "Remote", defense: false }, 0, 0), null);
  assert.equal(vehicleDice({ dice: 2, by: "Remote", defense: false }, -1, 3), 0);
});

test("p. 236 and 242: up to three marks, and a reboot takes them all", () => {
  let all = mark([], " Host ");
  assert.deepEqual(all, [{ name: "Host", own: 1, theirs: 0 }]);
  assert.equal(mark(all, "Host"), all);
  assert.equal(mark(all, "  "), all);
  all = marked(all, "Host", { own: 4, theirs: 1 });
  assert.deepEqual(all, [{ name: "Host", own: 3, theirs: 1 }]);
  const state = { noise: 2, overwatch: 41, marks: all, slaved: { a: "b" }, sharing: {} };
  assert.deepEqual(rebooted(state), { ...state, overwatch: 0, marks: [] });
  assert.deepEqual(marked(all, "Host", { own: 0, theirs: 0 }), []);
});
