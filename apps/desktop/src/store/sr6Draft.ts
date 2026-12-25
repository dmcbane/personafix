import type {
  BuildSettings,
  CharacterDraft,
  MagicTradition,
  PriorityLevel,
  PrioritySelection,
  RacialLimits,
} from "./types";

const talents = (build: BuildSettings | null, level: PriorityLevel) => build?.sr6?.talents[level] ?? [];

/** With this talent, or the first that the level offers; what was bought for Magic or Resonance
 *  is given back. */
export function withTalent(draft: CharacterDraft, wanted: MagicTradition | null): CharacterDraft {
  const level = draft.priority_selection?.magic_or_resonance ?? "E";
  const offered = talents(draft.build, level);
  const talent = offered.find((t) => t.tradition === wanted) ?? offered[0];
  const emerged = talent?.tradition === "Technomancer";
  const refund = (bought: Record<string, number> = {}) => ({ ...bought, magic: 0, resonance: 0 });
  return {
    ...draft,
    magic_tradition: talent?.tradition ?? null,
    complex_forms: emerged ? draft.complex_forms : [],
    attributes: {
      ...draft.attributes,
      magic: talent && !emerged ? talent.rating : null,
      resonance: talent && emerged ? talent.rating : null,
    },
    purchases: {
      ...draft.purchases,
      attribute_adjusted: refund(draft.purchases.attribute_adjusted),
      attribute_karma: refund(draft.purchases.attribute_karma),
    },
  };
}

/** Gives a category this level; the category that had it takes the old one. */
export function withPriority(
  draft: CharacterDraft,
  category: keyof PrioritySelection,
  level: PriorityLevel,
): CharacterDraft {
  const old = draft.priority_selection;
  if (!old || old[category] === level) return draft;
  const other = (Object.keys(old) as (keyof PrioritySelection)[]).find((c) => old[c] === level);
  const chosen = { ...old, ...(other && { [other]: old[category] }), [category]: level };
  const next = { ...draft, priority_selection: chosen };
  const same = chosen.magic_or_resonance === old.magic_or_resonance;
  return same ? next : withTalent(next, draft.magic_tradition);
}

/** Mundane where the metatype allows it. */
export function startSr6(draft: CharacterDraft, limits: RacialLimits, build: BuildSettings): void {
  const allowed = limits.priority.map((g) => g.level);
  const metatype = allowed.find((l) => l !== "E") ?? "E";
  const left = build.priority_array.filter((l) => l !== metatype);
  const magic = left.pop() ?? "E";
  draft.priority_selection = {
    metatype,
    magic_or_resonance: magic,
    attributes: left[0],
    skills: left[1],
    resources: left[2],
  };
  Object.assign(draft, withTalent(draft, null));
}
