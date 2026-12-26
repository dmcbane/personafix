import type { GuideField, Guided } from "../../store/editor";

/** Values as the game data has them: text, or fields with "@attribute" and "$text" among them. */
export type Node = unknown;
type Fields = Record<string, unknown>;

const isFields = (node: Node): node is Fields => typeof node === "object" && node !== null && !Array.isArray(node);

/** What is at a path. undefined: nothing. */
export function read(node: Node, path: string): Node {
  if (path === "") return isFields(node) ? node["$text"] : node;
  const [first, ...rest] = path.split("/");
  if (!isFields(node)) return undefined;
  return rest.length ? read(node[first], rest.join("/")) : isFields(node[first]) ? node[first]["$text"] : node[first];
}

/** The same with something else there. undefined takes it out. */
export function write(node: Node, path: string, value: Node): Node {
  const fields: Fields = isFields(node) ? { ...node } : node !== undefined && node !== "" ? { $text: node } : {};
  if (path === "") {
    fields["$text"] = value;
  } else {
    const [first, ...rest] = path.split("/");
    fields[first] = rest.length ? write(fields[first], rest.join("/"), value) : value;
  }
  for (const key of Object.keys(fields)) if (fields[key] === undefined) delete fields[key];
  const names = Object.keys(fields);
  if (names.length === 0) return "";
  return names.length === 1 && names[0] === "$text" ? fields["$text"] : fields;
}

/** Whether the fields of the guide show all there is, so that nothing is lost from view. */
export function covered(node: Node, guide: GuideField[]): boolean {
  let rest = node;
  for (const { path, holds } of guide) {
    const value = read(rest, path);
    if (value === undefined) continue;
    if (typeof value !== "string") return false;
    if (holds.is === "flag" && value !== holds.value) return false;
    rest = write(rest, path, undefined);
  }
  return rest === "" || rest === undefined || (isFields(rest) && Object.values(rest).every((v) => v === ""));
}

/** What a new one starts with. */
export const start = (guide: Guided): Node =>
  guide.fields
    .filter((f) => f.needed)
    .reduce<Node>((node, { path, holds }) => write(node, path, holds.is === "one_of" ? holds.options[0][0] : ""), "");

/** A block with tags as a list: the same tag can be there more than once. */
export function rows(block: Node): { tag: string; node: Node }[] {
  if (!isFields(block)) return [];
  return Object.entries(block)
    .filter(([tag]) => !tag.startsWith("@") && !tag.startsWith("$"))
    .flatMap(([tag, node]) => (Array.isArray(node) ? node : [node]).map((node) => ({ tag, node })));
}

/** The way back, with what belongs to the block itself. null: nothing is left. */
export function block(old: Node, all: { tag: string; node: Node }[]): Node | null {
  const out: Fields = {};
  if (isFields(old)) for (const [key, v] of Object.entries(old)) if (key.startsWith("@") || key.startsWith("$")) out[key] = v;
  for (const { tag, node } of all) {
    const there = out[tag];
    out[tag] = there === undefined ? node : Array.isArray(there) ? [...there, node] : [there, node];
  }
  return all.length ? out : null;
}
