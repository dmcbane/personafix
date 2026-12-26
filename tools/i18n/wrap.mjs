// Puts texts of the frontend in `t()`, and lists those it can't do. docs/translations.md
//   node tools/i18n/wrap.mjs                  how much is left, by folder
//   node tools/i18n/wrap.mjs --list path…     each place in these files or folders
//   node tools/i18n/wrap.mjs --write file…    changes the files
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join, relative, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { files, frontend, isCode, parse, ts } from "./collect.mjs";

/** Attributes and fields that are read by people. */
const SHOWN = new Set(["placeholder", "title", "aria-label", "alt", "label", "text", "hint", "note", "desc", "description", "empty", "summary", "unit", "heading", "what", "saveLabel"]);
/** Our own names and marks, which are the same everywhere. */
const SAME = /^(personafix|SR\d|Chummer|JSON|PDF|HTML|OK|[A-Z]|[SMLX]+)$/;
const isText = (text) => /\p{L}{2}|^[A-Z]$/u.test(text) && !SAME.test(text.trim());

/** Text between tags as React shows it. */
function shown(raw) {
  const lines = raw.split(/\r?\n/);
  return lines
    .map((line, i) => (i > 0 ? line.replace(/^[ \t]+/, "") : line))
    .map((line, i) => (i < lines.length - 1 ? line.replace(/[ \t]+$/, "") : line))
    .filter((line) => line !== "")
    .join(" ")
    .replace(/&(\w+);/g, (all, name) => ({ amp: "&", lt: "<", gt: ">", quot: '"', apos: "'", nbsp: "\u00a0" })[name] ?? all);
}

const COUNTED = /\b(length|count|quantity|left|n)\b/;

const literal = (node) => node && (ts.isStringLiteral(node) || ts.isNoSubstitutionTemplateLiteral(node));
const inJsx = (node) => ts.isJsxExpression(node.parent) || ts.isJsxAttribute(node.parent);

/** A name for a value's place, from what it is called in the code. */
function placeFor(node, used) {
  const argument = ts.isCallExpression(node) && node.arguments[0];
  if (argument && simple(argument) && !literal(argument)) return placeFor(argument, used);
  const name = ts.isIdentifier(node) ? (node.text === "err" ? "error" : node.text)
    : ts.isPropertyAccessExpression(node) ? node.name.text
    : ts.isCallExpression(node) ? placeFor(node.expression, new Map())
    : "value";
  let own = name;
  for (let i = 2; used.has(own); i++) own = `${name}${i}`;
  return own;
}

/** What can stand in a sentence as a word or number. */
const simple = (node) =>
  ts.isIdentifier(node) ||
  (ts.isPropertyAccessExpression(node) && simple(node.expression)) ||
  node.kind === ts.SyntaxKind.ThisKeyword ||
  (ts.isNonNullExpression(node) && simple(node.expression)) ||
  (ts.isCallExpression(node) && simple(node.expression) && node.arguments.every((a) => simple(a) || literal(a) || ts.isNumericLiteral(a)));

/** The edits for a file, and what has to be done by hand. */
export function look(path, code = readFileSync(path, "utf8")) {
  const source = parse(path, code);
  const edits = [];
  const left = [];
  const uses = new Set();
  const line = (node) => source.getLineAndCharacterOfPosition(node.getStart()).line + 1;
  const list = (node, why, text) => left.push({ path, line: line(node), why, text: text.replace(/\s+/g, " ").slice(0, 100) });

  /** Whether something else is called `t` here. */
  const taken = (node, name) => {
    for (let up = node.parent; up && !ts.isSourceFile(up); up = up.parent) {
      if (ts.isFunctionLike(up) && up.parameters.some((p) => p.name.getText().match(new RegExp(`\\b${name}\\b`)))) return true;
      const declared = ts.isBlock(up) ? up.statements.filter(ts.isVariableStatement).flatMap((s) => s.declarationList.declarations) : [];
      if (declared.some((d) => ts.isIdentifier(d.name) && d.name.text === name)) return true;
    }
    return false;
  };
  const edit = (node, name, start, end, text) => {
    if (taken(node, name)) return list(node, `\`${name}\` is something else here`, node.getText());
    uses.add(name);
    edits.push({ start, end, text });
  };
  const call = (text, values = new Map()) => {
    const given = [...values].map(([name, value]) => (name === value ? name : `${name}: ${value}`)).join(", ");
    return `t(${JSON.stringify(text)}${given && `, { ${given} }`})`;
  };

  /** The words of an element, which are one sentence with everything between them. */
  const children = (node) => {
    const opening = ts.isJsxElement(node) ? node.openingElement : undefined;
    const isOption = opening?.tagName.getText() === "option";
    if (isOption && !opening.attributes.properties.some((p) => p.name?.getText() === "value"))
      return list(node, "an option without a value: its text is what is chosen", node.getText());
    const all = node.children.filter((c) => !(ts.isJsxText(c) && shown(c.text) === "") && !(ts.isJsxExpression(c) && !c.expression));
    const words = all.filter((c) => ts.isJsxText(c) && isText(shown(c.text)));
    if (words.length === 0) return;
    const text = all.map((c) => (ts.isJsxText(c) ? shown(c.text) : `{${c.getText()}}`)).join("");
    if (all.length === 1) {
      const [, mark, own] = /^((?:\/\/|[←✓✕+·—–-]) )?([\s\S]*)$/.exec(shown(all[0].text));
      const from = all[0].getFullStart() + all[0].text.search(/\S/);
      const to = all[0].getFullStart() + all[0].text.trimEnd().length;
      const [, before, inside, after] = /^(\s*)([\s\S]*?)(\s*)$/.exec(own);
      const kept = `${mark ?? ""}`;
      // Spaces at the ends are only there if they are on the same line.
      if (before || after) return list(node, "spaces around the text", text);
      return edit(node, "t", from, to, `${kept}{${call(inside)}}`);
    }
    const values = new Map();
    let sentence = "";
    for (const c of all) {
      if (ts.isJsxText(c)) sentence += shown(c.text);
      else if (ts.isJsxExpression(c) && literal(c.expression)) sentence += c.expression.text;
      else if (ts.isJsxExpression(c) && simple(c.expression) && !/children|icon|node|element/i.test(c.getText())) {
        const name = placeFor(c.expression, values);
        values.set(name, c.expression.getText());
        sentence += `{${name}}`;
      } else return list(node, "a sentence around other things", text);
    }
    if (/[{}]/.test(sentence.replace(/\{\w+\}/g, ""))) return list(node, "a sentence with braces", text);
    if (COUNTED.test([...values.values()].join(" "))) return list(node, "words after a number: tn()", text);
    const first = all[0].getFullStart() + (ts.isJsxText(all[0]) ? all[0].text.search(/\S/) : 0);
    const last = all.at(-1);
    const end = ts.isJsxText(last) ? last.getFullStart() + last.text.trimEnd().length : last.end;
    edit(node, "t", first, end, `{${call(sentence.trim(), values)}}`);
  };

  /** A template such as `Raise ${name}`. */
  const template = (node, inExpression) => {
    const values = new Map();
    let text = node.head.text;
    for (const span of node.templateSpans) {
      if (!simple(span.expression)) return list(node, "a text put together", node.getText());
      const name = placeFor(span.expression, values);
      values.set(name, span.expression.getText());
      text += `{${name}}${span.literal.text}`;
    }
    if (text !== text.trim()) return list(node, "a piece of a sentence", node.getText());
    if (COUNTED.test([...values.values()].join(" "))) return list(node, "words after a number: tn()", node.getText());
    const made = call(text, values);
    edit(node, "t", node.getStart(), node.end, inExpression ? made : `{${made}}`);
  };

  /** What an attribute or an expression among the children says. */
  const value = (node) => {
    if (ts.isParenthesizedExpression(node)) return value(node.expression);
    if (ts.isConditionalExpression(node)) {
      const words = [node.whenTrue, node.whenFalse].filter((x) => literal(x) && isText(x.text));
      if (words.length === 2 && /(length|\bn|count|quantity|left)\s*(===|!==|>)\s*1\b/.test(node.condition.getText()))
        return list(node, "one or many: tn()", node.getText());
      return [node.whenTrue, node.whenFalse].forEach(value);
    }
    if (ts.isBinaryExpression(node) && [ts.SyntaxKind.AmpersandAmpersandToken, ts.SyntaxKind.BarBarToken, ts.SyntaxKind.QuestionQuestionToken].includes(node.operatorToken.kind)) {
      if (node.operatorToken.kind !== ts.SyntaxKind.AmpersandAmpersandToken) value(node.left);
      return value(node.right);
    }
    if (literal(node)) {
      if (!isText(node.text)) return;
      if (node.text !== node.text.trim()) return list(node, "a piece of a sentence", node.getText());
      return edit(node, "t", node.getStart(), node.end, call(node.text));
    }
    if (ts.isTemplateExpression(node) && isText([node.head, ...node.templateSpans.map((s) => s.literal)].map((x) => x.text).join(" ")))
      template(node, true);
  };

  const visit = (node) => {
    if (ts.isJsxElement(node) || ts.isJsxFragment(node)) children(node);
    if (ts.isJsxExpression(node) && node.expression && !ts.isJsxAttribute(node.parent)) value(node.expression);
    if (ts.isJsxAttribute(node) && SHOWN.has(node.name.getText()) && node.initializer) {
      if (ts.isStringLiteral(node.initializer)) {
        if (isText(node.initializer.text)) edit(node, "t", node.initializer.getStart(), node.initializer.end, `{${call(node.initializer.text)}}`);
      } else if (node.initializer.expression) value(node.initializer.expression);
    }
    if (ts.isPropertyAssignment(node) && SHOWN.has(node.name.getText()) && literal(node.initializer) && isText(node.initializer.text))
      list(node, "a constant: k() here, and t() where it is shown", node.getText());
    if (ts.isCallExpression(node)) {
      const called = node.expression.getText();
      if (/^set\w*(Error|Problem|Told|Message)$/.test(called) && literal(node.arguments[0]) && isText(node.arguments[0].text)) value(node.arguments[0]);
      if (called.endsWith(".toLocaleString") && node.arguments.length === 0)
        edit(node, "num", node.getStart(), node.end, `num(${node.expression.expression.getText()})`);
    }
    if (ts.isNewExpression(node) && node.expression.getText() === "Error" && node.arguments?.length)
      if (literal(node.arguments[0]) || ts.isTemplateExpression(node.arguments[0])) value(node.arguments[0]);
    ts.forEachChild(node, visit);
  };
  visit(source);

  // Texts that code compares or keeps have to stay English there.
  const wrapped = new Set(edits.flatMap((e) => [...e.text.matchAll(/t\("((?:[^"\\]|\\.)*)"/g)].map((m) => m[1])));
  const compared = (node) => {
    if (ts.isBinaryExpression(node) && [ts.SyntaxKind.EqualsEqualsEqualsToken, ts.SyntaxKind.ExclamationEqualsEqualsToken].includes(node.operatorToken.kind))
      for (const side of [node.left, node.right]) if (literal(side) && wrapped.has(side.text)) list(node, "a shown text is compared", node.getText());
    ts.forEachChild(node, compared);
  };
  compared(source);
  return { code, source, edits: outermost(edits), left, uses };
}

/** An edit inside another one is part of it already. */
function outermost(edits) {
  const kept = [];
  for (const e of [...edits].sort((a, b) => a.start - b.start || b.end - a.end)) if (kept.length === 0 || e.start >= kept.at(-1).end) kept.push(e);
  return kept;
}

export function wrapped(path, code) {
  const found = look(path, code);
  let out = found.code;
  for (const { start, end, text } of [...found.edits].reverse()) out = out.slice(0, start) + text + out.slice(end);
  if (found.edits.length === 0) return out;
  const imports = found.source.statements.filter(ts.isImportDeclaration);
  const own = imports.find((i) => /(^|\/)lang$/.test(i.moduleSpecifier.text));
  const there = own ? own.importClause.namedBindings.elements.map((e) => e.getText()) : [];
  const names = [...new Set([...there, ...found.uses])].sort((a, b) => a.localeCompare(b)).join(", ");
  let from = relative(dirname(path), join(frontend, "lang"));
  if (!from.startsWith(".")) from = `./${from}`;
  const line = `import { ${names} } from "${from}";`;
  if (own) return out.slice(0, own.getStart()) + line + out.slice(own.end);
  const last = imports.at(-1)?.end ?? 0;
  return `${out.slice(0, last)}\n${line}${out.slice(last)}`;
}

function main(args) {
  const mode = args[0]?.startsWith("--") ? args.shift() : "";
  const all = files(frontend, isCode).filter((f) => args.length === 0 || args.some((a) => f === resolve(a) || f.startsWith(resolve(a) + "/")));
  if (mode === "--write") {
    if (args.length === 0) throw new Error("Which files?");
    for (const path of all) writeFileSync(path, wrapped(path));
  }
  const folders = {};
  for (const path of all) {
    const { edits, left } = look(path);
    const folder = (folders[relative(frontend, dirname(path)) || "."] ??= { easy: 0, byHand: 0 });
    folder.easy += edits.length;
    folder.byHand += left.length;
    if (mode === "--list" || mode === "--write") for (const { line, why, text } of left) console.log(`${relative("", path)}:${line}: ${why}: ${text}`);
  }
  if (mode === "") console.table(folders);
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) main(process.argv.slice(2));
