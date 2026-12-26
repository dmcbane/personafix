import { useState } from "react";
import type { ComputedCharacter, Condition, LedgerEvent, Sr6PowerTest } from "../../store/types";
import type { RollResult } from "../DiceRoller";
import { Button, FIELD, Line, Text } from "../magic/parts";
import Rejection from "./Rejection";
import { flatDice, shifted, shiftOf } from "./states";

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
      <h2 className="text-sm font-semibold text-cyber-heading font-mono mb-3">// Powers</h2>
      {infected?.essence && <Essence {...props} store={infected.essence} months={infected.months} />}
      {infected && infected.at_risk.length > 0 && <Rejection {...props} infected={infected} />}
      {tests.map((t) => <Test key={t.name} {...props} of={t} heal={(boxes) => change(healed(saved, boxes))} />)}
      {notes.map((n, i) => (
        <details key={i} className="mb-1">
          <summary className="cursor-pointer text-cyber-text">
            {n.name} <span className="text-xs text-cyber-text-dim">{n.place}</span>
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

function Test({ of: t, saved, wounds, roll, heal }: PowersProps & { of: Sr6PowerTest; heal: (boxes: number) => void }) {
  const attributes = t.dice + t.times * shifted(saved, t.attributes);
  const flat = t.kind === "value" ? 0 : flatDice(saved, t.attributes);
  const pool = Math.max(0, attributes + flat + (t.kind === "action" ? wounds : 0));
  const act = () => {
    const { hits } = roll(pool, `${t.name} (${pool})`);
    if (t.kind === "heals") heal(hits + saved.computed_attributes.body + shiftOf(saved, "BOD"));
  };
  return (
    <Line name={t.name} details={[t.against && `against ${t.against}`, t.text].filter(Boolean).join(" · ")}>
      {t.kind === "value"
        ? <Text>{pool}</Text>
        : <Button label={`Use ${t.name}`} disabled={pool === 0} onClick={act}>{pool} dice</Button>}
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
          Essence: <span className="font-mono text-cyber-green">{(now / 100).toFixed(2)}</span> of {most / 100}
        </span>
        <Button disabled={busy || now >= most} onClick={() => apply([drained(100, "Drained")])}>Drain a point</Button>
        <Button disabled={busy || now <= 0} onClick={() => apply([drained(-100, "Lost over time")])}>Lose a point</Button>
        <Text>
          A point goes every {months === 1 ? "month" : `${months} months`}, a week sooner for each power used.
        </Text>
      </div>
      {now <= 0 && <p className="text-xs text-cyber-red">Dies in {body + willpower} days without new Essence.</p>}
      {to && (
        <div className="flex flex-wrap items-center gap-3">
          <select aria-label="Attribute to boost" value={to.id} onChange={(e) => setInto(e.target.value)} className={FIELD}>
            {boosts.map((s) => <option key={s.id} value={s.id}>{s.label}</option>)}
          </select>
          <Button
            label="Boost it"
            disabled={busy || now < 100 || (states[to.id] ?? 0) >= to.most}
            onClick={() => apply([drained(-100, to.label), put({ [to.id]: (states[to.id] ?? 0) + 1 })])}
          >
            Boost it for a point
          </Button>
          {on.length > 0 && (
            <Button label="End of the boosts" disabled={busy} onClick={() => apply([put(Object.fromEntries(on.map((s) => [s.id, 0])))])}>
              12 hours are over
            </Button>
          )}
        </div>
      )}
    </div>
  );
}
