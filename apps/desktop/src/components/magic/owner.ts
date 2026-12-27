import { createContext, useContext } from "react";
import { said, type Said } from "../../lang";
import { useAnswer } from "./parts";
import type { Ally, CharacterDraft, DraftAdeptPower, DraftComplexForm, DraftSpell, GradeStep, Magic, OwnedItem, Resonance, Sr6Magic } from "../../store/types";

/** Kinds of what the Awakened and technomancers have, in the game data. */
export const TRADITION = "traditions/traditions";
export const MENTOR = "mentors/mentors";
export const METAMAGIC = "metamagic/metamagics";
/** SR6: spells put into things. */
export const PREPARATION = "magic/preparations";
export const SPIRIT = "traditions/spirits";
/** Called with a ritual of its own, for karma. */
export const ALLY = "Ally Spirit";
export const FETTER = "traditions/fettering";
export const STREAM = "streams/traditions";
export const PARAGON = "paragons/mentors";
export const SPRITE = "streams/spirits";
export const ECHO = "echoes/echoes";
/** Complex forms of SR5 and SR4. */
export const FORM = ["complexforms/complexforms", "programs/programs"];

/** Whose magic is shown, and what happens when it changes: a draft, or a character in play. */
export interface MagicOwner {
  character: CharacterDraft;
  magic: Magic;
  /** null for the other editions, and without magic. */
  sr6: Sr6Magic | null;
  resonance: Resonance;
  /** Karma to spend; null for a draft, whose karma is counted elsewhere. */
  karma: number | null;
  /** Nuyen to spend; null for a draft. */
  nuyen: number | null;
  /** While a change is being saved. */
  busy: boolean;
  /** Each says what it costs in play. */
  addSpell: (spell: DraftSpell, karma: number) => void;
  /** null: what is learned stays. */
  removeSpell: ((id: string) => void) | null;
  /** Learns a complex form, or changes one. */
  setForm: (form: DraftComplexForm, karma: number) => void;
  removeForm: ((id: string) => void) | null;
  setPower: (power: DraftAdeptPower) => void;
  removePower: (power: DraftAdeptPower) => void;
  /** For a mystic adept; null: as many as the powers need. */
  setPowerPoints: (points: number | null, karma: number) => void;
  /** Joins or leaves a magical group, or a network. */
  setGroupMember: (member: boolean, karma: number) => void;
  addItem: (item: OwnedItem, karma: number, holderId?: string) => void;
  changeItem: (item: Pick<OwnedItem, "id" | "name">, change: Partial<Pick<OwnedItem, "quantity" | "bonded" | "active">>, karma: number) => void;
  removeItem: (item: OwnedItem) => void;
  /** Into another thing, or out of it. */
  moveItem: (item: Pick<OwnedItem, "id" | "name">, holderId: string | null) => void;
  /** Another grade, of submersion for a technomancer, and what is learned with it. */
  initiate: (step: GradeStep, lesson: OwnedItem | null, karma: number, lessonKarma: number) => void;
  /** Calls an ally spirit or changes one; null for a draft. */
  bindAlly: ((ally: Ally, karma: number) => void) | null;
  loseAlly: (ally: Ally) => void;
  /** null: a grade can't be undone. */
  undoGrade: (() => void) | null;
}

/** Nuyen for a grade taken with schooling. */
export const SCHOOLING = 10_000;

export const MagicOwnerContext = createContext<MagicOwner | null>(null);

export function useMagicOwner(): MagicOwner {
  const owner = useContext(MagicOwnerContext);
  if (!owner) throw new Error("no MagicOwnerContext around this component");
  return owner;
}

/** Came with something else, so it goes only with that. */
export const isGranted = (id: string) => id.startsWith("granted:");

export const newItem = (item: Pick<OwnedItem, "kind" | "name"> & Partial<OwnedItem>): OwnedItem => ({
  id: crypto.randomUUID(),
  catalog_id: "",
  rating: 0,
  grade: null,
  quantity: 1,
  choice: "",
  included: false,
  equipped: true,
  wireless: false,
  bonded: false,
  active: false, stored: "", array: [], overclocked: "", loaded: "",
  prototype: null,
  discounted: false,
  data: {},
  children: [],
  ...item,
});

/** Why things of a kind can't be learned now, by name. `character`: if not as it is. */
export function useBlocked(kind: string, character?: CharacterDraft) {
  const owner = useMagicOwner();
  const draft = character ?? owner.character;
  const { answer, error } = useAnswer<{ name: string; reasons: Said[] }[]>("check_entries", { draft, kind, career: owner.karma !== null });
  const all = new Map((answer ?? []).map((b) => [b.name, b.reasons.map(said).join("; ")]));
  return { why: (name: string) => all.get(name) ?? "", error };
}
