import { test } from "node:test";
import assert from "node:assert/strict";
import { check } from "./check.mjs";
import { countedKey, fromRust, fromTypeScript } from "./collect.mjs";

const keysOf = (found) => found.keys.map((k) => k.key);

test("the texts in TypeScript are found", () => {
  const found = fromTypeScript(
    "a.tsx",
    `const L = k("Light");
     const A = () => <p title={t("Raise {name}", { name })}>
       {t(open ? "Open" : "Shut")} {tn(n, "{n} point", "{n} points")} {rich("Costs {x}", { x: <b /> })}
       {tIn("spirit", "Force")} {t(theme.label)}
     </p>;`,
  );
  assert.deepEqual(keysOf(found), ["Light", "Raise {name}", "Open", "Shut", "{n} point | {n} points", "Costs {x}", "Force @spirit"]);
  assert.deepEqual(found.problems, []);
});

test("texts put together and places without a value are wrong", () => {
  const found = fromTypeScript("a.ts", "t(`Raise ${name}`);\nt('a' + b);\nt('Raise {name}', { nme: 1 });\nt('Raise {name}');");
  assert.deepEqual(found.problems.map((p) => p.split(":")[1]), ["1", "2", "3", "4"]);
});

test("the texts in Rust are found, but not those of comments and tests", () => {
  const found = fromRust(
    "a.rs",
    `// say!("No")
     let a = say!("Skill \\"{name}\\" at \\
        {n}", name = f("x, y"), n);
     say_n!(left(1, 2), "{n} point", "{n} points");
     let c = '"'; let b = s.stat("body", "Body", 1); s.t_in("vehicle", "Pilot"); s.t(&name);
     const X: &str = k("Magic"); Said::untranslated(e); block("no");
#[cfg(test)]
mod tests { fn a() { say!("Nor this"); } }`,
  );
  assert.deepEqual(keysOf(found).sort(), ["Body", "Magic", "Pilot @vehicle", 'Skill "{name}" at {n}', "{n} point | {n} points"]);
  assert.equal(found.untranslated, 1);
});

test("the labels of the house rules are found", () => {
  const found = fromRust("model/rule_table.rs", 'rules! {\n    "Prices" {\n        SkillKarma "New skill" Number Is(4), No, 0..1;\n    }\n}');
  assert.deepEqual(keysOf(found), ["Prices", "New skill"]);
});

test("the labels of the bonus guide are found", () => {
  const found = fromRust(
    "engine/bonus_guide/table.rs",
    `const fn num(path: &'static str, label: &'static str) -> Field {}
     const A: &[Row] = &[row(Sr5, "tag", "Limits", "A limit", &[num("val", "Points"), one("x", "How", WAYS)]).asks("a limit")];`,
  );
  assert.deepEqual(keysOf(found).sort(), ["A limit", "How", "Limits", "Points", "a limit"]);
  assert.deepEqual(keysOf(fromRust("engine/bonus_guide/sr6.rs", 'part("skills", "Dice for a skill", BySkill)')), ["Dice for a skill"]);
  assert.deepEqual(keysOf(fromRust("engine/bonus_guide/sr6.rs", 'Part { on: Both, ..part("dice", "Dice for all", Number) }')), ["Dice for all"]);
  assert.deepEqual(keysOf(fromRust("engine/bonus_guide/sr6.rs", 'all.part("dice", "Dice for all", Number)')), []);
  assert.deepEqual(keysOf(fromRust("engine/other.rs", 'part("skills", "Dice for a skill", BySkill)')), []);
});

test("a language's files are compared with the texts", () => {
  const keys = new Map(["A {x}", "B | b", "C", countedKey("{n} one", "{n} many")].map((k) => [k, ["a.ts:1"]]));
  const good = { "a.json": { "A {x}": "{x} a", "B | b": "b" }, "b.json": { "B | b": "b", "{n} one | {n} many": { one: "eins", other: "{n}" } } };
  assert.deepEqual(check("de", good, keys), { problems: [], missing: ["C"] });
  const bad = { "a.json": { "A {x}": "{y} a", "B | b": "", D: "d", "{n} one | {n} many": { other: "x" } }, "b.json": { "A {x}": "{x}" } };
  assert.equal(check("de", bad, keys).problems.length, 5);
});
