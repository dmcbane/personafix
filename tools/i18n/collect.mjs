// Every text that can be translated, from the code of the app: what is given to `t` and its like in
// TypeScript, and to `say!`, `k` and the sheets' functions in Rust. docs/translations.md
import { readFileSync, readdirSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

export const root = join(dirname(fileURLToPath(import.meta.url)), "../..");
export const frontend = join(root, "apps/desktop/src");
/** The compiler that the frontend has already. */
export const ts = createRequire(join(root, "apps/desktop/package.json"))("typescript");

export function files(folder, wanted) {
  return readdirSync(folder, { withFileTypes: true })
    .sort((a, b) => (a.name < b.name ? -1 : 1))
    .flatMap((f) => {
      const path = join(folder, f.name);
      if (f.isDirectory()) return files(path, wanted);
      return wanted(path) ? [path] : [];
    });
}

export const isCode = (path) => /\.tsx?$/.test(path) && !path.endsWith(".d.ts") && !path.includes("/src/lang/");

export const parse = (path, code = readFileSync(path, "utf8")) =>
  ts.createSourceFile(path, code, ts.ScriptTarget.Latest, true, path.endsWith("x") ? ts.ScriptKind.TSX : ts.ScriptKind.TS);

/** Keys that have a text for each form a number asks for. */
export const counted = new Set();
export function countedKey(one, many) {
  counted.add(`${one} | ${many}`);
  return `${one} | ${many}`;
}
export const placesIn = (text) => [...new Set([...text.matchAll(/\{(\w+)\}/g)].map((m) => m[1]))].sort();

/** The texts an argument can be. null: it is put together, so no list can have it. */
function literals(node) {
  if (ts.isStringLiteral(node) || ts.isNoSubstitutionTemplateLiteral(node)) return [node.text];
  if (ts.isParenthesizedExpression(node) || ts.isAsExpression(node)) return literals(node.expression);
  if (ts.isConditionalExpression(node)) return both(node.whenTrue, node.whenFalse);
  if (ts.isBinaryExpression(node)) {
    const kind = node.operatorToken.kind;
    if (kind === ts.SyntaxKind.PlusToken) return null;
    if (kind === ts.SyntaxKind.BarBarToken || kind === ts.SyntaxKind.QuestionQuestionToken) return both(node.left, node.right);
  }
  return ts.isTemplateExpression(node) ? null : [];
}

function both(a, b) {
  const [first, second] = [literals(a), literals(b)];
  return first && second && [...first, ...second];
}

/** Where the text is among the arguments. */
const FRONTEND = { t: 0, rich: 0, k: 0, tIn: 1, tn: 1 };

export function fromTypeScript(path, code) {
  const source = parse(path, code);
  const out = { keys: [], problems: [] };
  const at = (node) => source.getLineAndCharacterOfPosition(node.getStart()).line + 1;
  const wrong = (node, text) => out.problems.push(`${path}:${at(node)}: ${text}`);
  const given = (node) => {
    if (!node) return [];
    if (!ts.isObjectLiteralExpression(node) || node.properties.some(ts.isSpreadAssignment)) return null;
    return node.properties.map((p) => p.name.text);
  };
  const add = (node, key, texts, values) => {
    out.keys.push({ key, path, line: at(node) });
    const there = given(values);
    for (const place of there ? texts.flatMap(placesIn) : [])
      if (!there.includes(place)) wrong(node, `nothing is given for {${place}} in "${key}"`);
  };
  const visit = (node) => {
    if (ts.isCallExpression(node) && ts.isIdentifier(node.expression) && Object.hasOwn(FRONTEND, node.expression.text)) {
      const call = node.expression.text;
      const args = node.arguments;
      const texts = args[FRONTEND[call]] && literals(args[FRONTEND[call]]);
      if (!texts) wrong(node, `${call}() needs one whole text, with {places} for what changes`);
      else if (call === "tn") {
        const many = args[2] && literals(args[2]);
        if (texts.length !== 1 || many?.length !== 1) wrong(node, "tn() needs both texts written out");
        else {
          const values = args[3];
          const there = given(values);
          add(node, countedKey(texts[0], many[0]), [], undefined);
          for (const place of there ? placesIn(texts[0] + many[0]) : [])
            if (place !== "n" && !there.includes(place)) wrong(node, `nothing is given for {${place}}`);
        }
      } else if (call === "tIn") {
        const context = literals(args[0]);
        if (context?.length !== 1) wrong(node, "tIn() needs its context written out");
        else for (const text of texts) add(node, `${text} @${context[0]}`, [text], args[2]);
      } else for (const text of texts) add(node, text, call === "k" ? [] : [text], args[1]);
    }
    ts.forEachChild(node, visit);
  };
  visit(source);
  return out;
}

/** The code without comments and without the module with its tests, and each string by its place. */
function rust(code) {
  const tests = code.search(/^#\[cfg\(test\)\]\n(pub(\([a-z]+\))? )?mod \w+ \{/m);
  const own = tests < 0 ? code : code.slice(0, tests);
  const strings = new Map();
  let out = "";
  for (let i = 0; i < own.length; ) {
    const rest = own.slice(i, i + 12);
    const raw = /^r(#*)"/.exec(rest);
    let end = i + 1;
    if (rest.startsWith("//")) {
      end = own.indexOf("\n", i);
      end = end < 0 ? own.length : end;
      i = end;
      continue;
    }
    if (raw && !/\w/.test(own[i - 1] ?? "")) {
      end = own.indexOf(`"${raw[1]}`, i + raw[0].length) + 1 + raw[1].length;
      strings.set(out.length, own.slice(i + raw[0].length, end - 1 - raw[1].length));
      out += `"${" ".repeat(end - i - 2)}"`;
    } else if (own[i] === '"') {
      while (own[end] !== '"') end += own[end] === "\\" ? 2 : 1;
      end += 1;
      strings.set(out.length, unescaped(own.slice(i + 1, end - 1)));
      out += `"${" ".repeat(end - i - 2)}"`;
    } else if (/^'(\\.[^']*|[^\\'])'/.test(rest)) {
      end = i + /^'(\\.[^']*|[^\\'])'/.exec(rest)[0].length;
      out += "' '".padEnd(end - i, " ");
    } else out += own[i];
    i = end;
  }
  return { code: out, strings };
}

const unescaped = (text) =>
  text
    .replace(/\\\r?\n\s*/g, "")
    .replace(/\\(u\{([0-9a-f]+)\}|.)/gi, (_, all, hex) =>
      hex ? String.fromCodePoint(parseInt(hex, 16)) : { n: "\n", t: "\t", r: "\r", 0: "\0" }[all] ?? all,
    );

/** What takes a text in Rust, and which of the arguments it is. */
const BACKEND = [
  [/\bsay!\(/g, 0],
  [/\bsay_n!\(/g, 1, "counted"],
  [/(?<![\w.])k\(/g, 0],
  [/\.t\(/g, 0],
  [/\.t_in\(/g, 1, "context"],
  [/\.named\(/g, 0],
  [/\.(?:wide|number|stat|section)\(/g, 1],
];

/** Tables of labels, and what takes a label in them. */
const TABLES = {
  "bonus_guide/table.rs": [[/\brow\(/g, 2], [/\brow\(/g, 3], [/\.asks\(/g, 0], [/(?<![\w.])(?:num|txt|flag|of|one)\(/g, 1]],
  "bonus_guide/needs.rs": [[/(?<![\w.])(?:need|field)\(/g, 1]],
  "bonus_guide/sr6.rs": [[/(?<!\w|[^.]\.)part\(/g, 1]],
};

/** The house rules are a table: `Name "Label" Number …;` in groups, `"Group" {`. */
const RULES = /(?<=\n {8}\w+ )" *"(?= (?:Number|Switch|Percent|Nuyen) )|(?<=\n {4})" *"(?= \{)/g;

export function fromRust(path, text) {
  const { code, strings } = rust(text);
  const out = { keys: [], untranslated: (code.match(/Said::untranslated/g) ?? []).length };
  const table = Object.keys(TABLES).find((file) => path.endsWith(file));
  for (const [call, at, how] of [...BACKEND, ...(table ? TABLES[table] : [])])
    for (const found of code.matchAll(call)) {
      const args = [];
      // The arguments, as the places where they start.
      let depth = 0;
      let i = found.index + found[0].length;
      let start = i;
      for (; depth >= 0 && i < code.length; i++) {
        if (code[i] === '"') i = code.indexOf('"', i + 1);
        else if ("([{".includes(code[i])) depth += 1;
        else if (")]}".includes(code[i])) depth -= 1;
        if ((depth === 0 && code[i] === ",") || depth < 0) {
          args.push(start + code.slice(start, i).search(/\S|$/));
          start = i + 1;
        }
      }
      const text = strings.get(args[at]);
      if (text === undefined || text === "") continue;
      const line = code.slice(0, found.index).split("\n").length;
      const key =
        how === "counted" ? countedKey(text, strings.get(args[2]))
        : how === "context" ? `${text} @${strings.get(args[0])}`
        : text;
      out.keys.push({ key, path, line });
    }
  if (path.endsWith("model/rule_table.rs"))
    for (const found of code.matchAll(RULES))
      out.keys.push({ key: strings.get(found.index), path, line: code.slice(0, found.index).split("\n").length });
  return out;
}

/** All keys with where they are used, and what is wrong with the code. */
export function collect() {
  const keys = new Map();
  const problems = [];
  let untranslated = 0;
  const add = (found) => {
    for (const { key, path, line } of found) {
      if (!keys.has(key)) keys.set(key, []);
      keys.get(key).push(`${path}:${line}`);
    }
  };
  for (const path of files(frontend, isCode)) {
    const found = fromTypeScript(relative(root, path), readFileSync(path, "utf8"));
    add(found.keys);
    problems.push(...found.problems);
  }
  const folders = ["crates/core/src", "crates/data/src", "crates/import-export/src", "apps/desktop/src-tauri/src"];
  const isRust = (path) => path.endsWith(".rs") && !/\/tests?(\.rs|\/)/.test(path) && !path.endsWith("model/said.rs");
  for (const path of [...folders.flatMap((f) => files(join(root, f), isRust)), join(root, "crates/core/src/model/said.rs")]) {
    const found = fromRust(relative(root, path), readFileSync(path, "utf8"));
    add(found.keys.filter((x) => !path.endsWith("said.rs") || x.key.startsWith(" ")));
    untranslated += path.endsWith("said.rs") ? 0 : found.untranslated;
  }
  return { keys, problems, untranslated };
}
