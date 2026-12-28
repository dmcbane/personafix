import assert from "node:assert/strict";
import { test } from "node:test";
import { afterWounds } from "../src/components/sr6/wounds.ts";

const body = 4;
const boxes = 10;
const both = { bleeding: true, dying: true };
const at = (physical, states = {}, stun = 0) => ({ physical, stun, states });
const states = (before, after, rules = both) => afterWounds(before, { ...before, ...after }, { body, boxes }, rules);

test("more than Body at once bleeds, as much as Body doesn't", () => {
  assert.deepEqual(states(at(0), { physical: 4 }), {});
  assert.deepEqual(states(at(0), { physical: 5 }), { bleeding: 1 });
  assert.deepEqual(states(at(0), { physical: 5 }, { bleeding: false, dying: false }), {});
});

test("any healing ends the bleeding, and Stun doesn't start it", () => {
  assert.deepEqual(states(at(5, { bleeding: 1 }), { physical: 4 }), { bleeding: 0 });
  assert.deepEqual(states(at(5, { bleeding: 1 }, 3), { stun: 2 }), { bleeding: 0 });
  assert.deepEqual(states(at(0), { stun: 9 }), {});
});

test("overflow starts the count, a box less ends it, and more starts it anew", () => {
  assert.deepEqual(states(at(9), { physical: 10 }), {});
  assert.deepEqual(states(at(9), { physical: 11 }), { "deaths-door": 1 });
  // It goes on counting.
  assert.deepEqual(states(at(11, { "deaths-door": 3 }), { physical: 12 }), { "deaths-door": 3 });
  assert.deepEqual(states(at(12, { "deaths-door": 3 }), { physical: 11 }), { "deaths-door": 0 });
  assert.deepEqual(states(at(11, { "deaths-door": 0 }), { physical: 12 }), { "deaths-door": 1 });
});

test("what the player sets stays", () => {
  assert.deepEqual(states(at(11), { states: { burning: 2 } }), { burning: 2 });
});
