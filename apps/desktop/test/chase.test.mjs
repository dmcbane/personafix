// Chases. SR4: 20th Anniversary p. 169-171. SR5: core p. 201-205. SR6 has no such rules.
import assert from "node:assert/strict";
import test from "node:test";
import { act, able, answer, diceFor, driven, eased, limitFor, NEW_CAR, nextTurn, NO_CHASE, over, shift, waysOf, winner } from "../src/chase.ts";

const car = (id, more = {}) => ({ ...NEW_CAR, id, name: id, dice: 10, handling: 4, speed: 5, accel: 2, body: 11, ...more });
const fox = (more) => car("fox", { flees: true, ...more });
const dog = (more) => car("dog", more);
const chase = (cars, more = {}) => ({ ...NO_CHASE, range: 2, cars, ...more });
const of = (c, id) => c.cars.find((x) => x.id === id);
const go = (edition, c, id, action, more = {}) => act(edition, c, { car: id, action, hits: 0, against: 0, threshold: 1, target: "", ...more });

test("SR4: the dice for the test that opens a turn", () => {
  // Two against one: 4 - 2 for the two, 2 - 4 for the one, which is 25 faster.
  const c = chase([fox({ speed: 125, bonus: 3 }), dog({ speed: 100 }), car("cat", { speed: 40 })]);
  assert.deepEqual(["fox", "dog", "cat"].map((id) => diceFor("SR4", c, id, "open")), [10 - 2 + 2 + 3, 12, 12]);
  // Whoever is out of it doesn't count.
  const alone = chase([fox({ speed: 100 }), dog({ speed: 100 }), car("cat", { gone: "crashed" })]);
  assert.equal(diceFor("SR4", alone, "fox", "open"), 10);
});

test("SR4: the slower side has fewer dice for stunts, and an uncontrolled vehicle has two fewer", () => {
  const c = chase([fox({ speed: 145 }), dog({ speed: 100, loose: 1 })]);
  assert.deepEqual([diceFor("SR4", c, "fox", "maneuver"), diceFor("SR4", c, "dog", "ram")], [10, 6]);
  assert.equal(diceFor("SR5", c, "dog", "ram"), 8);
  // The Speed of all on a side is added up (p. 171), but for the opening test the fastest count.
  const many = chase([fox({ speed: 100 }), dog({ speed: 100 }), car("cat", { speed: 100 }), car("rat", { speed: 100, gone: "crashed" })]);
  assert.deepEqual([diceFor("SR4", many, "fox", "maneuver"), diceFor("SR4", many, "dog", "maneuver")], [5, 10]);
  assert.equal(diceFor("SR4", many, "dog", "open"), 10 + 4 - 2);
});

test("SR4: the best of each side are compared, and the winner moves everybody by a step", () => {
  const c = chase([fox(), dog(), car("cat")]);
  assert.equal(winner(c, { fox: 3, dog: 1, cat: 4 }), "hunters");
  assert.equal(winner(c, { fox: 5, dog: 1, cat: 4 }), "quarry");
  assert.equal(winner(c, { fox: 4, dog: 1, cat: 4 }), "tied");
  assert.deepEqual([shift(c, 1).range, shift(c, -1).range, shift(chase(c.cars, { range: 3 }), 1).range, shift(chase(c.cars, { range: 0 }), -1).range], [3, 1, 3, 0]);
});

test("what can be done depends on the range", () => {
  const at = (edition, range) => ["breakoff", "cutoff", "maneuver", "ram", "closer", "away", "stunt"].filter((a) => able(edition, chase([fox({ range }), dog({ range })], { range }), "fox", a));
  assert.deepEqual([at("SR4", 0), at("SR4", 2), at("SR4", 3)], [["cutoff", "maneuver", "ram"], ["breakoff", "maneuver"], ["maneuver"]]);
  assert.deepEqual([at("SR5", 0), at("SR5", 1)], [["cutoff", "ram", "closer", "away", "stunt"], ["closer", "away", "stunt"]]);
  // Only the quarry does stunts, and each drives once in a turn.
  assert.equal(able("SR5", chase([fox(), dog()]), "dog", "stunt"), false);
  assert.equal(able("SR4", chase([fox({ drove: true }), dog()]), "fox", "maneuver"), false);
  // SR5 p. 203: nothing else until it is under control again. SR4 only takes dice.
  const loose = chase([fox({ loose: 1 }), dog()]);
  assert.deepEqual(["control", "stunt", "away"].map((a) => able("SR5", loose, "fox", a)), [true, false, false]);
  assert.equal(able("SR4", loose, "fox", "maneuver"), true);
});

test("SR4: whoever breaks off three turns in a row at long range is gone", () => {
  let c = chase([fox(), dog(), car("cat")]);
  const off = (hits) => (c = nextTurn("SR4", go("SR4", c, "dog", "maneuver", { hits: 9 }).chase));
  const flee = (hits) => {
    c = go("SR4", c, "fox", "breakoff", { hits, threshold: 1 }).chase;
    return of(c, "fox").broke;
  };
  // The second pursuer makes it harder by one.
  assert.equal(flee(1), 0);
  off();
  assert.equal(flee(2), 1);
  off();
  assert.equal(flee(2), 2);
  const lost = nextTurn("SR4", c);
  assert.equal(of(shift(lost, -1), "fox").broke, 0);
  off();
  assert.equal(flee(2), 3);
  assert.deepEqual([of(c, "fox").gone, over(c)], ["escaped", true]);
  // A turn without an attempt breaks the row.
  const once = go("SR4", chase([fox(), dog()]), "fox", "breakoff", { hits: 2 }).chase;
  const idle = nextTurn("SR4", go("SR4", nextTurn("SR4", once), "fox", "maneuver", { hits: 2 }).chase);
  assert.equal(of(idle, "fox").broke, 0);
});

test("SR4: a maneuver brings dice for the next opening test only", () => {
  let c = go("SR4", chase([fox(), dog()]), "fox", "maneuver", { hits: 5, threshold: 2 }).chase;
  assert.equal(of(c, "fox").bonus, 0);
  c = nextTurn("SR4", c);
  assert.equal(of(c, "fox").bonus, 3);
  assert.equal(of(nextTurn("SR4", c), "fox").bonus, 0);
});

test("SR4: the loser of a cut off can crash, whoever that is", () => {
  const c = chase([fox(), dog()], { range: 0, terrain: 2 });
  const won = go("SR4", c, "dog", "cutoff", { target: "fox", hits: 4, against: 1, threshold: 3 }).chase;
  assert.deepEqual(won.tests, [{ car: "fox", kind: "crash", threshold: 3, dice: -3 }]);
  const lost = go("SR4", c, "dog", "cutoff", { target: "fox", hits: 1, against: 2 }).chase;
  assert.deepEqual([lost.tests[0].car, lost.tests[0].dice], ["dog", -1]);
  assert.deepEqual(go("SR4", c, "dog", "cutoff", { target: "fox", hits: 2, against: 2 }).chase.tests, []);
  assert.equal(of(answer("SR4", won, 0, 2).chase, "fox").gone, "crashed");
  const saved = answer("SR4", won, 0, 3).chase;
  assert.deepEqual([of(saved, "fox").gone, saved.tests], ["", []]);
});

test("SR4: after a ram both have to stay on the road", () => {
  const { chase: c, told } = go("SR4", chase([fox(), dog()], { range: 0 }), "dog", "ram", { target: "fox", hits: 3, against: 1 });
  assert.deepEqual(c.tests, [{ car: "dog", kind: "crash", threshold: 2, dice: 0 }, { car: "fox", kind: "crash", threshold: 3, dice: 0 }]);
  assert.equal(told[0].what, "rammed4");
});

test("SR5: the environment says which limit counts", () => {
  const c = (fast) => chase([fox()], { fast });
  assert.deepEqual([limitFor("SR5", c(true), "fox", "away"), limitFor("SR5", c(false), "fox", "away")], [5, 4]);
  assert.equal(limitFor("SR5", c(true), "fox", "cutoff"), 4);
  assert.equal(limitFor("SR4", c(true), "fox", "ram"), null);
});

test("SR5: each hit above the threshold is a range, up to the Acceleration", () => {
  const c = chase([fox(), dog({ range: 3 }), car("cat", { range: 1 })]);
  const near = go("SR5", c, "dog", "closer", { hits: 5, threshold: 2 }).chase;
  assert.deepEqual([of(near, "dog").range, of(near, "cat").range], [1, 1]);
  assert.equal(of(go("SR5", c, "dog", "closer", { hits: 2, threshold: 2 }).chase, "dog").range, 3);
  // The quarry gets away from all of them.
  const far = go("SR5", c, "fox", "away", { hits: 3, threshold: 2 }).chase;
  assert.deepEqual([of(far, "dog").range, of(far, "cat").range], [3, 2]);
  assert.deepEqual(far.tests, [{ car: "dog", kind: "sight", threshold: 2, dice: 0 }]);
  assert.equal(of(answer("SR5", far, 0, 2).chase, "dog").gone, "");
  const lost = answer("SR5", far, 0, 1).chase;
  assert.deepEqual([of(lost, "dog").gone, over(lost)], ["lost", false]);
});

test("SR5: a stunt has to be followed", () => {
  const c = chase([fox(), dog({ range: 3 }), car("cat", { range: 0 })]);
  const done = go("SR5", c, "fox", "stunt", { hits: 3, threshold: 3 }).chase;
  assert.deepEqual(done.tests.map((x) => [x.car, x.kind, x.threshold]), [["dog", "follow", 3], ["cat", "follow", 3]]);
  let after = answer("SR5", done, 1, 2).chase;
  assert.equal(of(after, "cat").range, 1);
  after = answer("SR5", after, 0, 0).chase;
  assert.equal(of(after, "dog").gone, "lost");
  const failed = go("SR5", c, "fox", "stunt", { hits: 2, threshold: 3 }).chase;
  assert.deepEqual([of(failed, "fox").loose, failed.tests], [1, []]);
  // There is a turn to get it under control again.
  const later = nextTurn("SR5", failed);
  assert.deepEqual([of(later, "fox").loose, of(nextTurn("SR5", later), "fox").loose], [1, 0]);
  // The last pursuer is gone: the quarry has escaped.
  const alone = answer("SR5", go("SR5", chase([fox(), dog({ range: 3 })]), "fox", "stunt", { hits: 3, threshold: 3 }).chase, 0, 0).chase;
  assert.equal(over(alone), true);
});

test("SR5: cut off and ram", () => {
  const c = chase([fox(), dog({ range: 0 })]);
  const cut = go("SR5", c, "dog", "cutoff", { target: "fox", hits: 4, against: 2 }).chase;
  assert.deepEqual(cut.tests, [{ car: "fox", kind: "crash", threshold: 2, dice: 0 }]);
  assert.deepEqual(go("SR5", c, "dog", "cutoff", { target: "fox", hits: 1, against: 2 }).chase.tests, []);
  const { chase: hit, told } = go("SR5", c, "dog", "ram", { target: "fox", hits: 4, against: 2 });
  assert.deepEqual([hit.tests, told[0]], [[], { what: "rammed5", who: "dog", whom: "fox", n: 13, m: 6 }]);
});

test("nobody at the wheel: first uncontrolled, then a crash in SR4 and the autopilot in SR5", () => {
  for (const edition of ["SR4", "SR5"]) {
    let c = nextTurn(edition, chase([fox(), dog({ drove: true })]));
    assert.deepEqual([c.turn, of(c, "fox").loose, of(c, "dog").loose, of(c, "dog").drove], [2, 1, 0, false]);
    const caught = go(edition, c, "fox", "control", { hits: 2, threshold: 2 }).chase;
    assert.equal(of(caught, "fox").loose, 0);
    c = nextTurn(edition, go(edition, c, "fox", "control", { hits: 1, threshold: 2 }).chase);
    assert.deepEqual([of(c, "fox").gone, of(c, "fox").loose], edition === "SR4" ? ["crashed", 1] : ["", 0]);
  }
});

test("tests that are still open go with the vehicle, and an unknown vehicle changes nothing", () => {
  const c = chase([fox(), dog()], { range: 0, tests: [{ car: "fox", kind: "crash", threshold: 1, dice: 0 }, { car: "fox", kind: "crash", threshold: 1, dice: 0 }] });
  assert.deepEqual(answer("SR4", c, 0, 0).chase.tests, []);
  assert.equal(go("SR4", c, "owl", "ram", { target: "fox" }).chase, c);
});

const said = (english, args) => ({ english, template: english, args });
const pool = (name, by, dice, road, more = {}) => ({ name: said(name), dice, limit: road === null ? said("") : said("Handling", { road }), made_of: said(""), by, defense: false, ...more });
const van = {
  stats: { handling: 3, speed: 4, accel: 1, body: 16 },
  pools: [
    pool("Autopilot", "Itself", 20, null), pool("Pilot Watercraft", "Driver", null, 3), pool("Pilot Ground Craft", "Driver", 9, 3),
    pool("Pilot Ground Craft, jumped in", "Remote", 11, 5), pool("Defense, driving", "Driver", 30, null, { defense: true }),
  ],
};

test("a character's own vehicle: dice and limits of the way it is driven", () => {
  assert.deepEqual(waysOf(van).map((p) => p.name.english), ["Pilot Ground Craft", "Pilot Ground Craft, jumped in"]);
  // By hand unless something else is chosen. Wounds count, noise doesn't.
  const byHand = driven("SR5", van, "", -2, 3);
  assert.deepEqual([byHand.way, byHand.dice, byHand.handling, byHand.speed, byHand.rig], ["Pilot Ground Craft", 7, 3, 4, 0]);
  // SR5 p. 452: the rig raises Handling and Speed.
  const inside = driven("SR5", van, "Pilot Ground Craft, jumped in", -2, 3);
  assert.deepEqual([inside.dice, inside.handling, inside.speed, inside.accel, inside.body, inside.rig], [6, 5, 6, 1, 16, 2]);
  assert.equal(driven("SR5", van, "Pilot Ground Craft", -20, 0).dice, 0);
  // A drone is always steered from afar.
  const drone = { ...van, pools: [pool("Pilot Aircraft", "Remote", 8, 3)] };
  assert.equal(driven("SR5", drone, "", 0, 3).dice, 5);
  // Nobody can drive it.
  assert.equal(driven("SR5", { ...van, pools: [] }, "", 0, 0).dice, 0);
});

test("SR4: a control rig changes no limit and no Speed", () => {
  const sr4 = { ...van, stats: { ...van.stats, speed: 120 }, pools: [pool("Pilot Ground Craft", "Driver", 9, 1), pool("Pilot Ground Craft, jumped in", "Remote", 11, 3)] };
  const inside = driven("SR4", sr4, "Pilot Ground Craft, jumped in", -1, 0);
  assert.deepEqual([inside.dice, inside.speed, inside.rig], [10, 120, 0]);
});

test("SR5: jumped in, thresholds are lower by the rig, but at least 1", () => {
  assert.deepEqual([eased(fox({ rig: 2 }), 4), eased(fox({ rig: 2 }), 2), eased(fox(), 4), eased(fox({ rig: 2 }), 0)], [2, 1, 4, 0]);
  const c = chase([fox({ rig: 2 }), dog({ range: 1, rig: 1 }), car("cat", { range: 1 })]);
  const done = go("SR5", c, "fox", "stunt", { hits: 2, threshold: 4 }).chase;
  // The pursuers have the stunt's own threshold, each with their own rig.
  assert.deepEqual(done.tests.map((x) => x.threshold), [4, 4]);
  assert.equal(of(answer("SR5", done, 0, 3).chase, "dog").range, 1);
  assert.equal(of(answer("SR5", done, 1, 3).chase, "cat").range, 2);
});
