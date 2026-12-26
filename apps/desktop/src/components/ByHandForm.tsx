import { useState } from "react";
import type { Edition, OwnedItem } from "../store/types";
import BonusEditor from "./BonusEditor";
import { button, field } from "./sr6/ui";

type ByHand = NonNullable<OwnedItem["by_hand"]>;
const NOTHING: ByHand = { name: "", notes: "", price: null, bonus: null };

/** A name, a note, a price and a bonus that only this one thing has. */
export default function ByHandForm({ edition, item, useful, busy, onSave }: {
  edition: Edition;
  item: OwnedItem;
  /** A bonus on it does something for the character. */
  useful: boolean;
  busy: boolean;
  onSave: (own: ByHand) => void;
}) {
  const [own, setOwn] = useState<ByHand>(item.by_hand ?? NOTHING);
  const set = (part: Partial<ByHand>) => setOwn({ ...own, ...part });
  const same = JSON.stringify(own) === JSON.stringify(item.by_hand ?? NOTHING);
  return (
    <details open={!!item.by_hand} className="space-y-2">
      <summary className="cursor-pointer">Written by hand</summary>
      <div className="grid grid-cols-[2fr_1fr] gap-2">
        <input className={field} aria-label={`Own name of ${item.name}`} placeholder={`Own name, instead of ${item.name}`} value={own.name} onChange={(e) => set({ name: e.target.value })} />
        {!item.included && (
          <input
            type="number"
            min={0}
            className={field}
            aria-label={`Own price of ${item.name}`}
            title="Instead of the one in the game data. The grade, the number and the parts are counted on top."
            placeholder="Own price in nuyen"
            value={own.price ?? ""}
            onChange={(e) => set({ price: e.target.value === "" ? null : Math.max(0, Math.min(1e9, Math.round(Number(e.target.value)))) })}
          />
        )}
        <textarea className={`${field} col-span-2`} rows={2} aria-label={`Notes on ${item.name}`} placeholder="Notes" value={own.notes} onChange={(e) => set({ notes: e.target.value })} />
      </div>
      {useful && (
        <>
          <p>What you add here counts on top of what it does already, while it is used.</p>
          <BonusEditor edition={edition} kind={item.kind} value={own.bonus} onChange={(bonus) => set({ bonus })} />
        </>
      )}
      <button className={button} disabled={busy || same} onClick={() => onSave(own)}>Keep what is written</button>
    </details>
  );
}
