// Saving after a moment without changes, for several things at once.
import assert from "node:assert/strict";
import test from "node:test";
import { saver } from "../src/store/saver.ts";

const wait = (ms) => new Promise((r) => setTimeout(r, ms));

test("only the last change of each is saved", async () => {
  const saved = [];
  const s = saver(20, () => {});
  for (const n of [1, 2, 3]) s.later("a", async () => void saved.push(`a${n}`));
  s.later("b", async () => void saved.push("b1"));
  await wait(60);
  assert.deepEqual(saved, ["a3", "b1"]);
});

test("what waits is saved at once when asked, one after the other", async () => {
  const saved = [];
  const s = saver(10_000, () => {});
  s.later("a", async () => { await wait(20); saved.push("a"); });
  s.later("b", async () => void saved.push("b"));
  await s.now();
  assert.deepEqual(saved, ["a", "b"]);
  await s.now();
  assert.equal(saved.length, 2);
});

test("a change that can't be saved is said until it is, and tried again", async () => {
  const told = [];
  const saved = [];
  let full = true;
  const s = saver(10_000, (err) => told.push(err));
  s.later("a", async () => {
    if (full) throw "full";
    saved.push("a");
  });
  s.later("b", async () => void saved.push("b"));
  assert.equal(await s.now(), false);
  // That b was saved doesn't hide it.
  assert.deepEqual([told, saved], [["full", "full"], ["b"]]);
  full = false;
  assert.equal(await s.now(), true);
  assert.deepEqual([told.at(-1), saved], [null, ["b", "a"]]);
  assert.equal(await s.now(), true);
  assert.equal(saved.length, 2);
});

test("an old change is never saved over a newer one", async () => {
  const saved = [];
  const s = saver(10_000, () => {});
  s.later("a", async () => { await wait(20); throw "busy"; });
  const first = s.now();
  s.later("a", async () => { await wait(20); saved.push("new"); });
  const second = s.now();
  await wait(30);
  await Promise.all([first, second, s.now()]);
  assert.deepEqual(saved, ["new"]);
});
