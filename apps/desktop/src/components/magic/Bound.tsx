import { useState } from "react";
import { ALLY, FETTER, newItem, SPIRIT, SPRITE, useMagicOwner } from "./owner";
import { Block, Button, canPay, Check, FIELD, forKarma, Line, Remove, Stepper, Value } from "./parts";
import { k, name as named, rich, sorted, t } from "../../lang";

/** Those stacked have the names of all. */
export const focusName = (english: string) => english.split(" + ").map((one) => named(["gear/gears", ""], one)).join(" + ");

/** Foci are bought with the gear; here they are bonded. */
export function Foci() {
  const { magic, karma, busy, changeItem, moveItem } = useMagicOwner();
  const loose = magic.foci.filter((f) => !f.bonded);
  const [first, setFirst] = useState("");
  const [second, setSecond] = useState("");
  const pick = (label: string, value: string, set: (id: string) => void, foci: typeof loose) => (
    <select aria-label={label} value={value} onChange={(e) => set(e.target.value)} className={FIELD}>
      <option value="">{t("Choose a focus…")}</option>
      {foci.map((f) => <option key={f.item_id} value={f.item_id}>{t("{name}, Force {force}", { name: focusName(f.name), force: f.force })}</option>)}
    </select>
  );
  const others = loose.filter((f) => !f.stacked?.length && f.item_id !== first);
  const bonded = magic.foci.filter((f) => f.bonded);
  if (magic.foci.length === 0) {
    return (
      <Block title={t("Foci")}>
        <p className="text-xs text-cyber-text-dim">{t("None yet. Buy them with the gear, then bond them here.")}</p>
      </Block>
    );
  }
  return (
    <Block title={t("Foci")} note={t("{n} bonded, Force {force} together", { n: bonded.length, force: bonded.reduce((sum, f) => sum + f.force, 0) })}>
      {magic.foci.map((f) => (
        <Line key={f.item_id} about={{ kinds: "gear/gears", name: f.name }} name={focusName(f.name)} details={t("Force {n}", { n: f.force })}>
          <Value>{t("{n} karma", { n: f.karma })}</Value>
          <Button
            label={f.bonded ? t("Unbond {name}", { name: focusName(f.name) }) : t("Bond {name}", { name: focusName(f.name) })}
            disabled={busy || (!f.bonded && !canPay(karma, f.karma))}
            onClick={() => changeItem({ id: f.item_id, name: f.name }, { bonded: !f.bonded }, f.bonded ? 0 : f.karma)}
          >
            {f.bonded ? t("Unbond") : t("Bond")}
          </Button>
          {!f.bonded && !!f.stacked?.length && (
            <Button
              label={t("Take {name} apart", { name: focusName(f.name) })}
              disabled={busy}
              onClick={() => moveItem({ id: f.stacked![f.stacked!.length - 1], name: "the last focus of the stack" }, null)}
            >
              {t("Take one off")}
            </Button>
          )}
        </Line>
      ))}
      {loose.length > 1 && (
        <div className="flex flex-wrap items-center gap-2 mt-3 text-xs text-cyber-text-dim">
          {rich("Stack {first} with {second}", {
            first: pick(t("First focus"), first, setFirst, loose),
            second: pick(t("Second focus"), second, setSecond, others),
          })}
          <Button
            label={t("Stack foci")}
            disabled={busy || !loose.some((f) => f.item_id === first) || !others.some((f) => f.item_id === second)}
            onClick={() => {
              moveItem({ id: second, name: others.find((f) => f.item_id === second)!.name }, first);
              setSecond("");
            }}
          >
            {t("Stack")}
          </Button>
        </div>
      )}
    </Block>
  );
}

/** What differs between spirits and sprites. `fettering` is karma for each point of strength. */
const SPIRITS = {
  kind: SPIRIT,
  title: k("Spirits"),
  which: k("Kind of spirit"),
  choose: k("Choose a spirit…"),
  strength: k("Force"),
  strong: k("Force {n}"),
  count: k("Services"),
  owed: k("services"),
  of: k("services of {name}"),
  tied: k("Bound"),
  add: k("Add spirit"),
  none: k("The tradition decides which spirits come."),
  fettering: 3,
};
const SPRITES = {
  kind: SPRITE,
  title: k("Sprites"),
  which: k("Kind of sprite"),
  choose: k("Choose a sprite…"),
  strength: k("Level"),
  strong: k("Level {n}"),
  count: k("Tasks"),
  owed: k("tasks"),
  of: k("tasks of {name}"),
  tied: k("Registered"),
  add: k("Add sprite"),
  none: k("The stream decides which sprites come."),
  fettering: 1,
};

export function Spirits({ sprites = false }: { sprites?: boolean }) {
  const words = sprites ? SPRITES : SPIRITS;
  const { character, magic, resonance, karma, busy, addItem, changeItem, removeItem } = useMagicOwner();
  const [type, setType] = useState("");
  const [force, setForce] = useState(1);
  const [services, setServices] = useState(1);
  const [bound, setBound] = useState(true);
  const mine = character.items.filter((i) => i.kind === words.kind);
  const kinds = sprites ? resonance.sprites : magic.spirits.map((s) => s.name).filter((name) => name !== ALLY);
  const shown = (type: string) => named([words.kind, "critters/metatypes"], type);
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
    <Block title={t(words.title)}>
      <div className="flex flex-wrap items-center gap-3 mb-3">
        <select aria-label={t(words.which)} value={type} onChange={(e) => setType(e.target.value)} className={FIELD}>
          <option value="">{t(words.choose)}</option>
          {sorted(kinds, shown).map((name) => <option key={name} value={name}>{shown(name)}</option>)}
        </select>
        {number(force, setForce, t(words.strength), Math.max(1, strongest))}
        {number(services, setServices, t(words.count), 99)}
        <Check checked={bound} onChange={setBound}>{t(words.tied)}</Check>
        <Button label={t(words.add)} onClick={add} disabled={busy || !type}>{t("Add")}</Button>
      </div>
      {kinds.length === 0 && <p className="text-xs text-cyber-text-dim">{t(words.none)}</p>}
      {mine.map((s) => {
        const fetter = s.children.find((c) => c.kind === FETTER);
        const cost = words.fettering * s.rating;
        const toggle = (on: boolean) => {
          if (on) addItem(newItem({ kind: FETTER, name: "Fettered" }), cost, s.id);
          else if (fetter) removeItem(fetter);
        };
        return (
          <Line key={s.id} name={s.choice ? `${shown(s.name)}, ${s.choice}` : shown(s.name)} details={t(words.strong, { n: s.rating })}>
            <span className="text-xs text-cyber-text-dim">{t(words.owed)}</span>
            <Stepper
              name={t(words.of, { name: shown(s.name) })}
              value={s.quantity}
              min={0}
              max={99}
              disabled={busy}
              onChange={(quantity) => changeItem(s, { quantity }, 0)}
            />
            <Check checked={s.bonded} disabled={busy} onChange={(bonded) => changeItem(s, { bonded }, 0)}>{t(words.tied)}</Check>
            {(canFetter || fetter) && (
              <Check checked={!!fetter} disabled={busy || (!fetter && !canPay(karma, cost))} onChange={toggle}>
                {t("Fettered")}{fetter ? "" : forKarma(karma, cost)}
              </Check>
            )}
            <Remove name={shown(s.name)} disabled={busy} onClick={() => removeItem(s)} />
          </Line>
        );
      })}
    </Block>
  );
}
