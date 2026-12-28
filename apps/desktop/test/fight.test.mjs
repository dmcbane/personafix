// The order of a fight. SR4: 20th Anniversary p. 144-145. SR5: core p. 159-160. SR6: core p. 106-107.
import assert from "node:assert/strict";
import test from "node:test";
import { another, copies, dicePool, done, enlist, flees, goOn, isDown, monitorOf, NEW_FIGHTER, order, roll, scoreOf, start, takeBack, typed, withAttribute, withRank, without, wounds } from "../src/fight.ts";

const who = (id, more = {}) => ({ ...NEW_FIGHTER, id, name: id, initiative: 8, dice: 1, physical_boxes: 10, stun_boxes: 9, ...more });
const fight = (...fighters) => ({ round: 1, pass: 1, fighters, squads: [], foes: [] });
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

const squad = (more = {}) => ({ id: "s", name: "Pond", rating: 2, size: 3, edge_spent: 0, edge_round: 0, ...more });

test("a group rolls once, and its lieutenant for themselves", () => {
  let n = 0;
  const rising = (count) => Array.from({ length: count }, () => ++n);
  const f = { ...fight(who("a", { squad: "s" }), who("lead", { squad: "s", lieutenant: true }), who("b", { squad: "s", stun: 6 }), who("other")), squads: [squad()] };
  assert.deepEqual(roll("SR5", f, own("SR5"), rising).fighters.map((x) => x.rolled), [1, 2, 1, 3]);
  // Someone who joins later has the group's roll.
  const later = { ...f, fighters: [{ ...f.fighters[0], rolled: 4 }, f.fighters[2]] };
  assert.deepEqual(roll("SR5", later, own("SR5"), rising).fighters.map((x) => x.rolled), [4, 4]);
});

test("a lieutenant goes before the own group in SR4 and SR5, if the score is the same", () => {
  const same = { rolled: 2, squad: "s" };
  const f = { ...fight(who("a", { ...same, reaction: 5 }), who("b", same), who("lead", { ...same, lieutenant: true })), squads: [squad()] };
  for (const edition of ["SR4", "SR5"]) assert.deepEqual(names(edition, f), ["lead", "a", "b"]);
  assert.equal(order("SR5", f, own("SR5"))[0].tied, false);
  assert.deepEqual(names("SR6", f), ["a", "b", "lead"]);
  // Not before somebody of another group whose score is higher.
  f.fighters.push(who("runner", { rolled: 3 }));
  assert.deepEqual(names("SR5", f), ["runner", "lead", "a", "b"]);
});

test("when a group gives up depends on the edition", () => {
  // Rating, how many there were, how many are left.
  const gives = (edition, rating, size, left) => flees(edition, squad({ rating, size }), left);
  // SR4A p. 281: more than a quarter, half, three quarters; never.
  assert.deepEqual([gives("SR4", 0, 4, 3), gives("SR4", 0, 4, 2), gives("SR4", 2, 4, 2), gives("SR4", 2, 4, 1)], [false, true, false, true]);
  assert.deepEqual([gives("SR4", 4, 4, 1), gives("SR4", 4, 5, 1), gives("SR4", 5, 5, 1)], [false, true, false]);
  // SR5 p. 380: the first one; more than a quarter, half; never.
  assert.deepEqual([gives("SR5", 0, 9, 9), gives("SR5", 0, 9, 8), gives("SR5", 2, 4, 3), gives("SR5", 2, 4, 2)], [false, true, false, true]);
  assert.deepEqual([gives("SR5", 4, 4, 2), gives("SR5", 4, 4, 1), gives("SR5", 6, 9, 1)], [false, true, false]);
  // SR6 p. 204, with other ratings.
  assert.deepEqual([gives("SR6", 0, 9, 8), gives("SR6", 4, 4, 3), gives("SR6", 4, 4, 2)], [true, false, true]);
  assert.deepEqual([gives("SR6", 7, 4, 2), gives("SR6", 7, 4, 1), gives("SR6", 8, 9, 1)], [false, true, false]);
  // Nobody is left to run.
  assert.equal(gives("SR4", 0, 4, 0), false);
});

const goose = { id: "g", name: "Goose", category: "Pond", rating: 2, lieutenant: false, initiative: 7, dice: 2, boxes: 11, attributes: [{ code: "REA", natural: 3, value: 5 }, { code: "INT", natural: 2, value: 2 }], skills: [], lines: [] };

test("opponents of one kind and rating join the same group", () => {
  let n = 0;
  const id = () => `id${n++}`;
  const empty = { round: 0, pass: 1, fighters: [], squads: [], foes: [] };
  let f = enlist(empty, goose, 3, id);
  f = enlist(f, { ...goose, name: "Swan", lieutenant: true, initiative: 9 }, 1, id);
  assert.deepEqual(f.squads.map(({ name, rating, size }) => [name, rating, size]), [["Pond", 2, 4]]);
  assert.deepEqual(f.fighters.map((x) => x.name), ["Goose 1", "Goose 2", "Goose 3", "Swan"]);
  const [one, , , lead] = f.fighters;
  assert.deepEqual([one.initiative, one.dice, one.physical_boxes, one.stun_boxes, one.reaction, one.intuition], [7, 2, 11, 0, 5, 2]);
  assert.ok(one.squad === lead.squad && lead.lieutenant && one.against);
  // Each has a block of its own to change.
  one.block.lines.push("x");
  assert.equal(f.fighters[1].block.lines.length, 0);
  assert.equal(enlist(f, { ...goose, rating: 3 }, 1, id).squads.length, 2);
  // Without a group there is no name for it but the own one.
  assert.equal(enlist(empty, { ...goose, category: "" }, 1, id).squads[0].name, "Goose");
});

test("one more of the same comes fresh, and who is gone still counts for the group", () => {
  let n = 0;
  const id = () => `id${n++}`;
  let f = enlist({ round: 2, pass: 1, fighters: [], squads: [], foes: [] }, goose, 2, id);
  f.fighters[0] = { ...f.fighters[0], physical: 5, acted: true, rolled: 3, out: true };
  f = another(f, f.fighters[0].id, id);
  const last = f.fighters.at(-1);
  assert.deepEqual([last.name, last.physical, last.acted, last.rolled, last.out, f.squads[0].size], ["Goose 3", 0, false, null, false, 3]);
  assert.notEqual(last.block, f.fighters[0].block);
  f = without(f, last.id);
  assert.deepEqual([f.fighters.length, f.squads[0].size], [2, 3]);
  // Before the fight it was only a wrong click.
  assert.equal(without({ ...f, round: 0 }, f.fighters[0].id).squads[0].size, 2);
  const none = without(without(f, f.fighters[0].id), f.fighters[1].id);
  assert.deepEqual([none.fighters, none.squads], [[], []]);
});

test("an attribute takes with it what is worked out from it, unless that was changed by hand", () => {
  const plain = { ...goose, attributes: ["BOD", "REA", "INT", "WIL"].map((code) => ({ code, natural: 3, value: 3 })), initiative: 6, boxes: 10 };
  const quick = withAttribute("SR5", plain, "REA", 5);
  assert.deepEqual([quick.initiative, quick.boxes, quick.attributes[1].value], [8, 10, 5]);
  assert.equal(withAttribute("SR5", plain, "BOD", 6).boxes, 11);
  assert.equal(withAttribute("SR5", { ...plain, boxes: 12, initiative: 9 }, "BOD", 6).boxes, 12);
  // One that it didn't have.
  assert.equal(withAttribute("SR5", plain, "MAG", 4).attributes.at(-1).value, 4);
  assert.equal(withAttribute("SR5", withAttribute("SR5", plain, "MAG", 4), "MAG", 0).attributes.length, 4);
});

test("the monitor of an SR6 lieutenant follows their rating, unless it was changed by hand", () => {
  const plain = { ...goose, rating: 4, attributes: ["BOD", "WIL"].map((code) => ({ code, natural: 3, value: 3 })), boxes: 10 };
  const lead = withRank("SR6", plain, { lieutenant: true });
  assert.deepEqual([lead.boxes, withRank("SR6", lead, { rating: 6 }).boxes, withRank("SR6", lead, { lieutenant: false }).boxes], [14, 16, 10]);
  assert.equal(withAttribute("SR6", lead, "BOD", 6).boxes, 15);
  assert.equal(withRank("SR6", { ...plain, boxes: 12 }, { lieutenant: true }).boxes, 12);
  assert.equal(withRank("SR5", plain, { lieutenant: true }).boxes, 10);
});

test("who comes later joins the group even if a lieutenant has raised its rating", () => {
  let n = 0;
  const id = () => `id${n++}`;
  let f = enlist({ round: 1, pass: 1, fighters: [], squads: [], foes: [] }, goose, 2, id);
  f = { ...f, squads: [{ ...f.squads[0], rating: 3 }] };
  f = enlist(f, goose, 1, id);
  assert.deepEqual(f.squads.map((s) => [s.rating, s.size]), [[3, 3]]);
  // One whose own rating is that is of another kind.
  assert.equal(enlist(f, { ...goose, rating: 3 }, 1, id).squads.length, 2);
});

test("dice of a skill come from the attribute with augmentations", () => {
  const skill = { name: "Honking", group: false, rating: 3, note: "", attribute: "REA" };
  assert.equal(dicePool(goose, skill), 8);
  assert.equal(dicePool(goose, { ...skill, attribute: "" }), null);
});

test("grunts have one monitor, and SR6 counts their wounds by twos", () => {
  assert.equal(monitorOf("SR5", { body: 3, willpower: 6, rating: 4, lieutenant: true }), 11);
  assert.equal(monitorOf("SR6", { body: 5, willpower: 2, rating: 4, lieutenant: true }), 15);
  assert.equal(monitorOf("SR6", { body: 5, willpower: 2, rating: 4, lieutenant: false }), 11);
  const hurt = { physical: 5, stun: 0 };
  assert.deepEqual([wounds(hurt), wounds(hurt, 2)], [1, 2]);
});

test("a new fight has a first round again for Edge, and takes back only the turn", () => {
  const f = { ...fight(who("a", { squad: "s" })), round: 3, squads: [squad({ edge_spent: 1, edge_round: 1 })], foes: ["x"] };
  assert.deepEqual([start(f).squads[0].edge_round, start(f).squads[0].edge_spent, start(f).foes], [0, 1, ["x"]]);
  const before = { ...f, squads: [squad()] };
  assert.equal(takeBack(before, f).squads[0].edge_spent, 1);
});

test("a fight starts anew with everybody in it, and their damage", () => {
  const f = start({ round: 4, pass: 2, fighters: [who("a", { rolled: 3, acted: true, physical: 2 })], squads: [], foes: [] });
  assert.deepEqual([f.round, f.pass, f.fighters[0].rolled, f.fighters[0].acted, f.fighters[0].physical], [1, 1, null, false, 2]);
});

test("scores that were said before the fight begins count in it", () => {
  const f = start({ round: 0, pass: 1, fighters: [who("a", { rolled: 3 }), who("b")], squads: [], foes: [] });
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
