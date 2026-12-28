import { useState } from "react";
import { copies, NEW_FIGHTER } from "../../fight";
import type { Edition, Fighter } from "../../store/types";
import { button, field } from "../sr6/ui";
import { t } from "../../lang";
import { Check } from "../magic/parts";
import { Count, small } from "./parts";

/** Someone the game master makes up, or whose numbers stand on a copy that can only be read. */
export default function NewOpponent({ edition, there, first, onAdd, onCancel }: {
  edition: Edition;
  there: Fighter[];
  /** What is known already. */
  first?: Partial<Fighter>;
  onAdd: (fighters: Fighter[]) => void;
  onCancel?: () => void;
}) {
  const blank = { ...NEW_FIGHTER, stun_boxes: edition === "SR6" ? 0 : 10, ...first };
  const [one, setOne] = useState<Fighter>(blank);
  const [count, setCount] = useState(1);
  const set = (part: Partial<Fighter>) => setOne({ ...one, ...part });
  const add = () => {
    onAdd(copies({ ...one, name: one.name.trim() }, count, there, () => crypto.randomUUID()));
    setOne({ ...one, name: "" });
    setCount(1);
  };
  return (
    <div className="space-y-3">
      <div className="flex flex-wrap items-end gap-3">
        <label className={`${small} flex flex-col gap-1 flex-1 min-w-40`}>
          {t("Name")}
          <input value={one.name} onChange={(e) => set({ name: e.target.value })} placeholder={t("Name of the opponent")} className={`${field} w-full`} />
        </label>
        {!one.hub && <Count label={t("How many")} value={count} least={1} most={20} onChange={setCount} />}
        <Count label={t("Initiative")} value={one.initiative} onChange={(initiative) => set({ initiative })} />
        <Count label={edition === "SR4" ? t("Initiative Passes") : t("Initiative Dice")} value={one.dice} least={1} most={edition === "SR4" ? 4 : 5} onChange={(dice) => set({ dice })} />
        <Count label={t("Physical boxes")} value={one.physical_boxes} least={1} onChange={(physical_boxes) => set({ physical_boxes })} />
        <Count label={t("Stun boxes, 0 for none")} value={one.stun_boxes} onChange={(stun_boxes) => set({ stun_boxes })} />
      </div>
      <div className="flex flex-wrap items-end gap-3">
        <Count label={t("Edge")} value={one.edge} onChange={(edge) => set({ edge })} />
        <Count label={t("Reaction")} value={one.reaction} onChange={(reaction) => set({ reaction })} />
        <Count label={t("Intuition")} value={one.intuition} onChange={(intuition) => set({ intuition })} />
        <label className={`${small} flex flex-col gap-1 flex-1 min-w-60`}>
          {t("Notes")}
          <input value={one.notes} onChange={(e) => set({ notes: e.target.value })} placeholder={t("Weapons, dice, what it wants")} className={`${field} w-full`} />
        </label>
        <Check checked={one.against} onChange={(against) => set({ against })}>{t("On the other side")}</Check>
        <button className={button} disabled={!one.name.trim()} onClick={add}>{t("Add to the fight")}</button>
        {onCancel && <button className={button} onClick={onCancel}>{t("Cancel")}</button>}
      </div>
      <p className={small}>{t("Edge, Reaction and Intuition only break a tie.")}</p>
    </div>
  );
}
