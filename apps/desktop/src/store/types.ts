import type { Sr4Priorities } from "./sr4Priorities";
import type { Said } from "../lang/words";

// Types matching the Rust model types
export interface Attributes {
  body: number;
  agility: number;
  reaction: number;
  strength: number;
  willpower: number;
  logic: number;
  intuition: number;
  charisma: number;
  edge: number;
  essence: number;
  magic: number | null;
  resonance: number | null;
  /** SR5 A.I.s only. */
  depth: number | null;
}

export interface RacialLimits {
  metatype: string;
  edition: string;
  body: [number, number];
  agility: [number, number];
  reaction: [number, number];
  strength: [number, number];
  willpower: [number, number];
  logic: [number, number];
  intuition: [number, number];
  charisma: [number, number];
  edge: [number, number];
  metavariant: string | null;
  category: string;
  /** BP in SR4; karma in SR5 point buy. */
  cost: number;
  /** SR5: what each metatype priority gives. Levels not listed aren't allowed. */
  priority: { level: PriorityLevel; special_points: number; karma: number }[];
  /** SR6: `magic` is the range that every member of a species has. */
  bonus?: { magic?: [number, number] } | null;
  /** It is a critter, spirit or sprite. */
  critter?: Critter | null;
  /** SR5 A.I.s only. */
  depth?: [number, number] | null;
  /** SR5 shapeshifters: the animal's, where all the rest is about the metahuman. In the order of
   * ATTRIBUTE_NAMES. */
  animal?: { limits: [number, number][]; attributes?: number[] | null } | null;
}

/** What is different about a shapeshifter as the animal. */
export interface AnimalForm {
  attributes: number[];
  natural: number[];
  limits: [number, number][];
  physical_condition_monitor: number;
  stun_condition_monitor: number;
  initiative: number;
  initiative_dice: number;
  physical_limit: number;
  mental_limit: number;
  social_limit: number;
  /** Part of its body. */
  weapons: WeaponStats[];
}

export interface Ai {
  homes: { item_id: string; name: string; chosen: boolean }[];
  /** SR4 only. */
  attributes: { name: string; value: number }[];
  /** SR5 only. `item_id` is "" if a quality gave it. */
  programs: { item_id: string; name: string; advanced: boolean }[];
}

export interface CritterOwner {
  character_id: string;
  /** The owner's spirit or sprite that this is; "" for a pet. */
  item_id: string;
}

export interface Critter {
  /** 0: it has none. */
  force: number;
  magic: [number, number] | null;
  resonance: [number, number] | null;
  owner: CritterOwner | null;
}

/** A metatype or metavariant offered for a new character. */
export interface MetatypeOption {
  limits: RacialLimits;
  source: string;
  page: string;
  qualities: string[];
}

export interface Specialization {
  name: string;
  bonus: number;
  /** SR5: bought with karma, not a skill point. */
  karma?: boolean;
  free?: boolean;
}

export interface Skill {
  id: string;
  name: string;
  linked_attribute: string;
  group: string | null;
  rating: number;
  specializations: Specialization[];
  category: string;
  exotic: boolean;
  /** SR5: how much of the rating was bought with karma. */
  karma?: number;
  /** SR5: how much of the rating came free with the priority. */
  free?: number;
  /** SR5: how much of the rating came free with life modules. */
  free_karma?: number;
}

export interface SkillGroup {
  name: string;
  skills: string[];
  rating: number;
  /** SR5: how much of the rating was bought with karma. */
  karma?: number;
  /** SR5: how much of the rating came free. */
  free?: number;
}

export interface Quality {
  id: string;
  name: string;
  quality_type: "Positive" | "Negative";
  cost: number;
  source: string;
  page: string;
  improvements: unknown[];
  incompatible_with: string[];
  outside_limit?: boolean;
  /** Came with something else and costs nothing. */
  free?: boolean;
  metagenic?: boolean;
  spell_points?: boolean;
  /** Its game data, which its bonuses are read from. */
  data?: Record<string, unknown> | null;
  choice?: string;
  /** SR6: for those that have levels. */
  level?: number;
  /** SR6: the kind of it that was paid for, such as how bad it is. */
  option?: string;
}

// Subset of Rust's LedgerEvent enum (externally tagged serde format)
export type LedgerEvent =
  | {
      ItemAcquired: { item: OwnedItem; parent_id: string | null; nuyen: number; karma: number };
    }
  | {
      ItemChanged: {
        item_id: string;
        item_name: string;
        change: Partial<Pick<OwnedItem, "rating" | "grade" | "quantity" | "choice" | "equipped" | "wireless" | "bonded" | "loaded" | "rounds" | "active" | "stored" | "array" | "overclocked" | "by_hand">> & { months?: number; damage?: [number, number]; home?: boolean; off_hand?: boolean; pirated?: boolean; doses?: number };
        nuyen: number;
        karma: number;
      };
    }
  | { ConditionChanged: { now: Condition } }
  | { HouseRulesChanged: { house: HouseRules } }
  | { ContactSaved: { contact: Contact; karma: number; nuyen: number; reason: string } }
  | { EntryRecorded: { entry: Entry } }
  | { ReputationChanged: { what: Standing; by: number; faction: string; reason: string; karma?: number; nuyen?: number; helper?: string; spreads?: boolean; spent?: boolean } }
  | { StreetCredBurned: { points: number } }
  | { RunCompleted: { run_id: string; name: string; date: string; notes: string } }
  | { WeekSaved: { week: Week } }
  | { WeekRemoved: { year: number; week: number } }
  | { Undone: { position: number; what: string } }
  | { ItemMoved: { item_id: string; item_name: string; parent_id: string | null } }
  | { ItemRemoved: { item_id: string; item_name: string; nuyen: number; reason: string } }
  | { KarmaReceived: { amount: number; reason: string; run_id: null } }
  | { KarmaSpent: { amount: number; description: string } }
  | { NuyenReceived: { amount: number; reason: string; run_id: null } }
  | { NuyenSpent: { amount: number; description: string } }
  | {
      SkillImproved: {
        skill_name: string;
        from: number;
        to: number;
        karma_cost: number;
        /** What an exotic skill covers. */
        subject: string;
        linked_attribute: string;
      };
    }
  | { SkillLearned: { skill: Skill; karma_cost: number } }
  | { SkillGroupImproved: { group_name: string; members: string[]; from: number; to: number; karma_cost: number } }
  | { KnowledgeSkillLearned: { skill: KnowledgeSkill; karma_cost: number } }
  | { KnowledgeSkillImproved: { skill_name: string; from: number; to: number; karma_cost: number } }
  | { SpecializationLearned: { skill_name: string; knowledge: boolean; specialization: string; karma_cost: number } }
  | { ExpertiseLearned: { skill_name: string; specialization: string; karma_cost: number } }
  | {
      AttributeImproved: {
        attribute: string;
        from: number;
        to: number;
        karma_cost: number;
      };
    }
  | {
      ContactChanged: {
        contact_id: string;
        new_connection: number;
        new_loyalty: number;
      };
    }
  | {
      ContactAdded: {
        contact_id: string;
        name: string;
        connection: number;
        loyalty: number;
      };
    }
  | { ContactLost: { contact_id: string; reason: string } }
  | { Transhumanized: { new_grade: number; karma_cost: number } }
  | { Awakened: { talent: MagicTradition; karma_cost: number } }
  | { Initiated: { new_grade: number; karma_cost: number; step?: GradeStep; nuyen?: number } }
  | { SpellLearned: { spell: DraftSpell; karma_cost: number } }
  | { PowerChanged: { power: DraftAdeptPower } }
  | { PowerRemoved: { power_id: string; power_name: string } }
  | { PowerPointsChanged: { points: number; karma_cost: number } }
  | { GroupMembershipChanged: { member: boolean; karma_cost: number } }
  | { Submerged: { new_grade: number; karma_cost: number; step?: GradeStep; nuyen?: number } }
  | { FormChanged: { form: DraftComplexForm; karma_cost: number } }
  | {
      QualityAdded: {
        quality_id: string;
        quality_name: string;
        karma_cost: number;
        quality: Quality | null;
      };
    }
  | { QualityRemoved: { quality_id: string; quality_name: string; karma_cost: number } }
  | { PathStepped: { step: Sr6StepTaken } }
  | { EssenceDrained: { now: number; reason: string } }
  | { EssenceLost: { amount: number; reason: string } }
  | { Fed: { step: FeedStep } }
  | { Habit: { step: HabitStep } }
  | { Ally: { step: { Bound: { ally: Ally; karma: number } } | { Lost: { id: string; name: string } } } }
  | { Quickening: { step: { Quickened: { spell: Quickened } } | { Ended: { id: string; name: string } } } }
  | { CyberzombieMade: { items: OwnedItem[] } };

/** SR4 and SR5: something one can get hooked on. */
export interface Substance {
  name: string;
  /** SR5: the higher it is, the sooner a test is due. SR4 has none. */
  rating: number;
  threshold: number;
  physical: boolean;
  mental: boolean;
}

/** SR5: a spell waiting in an object. */
export interface Preparation {
  id: string;
  name: string;
  category: string;
  force: number;
  /** When it was made. */
  potency: number;
  trigger: string;
  hours: number;
}

/** SR4 and SR5: an ally spirit. Its powers and skills are those that not every ally has. */
export interface Ally {
  id: string;
  name: string;
  force: number;
  edge: number;
  /** The power that lets it act in the world. */
  way: string;
  /** Forms besides the first. */
  forms: number;
  powers: string[];
  skills: string[];
  /** `known`: its conjurer knew it, which makes it cheaper. */
  spells: { name: string; known: boolean }[];
}

/** A spell that sustains itself for karma. */
export interface Quickened {
  id: string;
  name: string;
  category: string;
  force: number;
  karma: number;
}

export type HabitStep =
  | { Used: { substance: Substance } }
  | { Dropped: { substance: string } }
  /** At the worst level a failed one takes Body or Willpower instead of bringing a quality. */
  | { Tested: { substance: Substance; failed: boolean; quality: Quality | null; attribute: string } }
  | { Withdrawal: { substance: string; on: boolean } }
  /** SR5: the test after weeks without it. */
  | { StayedClean: { substance: string; failed: boolean } }
  /** SR6: 4 karma for a level less, or for each of all levels. */
  | { Eased: { substance: string; karma_cost: number } }
  | { Belongs: { substance: string; quality: string } };

export interface HabitSheet {
  substance: Substance;
  /** The id of the addiction; empty if not addicted. */
  quality: string;
  /** What a failed test brings; empty if it can't get worse. */
  worse: string;
  /** SR5: weeks until a test is due. null: no calendar, or nothing is due. */
  due_in: number | null;
  threshold: number;
  craving: number;
  /** SR5: weeks from one craving to the next; 0: every day. */
  every: number | null;
  withdrawal: boolean;
  penalty: number;
  /** SR5: weeks to go until a test allows buying it off. */
  clean_in: number | null;
  /** SR5: that test was passed. */
  beaten: boolean;
  /** SR5: which attribute a failed test takes at the worst level. */
  pays: string[];
  /** SR6: dice against addiction. */
  dice: number | null;
  /** SR6: days without to be rid of it, and for one level less. */
  days: [number, number] | null;
}

/** SR5: what the Infected do with Essence. No karma: a geas. */
export type FeedStep = { Boosted: { attribute: string } } | "BoostsOver" | { Reconnected: { karma: number } };

export interface ValidationError {
  severity: "Error" | "Warning";
  field: string;
  /** In English. */
  message: string;
  /** With its parts, to be translated: `said(e.said ?? e.message)`. */
  said?: Said;
}

export type PriorityLevel = "A" | "B" | "C" | "D" | "E";

export interface PrioritySelection {
  metatype: PriorityLevel;
  attributes: PriorityLevel;
  magic_or_resonance: PriorityLevel;
  skills: PriorityLevel;
  resources: PriorityLevel;
}

export type BuildMethod = "BuildPoints" | "Priority" | "SumToTen" | "Karma" | "LifeModules" | "PointBuy";

/** The creation rules a character is made under; kept with the character. */
export interface Purchases {
  nuyen_points: number | null;
  /** SR5: levels bought with karma, by attribute. */
  attribute_karma?: Record<string, number>;
  /** SR6: levels bought with adjustment points, by attribute. */
  attribute_adjusted?: Record<string, number>;
  /** SR5: levels that came free, by attribute. */
  attribute_free?: Record<string, number>;
  life_modules?: LifeModule[];
  /** Grades of initiation, in order. */
  initiations?: GradeStep[];
  quickened?: Quickened[];
  allies?: Ally[];
  /** Grades of submersion, in order. */
  submersions?: GradeStep[];
  /** Belongs to a magical group or a technomancers' network. */
  group_member?: boolean;
  /** A mystic adept's Magic for powers, or SR5 power points bought. null: as many as needed. */
  power_points?: number | null;
  /** SR6: what the Companion's ways to make a character need. */
  sr6?: Sr6Purchases;
}

export interface Sr6Purchases {
  /** Character points turned into nuyen. */
  nuyen: number;
  /** Spells, rituals or complex forms paid with character points. */
  learned: number;
  life?: Sr6Life | null;
  transhuman?: number;
  awakened?: boolean;
  spared?: number;
  burned_out?: boolean;
}

/** How a grade of initiation was taken. */
export interface GradeStep {
  group: boolean;
  ordeal: boolean;
  /** SR5. */
  schooling: boolean;
}

/** What the rules engine works out for an Awakened character. */
export interface Magic {
  drain_attributes: string[];
  spirits: { category: string; name: string }[];
  spells: Casting[];
  /** In hundredths. null: not an adept. */
  power_points: { available: number; used: number } | null;
  powers: PowerLevel[];
  magician: number;
  foci: { item_id: string; name: string; force: number; bonded: boolean; karma: number; stacked?: string[] }[];
  /** Karma for the next grade, by the number of discounts. */
  next_grade: number[];
  /** Karma for another spell, ritual and preparation. */
  new_spell: [number, number, number];
  /** SR5: the arts that still bring a lesson along. */
  open_arts: string[];
  /** The only metamagics that can be learned at some grades. */
  metamagics: [number, string][];
  /** Outside of the body; null without Magic. */
  astral?: { name: string; score: number; dice: number } | null;
  /** Karma for what is learned in play. */
  prices: MagicPrices;
  /** `strength`: drams they count as; those of another tradition work at half strength. */
  reagents?: { item_id: string; name: string; tradition: string; drams: number; strength: number }[];
  /** Least and most karma to quicken a spell, by Force from 1 on. Empty: the character can't. */
  quickening?: [number, number][];
  /** `powers`, `skills`: what every ally has. */
  allies?: { can: boolean; ways: string[]; powers: string[]; skills: string[] };
}

export interface MagicPrices {
  /** A metamagic, art or echo beyond one a grade. */
  lesson: number;
  enhancement: number;
  power_point: number;
  /** null: only in creation. */
  power_point_in_play: number | null;
  join_group: number;
  leave_group: number;
}

export interface Casting {
  id: string;
  name: string;
  skill: string;
  /** null: can't be cast. */
  pool: number | null;
  drain: string;
  /** At Force 1, 2 and so on. Empty: it doesn't go by Force. */
  drain_by_force: number[];
  damage_bonus: number;
}

export interface PowerLevel {
  id: string;
  level: number;
  free: number;
  /** In hundredths of a power point. */
  cost: number;
  can_discount: boolean;
}

/** What the rules engine works out for a technomancer. */
export interface Resonance {
  fading_attributes: string[];
  sprites: string[];
  can_fetter: boolean;
  /** null: can't thread. */
  threading: number | null;
  forms: FormDice[];
  form_limit: number;
  /** Karma for another complex form in play. */
  new_form: number;
  /** SR4: the same for a skillsoft. */
  new_skillsoft?: number;
  /** Echoes or complex forms still to be learned for the grades of submersion. */
  free_lessons: number;
  free_sustained: number;
  persona: Persona | null;
  /** Karma for the next grade. The place is 1 for a group, 2 for a task and 4 for schooling, added up. */
  next_grade: number[];
}

export interface FormDice {
  id: string;
  /** Empty: no one skill is used with it. */
  skill: string;
  pool: number | null;
  /** SR5. */
  fading: string;
  /** SR5: at level 1, 2 and so on. */
  fading_by_level: number[];
  /** SR4: the highest rating it can have. */
  highest: number;
  /** SR4: karma for the next rating in play. */
  next_karma: number;
  /** SR4: karma for another option, or another rating of one. */
  option_karma?: number;
  /** SR4: how many options fit in. */
  option_room?: number;
  /** SR4: attributes and dice with each, where the table rolls forms with them. */
  by_attribute?: [string, number][];
}

/** What a technomancer has in place of a commlink or deck. */
export interface Persona {
  attributes: { name: string; value: number; bonus: number }[];
  /** `dice` are passes in SR4. */
  initiatives: { name: string; score: number; dice: number }[];
  monitor: number;
}

/** A stage of life and what it gives. Only the backend looks into the grants. */
export interface LifeModule {
  id: string;
  module_id: string;
  name: string;
  version: string;
  stage: string;
  karma: number;
  source: string;
  page: string;
  grants: ModuleGrant[];
  notes: string[];
}

export type ModuleGrant =
  | { Attribute: { attribute: string; levels: number } }
  | { Skill: { name: string; levels: number; specialization: string } }
  | { SkillGroup: { name: string; levels: number } }
  | { Knowledge: { name: string; levels: number; native: boolean; specialization: string } }
  | { KnowledgePoints: { points: number } }
  | { Quality: { quality: Quality; times: number } }
  | { Sinner: { quality: Quality } }
  | { Contact: { name: string; connection: number; loyalty: number } }
  | { Nuyen: { amount: number } };

export interface BuildSettings {
  name: string;
  method: BuildMethod;
  points: number;
  sum_to_ten: number;
  priority_array: PriorityLevel[];
  quality_limit: number;
  contact_multiplier: number;
  max_nuyen_karma: number;
  resources: Partial<Record<PriorityLevel, number>>;
  /** SR4: what the priorities give. */
  sr4?: Sr4Priorities | null;
  /** SR5: talents of other books than the core rulebook. */
  sr5_talents?: Sr5Talent[];
  /** SR6: the rest of the priority table. */
  sr6?: Sr6Priorities | null;
  /** SR6: how else than with priorities the character is made. */
  sr6_method?: Sr6Method | null;
  house?: HouseRules;
  /** What this way of making a character changes by itself. */
  rules?: Record<string, number>;
  /** SR6: another level of play. */
  sr6_level?: Sr6Level | null;
}

export interface Sr6Level {
  /** The highest letter there is. null: A. */
  highest: PriorityLevel | null;
  /** The letter that the mundane can have too, as there is no E. */
  mundane_at: PriorityLevel | null;
  /** A letter gives what this many rows below it say. */
  rows_lower: number;
  /** Nothing illegal, except from these categories. */
  legal_only: boolean;
  illegal_allowed: string[];
}

/** What a table decides for itself. Only what differs from the rulebook is written down. */
export interface HouseRules {
  /** Of the set they were taken from. "": none. */
  name: string;
  /** Codes of the books in use. null: all of them. */
  books: string[] | null;
  /** Numbers and yes-or-no rules (0 or 1) that differ from the rulebook, by name. */
  rules: Record<string, number>;
  /** Custom data in use, in the order in which it is applied. */
  data: CustomRef[];
}

/** A folder of custom data as it was when it was chosen. */
export interface CustomRef {
  id: string;
  name: string;
  version: string;
  print: string;
}

/** A rule a table can change. */
export interface RuleFact {
  rule: string;
  group: string;
  label: string;
  kind: "number" | "percent" | "nuyen" | "switch";
  /** What the rulebook says. null: it depends on how the character is made. */
  usual: number | null;
  min: number;
  max: number;
}

/** Something the character has from a book that isn't in use. */
export interface OtherBook {
  name: string;
  source: string;
}

export interface Sr6Talent {
  tradition: MagicTradition;
  rating: number;
}

/** How many are free, how many more can be bought, and what each of those costs. */
export interface Sr6Pool {
  free: number;
  more: number;
  cost: number;
}

export interface Sr6PointBuy {
  points: number;
  talent_cost: number;
  talents: Sr6Talent[];
  attributes: Sr6Pool;
  adjustment: Sr6Pool;
  skills: Sr6Pool;
  nuyen: Sr6Pool;
  free_nuyen: number;
  nuyen_step: number;
  power_cost: number;
  mystic_power_cost: number;
  learned_cost: number;
}

/** The numbers of a life path. */
export interface Sr6LifePath {
  talents: Sr6Talent[];
  attribute_start: number;
  high_attribute_start: number;
  mundane_edge: number;
  childhood_skills: string[];
  childhood_picks: number;
  childhood_rank: number;
  strongest_rank: number;
  strongest_childhood_rank: number;
  best_attribute: number;
  nuyen: number;
  contact_types: string[];
  contact_points: number;
  modules: number;
}

export type Sr6Method = { PointBuy: Sr6PointBuy } | { LifePath: Sr6LifePath };

/** Something that a module raises. */
export type LifePick = { attribute: string } | { skill: string } | { nuyen: number };
export type LifeAny = "skill" | "attribute" | "physical" | "mental" | "special" | "drain";

export interface LifeChoice {
  choose: number;
  bonus: number;
  options: (LifePick | LifeAny)[];
  other: boolean;
}

export interface LifePathModule {
  id: string;
  name: string;
  source: string;
  page: string;
  event: boolean;
  requires: "Awakened" | "Emerged" | "Adept" | null;
  preceded_by: string[];
  choices: LifeChoice[];
  nuyen: number;
  contact_points: number;
  /** "Any" stands for all. */
  contact_types: string[];
  knowledge: number;
  languages: number;
  knowledge_optional: boolean;
  knowledge_suggestions: string[];
  alignments: string[];
  quality_types: ("Positive" | "Negative")[];
  quality_needed: boolean;
  martial_arts: boolean;
  quality_path: string;
}

export interface LifeKnowledge {
  name: string;
  language: boolean;
}

/** Contact points for one contact. */
export interface ContactShare {
  contact: string;
  connection: number;
  loyalty: number;
  kind: string;
}

export interface LifeContact {
  id: string;
  name: string;
  connection_karma: number;
  loyalty_karma: number;
}

export interface LifeStep {
  module: LifePathModule;
  picks: LifePick[][];
  knowledge: LifeKnowledge[];
  contacts: ContactShare[];
  alignment: string;
  qualities: string[];
  martial_arts: string;
  quality_path: string;
}

export interface LifeMove {
  from: string;
  to: string;
}

export interface Sr6Life {
  nationality: string;
  native_language: string;
  childhood_skills: string[];
  home: string;
  strongest_skill: string;
  best_attribute: string;
  second_attribute: string;
  /** Of birth, childhood and coming of age. */
  early_qualities: string[][];
  contacts: LifeContact[];
  first_contact: ContactShare[];
  steps: LifeStep[];
  attribute_moved: LifeMove | null;
  skill_moved: LifeMove | null;
}

/** What follows from a life path. */
export interface LifeResult {
  attributes: Attributes;
  skills: Skill[];
  knowledge_skills: KnowledgeSkill[];
  contacts: Contact[];
  life: Sr6Life;
  drain_attribute: string | null;
  moves_attribute: boolean;
  moves_skill: boolean;
}

export interface Sr6Priorities {
  attribute_points: Partial<Record<PriorityLevel, number>>;
  skill_points: Partial<Record<PriorityLevel, number>>;
  talents: Partial<Record<PriorityLevel, Sr6Talent[]>>;
}

/** What only SR6 has on its sheet. */
export interface Sr6Sheet {
  defense_rating: number;
  unarmed_attack_rating: number;
  /** null: nothing that is worn has one. */
  social_rating: number | null;
  major_actions: number;
  minor_actions: number;
  lift_kg: number;
  lift_overhead_kg: number;
  limbs: { name: string; agility: number; strength: number }[];
  weapons: Sr6Weapon[];
  /** null: it can't hold anyone. */
  grapple: Sr6Grapple | null;
  healing: Sr6Healing;
  vehicles: Sr6Vehicle[];
  matrix: Sr6Matrix;
  /** null: not Awakened. */
  magic: Sr6Magic | null;
  arts: Sr6Arts;
  change: Sr6Change;
  /** Armor turns some Physical damage into Stun. */
  armor_stuns: boolean;
  /** How Edge comes and goes at this table (Companion p. 143-144). */
  edge: {
    /** What can be gained in a round, or for a test. */
    most: number;
    per_test: boolean;
    by_scene: boolean;
    bank: boolean;
    as_dice: boolean;
    actions: boolean;
  };
  play: Sr6Play;
  /** Uses of Edge that techniques make cheaper, by id. */
  cheaper_edge: { id: string; less: number; free: boolean }[];
}

/** What optional rules made of the character, and what they could (Companion p. 146). */
export interface Sr6Change {
  transhuman: number;
  /** null: not for this character, or not at this table. */
  next: { grade: number; karma: number; blocked: Said } | null;
  awakenings: { talent: MagicTradition; karma: number }[];
  burned_out: boolean;
}

/** Tests of a grapple (p. 111). */
export interface Sr6Grapple {
  /** Close Combat + Strength. */
  force: number;
  strength: number;
  /** Strength + Reaction. */
  resist: number;
  /** Body + Strength. */
  stand: number;
  /** Stun of being brought down, before the net hits. */
  tackle: number;
}

/** First aid and medkits (p. 119). */
export interface Sr6Healing {
  /** null: the character can't try. */
  pool: number | null;
  logic: number;
  /** Hits that the character needs as a patient. */
  threshold: number;
  natural: boolean;
  /** Treating implants instead of flesh. null: not at this table. */
  ports: { pool: number | null; threshold: number } | null;
  /** Essence in bioware that makes nothing harder, in hundredths. null: not at this table. */
  bioware: number | null;
}

export interface Sr6Arts {
  /** What to remember about qualities in play. */
  notes: { name: string; place: Said; lines: string[] }[];
  infected: Sr6Infected | null;
  tests: Sr6PowerTest[];
  warnings: Said[];
}

/** What takes a roll, or is only a number. */
export interface Sr6PowerTest {
  source: string;
  name: string;
  dice: number;
  /** Codes of the attributes in its dice, each counted this many times. */
  attributes: string[];
  times: number;
  /** What is rolled against it, or "". */
  against: string;
  text: string;
  /** Damage only takes dice from an action; "heals" gives back its hits and Body. */
  kind: "action" | "steady" | "heals" | "value";
}

/** An augmentation from before the infection. */
export interface AtRisk {
  id: string;
  name: string;
  rating: number;
  harm: "worse" | "lost" | "test" | "rejected";
}

export interface Sr6Infected {
  at_risk: AtRisk[];
  /** Dice for whether the body keeps an implant. */
  acceptance: number;
  id: string;
  name: string;
  strain: string;
  /** Hundredths: now, and at most. null: it doesn't live on Essence. */
  essence: [number, number] | null;
  /** Months in which a point goes. */
  months: number;
  /** Ids of the powers it can buy. */
  optional: string[];
}

/** What the player decides when the virus takes over. */
export interface Sr6InfectedPicks {
  physical: string[];
  mental: string[];
  power: string;
  /** The magic it had before. */
  was: MagicTradition | null;
}

/** A step of a quality path that can be taken now. */
export interface Sr6StepOffer {
  name: string;
  path: string;
  place: Said;
  data: Record<string, unknown>;
  when: string;
  asks: string;
  options: string[];
  /** One quality for each level that can be picked. */
  gains: { gain: { named: boolean }; qualities: Quality[] }[];
  /** Less than 0: the character receives it. */
  karma: number;
  open_karma: boolean;
  nuyen_at_least: number;
  buys: { credit: number; buyOff: boolean } | null;
}

export interface Sr6StepTaken {
  name: string;
  data: Record<string, unknown>;
  choice: string;
  gained: Quality[];
  bought_off: string;
  karma: number;
  nuyen: number;
}

/** What qualities and other things do in play. */
export interface Sr6Play {
  reminders: Sr6Reminder[];
  states: Sr6State[];
  wounds: Sr6Wounds;
  /** Boxes beyond the physical monitor before death. */
  overflow: number;
  /** Twos count as ones when it comes to glitches. */
  twos_glitch: boolean;
  /** Every glitch is a critical one. */
  glitches_critical: boolean;
  /** How far it gets, first in the usual way. Empty: it has no body. */
  paces: Sr6Pace[];
}

export interface Sr6Pace {
  /** "Swimming" or "Flying"; "" on the ground. */
  way: string;
  /** Metres of a Move, and of a Sprint without hits. */
  walk: number;
  sprint: number;
  /** Hundredths of a metre for each hit of a Sprint. */
  per_hit: number;
}

export interface Sr6Reminder {
  /** Names of skills and tests, codes of attributes, and places. */
  at: string[];
  source: string;
  text: Said;
  edge: number;
  /** Only for a skill test, and lost if it isn't used there. */
  fleeting: boolean;
  no_edge: boolean;
}

/** What is on is in the condition, by id. */
export interface Sr6State {
  id: string;
  source: string;
  label: string;
  dice: number;
  /** Codes of attributes and names of tests. Empty: all. */
  only: string[];
  except: string[];
  step: number;
  most: number;
  no_edge: boolean;
  text: Said;
  /** What each step adds to an attribute. The names are its code and the tests that count it. */
  shifts: { names: string[]; by: number }[];
  /** For the statuses of the rulebooks, which are chosen from a list. */
  status: Sr6Status | null;
}

/** What a status does besides forbidding Edge. */
export interface Sr6Status {
  dice: Sr6StatusDice[];
  initiative: number;
  /** For each level. */
  defense_rating: number;
  attack_rating: number;
  /** Kinds of weapon whose Attack Rating it changes. Empty: all. */
  attack_with: string[];
  /** Metres, if it changes them. 0: impossible. */
  walk: number | null;
  sprint: number | null;
  halved: boolean;
  no_reaction: boolean;
  /** Its number in damage at the end of each round. "": none. */
  damage: "" | "Physical" | "Stun";
  unresisted: boolean;
  fades: boolean;
  test: { attributes: string[]; hits: number; ends: boolean } | null;
  /** Ids of those that end when this one begins. */
  cancels: string[];
  /** While it lasts, those that it cancels can't begin. */
  keeps_off: boolean;
}

export interface Sr6StatusDice {
  /** The first level that does it. */
  from: number;
  dice: number;
  step: number;
  only: string[];
  except: string[];
  /** The player says for each test whether it counts. */
  ask: boolean;
  /** From this level on there is nothing to roll. */
  fails: number | null;
  on: Said;
}

/** How damage takes dice. */
export interface Sr6Wounds {
  less: number;
  double: boolean;
  ignored: boolean;
  /** Boxes that don't count, shared between the monitors. */
  boxes: number;
}

/** Attack, Sleaze, Data Processing and Firewall are always in this order. */
export interface Sr6Matrix {
  /** null: nothing to go into the Matrix with. */
  persona: Sr6Persona | null;
  devices: Sr6Device[];
  modes: Sr6MatrixMode[];
  actions: Sr6Action[];
  /** Dice that the persona defends itself with, and against which actions. */
  defenses: { name: string; value: number; against: string[]; note: Said }[];
  /** Edge actions of the Matrix can be used. */
  edge_actions: boolean;
  /** null: no technomancer. */
  resonance: Sr6Resonance | null;
}

export interface Sr6Resonance {
  resonance: number;
  grade: number;
  /** The living persona is what goes into the Matrix now. */
  in_use: boolean;
  /** To spread over the four attributes. */
  points: number;
  attributes: { name: string; from: string; base: number; bonus: number; most: number }[];
  attack_rating: number;
  form_fading: number;
  sprite_fading: number;
  /** null: the character can't try it. */
  tasking: number | null;
  specializations: Specialization[];
  forms: Sr6Form[];
  sprites: Sr6Sprite[];
  /** Dice that sustaining takes from every other test. */
  sustaining: number;
  /** Those that a form stands in for, and their rating. */
  autosofts: string[];
  autosoft_rating: number;
  next_grade: number;
  /** Why the next grade can't be had. */
  blocked: Said;
  echoes_left: number;
}

export interface Sr6Form {
  id: string;
  name: string;
  page: string;
  /** I, S or P. */
  duration: string;
  /** null: the book gives none. */
  fade: number | null;
  test: string;
  pool: number | null;
  specializations: Specialization[];
  against: string;
  threshold: number | null;
  /** The hits of the test change the persona. */
  counts_hits: boolean;
  summary: string;
}

export interface Sr6Sprite {
  id: string;
  name: string;
  page: string;
  level: number;
  tasks: number;
  registered: boolean;
  attributes: number[];
  initiative: number;
  initiative_dice: number;
  condition_monitor: number;
  skills: string[];
  /** Dice of any of its tests. */
  pool: number;
  powers: { name: string; test: string; against: string; summary: string }[];
}

/** What a technomancer can learn or compile, without ids and choices. */
export interface Sr6ResonanceList {
  forms: { entry: DraftComplexForm; pick: Sr6Pick | null }[];
  echoes: { entry: OwnedItem; pick: Sr6Pick | null }[];
  sprites: OwnedItem[];
}

export interface Sr6Pick {
  options: string[];
  open: boolean;
  parts: string[][];
}

export interface Sr6MatrixMode {
  name: string;
  initiative: number;
  dice: number;
  minor_actions: number;
  /** What is missing. */
  needs: string[];
}

export interface Sr6Action {
  name: string;
  page: string;
  legal: boolean;
  access: string[];
  /** What is rolled. Empty: no test. */
  test: string;
  /** null: the character can't try it, or there is no test. */
  pool: number | null;
  /** Dice lost to the link with the lower of Attack and Sleaze. `pool` counts them. */
  less: number;
  specializations: Specialization[];
  /** `less`: dice lost to its link, only once however many are used. */
  helps: { name: string; dice: number; less: number; edge: boolean; hacking: boolean; note: string }[];
  threshold: number | null;
  defense: string;
  other_defense: string;
  time: string;
  every: string;
  /** Before the net hits. */
  damage: number | null;
  needs: string[];
  summary: string;
}

export interface Sr6Persona {
  name: string;
  attributes: { name: string; base: number; value: number }[];
  attack_rating: number;
  defense_rating: number;
  noise_reduction: number;
  /** Ids of the devices that take its damage. */
  devices: string[];
}

export interface Sr6Device {
  id: string;
  name: string;
  device_rating: number;
  attributes: number[];
  condition_monitor: number;
  /** null: it runs no programs. */
  slots: number | null;
  programs: Sr6Program[];
  used: boolean;
  /** It links a team, and whether the character is linked to it. */
  network: boolean;
  linked: boolean;
  /** A rigger command console, and how many vehicles can be slaved to it. */
  console: boolean;
  most_slaves: number;
}

export interface Sr6Program {
  id: string;
  name: string;
  running: boolean;
  /** Every action it helps with raises the Overwatch Score. */
  hacking: boolean;
  summary: string;
  /** Dice that using it takes. */
  less: number;
}

/** How an SR6 character is in the Matrix now. */
export interface Sr6MatrixState {
  /** Whose value each attribute has, counted from 0. Empty: its own. */
  order: number[];
  /** Points of a living persona on the same four. */
  bonus: number[];
  /** The way of being connected, by name. Empty: in the physical world. */
  mode: string;
  noise: number;
  overwatch: number;
  /** Complex forms that last. */
  sustained: { form: string; hits: number; by_sprite: boolean }[];
  /** Overwatch Scores of sprites, by id. */
  sprites: Record<string, number>;
  /** The console that a drone or vehicle is slaved to: their ids. */
  slaved: Record<string, string>;
}

export interface Sr6Points {
  used: number;
  available: number;
}

/** What an Awakened character can do now. Dice don't count wounds and sustained spells. */
export interface Sr6Magic {
  magic: number;
  lost: number;
  grade: number;
  /** `blocked`: why it can't be reached now, or "". */
  next_grade: { grade: number; karma: number; blocked: Said };
  grade_drain: number;
  grade_shield: number;
  tradition: string | null;
  mentor: { name: string; advantages: Said[]; drawback: string; resist: number | null } | null;
  /** Dice against drain. */
  drain: number | null;
  /** A dram can be a hit against drain. */
  dram_soaks: boolean;
  /** Preparations that can be made at once. */
  batch: number;
  attack_rating: number | null;
  adjustments: number;
  spells: Sr6Spell[];
  rituals: Sr6Ritual[];
  /** Spells kept up without losing dice, up to that drain. */
  sustains: number;
  sustains_drain: number;
  /** Dice that each of the others takes. */
  sustain_penalty: number;
  astral: Sr6Astral | null;
  /** `by_kind`: more dice for one kind of spell or spirit. */
  rolls: { name: string; pool: number; by_kind: [string, number][]; notes: Said[] }[];
  foci: Sr6Focus[];
  preparations: Sr6Preparation[];
  spirits: Sr6Spirit[];
  reagents: { id: string; name: string; drams: number }[];
  /** null: the character can't summon. */
  spirit_force: Sr6Points | null;
  /** Only while the character is made. */
  start: { spells: Sr6Points; free: number; most_for_powers: number } | null;
  /** In hundredths; null for those without powers. */
  power_points: Sr6Points | null;
  powers: Sr6Power[];
  power_drain: number | null;
  problems: Said[];
}

export interface Sr6Spell {
  /** What is rolled against it, or its threshold. */
  against: Said;
  effect: Said;
  id: string;
  name: string;
  category: string;
  keywords: string;
  range: string;
  /** I, L, S or P. */
  duration: string;
  mana: boolean;
  drain: number;
  pool: number | null;
  attack_rating: number | null;
  attack_ratings: (number | null)[];
  /** Before net hits, or "". */
  damage: string;
  amp_up: boolean;
  area: boolean;
  radius: number;
  shift: boolean;
  drain_per_hit: number;
  /** When lifeless things resist it (p. 129). */
  on_objects: "never" | "sometimes" | "always";
}

/** A kind of lifeless things, and the dice it has against magic. */
export interface Sr6ObjectKind {
  name: string;
  page: string;
  rating: number;
  /** It can be more, as the gamemaster says. */
  orMore: boolean;
  suchAs: string;
}

export interface Sr6Ritual {
  against: Said;
  effect: Said;
  id: string;
  name: string;
  keywords: string;
  threshold: number;
  reagents: number;
  pool: number | null;
  drain_dice: number;
}

export interface Sr6Astral {
  assensing: number;
  defense_rating: number;
  defense: number;
  resist: number;
  unarmed: number | null;
  unarmed_damage: number | null;
  weapon: number | null;
  /** null: can't leave the body. */
  projection: { initiative: number; initiative_dice: number; hours: number } | null;
}

export interface Sr6Focus {
  id: string;
  name: string;
  force: number;
  bonded: boolean;
  active: boolean;
  karma: number;
  /** Kind of spell it can keep up. */
  sustains: string | null;
}

export interface Sr6Preparation {
  id: string;
  name: string;
  trigger: string;
  potency: number;
  pool: number;
  hours: number;
  range: number;
  damage: string;
  radius: number;
}

export interface Sr6Spirit {
  id: string;
  name: string;
  force: number;
  services: number;
  attributes: [string, number][];
  initiative: number;
  initiative_dice: number;
  astral_initiative: number;
  astral_initiative_dice: number;
  monitor: number;
  defense_rating: number;
  skills: [string, number][];
  powers: string[];
  weaknesses: string[];
  attacks: { name: string; damage: string; attack_ratings: (number | null)[] }[];
}

export interface Sr6Power {
  id: string;
  name: string;
  level: number;
  levels: boolean;
  /** Hundredths of a power point. */
  cost: number;
  roll: number | null;
  drain: number;
  initiative: number;
  activation: string;
}

/** A spell that is kept up, by the caster, the focus with that id, or something "other". */
export interface Sustained {
  name: string;
  category: string;
  drain: number;
  focus: string;
  /** Force or level, before SR6. */
  force?: number;
  /** Id of the spell or complex form. */
  of?: string;
  hits?: number;
}

export interface Sr6Vehicle {
  id: string;
  name: string;
  category: string;
  stats: { name: string; value: string }[];
  condition_monitor: number;
  ram: string;
  drivers: Sr6Driver[];
  weapons: Sr6Weapon[];
  parts: string[];
  /** Id of the console it is slaved to. Empty: none. */
  console: string;
  /** Autosofts in the drone itself, and room for them. null: it runs none. */
  programs: Sr6Program[];
  slots: number | null;
  /** null: it is protected by something else, or no drone. */
  matrix: Sr6DroneMatrix | null;
}

/** A drone that hackers can get at directly. */
export interface Sr6DroneMatrix {
  device_rating: number;
  condition_monitor: number;
  /** Dice against Matrix actions. */
  defense: number;
  defense_rating: number;
  noise_reduction: number;
  /** Boxes more from each attack that hits. */
  more_damage: number;
}

/** The character, or the drone itself. */
export interface Sr6Driver {
  itself: boolean;
  attack_rating: number;
  defense_rating: number;
  handling: number | null;
  shooting: number | null;
  initiative: number | null;
  initiative_dice: number;
  /** "remote" or "jumped in". Empty: in person or with AR. */
  vr: string;
  /** By how much a control rig lowers the thresholds. */
  easier: number;
  needs: string[];
  /** Of a drone: what it can do by itself. */
  tests: { name: Said; dice: number }[];
}

/** From close to extreme range; null: it can't be used there. */
export type AttackRatings = (number | null)[];

export interface Sr6Weapon {
  /** "" for bare hands. */
  id: string;
  name: string;
  holder: string;
  skill: string;
  specialization: string;
  /** "Melee", "Bow", "Shot" or "Thrown". */
  way: string;
  pool: number | null;
  attack_ratings: AttackRatings;
  damage: string;
  modes: { name: string; rounds: number; attack_ratings: AttackRatings; damage: string }[];
  magazine: number;
  magazines: string[];
  rounds: number;
  loaded: string;
  ammunition: { id: string; name: string; left: number }[];
  thrown: number | null;
  parts: string[];
  /** Parts that can be set or switched in play. */
  settings: { id: string; name: string; kind: string; options: string[]; now: string; switch: boolean | null }[];
  /** One of its dice is a wild die. */
  wild: boolean;
  /** null: no hand is worse for it. */
  off_hand: boolean | null;
  /** null: the table doesn't play that way, or not with this weapon. */
  strong: { pool: number; attack_rating: number } | null;
  notes: Said[];
}

export interface Sr6QualityList {
  offers: {
    quality: Quality;
    prices: { label: string; karma: number; level: number }[];
    ask: { what: string; options: string[] } | null;
    /** Of the Infected: one of these is free. */
    powers: { id: string; name: string }[];
  }[];
  unavailable: { name: string; reason: Said }[];
}

export interface BuildPreset {
  settings: BuildSettings;
  /** House rules in the preset that personafix doesn't apply. */
  ignored: string[];
}

/** One line of a draft's accounts, computed by the rules engine. */
export interface Budget {
  key: string;
  label: string;
  spent: number;
  /** null: part of another line. */
  available: number | null;
  /** Going over is allowed. */
  soft: boolean;
}

export type MagicTradition =
  | "Magician"
  | "Adept"
  | "MysticAdept"
  | "AlternateMystic"
  | "Technomancer"
  | "AspectedSorcery"
  | "AspectedConjuring"
  | "AspectedEnchanting"
  | LesserTalent;

/** SR5 talents that aren't in the core rulebook. Each comes with the quality of its name. */
export type LesserTalent = "Apprentice" | "Enchanter" | "Explorer" | "Aware";

/** What one letter gives one of them. */
export interface Sr5Talent {
  level: PriorityLevel;
  tradition: MagicTradition;
  magic: number;
  /** Code of the book. */
  source: string;
}

export interface CharacterDraft {
  name: string;
  edition: Edition;
  metatype: string;
  racial_limits: RacialLimits | null;
  build: BuildSettings | null;
  purchases: Purchases;
  attributes: Attributes;
  skills: Skill[];
  skill_groups: SkillGroup[];
  knowledge_skills: KnowledgeSkill[];
  qualities: Quality[];
  augmentations: DraftAugmentation[];
  spells: DraftSpell[];
  adept_powers: DraftAdeptPower[];
  complex_forms: DraftComplexForm[];
  contacts: Contact[];
  weapons: DraftWeapon[];
  armor: DraftArmor[];
  gear: unknown[];
  vehicles: DraftVehicle[];
  items: OwnedItem[];
  priority_selection: PrioritySelection | null;
  magic_tradition: MagicTradition | null;
  tradition_name: string | null;
  creation_points_spent: number;
  nuyen_spent: number;
}

/** Anything from the game data that a character has, with what is fitted in it. */
export interface OwnedItem {
  id: string;
  /** Catalogue kind, such as "gear/gears". */
  kind: string;
  catalog_id: string;
  name: string;
  /** 0: it has no rating. */
  rating: number;
  grade: { name: string; cost: number; essence: number; avail?: number } | null;
  quantity: number;
  choice: string;
  included: boolean;
  equipped: boolean;
  wireless: boolean;
  bonded: boolean;
  /** Weapons only: id of the ammunition in it. */
  loaded: string;
  /** SR6: rounds of that in the magazine. */
  rounds?: number;
  /** A device in use, or a drug that is working. */
  active: boolean;
  /** Where it was left; "" if it is carried. */
  stored: string;
  /** SR5: which value of the device's array each Matrix attribute has. */
  array: number[];
  overclocked: string;
  prototype: boolean | null;
  discounted: boolean;
  data: Record<string, unknown>;
  children: OwnedItem[];
  /** What the player wrote about this one thing. `bonus` is as in the game data. */
  by_hand?: { name: string; notes: string; price: number | null; bonus: unknown };
}

/** What a character owns: older characters' lists and newer ones' items, together. */
export interface Belongings {
  augmentations: DraftAugmentation[];
  weapons: DraftWeapon[];
  armor: DraftArmor[];
  gear: GearItem[];
  vehicles: DraftVehicle[];
  /** What is fitted or carried in an item, by the item's id. */
  parts: { item_id: string; names: string[] }[];
}

/** A bonus for some uses only, so not included in the total. */
export interface Situational {
  value: number;
  when: Said;
  source: string;
}

export interface SkillPool {
  name: string;
  attribute: string;
  knowledge: boolean;
  /** 0: untrained. */
  rating: number;
  bonus: number;
  /** null: can't be tried. */
  pool: number | null;
  specializations: Specialization[];
  situational: Situational[];
}

/** A limit, or a test made without a skill. */
export interface Pool {
  name: string;
  value: number;
  bonus: number;
  immune: boolean;
  /** Wounds take no dice from it. */
  unhurt: boolean;
  situational: Situational[];
}

/** A fight that the game master runs, see `src/fight.ts`. */
export interface Fight {
  /** 0: it hasn't begun. */
  round: number;
  pass: number;
  fighters: Fighter[];
  squads: Squad[];
  /** Characters that the game master plays against the group. */
  foes: string[];
  /** Where the fight is in the Matrix. */
  host: Host | null;
  chase: Chase | null;
}

/** A chase of vehicles. The rules are in `src/chase.ts`. */
export interface Chase {
  turn: number;
  /** SR4: of all, 0 (Short) to 3 (Extreme). */
  range: number;
  /** SR5: the environment is one of speed, not of handling. */
  fast: boolean;
  /** What the terrain adds to thresholds. */
  terrain: number;
  cars: Car[];
  /** Tests that somebody still has to make: "crash", "sight" or "follow". */
  tests: { car: string; kind: string; threshold: number; dice: number }[];
}

export interface Car {
  id: string;
  name: string;
  /** Hunted by the others. */
  flees: boolean;
  /** A character of the campaign, with `vehicle` of their own. "": typed. */
  driver: string;
  vehicle: string;
  /** With which test they drive it. */
  way: string;
  /** SR5: the rating of the control rig of someone who is jumped in. */
  rig: number;
  /** Of a Vehicle Test, with Handling in SR4. */
  dice: number;
  handling: number;
  speed: number;
  accel: number;
  body: number;
  /** SR5: how far a pursuer is behind. */
  range: number;
  /** SR4: dice from the last turn's maneuver, and from this one's. */
  bonus: number;
  earned: number;
  /** SR4: turns in a row in which it could break off, and whether it tried in this one. */
  broke: number;
  tried: boolean;
  /** The driver's one action of this turn is spent. */
  drove: boolean;
  /** The turn in which control was lost. 0: it wasn't. */
  loose: number;
  /** "", "escaped", "lost" or "crashed". */
  gone: string;
}

/** A host, or a node in SR4. The rules are in `src/host.ts`. */
export interface Host {
  /** Marks on somebody are kept under this name. */
  name: string;
  rating: number;
  attack: number;
  sleaze: number;
  data_processing: number;
  firewall: number;
  /** SR4 only, as `system`, `cutting` and `restarting`: hits so far. */
  response: number;
  system: number;
  alert: string;
  cutting: number;
  restarting: number;
  /** The turn in which it last launched IC. */
  launched: number;
  /** Characters of the campaign. */
  inside: string[];
}

/** What a fighter that is IC does. */
export interface Ic extends IcKind {
  kind: string;
  /** SR4 only, as what follows. */
  rating: number;
  program: string;
  program_rating: number;
}

export interface IcKind {
  /** What the target rolls: "INT Firewall". "": it attacks nobody. */
  defense: string;
  /** SR5: an attribute of the host. */
  limit: string;
  effect: string;
  source: string;
  page: string;
}

/** Opponents who share their Edge and one roll for Initiative. */
export interface Squad {
  id: string;
  name: string;
  /** The Professional Rating. */
  rating: number;
  /** With those who are gone. */
  size: number;
  edge_spent: number;
  /** The round in which they last used Edge. */
  edge_round: number;
}

/** What changes the dice of everybody in a place. */
export interface Surroundings {
  /** The id of a row on sight in SR4, or a step of light or glare in SR5. "": none. */
  light: string;
  /** SR5: rain, fog or smoke, and wind, from 0 to 3. */
  air: number;
  /** Thermographic vision doesn't help against this smoke. */
  thermal: boolean;
  wind: number;
  noise: number;
  /** Below 0: a mana ebb. */
  background: number;
  others: OtherModifier[];
  barriers: Barrier[];
  /** By the id of a character, or of an opponent in the fight. */
  people: Record<string, Senses>;
}

export interface OtherModifier {
  what: string;
  dice: number;
  tests: string;
  /** Ids as in `people`. Empty: everybody. */
  who: string[];
  /** null: until somebody takes it away. `pass` 0: the whole turn. */
  until: { round: number; pass: number } | null;
  /** What isn't dice, such as "ar 2": the Attack Rating. */
  note: string;
}

/** What a maneuver changes: so many, or so many for each `per` hits. */
export interface Shift {
  on: string;
  by: number;
  per: number;
}

/** What a team can do together, see `src/tactics.ts`. */
export interface Maneuver {
  name: string;
  /** 0: the hits say how much it does. */
  hits: number;
  team: Shift[];
  enemy: Shift[];
  note: string;
  source: string;
  page: string;
}

export interface Barrier {
  id: string;
  name: string;
  structure: number;
  /** None in SR6. */
  armor: number;
  damage: number;
  transparent: boolean;
}

export interface Senses {
  /** null: what their belongings say. */
  aids: string[] | null;
  /** What doesn't affect them: "sight", "noise", "background", "others". */
  spared: string[];
}

/** One row of the table on sight, from the user's own book. */
export interface SightRow {
  id: string;
  name: string;
  source: string;
  page: string;
  dice: number[];
}

/** What a book prints in a stat block. */
export interface Opponent {
  id: string;
  name: string;
  category: string;
  /** "": made by the game master. */
  source: string;
  page: string;
  rating: number;
  lieutenant: boolean;
  attributes: { code: string; natural: number; value: number }[];
  essence: string;
  initiative: number;
  dice: number;
  boxes: number;
  /** The Defense Rating in SR6. */
  armor: number | null;
  limits: string;
  movement: string;
  skills: { name: string; group: boolean; rating: number; natural?: number; note: string; attribute: string }[];
  lines: { label: string; texts: string[] }[];
}

export interface Fighter {
  id: string;
  name: string;
  against: boolean;
  /** One of the campaign's: its numbers and damage are its own, and those below aren't used. */
  character: string | null;
  /** A copy on a hub, which can only be read. */
  hub: { hub: string; id: string } | null;
  place: string;
  initiative: number;
  /** Initiative Dice, or passes in SR4. */
  dice: number;
  edge: number;
  reaction: number;
  intuition: number;
  physical_boxes: number;
  /** 0: there is only one monitor. */
  stun_boxes: number;
  physical: number;
  stun: number;
  /** What the dice added to the initiative. null: not rolled yet. */
  rolled: number | null;
  acted: boolean;
  out: boolean;
  notes: string;
  squad: string | null;
  lieutenant: boolean;
  /** Its own copy, which can be changed in the fight. */
  block: Opponent | null;
  /** A program of the host: its numbers follow from that. */
  ic: Ic | null;
}

export interface Pools {
  skills: SkillPool[];
  /** Empty before SR5. */
  limits: Pool[];
  tests: Pool[];
  wound_step: number;
  wound_offset: number;
  /** Boxes in all that don't count, on whichever monitor that helps most. */
  wound_shared?: number;
  /** Dice lost for each spell or form that is kept up, and which cost nothing: the most Force, 0 for any, and how many. */
  sustain?: { dice: number; free: [number, number][] };
  /** SR5: in kilograms, if anything has a weight; and the dice lost to it. */
  load?: { carried: number; carry: number; lift: number; dice: number } | null;
  /** What no number has, and the quality or thing it is from. */
  look_up?: { from: string; choice: string; what: string }[];
}

/** What an SR5 character can do in a fight. */
export interface CombatAction {
  name: string;
  kind: "Interrupt" | "Free" | "Simple" | "Complex";
  /** Taken from the Initiative Score. */
  initiative: number;
  edge: number;
  source: string;
  page: string;
  /** What it adds to. null: it is a test, or needs none. */
  adds: { against: "Anything" | "Melee" | "Matrix"; whole_turn: boolean } | null;
  /** What can be rolled, or added, one for each weapon that can be used. */
  ways: Way[];
  /** 0: not known, or against someone. */
  threshold: number;
  /** The technique that it needs and the character doesn't know. */
  untrained: string;
  lacking: boolean;
  /** Only once in a Combat Turn. */
  once: boolean;
  note: string;
  /** What the game data says about its test, if that wasn't understood. */
  unread: string;
}

export interface Way {
  /** The weapon, or the quality that allows it. */
  with: string;
  quality: boolean;
  dice: number;
  /** "" if there is none. */
  limit_name: string;
  limit: number;
}

/** Final numbers of a weapon. */
export interface WeaponStats {
  /** "" if it isn't an item, like bare hands. */
  id: string;
  name: string;
  category: string;
  /** The weapon it is fitted to. */
  holder: string;
  parts: string[];
  skill: string;
  /** null: the character can't use it. */
  pool: number | null;
  specialization: string;
  /** null: it makes no difference. */
  off_hand: boolean | null;
  damage: string;
  ap: string;
  /** "" before SR5. */
  accuracy: string;
  /** null: it isn't for close combat. */
  reach: number | null;
  modes: string;
  recoil: { normal: number; deployed: number } | null;
  ammo: string;
  ranges: { name: string; bands: string[] }[];
  conceal: number;
  loaded: string;
  loadable: { id: string; label: string }[];
  problems: Said[];
}

export interface Arms {
  weapons: WeaponStats[];
  range_bands: string[];
  special_armor: { against: string; rating: number }[];
}

/** `dice` is null if it can't be tried. */
export interface VehiclePool {
  name: Said;
  dice: number | null;
  /** What limits the hits, in SR5. */
  limit: Said;
  made_of: Said;
  /** Who makes the test. */
  by: "Itself" | "Driver" | "Remote";
  /** Noise takes no dice from it. */
  defense: boolean;
}

/** A vehicle or drone with its mods counted. */
export interface VehicleSheet {
  item_id: string;
  name: string;
  category: string;
  drone: boolean;
  stats: Record<
    | "handling"
    | "offroad_handling"
    | "speed"
    | "offroad_speed"
    | "accel"
    | "offroad_accel"
    | "body"
    | "armor"
    | "pilot"
    | "sensor"
    | "seats"
    | "device_rating",
    number
  >;
  /** SR4 only. */
  matrix: { response: number; system: number; firewall: number; signal: number } | null;
  condition_monitor: number;
  matrix_monitor: number | null;
  /** When it acts by itself: dice in SR5, passes in SR4. null: it has no Pilot. */
  initiative: { score: number; dice: number } | null;
  /** SR5: a drone's console, by id. "": none. */
  console: string;
  /** SR5: for a drone on a console. null: that of the device in use counts. */
  noise_reduction: number | null;
  damage: number;
  slots: { name: string; used: number; total: number }[];
  weapons: {
    item_id: string;
    name: string;
    mount: string;
    damage: string;
    ap: string;
    mode: string;
    /** With its accessories and ammunition. */
    numbers: WeaponStats;
    pools: VehiclePool[];
  }[];
  pools: VehiclePool[];
  problems: Said[];
}

export interface MatrixDevice {
  item_id: string;
  name: string;
  active: boolean;
  attributes: { name: string; value: number }[];
  /** 0 in SR4. */
  device_rating: number;
  /** SR4: a pirated one has lost some of its rating since it was patched. */
  programs: { item_id: string; name: string; running: boolean; rating: number; pirated: boolean; lost: number }[];
  running: string[];
  program_limit: number;
  boxes: number;
  can_swap: boolean;
  /** null: the character can't. */
  overclocked: string | null;
}

export interface Matrix {
  devices: MatrixDevice[];
  initiative: { mode: string; score: number; dice: number }[];
  pools: { name: string; dice: number; limit_name: string; limit: number; defense: boolean }[];
  problems: Said[];
  /** What doesn't follow the rules, or doesn't count in full. */
  notes: Said[];
  /** SR5 only, as what follows. */
  noise_reduction: { source: string; value: number }[];
  consoles: {
    item_id: string;
    name: string;
    rating: number;
    sharing: number;
    noise_reduction: number;
    running: number;
    drones: number;
    most_drones: number;
  }[];
}

export interface DrugSheet {
  item_id: string;
  name: string;
  quantity: number;
  taken: boolean;
  facts: Said[];
  /** How many work now. */
  doses: number;
  /** What taking one, or another one, does now. `resist`: dice against it, 0 if nothing helps. */
  overdose: Overdose | null;
}

export interface Overdose { boxes: number; resist: number; with: string[] }

/** Something karma can raise by one level. */
export interface Raise {
  /** Empty for a knowledge skill still to be named. */
  name: string;
  /** What an exotic skill covers; empty for a new one. */
  subject: string;
  category: string;
  attribute: string;
  exotic: boolean;
  members: string[];
  from: number;
  most: number;
  karma: number;
  /** Why it can't be raised; `english` is empty if it can. */
  blocked: Said;
  /** Price of a specialization; null if it can't have another. */
  specialization: number | null;
  /** The skill group that raising or specializing it alone breaks for good; empty if none. */
  breaks: string;
  /** SR6: price of turning a specialization into an expertise; null if there is none to turn. */
  expertise: number | null;
  /** How long the next level takes in play, and a specialization and an expertise. */
  takes: Said;
  special_takes: Said;
  expert_takes: Said;
  suggestions: string[];
}

export interface Learning {
  attributes: Raise[];
  /** Active skills, learned or not. */
  skills: Raise[];
  groups: Raise[];
  knowledge: Raise[];
  /** By category. */
  new_knowledge: Raise[];
  martial_arts: MartialArtPrices;
  /** Karma for each point of a positive quality in play. */
  quality_karma: number;
  /** The same for the few that never cost double. */
  single_quality_karma: number;
  /** Karma for each point of a drawback bought off. */
  buy_off_karma: number;
  /** How long the rest takes. */
  times: { spell: Said; form: Said; initiation: Said; submersion: Said; quality: Said; knowledge: Said };
}

export interface MartialArtPrices {
  /** Each rating of an SR4 art; an SR5 art without a price of its own. */
  art: number;
  /** Each SR5 technique after an art's first. */
  technique: number;
  maneuver: number;
  /** Arts that a quality gives. */
  free: string[];
  /** SR6: how much less karma than each entry says. */
  less: number;
}

export interface MartialArts {
  /** Options are an art's techniques, or advantages in SR4. */
  arts: { item: OwnedItem; options: OwnedItem[] }[];
  maneuvers: OwnedItem[];
}

/** A power of critters as it is now. */
export interface CritterPower {
  /** Empty: it comes from a drug. */
  item_id: string;
  name: string;
  choice: string;
  /** 0: it has none. */
  rating: number;
  category: string;
  details: string;
  source: string;
  page: string;
  /** It goes only with what brought it. */
  granted: boolean;
}

export interface CritterPowers {
  powers: CritterPower[];
  /** The character can take more. */
  open: boolean;
  categories: string[];
  /** Power points used and in all, for SR4 free spirits. */
  points: [number, number] | null;
  /** SR5: for the Infected who live on Essence. All of it in hundredths. */
  feeding: {
    now: number;
    normal: number;
    most: number;
    /** Points of Magic out of reach. */
    shut: number;
    /** Karma for the next of them. null: there is none to be had. */
    reconnect: number | null;
    /** By code of the attribute. */
    boosts: [string, number][];
    most_boost: number; boost_cost: number; one_boost: boolean; reconnects: boolean; months: number;
    days: number;
  } | null;
}

/** What isn't counted against the limits on qualities. */
export interface Uncounted {
  /** Free ones, and the mutations of a changeling. */
  ids: string[];
  /** Build points off the positive and the negative ones. */
  points: [number, number];
}

/** What play did to a character that wears off. The maps are by item id. */
/** Marks between the character and something in the Matrix. */
export interface Marks {
  name: string;
  own: number;
  theirs: number;
}

/** How an SR5 character is in the Matrix now, and how its drones are set up. */
export interface Sr5MatrixState {
  noise: number;
  overwatch: number;
  marks: Marks[];
  /** The console of a drone: their ids. "": none. Not said: the first one. */
  slaved: Record<string, string>;
  /** The Sharing rating of consoles, by id. Not said: all of the Device Rating. */
  sharing: Record<string, number>;
}

export interface Condition {
  physical: number;
  stun: number;
  edge_spent: number;
  /** SR6: Edge above the attribute. */
  edge_gained?: number;
  /** SR6: Edge gained in this combat round. */
  edge_round?: number;
  /** SR6: Edge that anyone in the team can use until the round ends. */
  edge_bank?: number;
  matrix: Record<string, number>;
  vehicles: Record<string, number>;
  sr6_matrix: Sr6MatrixState;
  sr5_matrix: Sr5MatrixState;
  /** Spells kept up now, and complex forms before SR6. */
  sustained?: Sustained[];
  /** SR5: alchemical preparations that weren't set off yet. */
  preparations?: Preparation[];
  /** SR6: states that are on, with their step. */
  states?: Record<string, number>;
  /** SR6: boxes of damage, by the spirit's id. */
  spirits?: Record<string, number>;
  /** SR5 shapeshifters: it is in its animal form. */
  animal?: boolean;
}

/** Something that Edge can be spent on in SR6. */
export interface Sr6EdgeUse {
  id: string;
  name: string;
  group: string;
  source: string;
  page: string;
  cost: number;
  /** It takes a point of the attribute for good, and all Edge there is. */
  burn: boolean;
  when: "before" | "after" | "any";
  /** The action it goes with. "": any. */
  with: string;
  needs: string[];
  /** It can be paid for several times at once. */
  many: boolean;
  does: "stun" | "physical" | "initiative" | null;
  /** Boxes, or points of the score. */
  amount: number;
  summary: string;
}

/** How fast a character is one way, in metres per combat turn. */
export interface Movement {
  /** The shape it is for. Empty: the only one. */
  form: string;
  way: "Ground" | "Swim" | "Fly";
  walk: number;
  run: number;
  /** Metres more for each hit. */
  sprint: number;
}

export interface ComputedCharacter {
  animal?: AnimalForm | null;
  /** All of it as the animal. Read it with `inForm`. */
  as_animal?: ComputedCharacter | null;
  belongings: Belongings;
  validation_errors: ValidationError[];
  /** Bonuses in the game data that aren't applied yet. */
  unapplied: Said[];
  other_books?: OtherBook[];
  pools: Pools;
  magic: Magic;
  resonance: Resonance;
  arms: Arms;
  vehicles: VehicleSheet[];
  learning: Learning;
  people: People;
  matrix: Matrix;
  /** SR5 only. */
  actions: CombatAction[];
  /** Only for characters that are programs. */
  ai: Ai | null;
  drugs: DrugSheet[];
  movement: Movement[];
  critter: CritterPowers;
  effects: { kind: string; name: string }[];
  condition: Condition;
  /** SR4 only. */
  impact_armor: number | null;
  sr6: Sr6Sheet | null;
  base: {
    id: string;
    campaign_id: string;
    name: string;
    edition: Edition;
    metatype: string;
    racial_limits: RacialLimits | null;
    build: BuildSettings | null;
    purchases: Purchases;
    priority_selection: PrioritySelection | null;
    attributes: Attributes;
    skills: Skill[];
    skill_groups: SkillGroup[];
    knowledge_skills: KnowledgeSkill[];
    qualities: Quality[];
    augmentations: DraftAugmentation[];
    spells: DraftSpell[];
    adept_powers: DraftAdeptPower[];
    complex_forms: DraftComplexForm[];
    contacts: Contact[];
    weapons: DraftWeapon[];
    armor: DraftArmor[];
    gear: GearItem[];
    vehicles: DraftVehicle[];
    items: OwnedItem[];
    magic_tradition: MagicTradition | null;
    tradition_name: string | null;
    notes: string;
  };
  computed_attributes: Attributes;
  physical_condition_monitor: number;
  stun_condition_monitor: number;
  initiative: number;
  initiative_dice: number;
  total_karma_earned: number;
  total_karma_spent: number;
  nuyen: number;
  initiation_grade: number;
  submersion_grade: number;
  effective_armor: number;
}

export type AugmentationGrade = "Standard" | "Alpha" | "Beta" | "Delta" | "Used";

export type AugmentationType = "Cyberware" | "Bioware";

export interface DraftAugmentation {
  id: string;
  name: string;
  augmentation_type: AugmentationType;
  grade: AugmentationGrade;
  /** Before its grade. */
  essence_cost: number;
  /** Percent its grade makes of that. */
  grade_percent?: number | null;
  availability: string;
  cost: number;
  source: string;
  page: string;
  improvements: unknown[];
  /** Genetic work, which has no grade. */
  ungraded?: boolean;
}

export interface DraftWeapon {
  id: string;
  name: string;
  category: string;
  damage: string;
  ap: string;
  mode: string;
  recoil_comp: number;
  ammo: string;
  availability: string;
  cost: number;
  source: string;
  page: string;
}

export interface DraftArmor {
  id: string;
  name: string;
  armor_value: number;
  availability: string;
  cost: number;
  source: string;
  page: string;
}

export interface GearItem {
  id: string;
  name: string;
  category: string;
  rating: number | null;
  availability: string;
  cost: number;
  source: string;
  page: string;
}

export interface KnowledgeSkill {
  name: string;
  category: string;
  rating: number;
  specializations: Specialization[];
  /** Spoken from childhood: no rating and no cost. */
  native: boolean;
  /** SR5: how much of the rating was bought with karma. */
  karma?: number;
  /** SR5: how much of the rating came free. */
  free?: number;
  /** SR5: came with a life module. */
  granted?: boolean;
  /** SR6: id of the quality it came with. */
  brought_by?: string;
}

export interface DraftVehicle {
  id: string;
  name: string;
  handling: string;
  speed: number;
  acceleration: number;
  body: number;
  armor: number;
  pilot: number;
  sensor: number;
  availability: string;
  cost: number;
  source: string;
  page: string;
}

export interface DraftSpell {
  id: string;
  name: string;
  category: string;
  spell_type: string;
  range: string;
  damage: string;
  duration: string;
  drain: string;
  source: string;
  page: string;
  limited?: boolean;
  extended?: boolean;
  /** SR5: a preparation. */
  alchemical?: boolean;
  free?: boolean;
  data?: Record<string, unknown> | null;
  choice?: string;
}

export interface DraftAdeptPower {
  id: string;
  name: string;
  /** Power point cost in hundredths (25 = 0.25 PP) — matches Rust AdeptPower.cost: i32 */
  cost: number;
  levels: boolean;
  rating: number;
  source: string;
  page: string;
  /** Paid once, in hundredths, on top of each level. */
  extra_cost?: number;
  /** Its game data, which its bonuses are read from. */
  data?: Record<string, unknown> | null;
  choice?: string;
  /** Came with something else, and no level of it was bought. */
  granted?: boolean;
  /** Taken at the discount an adept's Way gives. */
  way?: boolean;
  /** SR4: taken with a geas, at a discount. */
  geas?: boolean;
}

export interface DraftComplexForm {
  id: string;
  name: string;
  target: string;
  duration: string;
  /** Fading value, e.g. "L-2" */
  fading: string;
  source: string;
  page: string;
  /** SR4 only; 0 in SR5. */
  rating: number;
  category: string;
  data?: Record<string, unknown> | null;
  choice?: string;
  /** SR5: learned with a grade of submersion. */
  free?: boolean;
  /** SR4. */
  options?: FormOption[];
}

export interface FormOption {
  name: string;
  /** 0: it has none. */
  rating: number;
  /** The highest rating it can have. */
  most: number;
  source: string;
  page: string;
}

export interface Contact {
  id: string;
  name: string;
  connection: number;
  loyalty: number;
  archetype: string;
  notes: string;
  /** SR4: `reach` added up. */
  group_rating: number;
  /** SR4: gives points back. */
  enemy: boolean;
  free: boolean;
  family: boolean;
  blackmail: boolean;
  group: boolean;
  pet: boolean;
  metatype: string;
  gender: string;
  age: string;
  /** How the two know each other. SR6: its types. */
  relation: string;
  payment: string;
  hobby: string;
  personal_life: string;
  location: string;
  group_name: string;
  file: string;
  /** Of Chummer, for its files. */
  colour?: string;
  reach: GroupReach;
  /** Id of the quality it comes with. */
  brought_by: string;
  /** SR6: how much of the connection a quality added. */
  raised?: number;
  /** Loyalty that can't change, or 0. */
  fixed_loyalty: number;
  favors: number;
}

/** What a group can call on. */
export interface GroupReach {
  members: number;
  area: number;
  resources: number;
  magic: number;
  matrix: number;
}

/** Karma and nuyen gained (positive) or spent (negative) on a day. */
export interface Entry {
  date: string;
  reason: string;
  karma: number;
  nuyen: number;
  refund: boolean;
  earned: boolean;
}

export type Standing = "StreetCred" | "Notoriety" | "PublicAwareness" | "Astral" | "Wild" | "Reputation" | "Heat";

export interface Week {
  year: number;
  week: number;
  notes: string;
}

export interface Score {
  what: Standing;
  faction: string;
  total: number;
  parts: { label: string; value: number }[];
  /** SR5: steps by which a faction's members like the character better, or worse. */
  attitude: number;
}

export interface People {
  scores: Score[];
  can_burn: boolean;
  career_karma: number;
  calendar: Week[];
  /** Karma for a point of Connection or Loyalty in play. null: it can't be bought. */
  contact_karma: number | null;
  /** SR5: nuyen the Man gives for a point of karma, and the people ask for one. */
  exchange: [number, number] | null;
  /** Nuyen that comes in every month, from a job or a trust fund. */
  income: number;
  habits: HabitSheet[];
  /** What was learned since the last run; null if none was written down. */
  downtime: { run: string; trained: { what: Said; takes: Said }[]; least: Said; notes: Said[] } | null;
  /** SR6: favours asked for this month and bought this week, by contact. */
  favors: Record<string, { used: number; bought: number }>;
  /** SR6: what one more point of Connection takes. It is also the karma, weeks and favours. */
  helping: Record<string, { connection: number; nuyen: number }>;
  /** SR6: what groups ask for every month. */
  dues: Record<string, { nuyen: number; days: number }>;
}

export interface Accounts {
  lines: {
    position: number;
    date: string;
    reason: Said;
    karma: number;
    nuyen: number;
    refund: boolean;
    karma_left: number;
    nuyen_left: number;
  }[];
  last: { position: number; what: Said; blocked: Said } | null;
}

export interface CharacterSummary {
  id: string;
  name: string;
  edition: Edition;
  metatype: string;
  metavariant: string | null;
  owner: CritterOwner | null;
  /** The players don't know of it, or of its owner. */
  gm_only: boolean;
  total_karma: number;
}

export type Edition = "SR4" | "SR5" | "SR6";
