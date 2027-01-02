import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { COLORS, CYBER, chosen, contrast, copyOf, familyOf, isUsable, parseOwn, problemsOf, propertiesOf, THEMES, withoutTheme } from "../src/themes.ts";

const css = readFileSync(new URL("../src/index.css", import.meta.url), "utf8");
const hex = (channels) => `#${channels.trim().split(/\s+/).map((n) => Number(n).toString(16).padStart(2, "0")).join("")}`;
/** The colors of a built-in theme, as index.css has them. */
function builtIn(id) {
  const block = css.match(new RegExp(`\\[data-theme="${id}"\\] \\{([^}]*)\\}`))?.[1];
  assert.ok(block, `index.css has no theme ${id}`);
  return Object.fromEntries([...block.matchAll(/--c-([\w-]+):\s*([\d ]+);/g)].map(([, name, channels]) => [name, hex(channels)]));
}
const own = (id, name, colors = CYBER, font = null) => ({ id: `own-${id}`, name, colors, font });
const naming = (name, n) => (n === 1 ? `${name} (copy)` : `${name} (copy ${n})`);

test("every built-in theme has every color, and the editor knows them all", () => {
  const names = COLORS.map((c) => c.value).sort();
  for (const { id } of THEMES) assert.deepEqual(Object.keys(builtIn(id)).sort(), names, id);
  assert.deepEqual(CYBER, builtIn("cyber"));
});

test("the built-in themes are as readable as they were", () => {
  const hard = Object.fromEntries(THEMES.map(({ id }) => [id, problemsOf(builtIn(id)).map((p) => p.color)]));
  // Known, and not to grow. Nobody is kept from using them: even the least has more than 2.5.
  assert.deepEqual(hard, {
    cyber: ["text-dim", "green", "purple"],
    "high-contrast": ["green"],
    deuteranopia: ["text-dim", "green", "blue"],
    tritanopia: ["text-dim", "green", "purple"],
    light: ["text-dim", "green", "blue", "red", "yellow"],
  });
  for (const { id } of THEMES) {
    assert.ok(problemsOf(builtIn(id)).every((p) => p.found > 2.5), id);
    assert.ok(isUsable(builtIn(id)), id);
  }
});

test("a copy has a name and an id of its own", () => {
  const first = copyOf("Dark", { colors: CYBER, font: null }, [], naming);
  assert.deepEqual(first, own(1, "Dark (copy)"));
  const second = copyOf("Dark", first, [first], naming);
  assert.deepEqual([second.id, second.name], ["own-2", "Dark (copy 2)"]);
  // Of a copy, and after another was deleted.
  assert.deepEqual(copyOf("Dark (copy 2)", { colors: CYBER, font: "mono" }, [second], naming), own(3, "Dark (copy)", CYBER, "mono"));
  first.colors.text = "#ffffff";
  assert.notEqual(second.colors.text, "#ffffff");
  // In a language where the name comes last.
  assert.equal(copyOf("Kopie 1: X", first, [], (name, n) => `Kopie ${n}: ${name}`).name, "Kopie 1: X");
});

test("own themes are read again, and what makes no sense in them is replaced", () => {
  const kept = [own(1, "Mine"), own(4, "", CYBER, "family:Comic Neue")];
  assert.deepEqual(parseOwn(JSON.parse(JSON.stringify(kept))), kept);
  for (const odd of [undefined, null, 3, {}, [null], [{ name: "No id" }], [{ id: "light", name: "Not own" }], [{ id: "own-x", name: "" }]])
    assert.deepEqual(parseOwn(odd), [], JSON.stringify(odd));
  assert.deepEqual(parseOwn([{ id: "own-1", name: "Half", colors: { text: "#ABCDEF", card: "red", more: "#000000" } }]), [
    own(1, "Half", { ...CYBER, text: "#abcdef" }),
  ]);
  // Two with one id couldn't be told apart.
  assert.deepEqual(parseOwn([own(1, "A"), own(1, "B")]), [own(1, "A")]);
  for (const font of ["serif", "family:", "family:a\nb", `family:${"x".repeat(101)}`, 3])
    assert.equal(parseOwn([{ ...own(1, "A"), font }])[0].font, null, String(font));
});

test("a theme that isn't there gives way to the default", () => {
  assert.deepEqual(chosen({ theme: "own-2", own: [own(2, "A")] }), { theme: "own-2", own: [own(2, "A")] });
  assert.deepEqual(chosen({ theme: "own-3", own: [own(2, "A")] }), { theme: "cyber", own: [own(2, "A")] });
  // Settings from before there were own themes.
  assert.deepEqual(chosen({ theme: "light" }), { theme: "light", own: [] });
  assert.deepEqual(chosen(undefined), { theme: "cyber", own: [] });
  const two = { theme: "own-1", own: [own(1, "A"), own(2, "B")] };
  assert.deepEqual(withoutTheme(two, "own-1"), { theme: "cyber", own: [own(2, "B")] });
  assert.deepEqual(withoutTheme(two, "own-2"), { theme: "own-1", own: [own(1, "A")] });
});

test("the name of a font can't end early", () => {
  assert.equal(familyOf("family:Comic Neue"), '"Comic Neue", system-ui, sans-serif');
  assert.equal(familyOf('family:A"; x\\'), '"A\\"; x\\\\", system-ui, sans-serif');
});

test("the styles of an own theme replace all that a built-in one sets", () => {
  const made = propertiesOf({ ...CYBER, green: "#ff8800" });
  const wanted = builtInProperties("cyber");
  assert.deepEqual(Object.keys(made).sort(), wanted);
  // As channels, so that Tailwind can make them translucent.
  assert.equal(made["--c-green"], "255 136 0");
  assert.equal(made["--focus-color"], "#ff8800");
  assert.match(made["--select-arrow"], /fill='%236b7d95'/);
});
function builtInProperties(id) {
  const block = css.match(new RegExp(`\\[data-theme="${id}"\\] \\{([^}]*)\\}`))[1].replace(/\/\*.*?\*\//gs, "");
  return [...block.matchAll(/^\s*([\w-]+):/gm)].map((m) => m[1]).sort();
}

test("a theme is dark if its text is lighter than its cards, as the system draws some fields itself", () => {
  const scheme = (card, text) => propertiesOf({ ...CYBER, card, text })["color-scheme"];
  assert.equal(scheme("#808080", "#ffffff"), "dark");
  assert.equal(scheme("#757575", "#000000"), "light");
});

test("colors that are hard to read are named, each once and where it's worst", () => {
  const readable = { ...CYBER, "text-dim": "#a0b0c0", purple: "#b090ff", "green-dim": "#0a3018" };
  assert.deepEqual(problemsOf(readable), []);
  const [problem, ...more] = problemsOf({ ...readable, yellow: readable.surface });
  assert.deepEqual(more, []);
  assert.deepEqual([problem.color, problem.ground, problem.found], ["yellow", "surface", 1]);
  // Rounded down, so it never says that it has what it needs.
  assert.ok(problemsOf(CYBER).every((p) => p.found < 4.5 && p.found <= contrast(CYBER[p.color], CYBER[p.ground])));
});

test("with some colors, the settings couldn't be used to change them back", () => {
  assert.ok(isUsable({ ...CYBER, yellow: CYBER.card }));
  for (const name of ["text", "text-dim"]) for (const ground of ["bg", "surface", "card"])
    assert.ok(!isUsable({ ...CYBER, [name]: CYBER[ground] }), `${name} ${ground}`);
});
