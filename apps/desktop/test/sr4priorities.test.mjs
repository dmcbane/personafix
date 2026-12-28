// SR4 by priorities: what each letter gives, for the builder. None of the numbers are from a book.
import assert from "node:assert/strict";
import test from "node:test";
import { firstTalent, specialPoints, talentAt } from "../src/store/sr4Priorities.ts";

const table = {
  heritage: { A: { Human: 9, Ork: 7 }, B: { Human: 7 }, E: { Human: 0 } },
  sapient: { A: 3 },
  talents: { A: [{ tradition: "Magician", rating: 4, spells: 6, forms: 0 }], C: [{ tradition: "Adept", rating: 2, spells: 0, forms: 0 }] },
  attributes: {}, skills: {}, contacts: {}, contactPoints: 4, knack: "D",
};
const who = (metatype, category = "Metahuman", metavariant = null) => ({ metatype, category, metavariant });

test("a letter says who can be had, and with how many points", () => {
  assert.equal(specialPoints(table, who("Human"), "A"), 9);
  assert.equal(specialPoints(table, who("Human"), "E"), 0);
  assert.equal(specialPoints(table, who("Ork"), "B"), null);
});

test("a metavariant gets a letter less, and nothing is below the last", () => {
  assert.equal(specialPoints(table, who("Human", "Metahuman", "Mossy"), "A"), 7);
  assert.equal(specialPoints(table, who("Human", "Metahuman", "Mossy"), "E"), null);
});

test("sapient critters share a column, and others can't be had", () => {
  assert.equal(specialPoints(table, who("Walrus", "Sapient Critter"), "A"), 3);
  assert.equal(specialPoints(table, who("Walrus", "Sapient Critter"), "B"), null);
  assert.equal(specialPoints(table, who("Ghost", "Special"), "A"), null);
});

test("a talent stays if the letter has it", () => {
  assert.equal(talentAt(table, "A", "Magician").rating, 4);
  assert.equal(talentAt(table, "C", "Magician"), undefined);
  assert.equal(firstTalent(table, "C", "Magician"), "Adept");
  assert.equal(firstTalent(table, "A", "Magician"), "Magician");
  assert.equal(firstTalent(table, "E", "Magician"), null);
});
