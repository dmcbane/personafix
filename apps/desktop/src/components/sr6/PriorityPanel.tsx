import {
  PRIORITY_CATEGORIES,
  PRIORITY_LEVELS,
  type PriorityCategory,
  useCharacterStore,
} from "../../store/characterStore";
import { traditionLabel } from "../../store/helpers";
import { withPriority, withTalent } from "../../store/sr6Draft";
import type { CharacterDraft, PriorityLevel } from "../../store/types";
import { change, Title } from "./ui";

const box = (chosen: boolean) =>
  `px-2 py-1.5 rounded text-xs font-mono border transition-all ${
    chosen
      ? "bg-cyber-green-dim border-cyber-green text-cyber-green font-semibold"
      : "bg-cyber-card border-cyber-border text-cyber-text-dim hover:border-cyber-border-bright"
  }`;

/** What a level gives; null if it can't be chosen. */
function gives(draft: CharacterDraft, category: PriorityCategory, level: PriorityLevel): string | null {
  const table = draft.build?.sr6;
  switch (category) {
    case "metatype": {
      const grant = draft.racial_limits?.priority.find((g) => g.level === level);
      return grant ? `${grant.special_points} adjustment points` : null;
    }
    case "attributes":
      return `${table?.attribute_points[level] ?? 0} points`;
    case "skills":
      return `${table?.skill_points[level] ?? 0} points`;
    case "resources":
      return `${(draft.build?.resources[level] ?? 0).toLocaleString()}¥`;
    case "magic_or_resonance": {
      const talents = table?.talents[level] ?? [];
      const ratings = [...new Set(talents.map((t) => t.rating))].sort();
      return ratings.length === 0 ? "Mundane" : `Rating ${ratings.join(" or ")}`;
    }
  }
}

export default function PriorityPanel() {
  const draft = useCharacterStore((s) => s.draft);
  if (!draft?.priority_selection) return null;
  const chosen = draft.priority_selection;
  const talents = draft.build?.sr6?.talents[chosen.magic_or_resonance] ?? [];
  return (
    <div>
      <Title>Priorities</Title>
      <p className="text-sm text-cyber-text-dim mb-4">
        Each letter is used once. Choosing one that is taken swaps the two. The other ways to build
        an SR6 character aren't available yet.
      </p>
      <table className="w-full text-sm">
        <thead>
          <tr className="border-b border-cyber-border font-mono text-xs">
            <th className="text-left py-2 text-cyber-text-dim">Category</th>
            {PRIORITY_LEVELS.map((level) => (
              <th key={level} className="text-cyber-green">{level}</th>
            ))}
          </tr>
        </thead>
        <tbody>
          {PRIORITY_CATEGORIES.map(({ key, label }) => (
            <tr key={key} className="border-b border-cyber-border/50">
              <td className="py-2 pr-4 text-cyber-heading">{label}</td>
              {PRIORITY_LEVELS.map((level) => {
                const text = gives(draft, key, level);
                return (
                  <td key={level} className="py-2 px-1">
                    <button
                      aria-label={`${label} ${level}`}
                      disabled={text === null}
                      onClick={() => change((d) => withPriority(d, key, level))}
                      className={`w-full disabled:opacity-40 ${box(chosen[key] === level)}`}
                    >
                      {text ?? "Not available"}
                    </button>
                  </td>
                );
              })}
            </tr>
          ))}
        </tbody>
      </table>
      {talents.length > 0 && (
        <>
          <h3 className="text-base font-semibold text-cyber-heading font-mono mt-6 mb-2">// Talent</h3>
          <div className="flex flex-wrap gap-2">
            {talents.map((t) => (
              <button
                key={t.tradition}
                onClick={() => change((d) => withTalent(d, t.tradition))}
                className={box(draft.magic_tradition === t.tradition)}
              >
                {traditionLabel(t.tradition)} ({t.rating})
              </button>
            ))}
          </div>
        </>
      )}
    </div>
  );
}
