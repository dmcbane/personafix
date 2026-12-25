import { createContext, useContext } from "react";
import type { CharacterDraft, DraftAdeptPower, DraftSpell, GradeStep, Magic, OwnedItem } from "../../store/types";

/** Kinds of what the Awakened have, in the game data. */
export const TRADITION = "traditions/traditions";
export const MENTOR = "mentors/mentors";
export const SPIRIT = "traditions/spirits";
export const FETTER = "traditions/fettering";

/** Whose magic is shown, and what happens when it changes: a draft, or a character in play. */
export interface MagicOwner {
  character: CharacterDraft;
  magic: Magic;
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
  setPower: (power: DraftAdeptPower) => void;
  removePower: (power: DraftAdeptPower) => void;
  /** For a mystic adept; null: as many as the powers need. */
  setPowerPoints: (points: number | null) => void;
  addItem: (item: OwnedItem, karma: number, holderId?: string) => void;
  changeItem: (item: Pick<OwnedItem, "id" | "name">, change: Partial<Pick<OwnedItem, "quantity" | "bonded">>, karma: number) => void;
  removeItem: (item: OwnedItem) => void;
  /** Another grade, and what is learned with it. */
  initiate: (step: GradeStep, lesson: OwnedItem | null, karma: number) => void;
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
  loaded: "",
  prototype: null,
  discounted: false,
  data: {},
  children: [],
  ...item,
});
