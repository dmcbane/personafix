import assert from "node:assert/strict";
import { test } from "node:test";
import { edgeNow, gained } from "../src/components/sr6/edgeGain.ts";

const CORE = { most: 2, bank: false };
const start = { edge_spent: 0, edge_gained: 0, edge_round: 0, edge_bank: 0 };
const after = (c, limits, points) => {
  const next = { ...c, ...gained(3, c, limits, points) };
  return [edgeNow(3, next), next.edge_round, next.edge_bank];
};

test("core p. 45: 2 in a round and 7 in all", () => {
  assert.deepEqual(after(start, CORE, 1), [4, 1, 0]);
  assert.deepEqual(after(start, CORE, 3), [5, 2, 0]);
  assert.deepEqual(after({ ...start, edge_gained: 3 }, CORE, 2), [7, 1, 0]);
  assert.deepEqual(gained(3, { ...start, edge_round: 2 }, CORE, 1), {});
});

test("spent Edge comes back first", () => {
  assert.deepEqual(gained(3, { ...start, edge_spent: 2 }, CORE, 1), { edge_spent: 1, edge_gained: 0, edge_round: 1 });
});

test("Companion p. 143: 3 for a test, and the rest goes into the bank", () => {
  assert.deepEqual(after(start, { most: 3, bank: false }, 4), [6, 3, 0]);
  assert.deepEqual(after(start, { most: 2, bank: true }, 3), [5, 2, 1]);
  assert.deepEqual(after({ ...start, edge_gained: 4, edge_bank: 2 }, { most: 3, bank: true }, 2), [7, 0, 4]);
});
