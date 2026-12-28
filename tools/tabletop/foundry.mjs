// Compares files of ours with the type that a FoundryVTT system declares for what it imports.
//
//   node tools/tabletop/foundry.mjs IMPORTER_FOLDER TYPE FILE.json...
//
// IMPORTER_FOLDER has ActorSchema.ts. Prints a JSON list of what doesn't fit: values of another
// kind, and fields that aren't there although the importer reads them.
import { readFileSync, readdirSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";

const ts = createRequire(new URL("../../apps/desktop/package.json", import.meta.url))("typescript");
const [, , folder, name, ...files] = process.argv;

const schema = join(folder, "ActorSchema.ts");
const program = ts.createProgram([schema], { strict: true, noLib: false });
const checker = program.getTypeChecker();
const source = program.getSourceFile(schema);
const declared = source.statements.find((s) => ts.isTypeAliasDeclaration(s) && s.name.text === name);
if (!declared) throw new Error(`no type ${name} in ${schema}`);

// Its own files, without the type itself.
const code = readdirSync(folder, { recursive: true })
  .filter((f) => f.endsWith(".ts") && !f.endsWith("ActorSchema.ts"))
  .map((f) => readFileSync(join(folder, f), "utf8"))
  .join("\n");
const read = new Set(code.match(/\b[a-z_]\w*\b/gi));

const found = new Map();
const report = (path, what) => found.set(`${path}: ${what}`, (found.get(`${path}: ${what}`) ?? 0) + 1);

/** Whether the value is of the type, at the first level. */
function kind(value, type) {
  if (value === null) return !!(type.flags & ts.TypeFlags.Null);
  if (Array.isArray(value)) return checker.isArrayType(type) || checker.isTupleType(type);
  if (typeof value === "object") return !!(type.flags & ts.TypeFlags.Object) && !checker.isArrayType(type) && !checker.isTupleType(type);
  if (type.isStringLiteral()) return type.value === value;
  return typeof value === "string" && !!(type.flags & ts.TypeFlags.String);
}

function walk(value, type, path) {
  const kinds = type.isUnion() ? type.types : [type];
  const fits = kinds.filter((k) => kind(value, k));
  if (fits.length === 0) {
    const shown = value === null ? "null" : Array.isArray(value) ? "a list" : typeof value === "object" ? "an object" : JSON.stringify(value);
    return report(path, `${shown} isn't ${checker.typeToString(type).slice(0, 80)}`);
  }
  if (value === null || typeof value !== "object") return;
  for (const fit of fits) {
    if (Array.isArray(value)) {
      const parts = checker.getTypeArguments(fit);
      value.forEach((v, i) => walk(v, checker.isTupleType(fit) ? parts[i] : parts[0], path));
      continue;
    }
    for (const field of checker.getPropertiesOfType(fit)) {
      const of = checker.getTypeOfSymbolAtLocation(field, source);
      const own = value[field.name];
      if (own !== undefined) walk(own, of, `${path}.${field.name}`);
      else if (!(field.flags & ts.SymbolFlags.Optional) && read.has(field.name)) report(`${path}.${field.name}`, "missing");
    }
  }
}

for (const file of files) {
  const { characters } = JSON.parse(readFileSync(file, "utf8"));
  walk(characters.character, checker.getTypeAtLocation(declared.name), "character");
}
process.stdout.write(JSON.stringify([...found].map(([what, times]) => ({ what, times })), null, 1));
