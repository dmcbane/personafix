import { useEffect, useId, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { num, t } from "../lang";
import { COLORS, type Color, FONTS, isHex, isInstalled, nameOfFont, type OwnTheme, problemsOf, READABLE } from "../themes";
import { fmtErr } from "../utils";
import { button } from "./sr6/ui";

const heading = "text-xs font-mono text-cyber-text-dim uppercase tracking-wider";
const labelOf = (color: Color) => t(COLORS.find((one) => one.value === color)!.label);

/** Changes the theme that's shown, so everything beside it is the preview. */
export default function ThemeEditor({ theme, before, rescued, onChange, onBack }: {
  theme: OwnTheme;
  before: OwnTheme;
  /** Whether the editor has other colors, as it couldn't be read in these. */
  rescued: boolean;
  onChange: (theme: OwnTheme) => void;
  onBack: () => void;
}) {
  const problems = problemsOf(theme.colors);
  const changed = JSON.stringify(theme) !== JSON.stringify(before);
  return (
    <>
      <label className={`${heading} block`}>
        {t("Name of the theme")}
        <input
          type="text"
          autoFocus
          autoComplete="off"
          value={theme.name}
          onChange={(e) => onChange({ ...theme, name: e.target.value })}
          className="mt-2 w-full rounded px-3 py-2 text-sm normal-case tracking-normal"
        />
      </label>

      <FontField font={theme.font} onChange={(font) => onChange({ ...theme, font })} />

      <section>
        <p className={`${heading} mb-2`}>{t("Colors")}</p>
        <div className="space-y-1">
          {COLORS.map(({ value, label }) => (
            <ColorField
              key={value}
              label={t(label)}
              value={theme.colors[value]}
              onChange={(color) => onChange({ ...theme, colors: { ...theme.colors, [value]: color } })}
            />
          ))}
        </div>
      </section>

      <div role="status" className="text-xs text-cyber-text space-y-2">
        {problems.length > 0 && (
          <>
            <p className="font-semibold">{t("This may be hard to read:")}</p>
            <ul className="space-y-1">
              {problems.map(({ color, ground, found }) => (
                <li key={color}>
                  {t("“{color}” on “{ground}”: contrast {found}, better {wanted} or more", {
                    color: labelOf(color), ground: labelOf(ground), found: num(found, 1), wanted: num(READABLE, 1),
                  })}
                </li>
              ))}
            </ul>
          </>
        )}
        {rescued && <p>{t("So that you can change it back, this panel has the colors of the default theme.")}</p>}
      </div>

      <div className="flex flex-wrap gap-2">
        <button onClick={onBack} className={button}>{t("Back to the settings")}</button>
        <button onClick={() => onChange(before)} disabled={!changed} className={button}>{t("Undo changes")}</button>
      </div>
    </>
  );
}

function FontField({ font, onChange }: { font: OwnTheme["font"]; onChange: (font: OwnTheme["font"]) => void }) {
  const [names, setNames] = useState<string[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    invoke<string[]>("list_fonts").then(setNames, (err) => setError(fmtErr(err)));
  }, []);
  // It may have been uninstalled since. Until the list is there, nobody knows.
  const gone = isInstalled(font) && !names?.includes(nameOfFont(font)) ? nameOfFont(font) : null;
  return (
    <div>
      <label className={`${heading} block`}>
        {t("Font")}
        <select
          value={font ?? ""}
          onChange={(e) => onChange((e.target.value || null) as OwnTheme["font"])}
          className="mt-2 w-full rounded px-3 py-2 text-sm normal-case tracking-normal"
        >
          <option value="">{t("The one in the settings")}</option>
          {FONTS.map((one) => <option key={one.id} value={one.id}>{t(one.label)}</option>)}
          <optgroup label={t("On this computer")}>
            {gone !== null && (
              <option value={font!}>{names === null ? gone : t("{name} (not installed)", { name: gone })}</option>
            )}
            {names?.map((name) => <option key={name} value={`family:${name}`}>{name}</option>)}
          </optgroup>
        </select>
      </label>
      {error && <p role="alert" className="mt-1 text-xs text-cyber-red">{error}</p>}
      {isInstalled(font) && (
        <p className="mt-2 text-xs text-cyber-text-dim">
          {t("This panel keeps its font. A sample of the new one:")}{" "}
          <span className="font-sample text-sm text-cyber-text">{nameOfFont(font)} 0123456789</span>
        </p>
      )}
    </div>
  );
}

/** With a picker, and its code to type or paste. */
function ColorField({ label, value, onChange }: { label: string; value: string; onChange: (color: string) => void }) {
  const id = useId();
  const [code, setCode] = useState(value);
  useEffect(() => setCode(value), [value]);
  return (
    <div className="flex items-center gap-3">
      <input
        id={id}
        type="color"
        value={value}
        onChange={(e) => onChange(e.target.value)}
        className="h-7 w-10 shrink-0 cursor-pointer rounded border border-cyber-border bg-cyber-surface p-0.5"
      />
      <label htmlFor={id} className="min-w-0 flex-1 text-sm text-cyber-text">{label}</label>
      <input
        type="text"
        aria-label={t("Code of “{color}”", { color: label })}
        aria-invalid={!isHex(code)}
        autoComplete="off"
        spellCheck={false}
        maxLength={7}
        value={code}
        onChange={(e) => {
          setCode(e.target.value);
          if (isHex(e.target.value)) onChange(e.target.value.toLowerCase());
        }}
        // What isn't a color was never taken.
        onBlur={() => setCode(value)}
        className="w-24 shrink-0 rounded px-2 py-1 font-mono text-sm"
      />
    </div>
  );
}
