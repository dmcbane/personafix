import { metatypeLabel, traditionLabel, type ComputedCharacter } from "../../store/characterStore";
import { anything, t } from "../../lang";

export default function Header({
  base,
  tradition,
  onPlayMode,
  onSheets,
  reset,
  handleExportJson,
  handleExportChummer,
  handleExportTabletop,
}: {
  base: ComputedCharacter["base"];
  tradition: ComputedCharacter["base"]["magic_tradition"];
  onPlayMode: (() => void) | undefined;
  onSheets: () => void;
  reset: () => void;
  handleExportJson: () => Promise<void>;
  handleExportChummer: () => Promise<void>;
  handleExportTabletop: () => Promise<void>;
}) {
  return (
    <div className="flex items-center justify-between mb-6">
      <div>
        <h1 className="text-3xl font-bold text-cyber-heading">{base.name}</h1>
        <p className="text-cyber-text-dim font-mono">
          {t("{edition} {metatype} // Character Sheet", { edition: base.edition, metatype: metatypeLabel(base.metatype, base.racial_limits?.metavariant) })}
          {tradition && <span className="text-cyber-blue ml-2">[{traditionLabel(tradition)}{base.tradition_name ? ` · ${anything(base.tradition_name)}` : ""}]</span>}
        </p>
      </div>
      <div className="flex gap-2 flex-wrap">
        {onPlayMode && (
          <button
            onClick={onPlayMode}
            title={t("Switch to Play Mode")}
            className="px-3 py-2 bg-cyber-card border border-cyber-border hover:border-cyber-green text-cyber-green rounded text-sm transition-colors font-mono"
          >
            {t("⚔ Play")}
          </button>
        )}
        <button
          onClick={handleExportJson}
          title={t("Export character as JSON")}
          className="px-3 py-2 bg-cyber-card border border-cyber-border hover:border-cyber-border-bright text-cyber-text-dim hover:text-cyber-text rounded text-sm transition-colors font-mono"
        >
          {t("↓ JSON")}
        </button>
        {base.edition !== "SR6" && <button
          onClick={handleExportChummer}
          title={t("Export to Chummer")}
          className="px-3 py-2 bg-cyber-card border border-cyber-border hover:border-cyber-border-bright text-cyber-text-dim hover:text-cyber-text rounded text-sm transition-colors font-mono"
        >
          {t("↓ Chummer")}
        </button>}
        {base.edition !== "SR4" && <button
          onClick={handleExportTabletop}
          title={t("Export for FoundryVTT and Roll20")}
          className="px-3 py-2 bg-cyber-card border border-cyber-border hover:border-cyber-border-bright text-cyber-text-dim hover:text-cyber-text rounded text-sm transition-colors font-mono"
        >
          {t("↓ Tabletop")}
        </button>}
        <button
          onClick={onSheets}
          title={t("Print the character or save it as PDF, HTML or text")}
          className="px-3 py-2 bg-cyber-card border border-cyber-border hover:border-cyber-blue text-cyber-blue rounded text-sm transition-colors font-mono"
        >
          {t("⎙ Sheets")}
        </button>
        <button
          onClick={reset}
          className="px-4 py-2 bg-cyber-card border border-cyber-border hover:border-cyber-border-bright rounded text-sm text-cyber-text transition-colors"
        >
          ← {t("Characters")}
        </button>
      </div>
    </div>
  );
}
