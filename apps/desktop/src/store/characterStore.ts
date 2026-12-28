import { t, type Said } from "../lang/words";
import { fmtErr } from "../utils";
import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import type {
  Condition,
  CritterPowers,
  Uncounted,
  BuildMethod,
  LifeModule,
  RacialLimits,
  Skill,
  SkillGroup,
  Quality,
  LedgerEvent,
  Budget,
  BuildSettings,
  ValidationError,
  PriorityLevel,
  MagicTradition,
  CharacterDraft,
  ComputedCharacter,
  OwnedItem,
  OtherBook,
  Purchases,
  KnowledgeSkill,
  DraftSpell,
  DraftAdeptPower,
  DraftComplexForm,
  Contact,
  CharacterSummary,
  Edition,
  Learning,
  Magic,
  Resonance,
  Sr6Magic,
  LifeResult,
} from "./types";
import type {
  AttributeName,
  PriorityCategory,
} from "./rulesTables";
import {
  startingMagic,
  STARTING_DEPTH,
} from "./rulesTables";

import { hasPowers, isMystic, magicOf } from "./helpers";
import { firstTalent } from "./sr4Priorities";
import { startSr6, withResult } from "./sr6Draft";

export * from "./types";
export * from "./rulesTables";
export * from "./helpers";

interface CharacterState {
  // Current draft being built
  draft: CharacterDraft | null;
  racialLimits: RacialLimits | null;
  validationErrors: ValidationError[];
  budget: Budget[];
  /** Rating of the skills that come free with an SR5 magic priority. */
  freeSkillRating: number;
  /** The only skills that can come free with it; null when it doesn't name them. */
  freeSkillNames: string[] | null;
  /** The skill groups one of which comes free with it, and its rating. */
  freeGroups: [string[], number] | null;
  /** What can be learned, and how far. */
  learning: Learning | null;
  nativeLanguages: number;
  /** Price of each item, parts included, by its id. */
  itemCosts: Record<string, number>;
  contactCosts: Record<string, number>;
  /** Bonuses of the draft that aren't applied yet. */
  unapplied: Said[];
  /** Least and most of the Magic the draft has by nature, without a talent. */
  naturalMagic: [number, number] | null;
  /** What the draft can do with magic. null: not checked yet. */
  magic: Magic | null;
  /** SR6. null: not Awakened, or not checked yet. */
  sr6Magic: Sr6Magic | null;
  /** SR6: what follows from the draft's life path. */
  life: LifeResult | null;
  /** The same for a technomancer. */
  resonance: Resonance | null;
  critter: CritterPowers | null;
  uncounted: Uncounted;
  /** What the table's rules, or else the rulebook's, say for the draft. */
  rules: Record<string, number>;
  /** What the draft has from books that aren't in use. */
  otherBooks: OtherBook[];
  /** Raise or lower a trait by levels bought with karma, on top of points. */
  changeAttributeKarma: (attr: string, change: number) => void;
  changeSkillKarma: (skillId: string, change: number) => void;
  changeGroupKarma: (name: string, change: number) => void;
  changeKnowledgeKarma: (name: string, change: number) => void;
  setSpecializationKarma: (skillId: string, name: string, karma: boolean) => void;
  /** Take a skill as one that comes free with the priority; 0 to stop. */
  setFreeSkill: (skillId: string, rating: number) => void;
  /** The same for a skill group. */
  setFreeGroup: (name: string, rating: number) => void;
  /** Essence left in the draft, in hundredths, worked out by the rules engine. */
  essence: number;
  // Saved character (after finalization or load)
  savedCharacter: ComputedCharacter | null;
  // Characters in the active campaign
  characters: CharacterSummary[];

  // Actions
  startNewCharacter: (
    edition: Edition,
    limits: RacialLimits,
    build: BuildSettings,
    name: string,
  ) => Promise<void>;
  /** Opens a draft made elsewhere, such as a critter. */
  openDraft: (draft: CharacterDraft) => void;
  setAttribute: (attr: AttributeName, value: number) => void;
  setMagic: (value: number | null) => void;
  setResonance: (value: number | null) => void;
  setDepth: (value: number) => void;
  setMagicTradition: (tradition: MagicTradition | null) => void;
  addSkill: (skill: Skill) => void;
  removeSkill: (skillId: string) => void;
  updateSkillRating: (skillId: string, rating: number) => void;
  /** Changes a power, or adds it. */
  setPower: (power: DraftAdeptPower) => void;
  setPurchases: (change: Partial<Purchases>) => void;
  /** Changes a complex form, or adds it. */
  setForm: (form: DraftComplexForm) => void;
  /** Rating 0 removes the group. */
  setSkillGroup: (name: string, members: string[], rating: number) => void;
  changeKnowledgeRating: (name: string, rating: number) => void;
  /** Replaces the life modules, and everything they give. */
  setLifeModules: (modules: LifeModule[]) => Promise<void>;
  /** Applies them again, after Magic or Resonance came or went. */
  refreshLifeModules: () => void;
  /** null: as many points as the gear needs. */
  setNuyenPoints: (points: number | null) => void;
  addSpecialization: (skillId: string, specName: string) => void;
  removeSpecialization: (skillId: string, specName: string) => void;
  addQuality: (quality: Quality) => void;
  removeQuality: (qualityId: string) => void;
  /** What a quality that came with something is for. */
  chooseForQuality: (qualityId: string, choice: string) => void;
  /** Add an item, or fit it into the one with this id. */
  addItem: (item: OwnedItem, holderId: string | null) => void;
  moveItem: (id: string, holderId: string | null) => void;
  /** The draft with a kit. */
  takeKit: (draft: CharacterDraft) => void;
  updateItem: (id: string, change: Partial<OwnedItem>) => void;
  removeItem: (id: string) => void;
  addKnowledgeSkill: (skill: KnowledgeSkill) => void;
  removeKnowledgeSkill: (name: string) => void;
  addSpell: (spell: DraftSpell) => void;
  removeSpell: (spellId: string) => void;
  removeAdeptPower: (powerId: string) => void;
  removeComplexForm: (formId: string) => void;
  /** Adds it, or changes the one with its id. */
  saveContact: (contact: Contact) => void;
  removeContact: (contactId: string) => void;
  setPriority: (category: PriorityCategory, level: PriorityLevel) => void;
  cancelDraft: () => void;
  validate: () => Promise<void>;
  saveCharacter: (campaignId: string) => Promise<void>;
  listCharacters: (campaignId: string) => Promise<void>;
  loadCharacter: (id: string) => Promise<void>;
  applyEvent: (characterId: string, event: LedgerEvent) => Promise<void>;
  /** Several changes that belong together: all of them happen, or none. */
  applyEvents: (characterId: string, events: LedgerEvent[]) => Promise<void>;
  /** Damage and spent Edge: shown at once, and saved after a moment without changes. */
  /** Makes what a plugin has proposed, and says what went wrong beside that. */
  acceptPluginChanges: (token: string) => Promise<Said | null>;
  setCondition: (condition: Condition) => void;
  /** Why the last one couldn't be saved. */
  conditionError: string;
  updateNotes: (characterId: string, notes: string) => Promise<void>;
  reset: () => void;
}

let unsaved: { save: () => Promise<void>; timer: ReturnType<typeof setTimeout> } | null = null;

/** Saves damage and spent Edge now, before something that reads the saved character. */
export async function saveCondition() {
  if (!unsaved) return;
  clearTimeout(unsaved.timer);
  await unsaved.save();
}

/** Damage clicked while something else was being saved isn't in the answer yet. */
function withUnsaved(answer: ComputedCharacter): ComputedCharacter {
  const shown = useCharacterStore.getState().savedCharacter;
  return unsaved && shown?.base.id === answer.base.id ? { ...answer, condition: shown.condition } : answer;
}
window.addEventListener("pagehide", () => void saveCondition());

interface StartingBalance {
  karma: number;
  kept: number;
  dice: number;
  bonus: number;
  multiplier: number;
  lifestyle: string;
}

/** The items with one of them, at any depth, changed; null removes it. */
function mapItems(
  items: OwnedItem[],
  id: string,
  change: (item: OwnedItem) => OwnedItem | null,
): OwnedItem[] {
  return items.flatMap((item) => {
    const next = item.id === id ? change(item) : { ...item, children: mapItems(item.children, id, change) };
    return next ? [next] : [];
  });
}

/** Keep a tradition if the level allows it, otherwise pick one that it does. */
function defaultTradition(
  level: PriorityLevel,
  current: MagicTradition | null,
  build: BuildSettings | null | undefined,
): MagicTradition | null {
  if (build?.sr4) return firstTalent(build.sr4, level, current);
  if (level === "E") return null;
  const fits = (t: MagicTradition | null) => startingMagic(build, level, t) > 0;
  if (fits(current)) return current;
  return fits("Magician") ? "Magician" : "Adept";
}

const TALENTS: Record<string, MagicTradition> = {
  Magician: "Magician",
  Adept: "Adept",
  "Mystic Adept": "MysticAdept",
  Technomancer: "Technomancer",
  Apprentice: "Apprentice",
  Enchanter: "Enchanter",
  Explorer: "Explorer",
  Aware: "Aware",
};

/** By the skill group chosen for the quality. */
const ASPECTS: Record<string, MagicTradition> = {
  Sorcery: "AspectedSorcery",
  Conjuring: "AspectedConjuring",
  Enchanting: "AspectedEnchanting",
};

function isPointMethod(method: BuildMethod | undefined): boolean {
  return method === "Karma" || method === "LifeModules";
}

/** SR5 without priorities: everything is bought with karma. */
export function isPointBuy(draft: CharacterDraft): boolean {
  return draft.edition === "SR5" && isPointMethod(draft.build?.method);
}

/** SR4 with priorities, which has an account for each of them. */
export function isSr4Priority(draft: CharacterDraft): boolean {
  return draft.edition === "SR4" && draft.build?.method === "Priority";
}

/** What a quality changes by awakening the character; undefined if it doesn't. With
 *  priorities the priority decides instead. */
function talent(draft: CharacterDraft, quality: Quality | undefined) {
  const byQuality = (draft.edition === "SR4" && !isSr4Priority(draft)) || isPointBuy(draft);
  if (!byQuality || !quality) return undefined;
  const tradition = quality.name === "Aspected Magician" ? ASPECTS[quality.choice ?? ""] : TALENTS[quality.name];
  if (!tradition) return undefined;
  const tech = tradition === "Technomancer";
  return {
    magic_tradition: tradition,
    attributes: { ...draft.attributes, magic: tech ? null : 1, resonance: tech ? 1 : null },
  };
}

/** The trait with levels bought with karma added or taken away. */
function withKarma<T extends { rating: number; karma?: number }>(trait: T, change: number) {
  const karma = Math.max(0, (trait.karma ?? 0) + change);
  return { ...trait, karma, rating: trait.rating + karma - (trait.karma ?? 0) };
}

const LESSONS = ["metamagic/", "powers/"];
const CASTING = ["traditions/"];
const EMERGED = ["streams/", "echoes/", "paragons/"];

/** What the draft keeps when its talent becomes this one: nothing that needs another. */
function withTalent(draft: CharacterDraft, tradition: MagicTradition | null) {
  const { casts, learnsSpells, awakened } = magicOf(tradition);
  const adept = hasPowers(tradition);
  const tech = tradition === "Technomancer";
  const lost = [...(tech ? [] : EMERGED), ...(casts ? [] : CASTING), ...(awakened ? [] : ["mentors/", ...LESSONS])];
  return {
    magic_tradition: tradition,
    spells: learnsSpells ? draft.spells : [],
    adept_powers: adept ? draft.adept_powers : [],
    complex_forms: tech ? draft.complex_forms : [],
    items: draft.items.filter((i) => !lost.some((kind) => i.kind.startsWith(kind))),
    purchases: {
      ...draft.purchases,
      initiations: awakened ? draft.purchases.initiations : [],
      submersions: tech ? draft.purchases.submersions : [],
      power_points: isMystic(tradition) ? draft.purchases.power_points : null,
    },
  };
}

/** Whether a quality is what gives a character Magic by nature. */
function bringsMagic(quality: Quality | undefined): boolean {
  const bonus = (quality?.data as { bonus?: Record<string, unknown> } | undefined)?.bonus;
  const given = [bonus?.enableattribute, bonus?.addattribute].flat() as ({ name?: string } | undefined)[];
  return given.some((one) => one?.name === "MAG");
}

/** Without what brought it, its Magic starts over: the rules say what is left of it. */
function withoutNaturalMagic(draft: CharacterDraft) {
  const { magic: _, ...attribute_karma } = draft.purchases.attribute_karma ?? {};
  return {
    attributes: { ...draft.attributes, magic: null },
    purchases: { ...draft.purchases, attribute_karma },
  };
}

/** Skills and groups when the priority for magic, or what it is for, changes: none is free any more. */
const allPaid = (draft: CharacterDraft) => ({
  skills: draft.skills.map((s) => ({ ...s, free: 0 })),
  skill_groups: draft.skill_groups.map((g) => ({ ...g, free: 0 })),
});

/** Without the talent there is nothing to cast with. */
const NO_TALENT = (draft: CharacterDraft) => ({
  ...withTalent(draft, null),
  attributes: { ...draft.attributes, magic: null, resonance: null },
});

export const useCharacterStore = create<CharacterState>((set, get) => ({
  draft: null,
  racialLimits: null,
  validationErrors: [],
  budget: [],
  essence: 600,
  freeSkillRating: 0,
  freeSkillNames: null,
  freeGroups: null,
  learning: null,
  nativeLanguages: 1,
  itemCosts: {},
  contactCosts: {},
  unapplied: [],
  naturalMagic: null,
  magic: null,
  sr6Magic: null,
  life: null,
  resonance: null,
  critter: null,
  uncounted: { ids: [], points: [0, 0] },
  rules: {} as Record<string, number>,
  otherBooks: [],
  savedCharacter: null,
  characters: [],

  startNewCharacter: async (edition, limits, build, name) => {
    console.log("[personafix] startNewCharacter:", { edition, limits, name });

    const levels = build.priority_array;
    const priorities = edition === "SR4" ? build.method === "Priority" : edition === "SR5" && !isPointMethod(build.method);
    const tradition = priorities && !limits.depth ? defaultTradition(levels[2], "Magician", build) : null;
    const draft: CharacterDraft = {
      name,
      edition,
      metatype: limits.metatype,
      racial_limits: limits,
      build,
      purchases: { nuyen_points: null },
      attributes: {
        body: limits.body[0],
        agility: limits.agility[0],
        reaction: limits.reaction[0],
        strength: limits.strength[0],
        willpower: limits.willpower[0],
        logic: limits.logic[0],
        intuition: limits.intuition[0],
        charisma: limits.charisma[0],
        edge: limits.edge[0],
        essence: 600,
        magic: tradition === "Technomancer" ? null : startingMagic(build, levels[2], tradition) || null,
        resonance: tradition === "Technomancer" ? startingMagic(build, levels[2], tradition) : null,
        depth: limits.depth ? (priorities ? STARTING_DEPTH[levels[2]] : limits.depth[0]) : null,
      },
      skills: [],
      skill_groups: [],
      knowledge_skills: [],
      qualities: [],
      augmentations: [],
      spells: [],
      adept_powers: [],
      complex_forms: [],
      contacts: [],
      weapons: [],
      armor: [],
      gear: [],
      vehicles: [],
      items: [],
      priority_selection:
        priorities
          ? {
              metatype: levels[0],
              attributes: levels[1],
              magic_or_resonance: levels[2],
              skills: levels[3],
              resources: levels[4],
            }
          : null,
      magic_tradition: tradition,
      tradition_name: null,
      creation_points_spent: 0,
      nuyen_spent: 0,
    };

    if (edition === "SR6") startSr6(draft, limits, build);
    console.log("[personafix] draft created:", draft);
    set({
      draft,
      racialLimits: limits,
      validationErrors: [],
      learning: null,
      essence: 600,
      savedCharacter: null,
    });
    console.log("[personafix] state set, builder should render");
  },

  openDraft: (draft) =>
    set({
      draft,
      racialLimits: draft.racial_limits,
      validationErrors: [],
      learning: null,
      essence: draft.attributes.essence,
      savedCharacter: null,
    }),

  setAttribute: (attr, value) => {
    const { draft, racialLimits } = get();
    if (!draft) return;
    const karma = draft.purchases.attribute_karma ?? {};
    const most = value - (racialLimits?.[attr][0] ?? 0);
    set({
      draft: {
        ...draft,
        purchases: {
          ...draft.purchases,
          attribute_karma: { ...karma, [attr]: Math.min(karma[attr] ?? 0, Math.max(0, most)) },
        },
        attributes: { ...draft.attributes, [attr]: value },
      },
    });
  },

  setMagic: (value) => {
    const { draft } = get();
    if (!draft) return;
    set({
      draft: {
        ...draft,
        attributes: { ...draft.attributes, magic: value },
      },
    });
  },

  setResonance: (value) => {
    const { draft } = get();
    if (!draft) return;
    set({
      draft: {
        ...draft,
        attributes: { ...draft.attributes, resonance: value },
      },
    });
  },

  setDepth: (value) => {
    const { draft } = get();
    if (!draft) return;
    set({ draft: { ...draft, attributes: { ...draft.attributes, depth: value } } });
  },

  setMagicTradition: (tradition) => {
    const { draft } = get();
    if (!draft) return;
    const startingVal = startingMagic(
      draft.build,
      draft.priority_selection?.magic_or_resonance,
      tradition,
    );
    const isTech = tradition === "Technomancer";
    set({
      draft: {
        ...draft,
        ...withTalent(draft, tradition),
        ...(draft.priority_selection && allPaid(draft)),
        attributes: {
          ...draft.attributes,
          magic: !isTech && tradition && startingVal > 0 ? startingVal : null,
          resonance: isTech && startingVal > 0 ? startingVal : null,
        },
      },
    });
  },

  setPurchases: (change) => {
    const { draft } = get();
    if (!draft) return;
    set({ draft: { ...draft, purchases: { ...draft.purchases, ...change } } });
  },

  addSkill: (skill) => {
    const { draft } = get();
    if (!draft) return;
    set({ draft: { ...draft, skills: [...draft.skills, skill] } });
  },

  removeSkill: (skillId) => {
    const { draft } = get();
    if (!draft) return;
    set({
      draft: {
        ...draft,
        skills: draft.skills.filter((s) => s.id !== skillId),
      },
    });
  },

  setSkillGroup: (name, members, rating) => {
    const { draft, rules } = get();
    if (!draft) return;
    const old = draft.skill_groups.find((g) => g.name === name);
    const others = draft.skill_groups.filter((g) => g.name !== name);
    const karma = Math.min(old?.karma ?? 0, rating);
    // A group covers its skills, so they aren't also bought one by one. Where a skill can be
    // raised above its group, it keeps those levels when the group changes.
    const above = (rules.skills_above_group ?? (draft.edition === "SR5" ? 1 : 0)) !== 0;
    const raised = above && old;
    const skills = draft.skills.flatMap((s) => {
      if (!members.includes(s.name) || (rating === 0 && !raised)) return [s];
      const own = raised ? s.rating - old.rating : 0;
      return own > 0 ? [{ ...s, rating: rating + own }] : [];
    });
    set({
      draft: {
        ...draft,
        skill_groups: rating > 0 ? [...others, { ...old, name, skills: members, rating, karma }] : others,
        skills,
      },
    });
  },

  changeAttributeKarma: (attr, change) => {
    const { draft } = get();
    if (!draft) return;
    const all = draft.purchases.attribute_karma ?? {};
    const karma = (all[attr] ?? 0) + change;
    const value = draft.attributes[attr as AttributeName] ?? 0;
    if (karma < 0) return;
    set({
      draft: {
        ...draft,
        attributes: { ...draft.attributes, [attr]: value + change },
        purchases: { ...draft.purchases, attribute_karma: { ...all, [attr]: karma } },
      },
    });
  },

  changeSkillKarma: (skillId, change) => {
    const { draft } = get();
    if (!draft) return;
    set({ draft: { ...draft, skills: draft.skills.map((s) => (s.id === skillId ? withKarma(s, change) : s)) } });
  },

  changeGroupKarma: (name, change) => {
    const { draft, setSkillGroup } = get();
    const group = draft?.skill_groups.find((g) => g.name === name);
    if (!group) return;
    const { rating, karma } = withKarma(group, change);
    setSkillGroup(name, group.skills, rating);
    const changed = get().draft;
    if (!changed) return;
    set({
      draft: {
        ...changed,
        skill_groups: changed.skill_groups.map((g) => (g.name === name ? { ...g, karma } : g)),
      },
    });
  },

  changeKnowledgeKarma: (name, change) => {
    const { draft } = get();
    if (!draft) return;
    const skills = draft.knowledge_skills.map((s) => (s.name === name ? withKarma(s, change) : s));
    set({ draft: { ...draft, knowledge_skills: skills } });
  },

  changeKnowledgeRating: (name, rating) => {
    const { draft } = get();
    if (!draft) return;
    const skills = draft.knowledge_skills.map((s) => (s.name === name ? { ...s, rating } : s));
    set({ draft: { ...draft, knowledge_skills: skills } });
  },

  setSpecializationKarma: (skillId, name, karma) => {
    const { draft } = get();
    if (!draft) return;
    const change = (s: Skill): Skill => ({
      ...s,
      specializations: s.specializations.map((sp) => (sp.name === name ? { ...sp, karma } : sp)),
    });
    set({ draft: { ...draft, skills: draft.skills.map((s) => (s.id === skillId ? change(s) : s)) } });
  },

  setFreeSkill: (skillId, rating) => {
    const { draft } = get();
    if (!draft) return;
    const change = (s: Skill): Skill => ({ ...s, free: rating, rating: Math.max(s.rating, rating) });
    set({ draft: { ...draft, skills: draft.skills.map((s) => (s.id === skillId ? change(s) : s)) } });
  },

  setFreeGroup: (name, rating) => {
    const { draft } = get();
    if (!draft) return;
    const change = (g: SkillGroup): SkillGroup => ({ ...g, free: rating, rating: Math.max(g.rating, rating) });
    set({ draft: { ...draft, skill_groups: draft.skill_groups.map((g) => (g.name === name ? change(g) : g)) } });
  },

  setLifeModules: async (modules) => {
    const { draft } = get();
    if (!draft) return;
    const result = await invoke<{ draft: CharacterDraft }>("set_life_modules", { draft, modules });
    // The draft was changed meanwhile: work from that.
    if (get().draft !== draft) return get().setLifeModules(modules);
    set({ draft: result.draft });
  },

  refreshLifeModules: () => {
    const modules = get().draft?.purchases.life_modules;
    if (!modules?.length) return;
    get().setLifeModules(modules).catch((err) => {
      const message = t("Couldn't apply the life modules: {error}", { error: fmtErr(err) });
      set({ validationErrors: [{ severity: "Error", field: "life_modules", message }] });
    });
  },

  setNuyenPoints: (points) => {
    const { draft } = get();
    if (!draft) return;
    set({ draft: { ...draft, purchases: { ...draft.purchases, nuyen_points: points } } });
  },

  updateSkillRating: (skillId, rating) => {
    const { draft } = get();
    if (!draft) return;
    set({
      draft: {
        ...draft,
        skills: draft.skills.map((s) =>
          s.id === skillId
            ? { ...s, rating, karma: Math.min(s.karma ?? 0, rating), free: Math.min(s.free ?? 0, rating) }
            : s,
        ),
      },
    });
  },

  addSpecialization: (skillId, specName) => {
    const { draft } = get();
    if (!draft) return;
    const trimmed = specName.trim();
    if (!trimmed) return;
    set({
      draft: {
        ...draft,
        skills: draft.skills.map((s) =>
          s.id === skillId && !s.specializations.some((sp) => sp.name === trimmed)
            ? { ...s, specializations: [...s.specializations, { name: trimmed, bonus: 2 }] }
            : s,
        ),
      },
    });
  },

  removeSpecialization: (skillId, specName) => {
    const { draft } = get();
    if (!draft) return;
    set({
      draft: {
        ...draft,
        skills: draft.skills.map((s) =>
          s.id === skillId
            ? { ...s, specializations: s.specializations.filter((sp) => sp.name !== specName) }
            : s,
        ),
      },
    });
  },

  addQuality: (quality) => {
    const { draft } = get();
    if (!draft) return;
    set({
      draft: {
        ...draft,
        ...talent(draft, quality),
        qualities: [...draft.qualities, quality],
      },
    });
    if (talent(draft, quality)) get().refreshLifeModules();
  },

  chooseForQuality: (qualityId, choice) => {
    const { draft } = get();
    if (!draft) return;
    const qualities = draft.qualities.map((q) => (q.id === qualityId ? { ...q, choice } : q));
    const chosen = talent(draft, qualities.find((q) => q.id === qualityId));
    // Another aspect is another talent.
    const changed = chosen && chosen.magic_tradition !== draft.magic_tradition;
    set({ draft: { ...draft, ...(changed && { ...withTalent(draft, chosen.magic_tradition), ...chosen }), qualities } });
    if (changed) get().refreshLifeModules();
  },

  removeQuality: (qualityId) => {
    const { draft } = get();
    if (!draft) return;
    const quality = draft.qualities.find((q) => q.id === qualityId);
    const awakened = talent(draft, quality);
    set({
      draft: {
        ...draft,
        ...(!draft.magic_tradition && bringsMagic(quality) && withoutNaturalMagic(draft)),
        ...(awakened && NO_TALENT(draft)),
        qualities: draft.qualities.filter((q) => q.id !== qualityId),
      },
    });
    if (awakened) get().refreshLifeModules();
  },

  addItem: (item, holderId) => {
    const { draft } = get();
    if (!draft) return;
    const items = holderId
      ? mapItems(draft.items, holderId, (i) => ({ ...i, children: [...i.children, item] }))
      : [...draft.items, item];
    set({ draft: { ...draft, items } });
  },

  takeKit: (draft) => {
    set({ draft });
    get().refreshLifeModules();
  },

  moveItem: (id, holderId) => {
    const { draft } = get();
    if (!draft) return;
    let moved: OwnedItem | null = null;
    const left = mapItems(draft.items, id, (i) => {
      moved = i;
      return null;
    });
    if (!moved) return;
    set({ draft: { ...draft, items: left } });
    get().addItem(moved, holderId);
  },

  updateItem: (id, change) => {
    const { draft } = get();
    if (!draft) return;
    set({ draft: { ...draft, items: mapItems(draft.items, id, (i) => ({ ...i, ...change })) } });
  },

  removeItem: (id) => {
    const { draft } = get();
    if (!draft) return;
    set({ draft: { ...draft, items: mapItems(draft.items, id, () => null) } });
  },

  addKnowledgeSkill: (skill) => {
    const { draft } = get();
    if (!draft) return;
    if (draft.knowledge_skills.some((k) => k.name.toLowerCase() === skill.name.toLowerCase())) return;
    set({ draft: { ...draft, knowledge_skills: [...draft.knowledge_skills, skill] } });
  },

  removeKnowledgeSkill: (name) => {
    const { draft } = get();
    if (!draft) return;
    set({
      draft: {
        ...draft,
        knowledge_skills: draft.knowledge_skills.filter((k) => k.name !== name),
      },
    });
  },

  addSpell: (spell) => {
    const { draft } = get();
    if (!draft) return;
    set({ draft: { ...draft, spells: [...draft.spells, spell] } });
  },

  removeSpell: (spellId) => {
    const { draft } = get();
    if (!draft) return;
    set({
      draft: {
        ...draft,
        spells: draft.spells.filter((s) => s.id !== spellId),
      },
    });
  },

  setPower: (power) => {
    const { draft } = get();
    if (!draft) return;
    const known = draft.adept_powers.some((p) => p.id === power.id);
    const adept_powers = known
      ? draft.adept_powers.map((p) => (p.id === power.id ? power : p))
      : [...draft.adept_powers, power];
    set({ draft: { ...draft, adept_powers } });
  },

  removeAdeptPower: (powerId) => {
    const { draft } = get();
    if (!draft) return;
    set({
      draft: {
        ...draft,
        adept_powers: draft.adept_powers.filter((p) => p.id !== powerId),
      },
    });
  },

  setForm: (form) => {
    const { draft } = get();
    if (!draft) return;
    const known = draft.complex_forms.some((f) => f.id === form.id);
    const complex_forms = known
      ? draft.complex_forms.map((f) => (f.id === form.id ? form : f))
      : [...draft.complex_forms, form];
    set({ draft: { ...draft, complex_forms } });
  },

  removeComplexForm: (formId) => {
    const { draft } = get();
    if (!draft) return;
    set({
      draft: {
        ...draft,
        complex_forms: draft.complex_forms.filter((f) => f.id !== formId),
      },
    });
  },

  saveContact: (contact) => {
    const { draft } = get();
    if (!draft) return;
    const known = draft.contacts.some((c) => c.id === contact.id);
    const contacts = known ? draft.contacts.map((c) => (c.id === contact.id ? contact : c)) : [...draft.contacts, contact];
    set({ draft: { ...draft, contacts } });
  },

  removeContact: (contactId) => {
    const { draft } = get();
    if (!draft) return;
    set({
      draft: {
        ...draft,
        contacts: draft.contacts.filter((c) => c.id !== contactId),
      },
    });
  },

  setPriority: (category, level) => {
    const { draft } = get();
    if (!draft || !draft.priority_selection) return;
    const newSelection = { ...draft.priority_selection, [category]: level };
    // Auto-sync magic attribute and tradition when magic_or_resonance priority changes
    let newAttrs = draft.attributes;
    let newTradition = draft.magic_tradition;
    if (category === "magic_or_resonance" && draft.racial_limits?.depth) {
      newAttrs = { ...draft.attributes, depth: STARTING_DEPTH[level] };
    } else if (category === "magic_or_resonance") {
      newTradition = defaultTradition(level, newTradition, draft.build);
      const starting = startingMagic(draft.build, level, newTradition) || null;
      const isTech = newTradition === "Technomancer";
      newAttrs = {
        ...draft.attributes,
        magic: isTech ? null : starting,
        resonance: isTech ? starting : null,
      };
    }
    set({
      draft: {
        ...draft,
        priority_selection: newSelection,
        ...(newTradition !== draft.magic_tradition && withTalent(draft, newTradition)),
        ...(category === "magic_or_resonance" && allPaid(draft)),
        attributes: newAttrs,
      },
    });
  },

  cancelDraft: () => set({ draft: null, validationErrors: [] }),

  validate: async () => {
    const { draft } = get();
    if (!draft) return;
    try {
      const review = await invoke<{
        errors: ValidationError[];
        budget: Budget[];
        essence: number;
        free_skill_rating: number;
        free_skill_names: string[] | null;
        free_groups: [string[], number] | null;
        item_costs: Record<string, number>;
        contacts: Contact[];
        knowledge_skills: KnowledgeSkill[] | null;
        contact_costs: Record<string, number>;
        unapplied: Said[];
        qualities: Quality[];
        learning: Learning;
        native_languages: number;
        adept_powers: DraftAdeptPower[];
        spells: DraftSpell[];
        items: OwnedItem[];
        natural_magic: [number, number] | null;
        magic: Magic;
        sr6_magic: Sr6Magic | null;
        life: LifeResult | null;
        resonance: Resonance;
        critter: CritterPowers;
        uncounted: Uncounted;
        rules: Record<string, number>;
        other_books: OtherBook[];
      }>("review_draft", {
        draft,
      });
      // A newer draft has its own check on the way.
      if (get().draft !== draft) return;
      set({ validationErrors: review.errors, budget: review.budget, essence: review.essence, freeSkillRating: review.free_skill_rating, freeSkillNames: review.free_skill_names, freeGroups: review.free_groups, learning: review.learning, nativeLanguages: review.native_languages, itemCosts: review.item_costs, contactCosts: review.contact_costs, unapplied: review.unapplied, naturalMagic: review.natural_magic, magic: review.magic, sr6Magic: review.sr6_magic, life: review.life, resonance: review.resonance, critter: review.critter, uncounted: review.uncounted, rules: review.rules, otherBooks: review.other_books });
      // Those that come with its metatype and belongings may have changed.
      const { qualities, adept_powers, spells, items, contacts } = review;
      const knowledge_skills = review.knowledge_skills ?? draft.knowledge_skills;
      const settled = { qualities, adept_powers, spells, items, contacts, knowledge_skills };
      const own = { qualities: draft.qualities, adept_powers: draft.adept_powers, spells: draft.spells, items: draft.items, contacts: draft.contacts, knowledge_skills: draft.knowledge_skills };
      if (JSON.stringify(settled) !== JSON.stringify(own)) set({ draft: { ...draft, ...settled } });
      if (review.life) set({ draft: withResult(get().draft!, review.life) });
    } catch (err) {
      if (get().draft !== draft) return;
      set({
        validationErrors: [
          { severity: "Error", field: "validation", message: t("Couldn't check the character: {error}", { error: fmtErr(err) }) },
        ],
        budget: [],
      });
    }
  },

  saveCharacter: async (campaignId) => {
    const { draft } = get();
    if (!draft) return;

    // Build CharacterBase from draft
    const base = {
      id: "", // given when saved
      campaign_id: campaignId,
      name: draft.name,
      edition: draft.edition,
      metatype: draft.metatype,
      racial_limits: draft.racial_limits,
      build: draft.build,
      purchases: draft.purchases,
      attributes: draft.attributes,
      skills: draft.skills,
      skill_groups: draft.skill_groups,
      knowledge_skills: draft.knowledge_skills,
      qualities: draft.qualities,
      augmentations: draft.augmentations,
      spells: draft.spells,
      adept_powers: draft.adept_powers,
      complex_forms: draft.complex_forms,
      contacts: draft.contacts,
      weapons: draft.weapons,
      armor: draft.armor,
      gear: draft.gear,
      vehicles: draft.vehicles,
      items: draft.items,
      priority_selection: draft.priority_selection,
      magic_tradition: draft.magic_tradition,
      tradition_name: draft.tradition_name,
      notes: "",
    };

    // What it takes into play, saved with it.
    const start = await invoke<StartingBalance>("get_starting_balance", { draft });
    const rolled = Array.from({ length: start.dice }, () => Math.floor(Math.random() * 6) + 1);
    const total = rolled.reduce((sum, d) => sum + d, 0);
    const nuyen = start.kept + (total + start.bonus) * start.multiplier;
    const history: LedgerEvent[] = [];
    if (start.karma > 0) {
      const reason = "Left over from creation";
      history.push({ KarmaReceived: { amount: start.karma, reason, run_id: null } });
    }
    if (nuyen > 0) {
      const reason = start.dice === 0 ? "Left over from creation" : `Starting nuyen: ${start.lifestyle} lifestyle, rolled ${total} on ${start.dice}d6`;
      history.push({ NuyenReceived: { amount: nuyen, reason, run_id: null } });
    }
    const computed = await invoke<ComputedCharacter>("save_new_character", { base, history });
    set({ savedCharacter: computed, draft: null });
  },

  listCharacters: async (campaignId) => {
    const chars = await invoke<CharacterSummary[]>("list_characters", {
      campaignId,
    });
    set({ characters: chars });
  },

  loadCharacter: async (id) => {
    await saveCondition();
    const computed = await invoke<ComputedCharacter>("get_character", { id });
    set({ savedCharacter: computed, draft: null });
  },

  conditionError: "",
  setCondition: (condition) => {
    const { savedCharacter } = get();
    if (!savedCharacter) return;
    set({ savedCharacter: { ...savedCharacter, condition } });
    // Clicking through a row of boxes is one change in the character's history.
    clearTimeout(unsaved?.timer);
    const save = async () => {
      unsaved = null;
      try {
        await invoke("record_condition", { characterId: savedCharacter.base.id, condition });
        set({ conditionError: "" });
      } catch (err) {
        set({ conditionError: t("Damage and Edge couldn't be saved: {error}", { error: fmtErr(err) }) });
      }
    };
    unsaved = { save, timer: setTimeout(() => void save(), 1000) };
  },

  acceptPluginChanges: async (token) => {
    await saveCondition();
    const done = await invoke<{ character: ComputedCharacter; problem: Said | null }>("accept_plugin_changes", { token });
    set({ savedCharacter: withUnsaved(done.character) });
    return done.problem;
  },

  applyEvent: async (characterId, event) => {
    await saveCondition();
    const computed = await invoke<ComputedCharacter>("apply_event", {
      characterId,
      event,
    });
    set({ savedCharacter: withUnsaved(computed) });
  },

  applyEvents: async (characterId, events) => {
    await saveCondition();
    const computed = await invoke<ComputedCharacter>("apply_events", { characterId, events });
    set({ savedCharacter: withUnsaved(computed) });
  },

  updateNotes: async (characterId, notes) => {
    await invoke("update_notes", { characterId, notes });
    const { savedCharacter } = get();
    if (savedCharacter) {
      set({
        savedCharacter: {
          ...savedCharacter,
          base: { ...savedCharacter.base, notes },
        },
      });
    }
  },

  reset: () => {
    set({
      draft: null,
      racialLimits: null,
      validationErrors: [],
      savedCharacter: null,
    });
  },
}));
