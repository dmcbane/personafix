import {
  PRIORITY_CATEGORIES,
  PRIORITY_LEVELS,
  type PriorityCategory,
  useCharacterStore,
} from "../../store/characterStore";
import { lettersOf, mundaneToo, pointBuy, rowOf, talents, withPriority } from "../../store/sr6Draft";
import type { CharacterDraft, PriorityLevel } from "../../store/types";
import PointBuyPanel from "./PointBuyPanel";
import TalentPicker from "./TalentPicker";
import { box, change, Title } from "./ui";
import { num, t, tn } from "../../lang";

/** What a level is worth where the levels only have to add up. */
const VALUES: Record<PriorityLevel, number> = { A: 4, B: 3, C: 2, D: 1, E: 0 };

/** What a level gives; null if it can't be chosen. */
function gives(draft: CharacterDraft, category: PriorityCategory, letter: PriorityLevel): string | null {
  if (!lettersOf(draft.build).includes(letter)) return null;
  const level = rowOf(draft.build, letter);
  const table = draft.build?.sr6;
  switch (category) {
    case "metatype": {
      const grant = draft.racial_limits?.priority.find((g) => g.level === level);
      return grant ? tn(grant.special_points, "{n} adjustment point", "{n} adjustment points") : null;
    }
    case "attributes":
      return tn(table?.attribute_points[level] ?? 0, "{n} point", "{n} points");
    case "skills":
      return tn(table?.skill_points[level] ?? 0, "{n} point", "{n} points");
    case "resources":
      return `${num(draft.build?.resources[level] ?? 0)}¥`;
    case "magic_or_resonance": {
      const talents = table?.talents[level] ?? [];
      const ratings = [...new Set(talents.map((talent) => talent.rating))].sort();
      return ratings.length === 0 ? t("Mundane") : t("Rating {ratings}", { ratings: ratings.join(t(" or ")) });
    }
  }
}

export default function PriorityPanel() {
  const draft = useCharacterStore((s) => s.draft);
  const rules = pointBuy(draft?.build ?? null);
  if (rules) return <PointBuyPanel rules={rules} />;
  if (!draft?.priority_selection) return null;
  const chosen = draft.priority_selection;
  const target = draft.build?.method === "SumToTen" ? draft.build.sum_to_ten : null;
  const letters = draft.build?.priority_array ?? PRIORITY_LEVELS;
  const once = new Set(letters).size === letters.length;
  const lower = draft.build?.sr6_level?.rows_lower ?? 0;
  const total = PRIORITY_CATEGORIES.reduce((sum, { key }) => sum + VALUES[chosen[key]], 0);
  return (
    <div>
      <Title>{t("Priorities")}</Title>
      <p className="text-sm text-cyber-text-dim mb-4">
        {target === null
          ? `${once ? t("Each letter is used once.") : t("The letters to use are {letters}.", { letters: letters.join(", ") })} ${t("Choosing one that is taken swaps the two.")}`
          : t("Any letters whose values add up to {target}: A is 4, B 3, C 2, D 1 and E 0. Now they add up to {total}.", { target, total })}
        {lower > 0 && ` ${t("At this level of play, each gives what the row below it says in the book.")}`}
      </p>
      <table className="w-full text-sm">
        <thead>
          <tr className="border-b border-cyber-border font-mono text-xs">
            <th className="text-left py-2 text-cyber-text-dim">{t("Category")}</th>
            {PRIORITY_LEVELS.map((level) => (
              <th key={level} className="text-cyber-green">{level}</th>
            ))}
          </tr>
        </thead>
        <tbody>
          {PRIORITY_CATEGORIES.map(({ key, label }) => (
            <tr key={key} className="border-b border-cyber-border/50">
              <td className="py-2 pr-4 text-cyber-heading">{t(label)}</td>
              {PRIORITY_LEVELS.map((level) => {
                const text = gives(draft, key, level);
                return (
                  <td key={level} className="py-2 px-1">
                    <button
                      aria-label={`${t(label)} ${level}`}
                      disabled={text === null}
                      onClick={() => change((d) => withPriority(d, key, level))}
                      className={`w-full disabled:opacity-40 ${box(chosen[key] === level)}`}
                    >
                      {text ?? t("Not available")}
                    </button>
                  </td>
                );
              })}
            </tr>
          ))}
        </tbody>
      </table>
      {talents(draft).length > 0 && <TalentPicker mundane={mundaneToo(draft)} />}
    </div>
  );
}
