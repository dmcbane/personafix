import { useState } from "react";
import { colorsOf, useReadable } from "../appearance";
import { useSettingsStore, type FontSize } from "../store/settingsStore";
import { copyOf, FONTS, type OwnTheme, type Theme, THEMES, withoutTheme } from "../themes";
import { LANGUAGES, t } from "../lang";
import { listBooks } from "../books/shelf";
import { fmtErr } from "../utils";
import ThemeEditor from "./ThemeEditor";

const FONT_SIZES: { id: FontSize; label: string }[] = [
  { id: "sm", label: "S" },
  { id: "md", label: "M" },
  { id: "lg", label: "L" },
  { id: "xl", label: "XL" },
];

const tool =
  "px-3 py-1 text-xs font-mono border border-cyber-border hover:border-cyber-border-bright text-cyber-text-dim hover:text-cyber-text rounded transition-colors";

const nameOf = (theme: OwnTheme) => theme.name.trim() || t("Unnamed theme");
const nameOfCopy = (name: string, n: number) => (n === 1 ? t("{name} (copy)", { name }) : t("{name} (copy {n})", { name, n }));

/** `onHubs`: for those who use hubs. */
export default function SettingsPanel({ onClose, onHubs }: { onClose: () => void; onHubs?: () => void }) {
  const { theme, own, font, fontSize, language, setThemes, setFont, setFontSize, setLanguage } =
    useSettingsStore();
  const readable = useReadable();
  /** The theme that's edited, as it was before. */
  const [before, setBefore] = useState<OwnTheme | null>(null);
  const [deleting, setDeleting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const made = own.find(({ id }) => id === theme);
  const editing = before !== null && made !== undefined;
  const themes: { id: Theme; label: string; desc: string; swatch: string }[] = [
    ...THEMES.map((one) => ({ ...one, label: t(one.label), desc: t(one.desc) })),
    ...own.map((one) => ({ id: one.id, label: nameOf(one), desc: t("Made by you"), swatch: one.colors.green })),
  ];

  /** They count at once, even if they can't be kept. */
  const choose = (change: { theme?: Theme; own?: OwnTheme[] }) => {
    setDeleting(false);
    setError(null);
    try {
      setThemes(change);
    } catch (err) {
      setError(fmtErr(err));
    }
  };
  const clone = () => {
    try {
      const from = THEMES.find(({ id }) => id === theme);
      if (!made && !from) throw new Error(`No theme "${theme}"`);
      const copy = made
        ? copyOf(nameOf(made), made, own, nameOfCopy)
        : copyOf(t(from!.label), { colors: colorsOf(from!.id), font: null }, own, nameOfCopy);
      choose({ theme: copy.id, own: [...own, copy] });
      setBefore(copy);
    } catch (err) {
      setError(fmtErr(err));
    }
  };

  return (
    <div
      {...readable}
      // While a theme is edited, the rest of the window shows what it looks like.
      className={`fixed inset-0 z-50 flex items-center p-4 text-cyber-text ${editing ? "justify-end" : "justify-center"}`}
      onClick={editing ? undefined : onClose}
    >
      {/* Backdrop */}
      {!editing && <div className="absolute inset-0 bg-cyber-bg/80 backdrop-blur-sm" />}

      {/* Panel */}
      <div
        key={editing ? "theme" : "settings"}
        role="dialog"
        aria-label={editing ? t("Edit a theme") : t("Settings")}
        className="relative z-10 w-full max-w-sm max-h-full overflow-y-auto bg-cyber-card border border-cyber-border rounded-lg shadow-glow p-5 space-y-5"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center justify-between">
          <h2 className="text-cyber-heading font-semibold text-base font-mono">
            // {editing ? t("Edit a theme") : t("Settings")}
          </h2>
          <button
            onClick={onClose}
            className="text-cyber-text-dim hover:text-cyber-text transition-colors text-lg leading-none"
            aria-label={t("Close settings")}
          >
            ✕
          </button>
        </div>

        {error && (
          <p role="alert" className="text-sm text-cyber-text border border-cyber-red rounded px-3 py-2">{error}</p>
        )}

        {editing ? (
          <ThemeEditor
            theme={made}
            before={before}
            rescued={"data-theme" in readable}
            onChange={(next) => choose({ own: own.map((one) => (one.id === next.id ? next : one)) })}
            onBack={() => setBefore(null)}
          />
        ) : (
        <>
        <section>
          <label className="text-xs font-mono text-cyber-text-dim uppercase tracking-wider block">
            {t("Language")}
            <select
              value={language}
              onChange={(e) => setLanguage(e.target.value)}
              className="mt-2 w-full bg-cyber-surface border border-cyber-border rounded px-3 py-2 text-sm text-cyber-text normal-case"
            >
              {LANGUAGES.map((l) => <option key={l.code} value={l.code}>{l.name}</option>)}
            </select>
          </label>
          {LANGUAGES.some((l) => l.code === language && !l.complete) && (
            <p className="mt-1 text-xs text-cyber-text-dim">{t("Not finished yet: the rest is in English.")}</p>
          )}
        </section>

        {/* Color Theme */}
        <section>
          <p className="text-xs font-mono text-cyber-text-dim uppercase tracking-wider mb-2">
            {t("Color Theme")}
          </p>
          <div className="space-y-1">
            {themes.map((one) => (
              <button
                key={one.id}
                onClick={() => choose({ theme: one.id })}
                className={`w-full flex items-center gap-3 px-3 py-2 rounded text-sm transition-colors ${
                  theme === one.id
                    ? "bg-cyber-green-dim/30 border border-cyber-green text-cyber-text"
                    : "bg-cyber-surface border border-cyber-border text-cyber-text-dim hover:text-cyber-text hover:border-cyber-border-bright"
                }`}
              >
                <span
                  className="w-3 h-3 rounded-full shrink-0 border border-cyber-border-bright"
                  style={{ backgroundColor: one.swatch }}
                />
                <span className="font-mono flex-1 min-w-[40%] [overflow-wrap:anywhere] text-left">{one.label}</span>
                <span className="text-xs text-cyber-text-dim text-right hidden sm:block">
                  {one.desc}
                </span>
                {theme === one.id && (
                  <span className="text-cyber-green text-xs shrink-0">✓</span>
                )}
              </button>
            ))}
          </div>
          {deleting && made ? (
            <div role="alert" className="mt-2 space-y-2 text-sm text-cyber-text">
              <p>{t("Delete “{name}” for good?", { name: nameOf(made) })}</p>
              <div className="flex flex-wrap gap-2">
                <button
                  onClick={() => choose(withoutTheme({ theme, own }, made.id))}
                  className="px-3 py-1 text-xs font-mono border border-cyber-red text-cyber-text rounded"
                >
                  {t("Delete the theme")}
                </button>
                <button autoFocus onClick={() => setDeleting(false)} className={tool}>{t("Keep it")}</button>
              </div>
            </div>
          ) : (
            <div className="mt-2 flex flex-wrap gap-2">
              <button onClick={clone} className={tool}>{t("Clone this theme")}</button>
              {made && <button onClick={() => setBefore(made)} className={tool}>{t("Edit this theme")}</button>}
              {made && <button onClick={() => setDeleting(true)} className={tool}>{t("Delete this theme…")}</button>}
            </div>
          )}
        </section>

        {/* Font */}
        <section>
          <p className="text-xs font-mono text-cyber-text-dim uppercase tracking-wider mb-2">
            {t("Font")}
          </p>
          <div className="space-y-1">
            {FONTS.map((f) => (
              <button
                key={f.id}
                onClick={() => setFont(f.id)}
                className={`w-full flex items-center gap-3 px-3 py-2 rounded text-sm transition-colors ${
                  font === f.id
                    ? "bg-cyber-green-dim/30 border border-cyber-green text-cyber-text"
                    : "bg-cyber-surface border border-cyber-border text-cyber-text-dim hover:text-cyber-text hover:border-cyber-border-bright"
                }`}
              >
                <span className="flex-1 text-left font-mono">{t(f.label)}</span>
                <span className="text-xs text-cyber-text-dim">{t(f.desc)}</span>
                {font === f.id && (
                  <span className="text-cyber-green text-xs shrink-0">✓</span>
                )}
              </button>
            ))}
          </div>
          {made && made.font !== null && (
            <p className="mt-1 text-xs text-cyber-text-dim">{t("The theme has its own font, so this one counts in the others.")}</p>
          )}
        </section>

        {/* Font size */}
        <section>
          <p className="text-xs font-mono text-cyber-text-dim uppercase tracking-wider mb-2">
            {t("Font Size")}
          </p>
          <div className="flex gap-2">
            {FONT_SIZES.map((s) => (
              <button
                key={s.id}
                onClick={() => setFontSize(s.id)}
                className={`flex-1 py-1.5 rounded text-sm font-mono transition-colors border ${
                  fontSize === s.id
                    ? "bg-cyber-green-dim/30 border-cyber-green text-cyber-green"
                    : "border-cyber-border text-cyber-text-dim hover:border-cyber-border-bright hover:text-cyber-text"
                }`}
              >
                {s.label}
              </button>
            ))}
          </div>
        </section>

        <button onClick={() => { onClose(); listBooks(); }} className="w-full py-1.5 rounded text-sm font-mono border border-cyber-border text-cyber-text-dim hover:border-cyber-border-bright hover:text-cyber-text transition-colors">
          {t("Your books…")}
        </button>

        {onHubs && (
          <button onClick={onHubs} className="w-full py-1.5 rounded text-sm font-mono border border-cyber-border text-cyber-text-dim hover:border-cyber-border-bright hover:text-cyber-text transition-colors">
            {t("Online hubs…")}
          </button>
        )}
        </>
        )}
      </div>
    </div>
  );
}
