// `tauri build` refuses packages that don't fit each other, and only a release runs it.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), "utf8");
const minor = (version) => version.split(".").slice(0, 2).join(".");

test("the Tauri packages of npm and Rust have the same major and minor version", () => {
  const { packages } = JSON.parse(read("apps/desktop/package-lock.json"));
  const crates = Object.fromEntries(
    [...read("Cargo.lock").matchAll(/^name = "(tauri[\w-]*)"\nversion = "([^"]+)"/gm)].map(([, name, version]) => [name, version]),
  );
  const pairs = Object.keys(packages)
    .map((path) => /^node_modules\/@tauri-apps\/(api|plugin-.+)$/.exec(path)?.[1])
    .filter(Boolean)
    .map((name) => [name, name === "api" ? "tauri" : `tauri-${name}`]);
  assert.ok(pairs.length >= 3, `only ${pairs.length} found`);
  for (const [npm, crate] of pairs) {
    const ours = packages[`node_modules/@tauri-apps/${npm}`].version;
    assert.ok(crates[crate], `${crate} isn't in Cargo.lock`);
    assert.equal(minor(ours), minor(crates[crate]), `@tauri-apps/${npm} ${ours} and ${crate} ${crates[crate]}`);
  }
});

// For macOS the app needs icons of known sizes, and only a build there tells.
test("the icons are square, and there is one for macOS", () => {
  const { icon } = JSON.parse(read("apps/desktop/src-tauri/tauri.conf.json")).bundle;
  const bytes = (name) => readFileSync(new URL(`../apps/desktop/src-tauri/${name}`, import.meta.url));
  const mac = icon.find((name) => name.endsWith(".icns"));
  assert.ok(mac, "no .icns");
  assert.equal(bytes(mac).toString("latin1", 0, 4), "icns");
  const pictures = icon.filter((name) => name.endsWith(".png"));
  assert.ok(pictures.length >= 3, `only ${pictures.length} found`);
  for (const name of pictures) {
    const [width, height] = [16, 20].map((at) => bytes(name).readUInt32BE(at));
    assert.equal(width, height, name);
    const said = /(\d+)x\d+(@2x)?\.png$/.exec(name);
    if (said) assert.equal(width, said[1] * (said[2] ? 2 : 1), name);
  }
});
