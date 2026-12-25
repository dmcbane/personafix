import { useState } from "react";
import { FETTER, newItem, SPIRIT, useMagicOwner } from "./owner";
import { Block, Button, canPay, Check, FIELD, forKarma, Line, Remove, Stepper, Value } from "./parts";

/** Foci are bought with the gear; here they are bonded. */
export function Foci() {
  const { magic, karma, busy, changeItem } = useMagicOwner();
  const bonded = magic.foci.filter((f) => f.bonded);
  if (magic.foci.length === 0) {
    return (
      <Block title="Foci">
        <p className="text-xs text-cyber-text-dim">None yet. Buy them with the gear, then bond them here.</p>
      </Block>
    );
  }
  return (
    <Block title="Foci" note={`${bonded.length} bonded, Force ${bonded.reduce((sum, f) => sum + f.force, 0)} together`}>
      {magic.foci.map((f) => (
        <Line key={f.item_id} name={f.name} details={`Force ${f.force}`}>
          <Value>{f.karma} karma</Value>
          <Button
            label={`${f.bonded ? "Unbond" : "Bond"} ${f.name}`}
            disabled={busy || (!f.bonded && !canPay(karma, f.karma))}
            onClick={() => changeItem({ id: f.item_id, name: f.name }, { bonded: !f.bonded }, f.bonded ? 0 : f.karma)}
          >
            {f.bonded ? "Unbond" : "Bond"}
          </Button>
        </Line>
      ))}
    </Block>
  );
}

/** Karma to fetter a spirit, for each point of its Force. */
const FETTERING = 3;

export function Spirits() {
  const { character, magic, karma, busy, addItem, changeItem, removeItem } = useMagicOwner();
  const [type, setType] = useState("");
  const [force, setForce] = useState(1);
  const [services, setServices] = useState(1);
  const [bound, setBound] = useState(true);
  const mine = character.items.filter((i) => i.kind === SPIRIT);
  const number = (value: number, set: (n: number) => void, label: string, max: number) => (
    <label className="flex items-center gap-2 text-xs text-cyber-text-dim">
      {label}
      <input
        type="number"
        min={1}
        max={max}
        value={value}
        onChange={(e) => set(Math.min(max, Math.max(1, Math.round(Number(e.target.value)))))}
        className={`${FIELD} w-16`}
      />
    </label>
  );
  const add = () => {
    addItem(newItem({ kind: SPIRIT, name: type, rating: force, quantity: services, bonded: bound }), 0);
    setType("");
  };
  return (
    <Block title="Spirits">
      <div className="flex flex-wrap items-center gap-3 mb-3">
        <select aria-label="Kind of spirit" value={type} onChange={(e) => setType(e.target.value)} className={FIELD}>
          <option value="">Choose a spirit…</option>
          {magic.spirits.map((s) => <option key={s.name}>{s.name}</option>)}
        </select>
        {number(force, setForce, "Force", Math.max(1, 2 * magic.magician))}
        {number(services, setServices, "Services", 99)}
        <Check checked={bound} onChange={setBound}>Bound</Check>
        <Button label="Add spirit" onClick={add} disabled={busy || !type}>Add</Button>
      </div>
      {magic.spirits.length === 0 && <p className="text-xs text-cyber-text-dim">The tradition decides which spirits come.</p>}
      {mine.map((s) => {
        const fetter = s.children.find((c) => c.kind === FETTER);
        const cost = FETTERING * s.rating;
        const toggle = (on: boolean) => {
          if (on) addItem(newItem({ kind: FETTER, name: "Fettered" }), cost, s.id);
          else if (fetter) removeItem(fetter);
        };
        return (
          <Line key={s.id} name={s.choice ? `${s.name}, ${s.choice}` : s.name} details={`Force ${s.rating}`}>
            <span className="text-xs text-cyber-text-dim">services</span>
            <Stepper
              name={`services of ${s.name}`}
              value={s.quantity}
              min={0}
              max={99}
              disabled={busy}
              onChange={(quantity) => changeItem(s, { quantity }, 0)}
            />
            <Check checked={s.bonded} disabled={busy} onChange={(bonded) => changeItem(s, { bonded }, 0)}>Bound</Check>
            {character.edition === "SR5" && (
              <Check checked={!!fetter} disabled={busy || (!fetter && !canPay(karma, cost))} onChange={toggle}>
                Fettered{fetter ? "" : forKarma(karma, cost)}
              </Check>
            )}
            <Remove name={s.name} disabled={busy} onClick={() => removeItem(s)} />
          </Line>
        );
      })}
    </Block>
  );
}
