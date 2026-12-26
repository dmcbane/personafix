import { test, beforeEach } from "node:test";
import assert from "node:assert/strict";
import * as w from "../../apps/desktop/src/lang/words.ts";

// Invented names.
const words = {
  Skill: "Fertigkeit",
  "Force @spirit": "Kraftstufe",
  "Needs {what}": "Braucht {what}",
  " or ": " oder ",
  "{n} point left | {n} points left": { one: "Noch {n} Punkt", other: "Noch {n} Punkte" },
};
const names = { "skills/skills": { Baking: "Ährenkunde", Juggling: "Balancieren" } };

beforeEach(() => w.use("en", {}));

test("English is what is written in the code", () => {
  assert.equal(w.t("Skill {name}", { name: "Baking" }), "Skill Baking");
  assert.equal(w.tIn("spirit", "Force"), "Force");
  assert.equal(w.tn(1, "{n} point left", "{n} points left"), "1 point left");
  assert.equal(w.tn(12345, "{n} point left", "{n} points left"), "12345 points left");
  assert.equal(w.num(12345), (12345).toLocaleString());
  assert.equal(w.name("skills/skills", "Baking"), "Baking");
  const list = ["b", "a"];
  assert.equal(w.sorted(list, (x) => x), list);
});

test("another language says it with its words, names and numbers", () => {
  w.use("de", words);
  w.setNames(names);
  assert.equal(w.t("Skill"), "Fertigkeit");
  assert.equal(w.tIn("spirit", "Force"), "Kraftstufe");
  assert.equal(w.t("Force"), "Force");
  assert.equal(w.tn(1, "{n} point left", "{n} points left"), "Noch 1 Punkt");
  assert.equal(w.tn(2, "{n} point left", "{n} points left"), "Noch 2 Punkte");
  assert.equal(w.num(12345.5), "12.345,5");
  assert.equal(w.t("Costs {x}", { x: 1234.5 }), "Costs 1234,5");
  assert.equal(w.name("skills/skills", "Baking"), "Ährenkunde");
  assert.equal(w.name(["gear/gears", "skills/skills"], "Baking"), "Ährenkunde");
  assert.equal(w.name("gear/gears", "Baking"), "Baking");
  assert.deepEqual(w.sorted(["Juggling", "Baking"], (n) => w.name("skills/skills", n)), ["Baking", "Juggling"]);
});

test("the search finds both names", () => {
  w.use("de", words);
  w.setNames(names);
  const baking = ["Baking", w.name("skills/skills", "Baking")];
  assert.ok(w.finds("ähren", ...baking) && w.finds("bak", ...baking) && w.finds("", ...baking));
  assert.ok(!w.finds("jug", ...baking));
});

test("what is filled in is never read again", () => {
  assert.equal(w.t("{a} and {b}", { a: "{b}", b: "2" }), "{b} and 2");
  assert.equal(w.t("{a} and {c}", { a: 1 }), "1 and {c}");
});

test("what was picked can be of any kind", () => {
  w.use("de", words);
  w.setNames({ ...names, "": { Baking: "Ährenkunde" } });
  assert.deepEqual(["Baking", "Skill", "My own"].map(w.anything), ["Ährenkunde", "Fertigkeit", "My own"]);
  assert.equal(w.anything("Baking + Skill"), "Ährenkunde + Fertigkeit");
});

test("messages from Rust are said with their parts", () => {
  const said = {
    english: "Needs Baking or Skill",
    template: "Needs {what}",
    args: { what: { list: [{ name: "Baking", kind: "skills/skills" }, { word: "Skill" }], with: "or" } },
  };
  const left = (n) => ({ english: `${n} points left`, template: "{n} points left", one: "{n} point left", args: { n } });
  assert.equal(w.said(said), "Needs Baking or Skill");
  assert.equal(w.said("As it is"), "As it is");
  w.use("de", words);
  w.setNames(names);
  assert.equal(w.said(said), "Braucht Ährenkunde oder Fertigkeit");
  assert.equal(w.said(left(1)), "Noch 1 Punkt");
  assert.equal(w.said({ english: "As it is" }), "As it is");
  assert.equal(w.said({ english: "Costs 0.50", template: "Costs {x}", args: { x: { number: 0.5, digits: 2 } } }), "Costs 0,50");
});

test("the marked language marks everything that goes through here", () => {
  w.use(w.MARKED, {});
  assert.equal(w.t("Raise {name}", { name: w.name("skills/skills", "Baking") }), "⟦Raise ⟧⟦Baking⟧");
  assert.equal(w.t("Raise {name}", { name: "Baking" }), "⟦Raise ⟧Baking");
  assert.equal(w.tn(2, "{n} point", "{n} points"), "2⟦ points⟧");
  assert.equal(w.t(""), "");
});

test("a sentence can be filled with more than text", () => {
  const span = { a: 1 };
  assert.deepEqual(w.piecesOf("Costs {x} now", { x: span }), ["Costs ", span, " now"]);
  w.use(w.MARKED, {});
  assert.deepEqual(w.piecesOf("Costs {x}", { x: span }), ["⟦Costs ⟧", span]);
});
