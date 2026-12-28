// Run with `node --test`, which reads TypeScript by itself.
import assert from "node:assert/strict";
import { test } from "node:test";
import { closeCall, PLAIN, pushAfter, pushBefore, rollPool, rollSum, secondChance, split } from "../src/dice.ts";

/** Throws these dice, one after the other, and says if they were too few or too many. */
function loaded(...dice) {
  const left = [...dice];
  const roll = (count) => {
    assert.ok(count <= left.length, `${count} dice wanted, ${left.length} left`);
    return left.splice(0, count);
  };
  return Object.assign(roll, { left });
}

const SR4 = { ...PLAIN, half: true };
const state = (r) => (r.isCriticalGlitch ? "critical" : r.isGlitch ? "glitch" : "fine");

test("SR4 p. 62: half of the dice are enough for a glitch, SR5 p. 45 wants more", () => {
  const half = () => loaded(1, 1, 5, 3);
  assert.equal(state(rollPool(4, "", SR4, half())), "glitch");
  assert.equal(state(rollPool(4, "", PLAIN, half())), "fine");
  assert.equal(state(rollPool(3, "", PLAIN, loaded(1, 1, 5))), "glitch");
  assert.equal(state(rollPool(2, "", SR4, loaded(1, 3))), "critical");
});

test("no dice are no glitch", () => {
  assert.equal(state(rollPool(0, "", SR4, loaded())), "fine");
  assert.equal(rollPool(-3, "", PLAIN, loaded()).hits, 0);
});

test("twos can count as ones, but not for a critical glitch, and every glitch can be critical", () => {
  assert.equal(state(rollPool(3, "", { ...PLAIN, twos: true }, loaded(1, 2, 3))), "glitch");
  const worst = rollPool(3, "", { ...PLAIN, critical: true }, loaded(1, 1, 6));
  assert.deepEqual([state(worst), worst.hits], ["critical", 0]);
});

test("SR4 p. 74, SR5 p. 56: Edge before the roll adds dice, and all sixes go on", () => {
  const roll = loaded(6, 2, 5, 6, 6, 1, 5);
  const r = pushBefore(2, 2, "x", SR4, true, roll);
  assert.deepEqual([r.dice, r.again, r.hits, r.edged], [[6, 2, 5, 6], [6, 1, 5], 5, true]);
  assert.equal(roll.left.length, 0);
});

test("what sixes bring doesn't count for a glitch", () => {
  assert.equal(state(pushBefore(1, 1, "", PLAIN, false, loaded(6, 3, 1))), "fine");
});

test("SR4 p. 61: a Long Shot is Edge dice alone, whose sixes don't go on; in SR5 they do", () => {
  assert.equal(pushBefore(0, 3, "", SR4, true, loaded(6, 6, 2)).hits, 2);
  assert.equal(pushBefore(0, 3, "", PLAIN, false, loaded(6, 6, 2, 5, 5)).hits, 4);
});

test("SR5 p. 56: a pool below nothing leaves fewer Edge dice, SR4 p. 61 rolls them all", () => {
  assert.equal(pushBefore(-2, 3, "", PLAIN, false, loaded(5)).hits, 1);
  assert.equal(pushBefore(-3, 3, "", PLAIN, false, loaded()).hits, 0);
  assert.equal(pushBefore(-2, 3, "", SR4, true, loaded(5, 5, 6)).hits, 3);
});

test("SR4 p. 74, SR5 p. 56: Edge after the roll, where only sixes of the new dice go on", () => {
  const before = rollPool(3, "x", PLAIN, loaded(6, 1, 1));
  assert.equal(state(before), "glitch");
  const r = pushAfter(before, 2, PLAIN, loaded(6, 4, 5));
  assert.deepEqual([r.dice, r.again, r.hits, state(r), r.edged], [[6, 1, 1, 6, 4], [5], 3, "fine", true]);
});

test("SR4 p. 74, SR5 p. 56: misses are rolled again, and hits stay", () => {
  const r = secondChance(rollPool(4, "x", PLAIN, loaded(5, 2, 3, 6)), PLAIN, true, loaded(6, 1));
  assert.deepEqual([r.dice, r.hits, r.again, r.edged], [[5, 6, 6, 1], 3, undefined, true]);
});

test("SR5 p. 56: rolling misses again doesn't take a glitch away", () => {
  const worst = rollPool(3, "", PLAIN, loaded(1, 1, 2));
  assert.equal(state(secondChance(worst, PLAIN, true, loaded(5, 5, 5))), "critical");
  assert.equal(state(secondChance(worst, SR4, false, loaded(5, 5, 5))), "fine");
});

test("SR4 p. 62 and 74, SR5 p. 56: a close call makes a glitch one step better", () => {
  const worst = rollPool(3, "", PLAIN, loaded(1, 1, 2));
  assert.equal(state(closeCall(worst)), "glitch");
  assert.equal(state(closeCall(rollPool(3, "", PLAIN, loaded(1, 1, 5)))), "fine");
});

test("dice that are added up have no glitches", () => {
  const r = rollSum(3, "", loaded(1, 1, 4));
  assert.deepEqual([r.hits, state(r), r.sum], [6, "fine", true]);
});

test("SR6 p. 48: a hit with the wild die is three, and a one on it cancels the fives", () => {
  const wild = (...dice) => rollPool(dice.length, "", PLAIN, loaded(...dice), true);
  assert.equal(wild(5, 5, 6, 2).hits, 5);
  assert.equal(wild(6, 1, 2).hits, 3);
  assert.equal(wild(1, 5, 5, 6).hits, 1);
  assert.equal(wild(4, 5, 6).hits, 2);
  assert.equal(wild(4, 5).wild, true);
  // It is one of the dice when it comes to glitches.
  assert.equal(state(wild(1, 1, 5)), "critical");
  assert.equal(state(wild(1, 1, 6)), "glitch");
  assert.equal(rollPool(0, "", PLAIN, loaded(), true).wild, undefined);
  assert.equal(rollPool(1, "", PLAIN, loaded(5)).hits, 1);
});

test("SR6 p. 111: several attacks share the dice as evenly as they can", () => {
  assert.deepEqual(split(11, 3), [4, 4, 3]);
  assert.deepEqual(split(11, 1), [11]);
  // Two kinds of attack: half for each, rounded down, and then by targets.
  assert.deepEqual(split(11, 2, true), [3, 2]);
  assert.deepEqual(split(2, 3), [1, 1, 0]);
  // p. 47: Anticipation doubles the dice first.
  assert.deepEqual(split(11, 3, false, true), [8, 7, 7]);
  assert.deepEqual(split(-2, 2), [0, 0]);
});
