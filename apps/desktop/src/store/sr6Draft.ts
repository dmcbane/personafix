import { hasRule } from "./houseRules";
import { asBefore, innateMagic, talentBefore } from "./sr6Qualities";
import type {
  BuildSettings,
  CharacterDraft,
  LifeResult,
  MagicTradition,
  PriorityLevel,
  PrioritySelection,
  Quality,
  RacialLimits,
  Raise,
  Sr6Life,
  Sr6LifePath,
  Sr6Pool,
  Sr6PointBuy,
  Sr6Purchases,
  Sr6Talent,
} from "./types";

export function pointBuy(build: BuildSettings | null): Sr6PointBuy | null {
  const method = build?.sr6_method;
  return method && "PointBuy" in method ? method.PointBuy : null;
}

export function lifePath(build: BuildSettings | null): Sr6LifePath | null {
  const method = build?.sr6_method;
  return method && "LifePath" in method ? method.LifePath : null;
}

const LETTERS: PriorityLevel[] = ["A", "B", "C", "D", "E"];

/** The row of the priority table that a letter stands for. */
export const rowOf = (build: BuildSettings | null, letter: PriorityLevel): PriorityLevel =>
  LETTERS[Math.min(LETTERS.length - 1, LETTERS.indexOf(letter) + (build?.sr6_level?.rows_lower ?? 0))];

/** The letters that this way to make a character has. */
export const lettersOf = (build: BuildSettings | null): PriorityLevel[] =>
  LETTERS.filter((l) => (build?.method === "SumToTen" ? l >= (build.sr6_level?.highest ?? "A") : build?.priority_array.includes(l)));

/** What the character can be, besides mundane. */
export function talents({ build, priority_selection }: CharacterDraft): Sr6Talent[] {
  const row = rowOf(build, priority_selection?.magic_or_resonance ?? "E");
  const other = pointBuy(build)?.talents ?? lifePath(build)?.talents;
  if (other) return other;
  const all = build?.sr6?.talents[row] ?? [];
  const mystic = hasRule(build, "alternate_mystics") && all.find((t) => t.tradition === "MysticAdept");
  return mystic ? [...all, { ...mystic, tradition: "AlternateMystic" }] : all;
}

/** Whether someone with a priority for talents can still be mundane. */
export const mundaneToo = ({ build, priority_selection }: CharacterDraft) =>
  !priority_selection || build?.sr6_level?.mundane_at === priority_selection.magic_or_resonance;

const NOTHING: Sr6Purchases = { nuyen: 0, learned: 0 };
export const bought = (draft: CharacterDraft) => draft.purchases.sr6 ?? NOTHING;

export const withBought = (draft: CharacterDraft, change: Partial<Sr6Purchases>): CharacterDraft => ({
  ...draft, purchases: { ...draft.purchases, sr6: { ...bought(draft), ...change } },
});

export const NO_LIFE: Sr6Life = {
  nationality: "", native_language: "", childhood_skills: [], home: "", strongest_skill: "", best_attribute: "",
  second_attribute: "", early_qualities: [[], [], []], contacts: [], first_contact: [], steps: [],
  attribute_moved: null, skill_moved: null,
};

export const withLife = (draft: CharacterDraft, next: (life: Sr6Life) => Partial<Sr6Life>): CharacterDraft => {
  const life = bought(draft).life ?? NO_LIFE;
  return withBought(draft, { life: { ...life, ...next(life) } });
};

/** The draft with what follows from its life; itself if nothing changes. */
export function withResult(draft: CharacterDraft, result: LifeResult): CharacterDraft {
  const { attributes, skills, knowledge_skills, contacts, life } = result;
  const has = (d: CharacterDraft) => JSON.stringify([d.attributes, d.skills, d.knowledge_skills, d.contacts, bought(d).life]);
  const next = { ...withBought(draft, { life }), attributes, skills, knowledge_skills, contacts };
  return has(next) === has(draft) ? draft : next;
}

/** Whether a character like this can learn the skill at all; one at its highest was learned. */
export const learnable = (s: Raise) => !s.blocked.english || s.from >= s.most;

/** How a life refers to a quality. */
export const lifeQuality = (q: Quality) => (q.choice ? `${q.name} (${q.choice})` : q.name);

/** Character points for as many as were used. */
export const price = (pool: Sr6Pool, used: number) => Math.max(0, used - pool.free) * pool.cost;

/** With this talent, or the first that a priority offers; what was bought for Magic or Resonance
 *  is given back. */
export const withTalent = (draft: CharacterDraft, wanted: MagicTradition | null) =>
  asBefore(draft, (d) => talented(d, wanted));

function talented(draft: CharacterDraft, wanted: MagicTradition | null): CharacterDraft {
  const offered = talents(draft);
  const chosen = offered.find((t) => t.tradition === wanted);
  // With priorities, the letter decides whether someone can be mundane.
  const talent = chosen ?? (mundaneToo(draft) ? undefined : offered[0]);
  const emerged = talent?.tradition === "Technomancer";
  const refund = (bought: Record<string, number> = {}) => ({ ...bought, magic: 0, resonance: 0 });
  return {
    ...draft,
    magic_tradition: talent?.tradition ?? null,
    complex_forms: emerged ? draft.complex_forms : [],
    attributes: {
      ...draft.attributes,
      // Every member of some species has a little.
      magic: talent && !emerged ? talent.rating : emerged ? null : innateMagic(draft),
      resonance: talent && emerged ? talent.rating : null,
    },
    purchases: {
      ...draft.purchases,
      attribute_adjusted: refund(draft.purchases.attribute_adjusted),
      attribute_karma: refund(draft.purchases.attribute_karma),
      power_points: talent?.tradition === draft.magic_tradition ? draft.purchases.power_points : null,
      sr6: { ...bought(draft), learned: 0 },
    },
  };
}

/** Gives a category this level; the category that had it takes the old one, unless the levels only
 *  have to add up. */
export function withPriority(
  draft: CharacterDraft,
  category: keyof PrioritySelection,
  level: PriorityLevel,
): CharacterDraft {
  const old = draft.priority_selection;
  if (!old || old[category] === level) return draft;
  const free = draft.build?.method === "SumToTen";
  const other = !free && (Object.keys(old) as (keyof PrioritySelection)[]).find((c) => old[c] === level);
  const chosen = { ...old, ...(other && { [other]: old[category] }), [category]: level };
  const next = { ...draft, priority_selection: chosen };
  const same = chosen.magic_or_resonance === old.magic_or_resonance;
  return same ? next : withTalent(next, talentBefore(draft));
}

/** With priorities, mundane where the metatype allows it. */
export function startSr6(draft: CharacterDraft, limits: RacialLimits, build: BuildSettings): void {
  if (build.sr6_method) {
    Object.assign(draft, withTalent(draft, null));
    return;
  }
  const rows = limits.priority.map((g) => g.level);
  const allowed = build.priority_array.filter((l) => rows.includes(rowOf(build, l)));
  const metatype = allowed.find((l) => l !== "E") ?? allowed[0] ?? build.priority_array[0];
  const left = [...build.priority_array];
  left.splice(left.indexOf(metatype), 1);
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
