// Hosts and IC. SR4: 20th Anniversary p. 236-238. SR5: core p. 246-248. SR6: core p. 185-187.
import assert from "node:assert/strict";
import test from "node:test";
import { NEW_FIGHTER, NO_FIGHT, goOn, start } from "../src/fight.ts";
import { attack, attributesOdd, cut, defenseOf, hostOf, launch, said, unable, withHost, withRating, wounded } from "../src/host.ts";

let last = 0;
const id = () => String(++last);
const goose = (kind = "Goose", more = {}) => ({ kind, defense: "INT Firewall", limit: "Attack", effect: "", source: "", page: "", rating: 0, program: "", program_rating: 0, ...more });
const with_ = (edition, more = {}) => ({ ...NO_FIGHT, host: { ...hostOf(edition, "Pond"), ...more } });
const now = (f) => ({ ...f });
const RATED = { rating: 5, attack: 6, sleaze: 5, data_processing: 8, firewall: 7 };

test("the attributes are the rating and up to 3 more, in any order", () => {
  assert.equal(attributesOdd({ ...hostOf("SR5", ""), ...RATED }), false);
  assert.equal(attributesOdd({ ...hostOf("SR5", ""), ...RATED, attack: 7 }), true);
  const raised = withRating({ ...hostOf("SR5", ""), ...RATED }, 6);
  assert.deepEqual([raised.rating, raised.attack, raised.sleaze, raised.data_processing, raised.firewall], [6, 7, 6, 9, 8]);
  assert.equal(attributesOdd(hostOf("SR6", "")), false);
});

test("IC has its numbers from the host, and follows it", () => {
  const numbers = (edition, more, ic) => {
    const f = launch(edition, with_(edition, more), goose("Goose", ic), id).fighters[0];
    return [f.initiative, f.dice, f.physical_boxes, f.stun_boxes, f.against, f.squad];
  };
  assert.deepEqual(numbers("SR5", RATED), [13, 4, 11, 0, true, null]);
  assert.deepEqual(numbers("SR6", RATED), [16, 3, 10, 0, true, null]);
  assert.deepEqual(numbers("SR4", { response: 5, system: 3, firewall: 4 }, { rating: 4 }), [9, 3, 10, 0, true, null]);
  const f = launch("SR5", with_("SR5", RATED), goose(), id);
  const changed = withHost("SR5", f, withRating(f.host, 6));
  assert.deepEqual([changed.fighters[0].initiative, changed.fighters[0].physical_boxes], [15, 11]);
});

test("the dice of an attack", () => {
  const five = { ...hostOf("SR5", ""), ...RATED };
  assert.deepEqual(attack("SR5", five, goose()), { dice: 10, limit: 6, rating: null });
  assert.deepEqual(attack("SR6", five, goose("Goose", { limit: "" })), { dice: 10, limit: null, rating: 11 });
  assert.deepEqual(attack("SR4", hostOf("SR4", ""), goose("Goose", { limit: "", rating: 4, program_rating: 3 })), { dice: 7, limit: null, rating: null });
  assert.equal(said("{Icon: Attack} and {Icon: Rating}, {Icon: Data Processing}", five), "6 and 5, 8");
  // What isn't known stays to be seen.
  assert.equal(said("{Icon: Feathers}", five), "{Icon: Feathers}");
});

test("one of each kind, one in a turn at its beginning, and no more than the rating", () => {
  for (const edition of ["SR5", "SR6"]) {
    let f = with_(edition, { ...RATED, rating: 2 });
    assert.equal(unable(edition, f, "Goose"), "");
    // Some can run before the fight.
    f = launch(edition, f, goose(), id);
    assert.equal(unable(edition, f, "Goose"), "there");
    assert.equal(unable(edition, f, "Duck"), "");
    f = start({ ...f, fighters: [{ ...f.fighters[0], rolled: 9 }] });
    f = launch(edition, f, goose("Duck"), id);
    assert.equal(unable(edition, f, "Swan"), "full");
    f = { ...f, host: { ...f.host, rating: 5 } };
    assert.equal(unable(edition, f, "Swan"), "launched");
    f = { ...f, fighters: f.fighters.map((x) => ({ ...x, rolled: 9, acted: true })), round: 2 };
    assert.equal(unable(edition, f, "Swan"), "late");
    f = { ...f, fighters: f.fighters.map((x) => ({ ...x, acted: false })) };
    assert.equal(unable(edition, f, "Swan"), "");
  }
  assert.equal(unable("SR4", launch("SR4", with_("SR4"), goose(), id), "Goose"), "");
});

test("crashed IC is gone, and can come again in the next turn", () => {
  let f = launch("SR5", with_("SR5", RATED), goose(), id);
  f = start(f);
  f = { ...f, fighters: f.fighters.map((x) => ({ ...x, physical: x.physical_boxes, rolled: 9 })) };
  assert.equal(unable("SR5", f, "Goose"), "");
  f = launch("SR5", f, goose(), id);
  assert.deepEqual(f.fighters.map((x) => [x.name, x.physical]), [["Goose IC", 0]]);
  f = { ...f, fighters: f.fighters.map((x) => ({ ...x, physical: x.physical_boxes })) };
  assert.equal(unable("SR5", f, "Goose"), "launched");
  f = goOn("SR5", f, now);
  assert.deepEqual([f.round, unable("SR5", f, "Goose")], [2, ""]);
});

test("in SR4 several can be alike, and each has its number", () => {
  let f = with_("SR4");
  for (let i = 0; i < 2; i++) f = launch("SR4", f, goose("Goose", { rating: 3 }), id);
  assert.deepEqual(f.fighters.map((x) => x.name), ["Goose IC", "Goose IC 2"]);
});

test("only in SR4 does damage take dice from IC", () => {
  const hurt = { ...NEW_FIGHTER, physical: 6, ic: goose() };
  assert.deepEqual(["SR4", "SR5", "SR6"].map((e) => wounded(e, hurt)), [2, 0, 0]);
  assert.deepEqual(["SR4", "SR5", "SR6"].map((e) => wounded(e, { ...hurt, ic: null })), [2, 2, 2]);
  assert.equal(wounded("SR6", { ...hurt, ic: null, squad: "a" }), 3);
});

test("SR4: what a node rolls to throw somebody out", () => {
  const f = launch("SR4", with_("SR4", { response: 4, system: 3, firewall: 5 }), goose(), id);
  assert.equal(cut(f), 9);
  assert.equal(cut({ ...f, host: { ...f.host, alert: "general" } }), 9);
  // The bonus is against the one that it knows.
  assert.equal(cut({ ...f, host: { ...f.host, alert: "restricted" } }), 13);
});

test("what a character defends with, by sheet", () => {
  const sheet = (edition, more) => ({ base: { edition }, computed_attributes: { willpower: 3, intuition: 5, logic: 2, charisma: 1 }, matrix: { pools: [], devices: [] }, sr6: null, ...more });
  const five = sheet("SR5", { matrix: { pools: [{ name: "INT Firewall Defense", dice: 9 }], devices: [] } });
  assert.deepEqual([defenseOf(five, "INT Firewall"), defenseOf(five, "WIL Sleaze")], [9, null]);
  const six = sheet("SR6", { sr6: { matrix: { persona: { attributes: [{ name: "Firewall", value: 4 }, { name: "Data Processing", value: 2 }] } } } });
  assert.deepEqual([defenseOf(six, "INT Firewall"), defenseOf(six, "WIL Data Processing"), defenseOf(six, "WIL Attack")], [9, 5, null]);
  assert.equal(defenseOf(sheet("SR6", { sr6: { matrix: { persona: null } } }), "INT Firewall"), null);
  // SR4 has one defense for all.
  const four = sheet("SR4", { matrix: { pools: [], devices: [{ active: true, attributes: [{ name: "Response", value: 3 }, { name: "Firewall", value: 4 }] }] } });
  assert.deepEqual([defenseOf(four, ""), defenseOf(sheet("SR4"), "")], [7, null]);
});
