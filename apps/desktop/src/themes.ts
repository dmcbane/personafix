// The color themes: those of the app, whose colors are in index.css, and those somebody made.
import { k } from "./lang/words.ts";

/** The colors of a theme by their names in index.css, where "green" is any color in its place. */
export const COLORS = [
  { value: "text", label: k("Text") },
  { value: "text-dim", label: k("Less important text") },
  { value: "heading", label: k("Headings") },
  { value: "bg", label: k("Window background") },
  { value: "surface", label: k("Panels") },
  { value: "card", label: k("Cards and fields") },
  { value: "card-hover", label: k("Cards under the mouse") },
  { value: "border", label: k("Lines") },
  { value: "border-bright", label: k("Lines under the mouse") },
  { value: "green", label: k("Main accent") },
  { value: "green-dim", label: k("Behind what's chosen") },
  { value: "blue", label: k("Second accent") },
  { value: "purple", label: k("Third accent") },
  { value: "red", label: k("Errors and damage") },
  { value: "red-dim", label: k("Behind errors") },
  { value: "yellow", label: k("Warnings and notes") },
  { value: "yellow-dim", label: k("Behind warnings") },
] as const;
export type Color = (typeof COLORS)[number]["value"];
/** Each as "#rrggbb". */
export type Colors = Record<Color, string>;

/** Those of the default theme, for what an own one lacks. A test compares them with index.css. */
export const CYBER: Colors = {
  text: "#c8d6e5", "text-dim": "#6b7d95", heading: "#e2e8f0",
  bg: "#0a0e17", surface: "#111827", card: "#151d2e", "card-hover": "#1a2438",
  border: "#1e3a5f", "border-bright": "#2a5a8f",
  green: "#39ff6e", "green-dim": "#1a8c3c", blue: "#00b4d8", purple: "#7c3aed",
  red: "#ff4757", "red-dim": "#8b1a25", yellow: "#f9c74f", "yellow-dim": "#6b5a00",
};

export const THEMES = [
  { id: "cyber", label: k("Cyber Dark"), desc: k("Neon cyberpunk default"), swatch: "#39ff6e" },
  { id: "high-contrast", label: k("High Contrast"), desc: k("Maximum contrast for low vision"), swatch: "#00ff46" },
  { id: "deuteranopia", label: k("No Red/Green"), desc: k("Safe for deuteranopia/protanopia"), swatch: "#00b4ff" },
  { id: "tritanopia", label: k("No Blue/Yellow"), desc: k("Safe for tritanopia"), swatch: "#e040fb" },
  { id: "light", label: k("Light"), desc: k("Light background"), swatch: "#16a34a" },
] as const;
export type BuiltIn = (typeof THEMES)[number]["id"];
export type OwnId = `own-${number}`;
export type Theme = BuiltIn | OwnId;

const APP_FONTS = ["mono", "sans", "opendyslexic"] as const;
export type AppFont = (typeof APP_FONTS)[number];
export const FONTS: { id: AppFont; label: string; desc: string }[] = [
  { id: "mono",         label: "Fira Code",      desc: k("Monospace (default)") },
  { id: "sans",         label: k("System Sans"),    desc: k("Clean proportional text") },
  { id: "opendyslexic", label: "OpenDyslexic",   desc: k("Dyslexia-friendly") },
];
/** One that's installed on the computer, by its name. */
export type Installed = `family:${string}`;

export const isInstalled = (font: unknown): font is Installed =>
  typeof font === "string" && /^family:[^\p{Cc}]{1,100}$/u.test(font);
export const nameOfFont = (font: Installed) => font.slice("family:".length);
/** For the style sheet. If it's gone, the system's takes its place. */
export const familyOf = (font: Installed) => `"${nameOfFont(font).replace(/["\\]/g, "\\$&")}", system-ui, sans-serif`;

export interface Look {
  colors: Colors;
  /** null: the one in the settings. */
  font: AppFont | Installed | null;
}
export interface OwnTheme extends Look {
  id: OwnId;
  name: string;
}
export interface Chosen {
  theme: Theme;
  own: OwnTheme[];
}

const rgb = (hex: string) => [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16));

function luminance(hex: string): number {
  const [r, g, b] = rgb(hex).map((n) => (n / 255 <= 0.04045 ? n / 255 / 12.92 : ((n / 255 + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

/** From 1 to 21, as WCAG counts it. */
export function contrast(a: string, b: string): number {
  const [low, high] = [luminance(a), luminance(b)].sort((x, y) => x - y);
  return (high + 0.05) / (low + 0.05);
}

/** The contrast that WCAG asks for of text. */
export const READABLE = 4.5;
const EVERYWHERE: Color[] = ["bg", "surface", "card"];
/** What text is written in, and what it is on. */
const WRITTEN: [Color, Color[]][] = [
  ["text", EVERYWHERE],
  ["text-dim", EVERYWHERE],
  ["heading", EVERYWHERE],
  ["green", [...EVERYWHERE, "green-dim"]],
  ["blue", EVERYWHERE],
  ["purple", EVERYWHERE],
  ["red", EVERYWHERE],
  ["yellow", EVERYWHERE],
];

export interface Problem {
  color: Color;
  /** Where it's hardest to read. */
  ground: Color;
  /** Rounded down to one decimal. */
  found: number;
}

/** What's hard to read. It's allowed, as everybody sees differently. */
export function problemsOf(colors: Colors): Problem[] {
  return WRITTEN.flatMap(([color, grounds]) => {
    const on = (ground: Color) => contrast(colors[color], colors[ground]);
    const ground = grounds.reduce((worst, next) => (on(next) < on(worst) ? next : worst));
    return on(ground) >= READABLE ? [] : [{ color, ground, found: Math.floor(on(ground) * 10) / 10 }];
  });
}

/** Whether somebody could still find the way to change them back. */
export const isUsable = (colors: Colors) =>
  (["text", "text-dim"] as const).every((color) => EVERYWHERE.every((ground) => contrast(colors[color], colors[ground]) >= 3));

export const isHex = (text: unknown): text is string => typeof text === "string" && /^#[0-9a-f]{6}$/i.test(text);

/** A copy to change. `naming` gives the name of the first, second… copy, in the player's language. */
export function copyOf(name: string, look: Look, others: OwnTheme[], naming: (name: string, n: number) => string): OwnTheme {
  const taken = (n: number) => naming(baseOf(name, others.length + 1, naming), n);
  let n = 1;
  while (others.some((other) => other.name === taken(n))) n++;
  const last = Math.max(0, ...others.map(({ id }) => Number(id.slice("own-".length))));
  return { id: `own-${last + 1}`, name: taken(n), colors: { ...look.colors }, font: look.font };
}

/** What a copy was made of, so that its copies aren't called "(copy) (copy)". */
function baseOf(name: string, most: number, naming: (name: string, n: number) => string): string {
  for (let n = 1; n <= Math.max(most, 99); n++) {
    const [before, after] = naming("\0", n).split("\0");
    if (name.length > before.length + after.length && name.startsWith(before) && name.endsWith(after))
      return name.slice(before.length, name.length - after.length);
  }
  return name;
}

const isFont = (font: unknown): font is AppFont | Installed => APP_FONTS.some((one) => one === font) || isInstalled(font);

/** Takes what makes sense. Colors that are missing are those of the default. */
export function parseOwn(kept: unknown): OwnTheme[] {
  const found: OwnTheme[] = [];
  for (const one of Array.isArray(kept) ? (kept as unknown[]) : []) {
    const { id, name, colors, font } = (one ?? {}) as Record<string, unknown>;
    if (typeof id !== "string" || !/^own-[1-9]\d{0,8}$/.test(id) || typeof name !== "string") continue;
    if (found.some((other) => other.id === id)) continue;
    const given = (colors ?? {}) as Record<string, unknown>;
    const all = COLORS.map(({ value }) => {
      const color = given[value];
      return [value, isHex(color) ? color.toLowerCase() : CYBER[value]];
    });
    found.push({ id: id as OwnId, name, colors: Object.fromEntries(all) as Colors, font: isFont(font) ? font : null });
  }
  return found;
}

/** The themes as they were kept. One that isn't there, such as one of a newer version, gives way to the default. */
export function chosen(kept: unknown): Chosen {
  const { theme, own: made } = (kept ?? {}) as Record<string, unknown>;
  const own = parseOwn(made);
  const known = [...THEMES, ...own].find(({ id }) => id === theme);
  return { theme: known?.id ?? "cyber", own };
}

export const withoutTheme = ({ theme, own }: Chosen, id: OwnId): Chosen => ({
  theme: theme === id ? "cyber" : theme,
  own: own.filter((one) => one.id !== id),
});

/** All that a built-in theme sets in index.css, for an own one. */
export function propertiesOf(colors: Colors): Record<string, string> {
  const channels = (color: Color) => rgb(colors[color]).join(" ");
  const arrow = `<svg xmlns='http://www.w3.org/2000/svg' width='12' height='12' viewBox='0 0 12 12'><path fill='${colors["text-dim"]}' d='M2 4l4 4 4-4'/></svg>`;
  return {
    ...Object.fromEntries(COLORS.map(({ value }) => [`--c-${value}`, channels(value)])),
    "--shadow-glow": `rgb(${channels("green")} / 0.15)`,
    "--shadow-glow-blue": `rgb(${channels("blue")} / 0.1)`,
    "--shadow-glow-red": `rgb(${channels("red")} / 0.15)`,
    "--select-arrow": `url("data:image/svg+xml,${arrow.replace(/[<>#]/g, encodeURIComponent)}")`,
    "--focus-color": colors.green,
    "--focus-shadow": `rgb(${channels("green")} / 0.3)`,
    "--scrollbar-track": colors.bg,
    "--scrollbar-thumb": colors.border,
    "--scrollbar-thumb-hover": colors["border-bright"],
    "color-scheme": luminance(colors.text) > luminance(colors.card) ? "dark" : "light",
  };
}
