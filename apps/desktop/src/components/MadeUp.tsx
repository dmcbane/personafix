import { useState } from "react";
import type { Edition, OwnedItem } from "../store/types";
import BonusEditor, { MADE_UP } from "./BonusEditor";
import { Says } from "./editor/BonusList";
import { useItemOwner } from "./itemOwner";
import { button, field, RemoveButton } from "./sr6/ui";
import { t } from "../lang";

/** Adds to whatever the rest comes to. */
const ON_TOP = { "@unique": "custom" };

const bonusOf = (edition: Edition, item: OwnedItem) => (edition === "SR6" ? item.data.effects : item.data.bonus);

function made(edition: Edition, id: string, name: string, bonus: unknown): OwnedItem {
  const data = edition === "SR6" ? { name, effects: bonus } : { name, bonus: { ...ON_TOP, ...(bonus as object) } };
  return {
    id, name, data, kind: MADE_UP, catalog_id: "", rating: 0, grade: null, quantity: 1, choice: "", included: false,
    equipped: true, wireless: false, bonded: false, loaded: "", active: false, stored: "", array: [], overclocked: "",
    prototype: null, discounted: false, children: [],
  };
}

/** Bonuses that the player gives the character by hand, for whatever the rules leave to the table. */
export default function MadeUp() {
  const { character, busy, add, update, remove, replace } = useItemOwner();
  const { edition } = character;
  /** Its id, or "" for a new one. null: none is open. */
  const [open, setOpen] = useState<string | null>(null);
  const [name, setName] = useState("");
  const [bonus, setBonus] = useState<unknown>(null);
  const all = character.items.filter((i) => i.kind === MADE_UP);
  const start = (item?: OwnedItem) => {
    setOpen(item?.id ?? "");
    setName(item?.name ?? "");
    setBonus(item ? bonusOf(edition, item) : null);
  };
  const save = () => {
    const old = all.find((i) => i.id === open);
    const item = made(edition, old?.id ?? crypto.randomUUID(), name.trim(), bonus);
    if (old) replace({ ...item, equipped: old.equipped }, 0);
    else add(item, null, 0, []);
    setOpen(null);
  };
  return (
    <section className="mt-6 space-y-2 text-sm">
      <h3 className="text-cyber-heading font-semibold">{t("Bonuses by hand")}</h3>
      <p className="text-xs text-cyber-text-dim">{t("For whatever your table agrees on. They cost nothing and count on top of everything else.")}</p>
      {all.map((item) => (
        <div key={item.id} className="bg-cyber-card border border-cyber-border rounded px-3 py-1.5">
          <div className="flex items-center gap-3">
            <span className="flex-1">{item.name}</span>
            <label className="flex items-center gap-1 text-xs text-cyber-text-dim">
              <input type="checkbox" aria-label={t("Counts: {name}", { name: item.name })} checked={item.equipped} disabled={busy} onChange={(e) => update(item, { equipped: e.target.checked }, 0)} />
              {t("Counts")}
            </label>
            <button className={button} disabled={busy} aria-label={t("Edit {name}", { name: item.name })} onClick={() => start(item)}>{t("Edit")}</button>
            <RemoveButton name={item.name} onClick={() => remove(item)} />
          </div>
          <Says edition={edition} kind={MADE_UP} data={item.data} />
        </div>
      ))}
      {open === null ? (
        <button className={button} onClick={() => start()}>{t("New bonus by hand")}</button>
      ) : (
        <div className="border border-cyber-border rounded p-3 space-y-2">
          <input className={`${field} w-full`} aria-label={t("What the bonus is from")} placeholder={t("What it is from, such as a blessing")} value={name} onChange={(e) => setName(e.target.value)} />
          <BonusEditor key={open} edition={edition} kind={MADE_UP} value={bonus} onChange={setBonus} />
          <div className="flex gap-2">
            <button className={button} disabled={busy || !name.trim() || !bonus} onClick={save}>{t("Keep the bonus")}</button>
            <button className={button} onClick={() => setOpen(null)}>{t("Cancel")}</button>
          </div>
        </div>
      )}
    </section>
  );
}
