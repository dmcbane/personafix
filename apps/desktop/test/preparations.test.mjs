// Alchemical preparations: SR5 core p. 304-306.
import assert from "node:assert/strict";
import test from "node:test";
import { makingLimit, physicalDrain, potency, potencyAfter, TRIGGERS, triggersFor } from "../src/preparations.ts";

test("p. 305: triggers add drain, and healing only takes a command", () => {
  assert.deepEqual(TRIGGERS, { Command: 2, Contact: 1, Time: 2 });
  assert.deepEqual(triggersFor("Health"), ["Command"]);
  assert.equal(triggersFor("Combat").length, 3);
});

test("p. 305: reagents take the place of the Force as the limit", () => {
  assert.equal(makingLimit(4, 0), 4);
  assert.equal(makingLimit(4, 7), 7);
  // Fewer of them make it lower, and those of another tradition count half (p. 316).
  assert.equal(makingLimit(4, 1.5), 1);
});

test("p. 305: Potency is the net hits, and more hits than Magic make drain Physical", () => {
  assert.equal(potency(6, 7, 1), 5);
  assert.equal(potency(6, 4, 1), 3);
  assert.equal(potency(2, 4, 3), 0);
  assert.equal(physicalDrain(6, 7, 5), true);
  assert.equal(physicalDrain(6, 5, 5), false);
});

test("p. 305: Potency stays for twice as many hours, and then goes by one each hour", () => {
  assert.deepEqual([0, 6, 6.9, 7, 8, 9, 20].map((h) => potencyAfter(3, h)), [3, 3, 3, 2, 1, 0, 0]);
});
