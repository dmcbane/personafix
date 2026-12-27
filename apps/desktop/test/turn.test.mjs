import assert from "node:assert/strict";
import { test } from "node:test";
import { act, canDo, defended, defense, NEW_TURN, pay, scoreNow } from "../src/turn.ts";

const way = (dice, limit_name = "", limit = 0) => ({ with: "", quality: false, dice, limit_name, limit });
const action = (name, initiative, against, whole_turn, more = {}) => ({
  name, kind: "Interrupt", initiative, edge: 0, source: "SR5", page: "1", adds: against ? { against, whole_turn } : null,
  ways: [], threshold: 0, untrained: "", lacking: false, once: false, note: "", unread: "", ...more,
});
const full = action("Full Defense", 10, "Anything", true);
const dodge = action("Dodge", 5, "Melee", false);

test("SR5 p. 191: an example with a score of 26", () => {
  let turn = act(NEW_TURN, full, way(4));
  assert.equal(scoreNow(26, turn, 1), 16);
  assert.ok(canDo(turn, 16, 0, dodge));
  turn = act(turn, dodge, way(6, "Physical", 5));
  assert.equal(scoreNow(26, turn, 1), 11);
  assert.deepEqual(defense(turn, true), { dice: 10, limit: way(6, "Physical", 5) });
  assert.deepEqual(defense(turn, false), { dice: 4, limit: null });
  // The next pass takes 10, and Full Defense stays.
  turn = defended(turn);
  assert.equal(scoreNow(26, turn, 2), 1);
  assert.equal(defense(turn, true).dice, 4);
});

test("SR5 p. 167: only with enough of the score left", () => {
  assert.ok(canDo(NEW_TURN, 10, 0, full));
  assert.ok(!canDo(NEW_TURN, 9, 0, full));
  // Tables that don't roll Initiative here aren't held up.
  assert.ok(canDo(NEW_TURN, null, 0, full));
  // What costs nothing can always be done.
  assert.ok(canDo(NEW_TURN, -3, 0, action("Shout", 0)));
});

test("SR5 p. 188: one of Parry, Block and Dodge for a defense, the best", () => {
  let turn = act(NEW_TURN, action("Pre-Emptive Block", 5, "Melee", true), way(6, "Physical", 5));
  turn = act(turn, dodge, way(3, "Physical", 5));
  assert.equal(defense(turn, true).dice, 6);
  assert.equal(defended(turn).boosts.length, 1);
});

test("the last action can be taken back, and only once", () => {
  const strike = action("Strike", 10, null, false, { edge: 1, once: true });
  const turn = act(pay(NEW_TURN, 5), strike);
  assert.deepEqual([turn.paid, turn.before.edge], [15, 1]);
  assert.ok(!canDo(turn, 30, 3, strike));
  assert.equal(turn.before.turn.paid, 5);
  assert.ok(canDo(turn.before.turn, 30, 3, strike));
  assert.ok(!canDo(NEW_TURN, 30, 0, strike));
});

test("Run & Gun p. 126: a point of Edge for a technique that wasn't learned, once a turn", () => {
  const kick = action("Kick", 0, null, false, { untrained: "Kick" });
  assert.ok(!canDo(NEW_TURN, 5, 0, kick));
  const turn = act(NEW_TURN, kick);
  assert.equal(turn.before.edge, 1);
  assert.ok(!canDo(turn, 5, 3, { ...kick, name: "Throw", untrained: "Throw" }));
});

test("what was lacking can't be done", () => {
  assert.ok(!canDo(NEW_TURN, 30, 5, { ...dodge, lacking: true }));
});
