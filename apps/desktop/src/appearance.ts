// Puts the theme, the font and its size on the page.
import { FONT_SIZE_PX, useSettingsStore } from "./store/settingsStore";
import { type BuiltIn, type Colors, COLORS, CYBER, familyOf, isInstalled, isUsable, propertiesOf } from "./themes";

const PROPERTIES = [...Object.keys(propertiesOf(CYBER)), "--own-font"];

/** The styles of built-in themes are in index.css. Those of own ones are set here. */
function show() {
  const { theme, own, font: preferred, fontSize } = useSettingsStore.getState();
  const html = document.documentElement;
  const made = own.find(({ id }) => id === theme);
  html.dataset.theme = made ? "own" : theme;
  const properties: Record<string, string> = made ? propertiesOf(made.colors) : {};
  const font = made?.font ?? preferred;
  if (isInstalled(font)) properties["--own-font"] = familyOf(font);
  for (const name of PROPERTIES) {
    if (name in properties) html.style.setProperty(name, properties[name]);
    else html.style.removeProperty(name);
  }
  if (font === "mono") delete html.dataset.font;
  else html.dataset.font = isInstalled(font) ? "installed" : font;
  html.style.fontSize = FONT_SIZE_PX[fontSize];
}

/** Before anything is drawn, so that the window doesn't change its looks. */
export function startAppearance() {
  show();
  useSettingsStore.subscribe(show);
}

/** The colors of a built-in theme, from index.css. */
export function colorsOf(theme: BuiltIn): Colors {
  const probe = document.createElement("div");
  probe.dataset.theme = theme;
  document.body.append(probe);
  const style = getComputedStyle(probe);
  const colors = COLORS.map(({ value }) => {
    const channels = style.getPropertyValue(`--c-${value}`).trim();
    if (!/^\d+ \d+ \d+$/.test(channels)) throw new Error(`${theme} has no color "${value}"`);
    return [value, `#${channels.split(" ").map((n) => Number(n).toString(16).padStart(2, "0")).join("")}`];
  });
  probe.remove();
  return Object.fromEntries(colors) as Colors;
}

/** For the settings and the way to them. They never have an installed font, which could be one of
 *  pictures, and have the default colors if they couldn't be read in those of the theme. */
export function useReadable(): { "data-plain": true; "data-theme"?: "cyber" } {
  const unreadable = useSettingsStore(({ theme, own }) => {
    const made = own.find(({ id }) => id === theme);
    return !!made && !isUsable(made.colors);
  });
  return unreadable ? { "data-plain": true, "data-theme": "cyber" } : { "data-plain": true };
}
