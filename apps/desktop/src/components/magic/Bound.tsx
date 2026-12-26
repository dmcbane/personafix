import { useState } from "react";
import { FETTER, newItem, SPIRIT, SPRITE, useMagicOwner } from "./owner";
import { Block, Button, canPay, Check, FIELD, forKarma, Line, Remove, Stepper, Value } from "./parts";

/** Foci are bought with the gear; here they are bonded. */
export function Foci() {
  const { magic, karma, busy, changeItem, moveItem } = useMagicOwner();
  const loose = magic.foci.filter((f) => !f.bonded);
  const [first, setFirst] = useState("");
  const [second, setSecond] = useState("");
  const pick = (label: string, value: string, set: (id: string) => void, foci: typeof loose) => (
    <select aria-label={label} value={value} onChange={(e) => set(e.target.value)} className={FIELD}>
      <option value="">Choose a focus…</option>
      {foci.map((f) => <option key={f.item_id} value={f.item_id}>{f.name}, Force {f.force}</option>)}
    </select>
  );
  const others = loose.filter((f) => !f.stacked?.length && f.item_id !== first);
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
          {!f.bonded && !!f.stacked?.length && (
            <Button
              label={`Take ${f.name} apart`}
              disabled={busy}
              onClick={() => moveItem({ id: f.stacked![f.stacked!.length - 1], name: "the last focus of the stack" }, null)}
            >
              Take one off
            </Button>
          )}
        </Line>
      ))}
      {loose.length > 1 && (
        <div className="flex flex-wrap items-center gap-2 mt-3 text-xs text-cyber-text-dim">
          Stack
          {pick("First focus", first, setFirst, loose)}
          with
          {pick("Second focus", second, setSecond, others)}
          <Button
            label="Stack foci"
            disabled={busy || !loose.some((f) => f.item_id === first) || !others.some((f) => f.item_id === second)}
            onClick={() => {
              moveItem({ id: second, name: others.find((f) => f.item_id === second)!.name }, first);
              setSecond("");
            }}
          >
            Stack
          </Button>
        </div>
      )}
    </Block>
  );
}

/** What differs between spirits and sprites. `fettering` is karma for each point of strength. */
const SPIRITS = { kind: SPIRIT, title: "Spirits", one: "spirit", strength: "Force", owed: "services", tied: "Bound", fettering: 3, from: "tradition" };
const SPRITES = { kind: SPRITE, title: "Sprites", one: "sprite", strength: "Level", owed: "tasks", tied: "Registered", fettering: 1, from: "stream" };

export function Spirits({ sprites = false }: { sprites?: boolean }) {
  const words = sprites ? SPRITES : SPIRITS;
  const { character, magic, resonance, karma, busy, addItem, changeItem, removeItem } = useMagicOwner();
  const [type, setType] = useState("");
  const [force, setForce] = useState(1);
  const [services, setServices] = useState(1);
  const [bound, setBound] = useState(true);
  const mine = character.items.filter((i) => i.kind === words.kind);
  const kinds = sprites ? resonance.sprites : magic.spirits.map((s) => s.name);
  // In play a sprite can be compiled at up to twice Resonance.
  const strongest = sprites ? (karma === null ? 1 : 2) * (character.attributes.resonance ?? 0) : 2 * magic.magician;
  const canFetter = sprites ? resonance.can_fetter : character.edition === "SR5";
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
    addItem(newItem({ kind: words.kind, name: type, rating: force, quantity: services, bonded: bound }), 0);
    setType("");
  };
  return (
    <Block title={words.title}>
      <div className="flex flex-wrap items-center gap-3 mb-3">
        <select aria-label={`Kind of ${words.one}`} value={type} onChange={(e) => setType(e.target.value)} className={FIELD}>
          <option value="">Choose a {words.one}…</option>
          {kinds.map((name) => <option key={name}>{name}</option>)}
        </select>
        {number(force, setForce, words.strength, Math.max(1, strongest))}
        {number(services, setServices, sprites ? "Tasks" : "Services", 99)}
        <Check checked={bound} onChange={setBound}>{words.tied}</Check>
        <Button label={`Add ${words.one}`} onClick={add} disabled={busy || !type}>Add</Button>
      </div>
      {kinds.length === 0 && <p className="text-xs text-cyber-text-dim">The {words.from} decides which {words.one}s come.</p>}
      {mine.map((s) => {
        const fetter = s.children.find((c) => c.kind === FETTER);
        const cost = words.fettering * s.rating;
        const toggle = (on: boolean) => {
          if (on) addItem(newItem({ kind: FETTER, name: "Fettered" }), cost, s.id);
          else if (fetter) removeItem(fetter);
        };
        return (
          <Line key={s.id} name={s.choice ? `${s.name}, ${s.choice}` : s.name} details={`${words.strength} ${s.rating}`}>
            <span className="text-xs text-cyber-text-dim">{words.owed}</span>
            <Stepper
              name={`${words.owed} of ${s.name}`}
              value={s.quantity}
              min={0}
              max={99}
              disabled={busy}
              onChange={(quantity) => changeItem(s, { quantity }, 0)}
            />
            <Check checked={s.bonded} disabled={busy} onChange={(bonded) => changeItem(s, { bonded }, 0)}>{words.tied}</Check>
            {(canFetter || fetter) && (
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
