import { useMemo } from "react";
import { useCharacterStore } from "../../store/characterStore";
import Awakened from "./Awakened";
import { MagicOwnerContext, type MagicOwner } from "./owner";

/** The magic of the character being built. */
export default function DraftMagic() {
  const character = useCharacterStore((s) => s.draft);
  const magic = useCharacterStore((s) => s.magic);
  const store = useCharacterStore.getState;
  const owner = useMemo<MagicOwner | null>(() => {
    if (!character || !magic) return null;
    const { addSpell, removeSpell, setPower, removeAdeptPower, setPurchases, addItem, updateItem, removeItem } = store();
    const grades = character.purchases.initiations ?? [];
    return {
      character,
      magic,
      karma: null,
      nuyen: null,
      busy: false,
      addSpell: (spell) => addSpell(spell),
      removeSpell,
      setPower,
      removePower: (power) => removeAdeptPower(power.id),
      setPowerPoints: (power_points) => setPurchases({ power_points }),
      addItem: (item, _, holderId) => addItem(item, holderId ?? null),
      changeItem: (item, change) => updateItem(item.id, change),
      removeItem: (item) => removeItem(item.id),
      initiate: (step, lesson) => {
        setPurchases({ initiations: [...grades, step] });
        if (lesson) addItem(lesson, null);
      },
      undoGrade: () => {
        setPurchases({ initiations: grades.slice(0, -1) });
        // What was learned with it goes too.
        const lessons = character.items.filter((i) => i.rating === grades.length && /^metamagic\/|^powers\//.test(i.kind));
        lessons.forEach((i) => removeItem(i.id));
      },
    };
  }, [character, magic, store]);
  if (!owner) return null;
  return (
    <MagicOwnerContext.Provider value={owner}>
      <Awakened />
    </MagicOwnerContext.Provider>
  );
}
