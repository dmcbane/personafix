import {
  useSettingsStore,
  type Theme,
  type AppFont,
  type FontSize,
} from "../store/settingsStore";
import { LANGUAGES, k, t } from "../lang";
import { listBooks } from "../books/shelf";

const THEMES: { id: Theme; label: string; desc: string; swatch: string }[] = [
  { id: "cyber",        label: k("Cyber Dark"),     desc: k("Neon cyberpunk default"),          swatch: "#39ff6e" },
  { id: "high-contrast",label: k("High Contrast"),  desc: k("Maximum contrast for low vision"), swatch: "#00ff46" },
  { id: "deuteranopia", label: k("No Red/Green"),   desc: k("Safe for deuteranopia/protanopia"),swatch: "#00b4ff" },
  { id: "tritanopia",   label: k("No Blue/Yellow"), desc: k("Safe for tritanopia"),             swatch: "#e040fb" },
  { id: "light",        label: k("Light"),          desc: k("Light background"),                swatch: "#16a34a" },
];

const FONTS: { id: AppFont; label: string; desc: string }[] = [
  { id: "mono",         label: "Fira Code",      desc: k("Monospace (default)") },
  { id: "sans",         label: k("System Sans"),    desc: k("Clean proportional text") },
  { id: "opendyslexic", label: "OpenDyslexic",   desc: k("Dyslexia-friendly") },
];

const FONT_SIZES: { id: FontSize; label: string }[] = [
  { id: "sm", label: "S" },
  { id: "md", label: "M" },
  { id: "lg", label: "L" },
  { id: "xl", label: "XL" },
];

/** `onHubs`: for those who use hubs. */
export default function SettingsPanel({ onClose, onHubs }: { onClose: () => void; onHubs?: () => void }) {
  const { theme, font, fontSize, language, setTheme, setFont, setFontSize, setLanguage } =
    useSettingsStore();

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center"
      onClick={onClose}
    >
      {/* Backdrop */}
      <div className="absolute inset-0 bg-cyber-bg/80 backdrop-blur-sm" />

      {/* Panel */}
      <div
        className="relative z-10 w-full max-w-sm bg-cyber-card border border-cyber-border rounded-lg shadow-glow p-5 space-y-5"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center justify-between">
          <h2 className="text-cyber-heading font-semibold text-base font-mono">
            // {t("Settings")}
          </h2>
          <button
            onClick={onClose}
            className="text-cyber-text-dim hover:text-cyber-text transition-colors text-lg leading-none"
            aria-label={t("Close settings")}
          >
            ✕
          </button>
        </div>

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
            {THEMES.map((one) => (
              <button
                key={one.id}
                onClick={() => setTheme(one.id)}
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
                <span className="font-mono flex-1 text-left">{t(one.label)}</span>
                <span className="text-xs text-cyber-text-dim hidden sm:block">
                  {t(one.desc)}
                </span>
                {theme === one.id && (
                  <span className="text-cyber-green text-xs shrink-0">✓</span>
                )}
              </button>
            ))}
          </div>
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
      </div>
    </div>
  );
}
