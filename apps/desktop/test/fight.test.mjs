// The order of a fight. SR4: 20th Anniversary p. 144-145. SR5: core p. 159-160. SR6: core p. 106-107.
import assert from "node:assert/strict";
import test from "node:test";
import { copies, done, goOn, isDown, NEW_FIGHTER, order, roll, scoreOf, start, takeBack, typed, wounds } from "../src/fight.ts";

const who = (id, more = {}) => ({ ...NEW_FIGHTER, id, name: id, initiative: 8, dice: 1, physical_boxes: 10, stun_boxes: 9, ...more });
const fight = (...fighters) => ({ round: 1, pass: 1, fighters });
const own = (edition) => (f) => ({ ...f, initiative: f.initiative - (edition === "SR6" ? 0 : wounds(f)) });
const names = (edition, f) => order(edition, f, own(edition)).map((o) => o.fighter.id);
/** Lets whoever is next act, and says who it was. */
const play = (edition, f) => {
  const first = order(edition, f, own(edition)).find((o) => !o.fighter.acted);
  return [first?.fighter.id, done(edition, f, first.fighter.id, own(edition))];
};

test("SR5: each pass takes 10, until nobody has a score above 0", () => {
  let f = fight(who("slow", { rolled: 2 }), who("fast", { initiative: 11, rolled: 11 }), who("mid", { initiative: 7, rolled: 9 }));
  const acted = [];
  for (let i = 0; i < 6; i++) {
    const [name, next] = play("SR5", f);
    acted.push(name);
    f = next;
  }
  assert.deepEqual(acted, ["fast", "mid", "slow", "fast", "mid", "fast"]);
  // A new turn, for which everybody rolls again.
  assert.deepEqual([f.round, f.pass, f.fighters.map((x) => x.rolled)], [2, 1, [null, null, null]]);
});

test("SR4: the passes that someone has decide, and the score stays", () => {
  let f = fight(who("one", { rolled: 5 }), who("three", { dice: 3, rolled: 1 }));
  const acted = [];
  for (let i = 0; i < 4; i++) {
    const [name, next] = play("SR4", f);
    acted.push(`${name} ${f.pass}`);
    f = next;
  }
  assert.deepEqual(acted, ["one 1", "three 1", "three 2", "three 3"]);
  assert.equal(f.round, 2);
});

test("SR6: one pass, and nobody rolls again", () => {
  let f = fight(who("a", { rolled: 2 }), who("b", { rolled: 6, dice: 4 }));
  for (const name of ["b", "a"]) {
    const [acted, next] = play("SR6", f);
    assert.equal(acted, name);
    f = next;
  }
  assert.deepEqual([f.round, f.pass, f.fighters.map((x) => x.rolled)], [2, 1, [2, 6]]);
  assert.ok(f.fighters.every((x) => !x.acted));
});

test("a tie goes to Edge, then to Reaction and Intuition", () => {
  const f = fight(who("a", { rolled: 1, edge: 2, reaction: 6 }), who("b", { rolled: 1, edge: 3 }), who("c", { rolled: 1, edge: 2, reaction: 6, intuition: 4 }));
  assert.deepEqual(names("SR5", f), ["b", "c", "a"]);
  const same = fight(who("a", { rolled: 1 }), who("b", { rolled: 1 }));
  assert.deepEqual(order("SR5", same, own("SR5")).map((o) => o.tied), [true, true]);
});

test("SR4 p. 145: a tie goes to Edge, then to Initiative and Reaction", () => {
  const f = fight(who("a", { rolled: 3, reaction: 9 }), who("b", { initiative: 9, rolled: 2 }));
  assert.deepEqual(names("SR4", f), ["b", "a"]);
});

test("wounds change the order at once", () => {
  const f = fight(who("ganger", { initiative: 9, rolled: 4 }), who("runner", { rolled: 4 }));
  assert.deepEqual(names("SR4", f), ["ganger", "runner"]);
  f.fighters[0].stun = 6;
  assert.deepEqual(names("SR4", f), ["runner", "ganger"]);
  assert.equal(wounds({ physical: 5, stun: 3 }), 2);
});

test("who is down, out or hasn't rolled doesn't act", () => {
  const f = fight(who("down", { rolled: 9, stun: 9 }), who("out", { rolled: 9, out: true }), who("late"), who("up", { rolled: 1 }));
  assert.deepEqual(names("SR5", f), ["up"]);
  assert.ok(isDown(who("one track", { stun_boxes: 0, physical: 10 })));
  assert.ok(!isDown(who("one track", { stun_boxes: 0 })));
});

test("what a player rolled at the table can be typed", () => {
  const f = typed("SR5", { ...fight(who("a")), pass: 2 }, "a", 5, own("SR5"));
  assert.equal(scoreOf("SR5", f.fighters[0], own("SR5")(f.fighters[0]), 2), 5);
  assert.equal(f.fighters[0].rolled, 7);
});

test("everybody who hasn't rolled does, by the dice of the edition", () => {
  const sixes = (n) => Array(n).fill(6);
  const f = fight(who("a", { dice: 2 }), who("b", { rolled: 1 }), who("c", { out: true }));
  assert.deepEqual(roll("SR5", f, own("SR5"), sixes).fighters.map((x) => x.rolled), [12, 1, null]);
  // SR4 rolls the Initiative and counts hits.
  assert.deepEqual(roll("SR4", f, own("SR4"), sixes).fighters.map((x) => x.rolled), [8, 1, null]);
});

test("when nobody is left to act in a pass, the fight still goes on", () => {
  // The last one of the second pass was taken away.
  const f = { ...fight(who("a", { rolled: 1, acted: true })), pass: 2 };
  assert.deepEqual([goOn("SR4", f, own("SR4")).round, goOn("SR4", f, own("SR4")).pass], [2, 1]);
  // Nobody has a score above 0.
  assert.equal(goOn("SR5", fight(who("a", { initiative: 0, rolled: 0 })), own("SR5")).round, 2);
  const waits = fight(who("a", { rolled: 1 }));
  assert.equal(goOn("SR5", waits, own("SR5")), waits);
});

test("a fight starts anew with everybody in it, and their damage", () => {
  const f = start({ round: 4, pass: 2, fighters: [who("a", { rolled: 3, acted: true, physical: 2 })] });
  assert.deepEqual([f.round, f.pass, f.fighters[0].rolled, f.fighters[0].acted, f.fighters[0].physical], [1, 1, null, false, 2]);
});

test("scores that were said before the fight begins count in it", () => {
  const f = start({ round: 0, pass: 1, fighters: [who("a", { rolled: 3 }), who("b")] });
  assert.deepEqual(f.fighters.map((x) => x.rolled), [3, null]);
});

test("taking back a turn only takes back the turn", () => {
  const before = fight(who("a", { rolled: 1 }), who("b", { rolled: 1, acted: true }), who("c", { rolled: 0 }));
  const after = done("SR5", { ...before, fighters: before.fighters.map((f) => ({ ...f, acted: f.id !== "a" })) }, "a", own("SR5"));
  assert.equal(after.round, 2);
  // Since then: damage, a note, one is gone and one is new.
  const [a, b] = after.fighters;
  const now = { ...after, fighters: [{ ...a, physical: 4, notes: "hides" }, { ...b, out: true, rolled: 9 }, who("new", { rolled: 2 })] };
  const back = takeBack(before, now);
  assert.deepEqual([back.round, back.pass], [1, 1]);
  assert.deepEqual(back.fighters, [
    { ...a, physical: 4, notes: "hides", rolled: 1, acted: false }, { ...b, out: true, rolled: 1, acted: true }, who("new", { rolled: 2 }),
  ]);
});

test("several of one kind are numbered on", () => {
  let n = 0;
  const id = () => `id${n++}`;
  const three = copies(who("Goose"), 3, [], id);
  assert.deepEqual(three.map((f) => f.name), ["Goose 1", "Goose 2", "Goose 3"]);
  assert.deepEqual(copies(who("Goose"), 1, three, id).map((f) => f.name), ["Goose 4"]);
  assert.deepEqual(copies(who("Swan"), 1, three, id).map((f) => f.name), ["Swan"]);
  assert.equal(new Set(three.map((f) => f.id)).size, 3);
});
