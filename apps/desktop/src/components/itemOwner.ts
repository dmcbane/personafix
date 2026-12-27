import type { Said } from "../lang";
import { createContext, useContext } from "react";
import type { CharacterDraft, ComputedCharacter, OwnedItem } from "../store/types";

/** Whose items are shown, and what happens when they change: a draft, or a character in play. */
export interface ItemOwner {
  character: CharacterDraft;
  costs: Record<string, number>;
  unapplied: Said[];
  /** Nuyen to pay with; null if spending is tracked elsewhere, as for a draft. */
  nuyen: number | null;
  /** Who buys, in play: with contacts, dice and heat. */
  saved?: ComputedCharacter;
  /** While a change is being saved. */
  busy: boolean;
  /** `cost` is what it adds by the rules. */
  add: (item: OwnedItem, holderId: string | null, cost: number, also: OwnedItem[]) => void;
  update: (
    item: OwnedItem,
    change: Partial<Pick<OwnedItem, "equipped" | "wireless" | "active" | "rating" | "grade" | "stored" | "choice" | "by_hand">>,
    cost: number,
  ) => void;
  /** Sets what armor has lost; undefined where it can't be damaged. */
  wearOut?: (item: OwnedItem, damage: [number, number]) => void;
  /** Puts it in another item, or on its own. */
  move: (item: OwnedItem, holderId: string | null) => void;
  remove: (item: OwnedItem) => void;
  /** Takes the place of the item with its id; `more` is what that adds to the price. */
  replace: (item: OwnedItem, more: number) => void;
  /** Sets the months a lifestyle is paid for. */
  pay: (item: OwnedItem, months: number, cost: number) => void;
}

export const ItemOwnerContext = createContext<ItemOwner | null>(null);

export function useItemOwner(): ItemOwner {
  const owner = useContext(ItemOwnerContext);
  if (!owner) throw new Error("no ItemOwnerContext around this component");
  return owner;
}
