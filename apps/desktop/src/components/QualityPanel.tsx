import { qualityLabel } from "../store/helpers";
import Unapplied from "./Unapplied";
import QualityPicker from "./QualityPicker";
import { useCharacterStore } from "../store/characterStore";
import { useGameDataStore } from "../store/gameDataStore";

export default function QualityPanel() {
  const draft = useCharacterStore((s) => s.draft);
  const unapplied = useCharacterStore((s) => s.unapplied);
  const addQuality = useCharacterStore((s) => s.addQuality);
  const removeQuality = useCharacterStore((s) => s.removeQuality);
  const validate = useCharacterStore((s) => s.validate);
  const gameQualities = useGameDataStore((s) => s.qualities);
  const gameDataLoaded = useGameDataStore((s) => s.loaded);

  if (!draft) return null;

  // SR4 karma characters pay two karma for each build point.
  const sr4 = draft.edition === "SR4";
  const isKarma = !sr4 || draft.build?.method === "Karma";
  const costUnit = isKarma ? "karma" : "BP";
  const factor = sr4 && isKarma ? 2 : 1;
  const limit = draft.build?.quality_limit ?? (sr4 ? 35 : 25);

  // Ratings in SR4 martial arts count against the same limit.
  const arts = sr4 ? draft.items.filter((i) => i.kind === "martialarts/martialarts") : [];
  const artCost = arts.reduce((sum, a) => sum + a.rating * 5 * factor, 0);
  const posCost = draft.qualities
    .filter((q) => q.quality_type === "Positive" && !q.outside_limit && !q.free)
    .reduce((sum, q) => sum + Math.abs(q.cost) * factor, artCost);
  const negCost = draft.qualities
    .filter((q) => q.quality_type === "Negative" && !q.outside_limit && !q.free)
    .reduce((sum, q) => sum + Math.abs(q.cost) * factor, 0);

  return (
    <div>
      <h2 className="text-xl font-semibold mb-4 text-cyber-heading">
        // Qualities
      </h2>

      {/* Stats */}
      <div className="flex gap-4 text-sm text-cyber-text-dim mb-4 font-mono">
        <span>
          Positive:{" "}
          <span className={posCost > limit ? "text-cyber-red" : "text-cyber-green"}>
            {posCost}
          </span>
          /{limit} {costUnit}
          {artCost > 0 && ` (${artCost} of it martial arts)`}
        </span>
        <span>
          Negative:{" "}
          <span className={negCost > limit ? "text-cyber-red" : "text-cyber-green"}>
            {negCost}
          </span>
          /{limit} {costUnit}
        </span>
        {gameDataLoaded && (
          <span className="text-cyber-green-dim">
            ({gameQualities.length} from game data)
          </span>
        )}
      </div>

      <QualityPicker
        character={draft}
        price={(q) => `${q.cost * factor} ${costUnit}`}
        onAdd={addQuality}
      />

      {/* Selected qualities */}
      {draft.qualities.length === 0 ? (
        <p className="text-cyber-text-dim text-sm font-mono">No qualities selected.</p>
      ) : (
        <div className="space-y-1">
          {draft.qualities.map((q) => (
            <div
              key={q.id}
              className="flex items-center gap-2 bg-cyber-card border border-cyber-border rounded px-3 py-1.5 text-sm"
            >
              <span className={q.quality_type === "Positive" ? "text-cyber-green" : "text-cyber-red"}>
                {q.quality_type === "Positive" ? "+" : "-"}
              </span>
              <span className="flex-1">
                {qualityLabel(q)}
              </span>
              <span className="text-cyber-text-dim font-mono text-xs">
                {q.free ? "free" : `${q.cost * factor} ${costUnit}`}
              </span>
              <button
                disabled={q.free}
                title={q.free ? "Comes with something else, such as the metatype" : undefined}
                onClick={() => { removeQuality(q.id); validate(); }}
                className="disabled:opacity-30 text-cyber-red hover:text-cyber-red/80 ml-2 transition-colors"
              >
                X
              </button>
            </div>
          ))}
        </div>
      )}
      <Unapplied unapplied={unapplied} />
    </div>
  );
}
