import { metatypeLabel, traditionLabel, type ComputedCharacter } from "../../store/characterStore";

export default function Header({
  base,
  tradition,
  onPlayMode,
  reset,
  handleExportJson,
  handleExportChummer,
}: {
  base: ComputedCharacter["base"];
  tradition: ComputedCharacter["base"]["magic_tradition"];
  onPlayMode: (() => void) | undefined;
  reset: () => void;
  handleExportJson: () => Promise<void>;
  handleExportChummer: () => Promise<void>;
}) {
  return (
    <div className="flex items-center justify-between mb-6">
      <div>
        <h1 className="text-3xl font-bold text-cyber-heading">{base.name}</h1>
        <p className="text-cyber-text-dim font-mono">
          {base.edition} {metatypeLabel(base.metatype, base.racial_limits?.metavariant)} // Character Sheet
          {tradition && <span className="text-cyber-blue ml-2">[{traditionLabel(tradition)}{base.tradition_name ? ` · ${base.tradition_name}` : ""}]</span>}
        </p>
      </div>
      <div className="flex gap-2 flex-wrap">
        {onPlayMode && (
          <button
            onClick={onPlayMode}
            title="Switch to Play Mode"
            className="px-3 py-2 bg-cyber-card border border-cyber-border hover:border-cyber-green text-cyber-green rounded text-sm transition-colors font-mono"
          >
            ⚔ Play
          </button>
        )}
        <button
          onClick={handleExportJson}
          title="Export character as JSON"
          className="px-3 py-2 bg-cyber-card border border-cyber-border hover:border-cyber-border-bright text-cyber-text-dim hover:text-cyber-text rounded text-sm transition-colors font-mono"
        >
          ↓ JSON
        </button>
        {base.edition === "SR5" && <button
          onClick={handleExportChummer}
          title="Export to Chummer5a"
          className="px-3 py-2 bg-cyber-card border border-cyber-border hover:border-cyber-border-bright text-cyber-text-dim hover:text-cyber-text rounded text-sm transition-colors font-mono"
        >
          ↓ Chummer
        </button>}
        <button
          onClick={() => window.print()}
          title="Print character sheet"
          className="px-3 py-2 bg-cyber-card border border-cyber-border hover:border-cyber-blue text-cyber-blue rounded text-sm transition-colors font-mono"
        >
          ⎙ Print
        </button>
        <button
          onClick={reset}
          className="px-4 py-2 bg-cyber-card border border-cyber-border hover:border-cyber-border-bright rounded text-sm text-cyber-text transition-colors"
        >
          ← Characters
        </button>
      </div>
    </div>
  );
}
