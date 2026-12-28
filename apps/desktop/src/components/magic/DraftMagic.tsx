import { useMemo } from "react";
import { useCharacterStore } from "../../store/characterStore";
import Awakened from "./Awakened";
import { isGranted, MagicOwnerContext, type MagicOwner } from "./owner";

/** The magic or resonance of the character being built. */
export default function DraftMagic() {
  const character = useCharacterStore((s) => s.draft);
  const magic = useCharacterStore((s) => s.magic);
  const resonance = useCharacterStore((s) => s.resonance);
  const sr6 = useCharacterStore((s) => s.sr6Magic);
  const store = useCharacterStore.getState;
  const owner = useMemo<MagicOwner | null>(() => {
    if (!character || !magic || !resonance) return null;
    const { addSpell, removeSpell, setForm, removeComplexForm, setPower, removeAdeptPower, setPurchases, addItem, updateItem, removeItem, moveItem } = store();
    const path = character.magic_tradition === "Technomancer" ? "submersions" : "initiations";
    const grades = character.purchases[path] ?? [];
    return {
      character,
      magic,
      sr6,
      resonance,
      karma: null,
      nuyen: null,
      busy: false,
      addSpell: (spell) => addSpell(spell),
      removeSpell,
      setForm: (form) => setForm(form),
      removeForm: removeComplexForm,
      setPower,
      removePower: (power) => removeAdeptPower(power.id),
      setPowerPoints: (power_points) => setPurchases({ power_points }),
      setGroupMember: (group_member) => setPurchases({ group_member }),
      addItem: (item, _, holderId) => addItem(item, holderId ?? null),
      changeItem: (item, change) => updateItem(item.id, change),
      removeItem: (item) => removeItem(item.id),
      moveItem: (item, holderId) => moveItem(item.id, holderId),
      initiate: (step, lesson) => {
        setPurchases({ [path]: [...grades, step] });
        if (lesson) addItem(lesson, null);
      },
      bindAlly: null,
      loseAlly: () => {},
      undoGrade: () => {
        setPurchases({ [path]: grades.slice(0, -1) });
        // What was learned with it goes too.
        const lessons = character.items.filter((i) => i.rating === grades.length && /^(metamagic|powers|echoes)\//.test(i.kind));
        lessons.forEach((i) => removeItem(i.id));
        // So does what came with an art.
        const arts = lessons.filter((i) => i.kind === "metamagic/arts").map((i) => i.name);
        character.spells
          .filter((s) => s.free && !isGranted(s.id) && arts.some((art) => JSON.stringify(s.data?.required ?? "").includes(JSON.stringify(art))))
          .forEach((s) => removeSpell(s.id));
        const form = character.complex_forms.filter((f) => f.free).slice(-1)[0];
        if (form && lessons.length === 0) removeComplexForm(form.id);
      },
    };
  }, [character, magic, sr6, resonance, store]);
  if (!owner) return null;
  return (
    <MagicOwnerContext.Provider value={owner}>
      <Awakened />
    </MagicOwnerContext.Provider>
  );
}
