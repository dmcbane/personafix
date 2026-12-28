import { About } from "./BookText";
import { qualityShown } from "../store/helpers";
import { AiPrograms, inherent } from "./Ai";
import CritterPowersBlock from "./CritterPowers";
import { GrantedChoice } from "./useTrait";
import Unapplied from "./Unapplied";
import QualityPicker from "./QualityPicker";
import { useCharacterStore } from "../store/characterStore";
import type { Quality } from "../store/types";
import { useGameDataStore } from "../store/gameDataStore";
import { rich, t } from "../lang";

export default function QualityPanel() {
  const draft = useCharacterStore((s) => s.draft);
  const unapplied = useCharacterStore((s) => s.unapplied);
  const addQuality = useCharacterStore((s) => s.addQuality);
  const chooseForQuality = useCharacterStore((s) => s.chooseForQuality);
  const removeQuality = useCharacterStore((s) => s.removeQuality);
  const uncounted = useCharacterStore((s) => s.uncounted);
  const rules = useCharacterStore((s) => s.rules);
  const critter = useCharacterStore((s) => s.critter);
  const addItem = useCharacterStore((s) => s.addItem);
  const removeItem = useCharacterStore((s) => s.removeItem);
  const updateItem = useCharacterStore((s) => s.updateItem);
  const validate = useCharacterStore((s) => s.validate);
  const gameQualities = useGameDataStore((s) => s.qualities);
  const gameDataLoaded = useGameDataStore((s) => s.loaded);

  if (!draft) return null;

  // SR4 karma characters pay two karma for each build point.
  const sr4 = draft.edition === "SR4";
  const isKarma = !sr4 || draft.build?.method === "Karma";
  const costUnit = isKarma ? t("karma") : t("BP");
  const factor = sr4 && isKarma ? (rules.quality_karma ?? 2) : 1;
  const limit = rules.quality_limit ?? draft.build?.quality_limit ?? (sr4 ? 35 : 25);
  const perArt = isKarma ? (rules.art_karma ?? 10) : (rules.art_points ?? 5);
  const over = (cost: number, unlimited: string) => cost > limit && !rules[unlimited];

  // Ratings in SR4 martial arts count against the same limit.
  const arts = sr4 ? draft.items.filter((i) => i.kind === "martialarts/martialarts") : [];
  const artCost = arts.reduce((sum, a) => sum + a.rating * perArt, 0);
  const free = (q: Quality) => q.free || uncounted.ids.includes(q.id);
  const counted = (q: Quality) => !q.outside_limit && !free(q);
  const posCost = draft.qualities
    .filter((q) => q.quality_type === "Positive" && counted(q))
    .reduce((sum, q) => sum + Math.abs(q.cost) * factor, artCost - uncounted.points[0] * factor);
  const negCost = draft.qualities
    .filter((q) => q.quality_type === "Negative" && counted(q))
    .reduce((sum, q) => sum + Math.abs(q.cost) * factor, -uncounted.points[1] * factor);

  return (
    <div>
      <h2 className="text-xl font-semibold mb-4 text-cyber-heading">
        // {t("Qualities")}
      </h2>

      {/* Stats */}
      <div className="flex gap-4 text-sm text-cyber-text-dim mb-4 font-mono">
        <span>
          {rich("Positive: {cost}/{limit} {unit}", {
            cost: <span className={over(posCost, "unlimited_positive") ? "text-cyber-red" : "text-cyber-green"}>{posCost}</span>,
            limit,
            unit: costUnit,
          })}
          {artCost > 0 && <> {t("({cost} of it martial arts)", { cost: artCost })}</>}
        </span>
        <span>
          {rich("Negative: {cost}/{limit} {unit}", {
            cost: <span className={over(negCost, "unlimited_negative") && !rules.nothing_beyond_limit ? "text-cyber-red" : "text-cyber-green"}>{negCost}</span>,
            limit,
            unit: costUnit,
          })}
        </span>
        {gameDataLoaded && (
          <span className="text-cyber-green-dim">
            {t("({n} from game data)", { n: gameQualities.length })}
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
        <p className="text-cyber-text-dim text-sm font-mono">{t("No qualities selected.")}</p>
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
                {qualityShown(q)}
                <About of={{ kinds: "qualities/qualities", name: q.name, source: q.source }} />
              </span>
              {q.data?.asks === true && (
                <GrantedChoice edition={draft.edition} name={q.name} choice={q.choice ?? ""} onChange={(choice) => { chooseForQuality(q.id, choice); validate(); }} />
              )}
              <span className="text-cyber-text-dim font-mono text-xs">
                {free(q) && !q.metagenic ? t("free") : `${q.cost * factor} ${costUnit}`}
              </span>
              <button
                disabled={q.free || q.id.startsWith("granted:")}
                title={q.free || q.id.startsWith("granted:") ? t("Comes with something else, such as the metatype") : undefined}
                onClick={() => { removeQuality(q.id); validate(); }}
                className="disabled:opacity-30 text-cyber-red hover:text-cyber-red/80 ml-2 transition-colors"
              >
                X
              </button>
            </div>
          ))}
        </div>
      )}
      {draft.racial_limits?.depth && (
        <div className="mt-6">
          <AiPrograms character={draft} known={inherent(draft.qualities)} karma={null} busy={false} add={(item) => addItem(item, null)} remove={(i) => removeItem(i.id)} />
        </div>
      )}
      {critter && (
        <div className="mt-6">
          <CritterPowersBlock
            character={draft}
            critter={critter}
            karma={null}
            busy={false}
            add={(item) => addItem(item, null)}
            choose={(item, choice) => updateItem(item.id, { choice })}
            remove={(p) => removeItem(p.item_id)}
          />
        </div>
      )}
      <Unapplied unapplied={unapplied} />
    </div>
  );
}
