import { fmtErr } from "../utils";
import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import type {
  RacialLimits,
  Skill,
  Quality,
  LedgerEvent,
  Budget,
  BuildSettings,
  ValidationError,
  PriorityLevel,
  MagicTradition,
  CharacterDraft,
  ComputedCharacter,
  DraftAugmentation,
  DraftWeapon,
  DraftArmor,
  KnowledgeSkill,
  DraftVehicle,
  DraftSpell,
  DraftAdeptPower,
  DraftComplexForm,
  Contact,
  CharacterSummary,
  Edition,
} from "./types";
import type {
  AttributeName,
  PriorityCategory,
} from "./rulesTables";
import {
  sr5StartingMagic,
} from "./rulesTables";

export * from "./types";
export * from "./rulesTables";
export * from "./helpers";

interface CharacterState {
  // Current draft being built
  draft: CharacterDraft | null;
  racialLimits: RacialLimits | null;
  validationErrors: ValidationError[];
  budget: Budget[];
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
  setAttribute: (attr: AttributeName, value: number) => void;
  setMagic: (value: number | null) => void;
  setResonance: (value: number | null) => void;
  setMagicTradition: (tradition: MagicTradition | null) => void;
  setTraditionName: (name: string | null) => void;
  addSkill: (skill: Skill) => void;
  removeSkill: (skillId: string) => void;
  updateSkillRating: (skillId: string, rating: number) => void;
  setPowerRating: (powerId: string, rating: number) => void;
  setFormRating: (formId: string, rating: number) => void;
  /** Rating 0 removes the group. */
  setSkillGroup: (name: string, members: string[], rating: number) => void;
  /** null: as many points as the gear needs. */
  setNuyenPoints: (points: number | null) => void;
  addSpecialization: (skillId: string, specName: string) => void;
  removeSpecialization: (skillId: string, specName: string) => void;
  addQuality: (quality: Quality) => void;
  removeQuality: (qualityId: string) => void;
  addAugmentation: (aug: DraftAugmentation) => void;
  removeAugmentation: (augId: string) => void;
  addWeapon: (weapon: DraftWeapon) => void;
  removeWeapon: (weaponId: string) => void;
  addArmor: (armor: DraftArmor) => void;
  removeArmor: (armorId: string) => void;
  addVehicle: (vehicle: DraftVehicle) => void;
  removeVehicle: (vehicleId: string) => void;
  addKnowledgeSkill: (skill: KnowledgeSkill) => void;
  removeKnowledgeSkill: (name: string) => void;
  addSpell: (spell: DraftSpell) => void;
  removeSpell: (spellId: string) => void;
  addAdeptPower: (power: DraftAdeptPower) => void;
  removeAdeptPower: (powerId: string) => void;
  addComplexForm: (form: DraftComplexForm) => void;
  removeComplexForm: (formId: string) => void;
  addContact: (contact: Contact) => void;
  removeContact: (contactId: string) => void;
  setPriority: (category: PriorityCategory, level: PriorityLevel) => void;
  cancelDraft: () => void;
  validate: () => Promise<void>;
  saveCharacter: (campaignId: string) => Promise<void>;
  listCharacters: (campaignId: string) => Promise<void>;
  loadCharacter: (id: string) => Promise<void>;
  applyEvent: (characterId: string, event: LedgerEvent) => Promise<void>;
  initiate: (characterId: string, currentGrade: number) => Promise<void>;
  submerge: (characterId: string, currentGrade: number) => Promise<void>;
  updateNotes: (characterId: string, notes: string) => Promise<void>;
  reset: () => void;
}

/** Keep a tradition if the level allows it, otherwise pick one that it does. */
function defaultTradition(
  level: PriorityLevel,
  current: MagicTradition | null,
): MagicTradition | null {
  if (level === "E") return null;
  const fits = (t: MagicTradition | null) => sr5StartingMagic(level, t) > 0;
  if (fits(current)) return current;
  return fits("Magician") ? "Magician" : "Adept";
}

const SR4_TALENTS: Record<string, MagicTradition> = {
  Magician: "Magician",
  Adept: "Adept",
  "Mystic Adept": "MysticAdept",
  Technomancer: "Technomancer",
};

/** What a quality changes by awakening an SR4 character; undefined if it doesn't. */
function sr4Talent(draft: CharacterDraft, quality: string | undefined) {
  const tradition = draft.edition === "SR4" && quality ? SR4_TALENTS[quality] : undefined;
  if (!tradition) return undefined;
  const tech = tradition === "Technomancer";
  return {
    magic_tradition: tradition,
    attributes: { ...draft.attributes, magic: tech ? null : 1, resonance: tech ? 1 : null },
  };
}

/** Without the talent there is nothing to cast with. */
const NO_TALENT = (draft: CharacterDraft) => ({
  magic_tradition: null,
  attributes: { ...draft.attributes, magic: null, resonance: null },
  spells: [],
  adept_powers: [],
  complex_forms: [],
});

export const useCharacterStore = create<CharacterState>((set, get) => ({
  draft: null,
  racialLimits: null,
  validationErrors: [],
  budget: [],
  savedCharacter: null,
  characters: [],

  startNewCharacter: async (edition, limits, build, name) => {
    console.log("[personafix] startNewCharacter:", { edition, limits, name });

    const levels = build.priority_array;
    const tradition = edition === "SR5" ? defaultTradition(levels[2], "Magician") : null;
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
        magic: sr5StartingMagic(levels[2], tradition) || null,
        resonance: null,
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
      priority_selection:
        edition === "SR5"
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

    console.log("[personafix] draft created:", draft);
    set({
      draft,
      racialLimits: limits,
      validationErrors: [],
      savedCharacter: null,
    });
    console.log("[personafix] state set, builder should render");
  },

  setAttribute: (attr, value) => {
    const { draft } = get();
    if (!draft) return;
    set({
      draft: {
        ...draft,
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

  setMagicTradition: (tradition) => {
    const { draft } = get();
    if (!draft) return;
    const startingVal = sr5StartingMagic(
      draft.priority_selection?.magic_or_resonance,
      tradition,
    );
    const isTech = tradition === "Technomancer";
    set({
      draft: {
        ...draft,
        magic_tradition: tradition,
        attributes: {
          ...draft.attributes,
          magic: !isTech && tradition && startingVal > 0 ? startingVal : null,
          resonance: isTech && startingVal > 0 ? startingVal : null,
        },
      },
    });
  },

  setTraditionName: (name) => {
    const { draft } = get();
    if (!draft) return;
    set({ draft: { ...draft, tradition_name: name } });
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
    const { draft } = get();
    if (!draft) return;
    const others = draft.skill_groups.filter((g) => g.name !== name);
    set({
      draft: {
        ...draft,
        skill_groups: rating > 0 ? [...others, { name, skills: members, rating }] : others,
        // A group covers its skills, so they aren't also bought one by one.
        skills: rating > 0 ? draft.skills.filter((s) => !members.includes(s.name)) : draft.skills,
      },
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
          s.id === skillId ? { ...s, rating } : s,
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
        ...sr4Talent(draft, quality.name),
        qualities: [...draft.qualities, quality],
      },
    });
  },

  removeQuality: (qualityId) => {
    const { draft } = get();
    if (!draft) return;
    set({
      draft: {
        ...draft,
        ...(sr4Talent(draft, draft.qualities.find((q) => q.id === qualityId)?.name) && NO_TALENT(draft)),
        qualities: draft.qualities.filter((q) => q.id !== qualityId),
      },
    });
  },

  addAugmentation: (aug) => {
    const { draft } = get();
    if (!draft) return;
    set({ draft: { ...draft, augmentations: [...draft.augmentations, aug] } });
  },

  removeAugmentation: (augId) => {
    const { draft } = get();
    if (!draft) return;
    set({
      draft: {
        ...draft,
        augmentations: draft.augmentations.filter((a) => a.id !== augId),
      },
    });
  },

  addWeapon: (weapon) => {
    const { draft } = get();
    if (!draft) return;
    set({
      draft: {
        ...draft,
        weapons: [...draft.weapons, weapon],
        nuyen_spent: draft.nuyen_spent + weapon.cost,
      },
    });
  },

  removeWeapon: (weaponId) => {
    const { draft } = get();
    if (!draft) return;
    const removed = draft.weapons.find((w) => w.id === weaponId);
    set({
      draft: {
        ...draft,
        weapons: draft.weapons.filter((w) => w.id !== weaponId),
        nuyen_spent: Math.max(0, draft.nuyen_spent - (removed?.cost ?? 0)),
      },
    });
  },

  addArmor: (armor) => {
    const { draft } = get();
    if (!draft) return;
    set({
      draft: {
        ...draft,
        armor: [...draft.armor, armor],
        nuyen_spent: draft.nuyen_spent + armor.cost,
      },
    });
  },

  removeArmor: (armorId) => {
    const { draft } = get();
    if (!draft) return;
    const removed = draft.armor.find((a) => a.id === armorId);
    set({
      draft: {
        ...draft,
        armor: draft.armor.filter((a) => a.id !== armorId),
        nuyen_spent: Math.max(0, draft.nuyen_spent - (removed?.cost ?? 0)),
      },
    });
  },

  addVehicle: (vehicle) => {
    const { draft } = get();
    if (!draft) return;
    if (draft.vehicles.some((v) => v.id === vehicle.id)) return;
    set({
      draft: {
        ...draft,
        vehicles: [...draft.vehicles, vehicle],
        nuyen_spent: draft.nuyen_spent + Number(vehicle.cost),
      },
    });
  },

  removeVehicle: (vehicleId) => {
    const { draft } = get();
    if (!draft) return;
    const removed = draft.vehicles.find((v) => v.id === vehicleId);
    set({
      draft: {
        ...draft,
        vehicles: draft.vehicles.filter((v) => v.id !== vehicleId),
        nuyen_spent: Math.max(0, draft.nuyen_spent - Number(removed?.cost ?? 0)),
      },
    });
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

  addAdeptPower: (power) => {
    const { draft } = get();
    if (!draft) return;
    set({ draft: { ...draft, adept_powers: [...draft.adept_powers, power] } });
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

  setPowerRating: (powerId, rating) => {
    const { draft } = get();
    if (!draft) return;
    const adept_powers = draft.adept_powers.map((p) => (p.id === powerId ? { ...p, rating } : p));
    set({ draft: { ...draft, adept_powers } });
  },

  setFormRating: (formId, rating) => {
    const { draft } = get();
    if (!draft) return;
    const complex_forms = draft.complex_forms.map((f) => (f.id === formId ? { ...f, rating } : f));
    set({ draft: { ...draft, complex_forms } });
  },

  addComplexForm: (form) => {
    const { draft } = get();
    if (!draft) return;
    set({ draft: { ...draft, complex_forms: [...draft.complex_forms, form] } });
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

  addContact: (contact) => {
    const { draft } = get();
    if (!draft) return;
    set({ draft: { ...draft, contacts: [...draft.contacts, contact] } });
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
    if (category === "magic_or_resonance") {
      newTradition = defaultTradition(level, newTradition);
      const startingMagic = sr5StartingMagic(level, newTradition) || null;
      const isTech = newTradition === "Technomancer";
      newAttrs = {
        ...draft.attributes,
        magic: isTech ? null : startingMagic,
        resonance: isTech ? startingMagic : null,
      };
    }
    set({
      draft: {
        ...draft,
        priority_selection: newSelection,
        attributes: newAttrs,
        magic_tradition: newTradition,
      },
    });
  },

  cancelDraft: () => set({ draft: null, validationErrors: [] }),

  validate: async () => {
    const { draft } = get();
    if (!draft) return;
    try {
      const review = await invoke<{ errors: ValidationError[]; budget: Budget[] }>("review_draft", {
        draft,
      });
      // A newer draft has its own check on the way.
      if (get().draft !== draft) return;
      set({ validationErrors: review.errors, budget: review.budget });
    } catch (err) {
      if (get().draft !== draft) return;
      set({
        validationErrors: [
          { severity: "Error", field: "validation", message: `Couldn't check the character: ${fmtErr(err)}` },
        ],
        budget: [],
      });
    }
  },

  saveCharacter: async (campaignId) => {
    const { draft } = get();
    if (!draft) return;

    // Create character in DB, then save the full base
    const summary = await invoke<{ id: string }>("create_character", {
      campaignId,
      edition: draft.edition,
      name: draft.name,
      metatype: draft.metatype,
      racialLimits: draft.racial_limits,
    });

    // Build CharacterBase from draft
    const base = {
      id: summary.id,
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
      priority_selection: draft.priority_selection,
      magic_tradition: draft.magic_tradition,
      tradition_name: draft.tradition_name,
      notes: "",
    };

    const computed = await invoke<ComputedCharacter>(
      "save_character_base",
      { base },
    );
    set({ savedCharacter: computed, draft: null });
  },

  listCharacters: async (campaignId) => {
    const chars = await invoke<CharacterSummary[]>("list_characters", {
      campaignId,
    });
    set({ characters: chars });
  },

  loadCharacter: async (id) => {
    const computed = await invoke<ComputedCharacter>("get_character", { id });
    set({ savedCharacter: computed, draft: null });
  },

  applyEvent: async (characterId, event) => {
    const computed = await invoke<ComputedCharacter>("apply_event", {
      characterId,
      event,
    });
    set({ savedCharacter: computed });
  },

  initiate: async (characterId, currentGrade) => {
    const newGrade = currentGrade + 1;
    const karmaCost = 10 + newGrade * 3;
    const event: LedgerEvent = { Initiated: { new_grade: newGrade, karma_cost: karmaCost } };
    const computed = await invoke<ComputedCharacter>("apply_event", { characterId, event });
    set({ savedCharacter: computed });
  },

  submerge: async (characterId, currentGrade) => {
    const newGrade = currentGrade + 1;
    const karmaCost = 10 + newGrade * 3;
    const event: LedgerEvent = { Submerged: { new_grade: newGrade, karma_cost: karmaCost } };
    const computed = await invoke<ComputedCharacter>("apply_event", { characterId, event });
    set({ savedCharacter: computed });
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
