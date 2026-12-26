import { test } from "node:test";
import assert from "node:assert/strict";
import { join } from "node:path";
import { frontend } from "./collect.mjs";
import { look, wrapped } from "./wrap.mjs";

const path = join(frontend, "components/A.tsx");
const inside = (jsx) => wrapped(path, `import x from "y";\nconst A = () => ${jsx};\n`);
const reasons = (code) => look(path, code).left.map((l) => l.why);

test("texts and labels are wrapped, with the import", () => {
  const out = inside('<p title="Close it">\n  Not  here\n</p>');
  assert.equal(out, 'import x from "y";\nimport { t } from "../lang";\nconst A = () => <p title={t("Close it")}>\n  {t("Not  here")}\n</p>;\n');
  assert.match(inside("<h2>// Settings</h2>"), /<h2>\/\/ \{t\("Settings"\)\}<\/h2>/);
  assert.match(inside('<b>{on ? "Open" : "Shut"}</b>'), /\{on \? t\("Open"\) : t\("Shut"\)\}/);
});

test("simple sentences keep their order", () => {
  assert.match(inside("<b>{value} karma for {q.name}</b>"), /<b>\{t\("\{value\} karma for \{name\}", \{ value, name: q.name \}\)\}<\/b>/);
  assert.match(inside("<b aria-label={`Raise ${name}`} />"), /aria-label=\{t\("Raise \{name\}", \{ name \}\)\}/);
  assert.match(inside("<b>{n.toLocaleString()}</b>"), /<b>\{num\(n\)\}<\/b>/);
});

test("marks, names and values stay", () => {
  const same = '<p className="Some class"><a>✕</a><a>+</a><a>SR5</a><option value="Fire">{x}</option></p>';
  assert.ok(inside(same).includes(same));
});

test("what needs a person is listed", () => {
  assert.deepEqual(reasons("const A = () => <p>Costs <b>{x}</b> now</p>"), ["a sentence around other things"]);
  assert.deepEqual(reasons('const A = () => <p>{n === 1 ? "bonus" : "bonuses"}</p>'), ["one or many: tn()"]);
  assert.deepEqual(reasons("const A = () => <p>{all.length} things</p>"), ["words after a number: tn()"]);
  assert.deepEqual(reasons("const A = () => <option>Fire</option>"), ["an option without a value: its text is what is chosen"]);
  assert.deepEqual(reasons("const A = () => <option key={c}>{c}</option>"), ["an option without a value: its text is what is chosen"]);
  assert.deepEqual(reasons("const A = () => <p>{x ? ` (${cost} karma)` : null}</p>"), ["a piece of a sentence"]);
  assert.deepEqual(reasons('const X = [{ label: "Light" }]'), ["a constant: k() here, and t() where it is shown"]);
  assert.deepEqual(reasons("const A = () => all.map((t) => <p>Costs a lot</p>)"), ["`t` is something else here"]);
  assert.deepEqual(reasons('const A = () => <p>{x === "Open" && y}<b>Open</b></p>'), ["a shown text is compared"]);
});

test("a second run changes nothing", () => {
  const once = inside('<p title="Close it">Costs {x}</p>');
  assert.equal(wrapped(path, once), once);
});
