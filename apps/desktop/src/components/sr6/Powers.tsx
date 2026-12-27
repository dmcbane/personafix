import { useState } from "react";
import type { ComputedCharacter, Condition, LedgerEvent, Sr6PowerTest } from "../../store/types";
import type { RollResult } from "../DiceRoller";
import { Button, FIELD, Line, Text } from "../magic/parts";
import Rejection from "./Rejection";
import { flatDice, shifted, shiftOf } from "./states";
import { anything, num, rich, said, t, tn } from "../../lang";

export interface PowersProps {
  saved: ComputedCharacter;
  /** Dice from damage and spells that are kept up. */
  wounds: number;
  busy: boolean;
  apply: (events: LedgerEvent[]) => void;
  change: (part: Partial<Condition>) => void;
  roll: (pool: number, label: string) => RollResult;
}

/** What powers and the like can do on a roll, and the Essence and augmentations of the Infected. */
export default function Powers(props: PowersProps) {
  const { saved, change } = props;
  const arts = saved.sr6?.arts;
  if (!arts) return null;
  const { notes, tests, infected } = arts;
  if (notes.length === 0 && tests.length === 0 && !infected?.essence && !infected?.at_risk.length) return null;
  return (
    <div className="mt-4 bg-cyber-card border border-cyber-border rounded-lg p-4 text-sm">
      <h2 className="text-sm font-semibold text-cyber-heading font-mono mb-3">// {t("Powers")}</h2>
      {infected?.essence && <Essence {...props} store={infected.essence} months={infected.months} />}
      {infected && infected.at_risk.length > 0 && <Rejection {...props} infected={infected} />}
      {tests.map((test) => <Test key={test.name} {...props} of={test} heal={(boxes) => change(healed(saved, boxes))} />)}
      {notes.map((n, i) => (
        <details key={i} className="mb-1">
          <summary className="cursor-pointer text-cyber-text">
            {anything(n.name)} <span className="text-xs text-cyber-text-dim">{said(n.place)}</span>
          </summary>
          <ul className="ml-4 mt-1 list-disc text-xs text-cyber-text-dim">
            {n.lines.map((line) => <li key={line}>{line}</li>)}
          </ul>
        </details>
      ))}
    </div>
  );
}

/** Physical damage heals first (p. 227). */
function healed({ condition }: ComputedCharacter, boxes: number): Partial<Condition> {
  const physical = Math.min(boxes, condition.physical);
  return { physical: condition.physical - physical, stun: Math.max(0, condition.stun - (boxes - physical)) };
}

function Test({ of: test, saved, wounds, roll, heal }: PowersProps & { of: Sr6PowerTest; heal: (boxes: number) => void }) {
  const attributes = test.dice + test.times * shifted(saved, test.attributes);
  const flat = test.kind === "value" ? 0 : flatDice(saved, test.kind === "action" ? test.attributes : [...test.attributes, "Resisting"]);
  const pool = Math.max(0, attributes + flat + (test.kind === "action" ? wounds : 0));
  const shown = anything(test.name);
  const act = () => {
    const { hits } = roll(pool, `${shown} (${pool})`);
    if (test.kind === "heals") heal(hits + saved.computed_attributes.body + shiftOf(saved, "BOD"));
  };
  return (
    <Line name={shown} details={[test.against && t("against {what}", { what: anything(test.against) }), test.text].filter(Boolean).join(" · ")}>
      {test.kind === "value"
        ? <Text>{pool}</Text>
        : <Button label={t("Use {name}", { name: shown })} disabled={pool === 0} onClick={act}>{t("{dice} dice", { dice: pool })}</Button>}
    </Line>
  );
}

const BOOST = "boost:";

/** What the Infected drained, and what they put it into (core p. 224, 228). */
function Essence({ saved, busy, apply, store: [now, most], months }: PowersProps & { store: [number, number]; months: number }) {
  const { condition } = saved;
  const states = condition.states ?? {};
  const boosts = (saved.sr6?.play.states ?? []).filter((s) => s.id.startsWith(BOOST));
  const [into, setInto] = useState("");
  const to = boosts.find((s) => s.id === into) ?? boosts[0];
  const drained = (by: number, reason: string): LedgerEvent =>
    ({ EssenceDrained: { now: Math.min(most, Math.max(0, now + by)), reason } });
  const put = (next: Record<string, number>): LedgerEvent => ({ ConditionChanged: { now: { ...condition, states: { ...states, ...next } } } });
  const on = boosts.filter((s) => (states[s.id] ?? 0) > 0);
  const { body, willpower } = saved.computed_attributes;
  return (
    <div className="mb-3 space-y-2">
      <div className="flex flex-wrap items-center gap-3">
        <span className="text-cyber-text">
          {rich("Essence: {now} of {most}", {
            now: <span className="font-mono text-cyber-green">{num(now / 100, 2)}</span>, most: num(most / 100),
          })}
        </span>
        <Button disabled={busy || now >= most} onClick={() => apply([drained(100, "Drained")])}>{t("Drain a point")}</Button>
        <Button disabled={busy || now <= 0} onClick={() => apply([drained(-100, "Lost over time")])}>{t("Lose a point")}</Button>
        <Text>
          {tn(months, "A point goes every month, a week sooner for each power used.", "A point goes every {n} months, a week sooner for each power used.")}
        </Text>
      </div>
      {now <= 0 && <p className="text-xs text-cyber-red">{t("Dies in {days} days without new Essence.", { days: body + willpower })}</p>}
      {to && (
        <div className="flex flex-wrap items-center gap-3">
          <select aria-label={t("Attribute to boost")} value={to.id} onChange={(e) => setInto(e.target.value)} className={FIELD}>
            {boosts.map((s) => <option key={s.id} value={s.id}>{anything(s.label)}</option>)}
          </select>
          <Button
            label={t("Boost it")}
            disabled={busy || now < 100 || (states[to.id] ?? 0) >= to.most}
            onClick={() => apply([drained(-100, to.label), put({ [to.id]: (states[to.id] ?? 0) + 1 })])}
          >
            {t("Boost it for a point")}
          </Button>
          {on.length > 0 && (
            <Button label={t("End of the boosts")} disabled={busy} onClick={() => apply([put(Object.fromEntries(on.map((s) => [s.id, 0])))])}>
              {t("12 hours are over")}
            </Button>
          )}
        </div>
      )}
    </div>
  );
}
