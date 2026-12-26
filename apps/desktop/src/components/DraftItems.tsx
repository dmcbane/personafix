import { useMemo, type ReactNode } from "react";
import { useCharacterStore } from "../store/characterStore";
import { ItemOwnerContext, type ItemOwner } from "./itemOwner";
import { monthsPaid } from "./people/contact";

/** Item panels inside change the draft. */
export default function DraftItems({ children }: { children: ReactNode }) {
  const character = useCharacterStore((s) => s.draft);
  const costs = useCharacterStore((s) => s.itemCosts);
  const unapplied = useCharacterStore((s) => s.unapplied);
  const addItem = useCharacterStore((s) => s.addItem);
  const moveItem = useCharacterStore((s) => s.moveItem);
  const updateItem = useCharacterStore((s) => s.updateItem);
  const removeItem = useCharacterStore((s) => s.removeItem);
  const owner = useMemo<ItemOwner | null>(
    () =>
      character && {
        character,
        costs,
        unapplied,
        nuyen: null,
        busy: false,
        add: (item, holderId, _cost, also) => [item, ...also].forEach((i) => addItem(i, holderId)),
        move: (item, holderId) => moveItem(item.id, holderId),
        update: (item, change) => updateItem(item.id, change),
        remove: (item) => removeItem(item.id),
        replace: (item) => updateItem(item.id, item),
        pay: (item, months) => updateItem(item.id, monthsPaid(character.edition, item, months)),
      },
    [character, costs, unapplied, addItem, moveItem, updateItem, removeItem],
  );
  if (!owner) return null;
  return <ItemOwnerContext.Provider value={owner}>{children}</ItemOwnerContext.Provider>;
}
