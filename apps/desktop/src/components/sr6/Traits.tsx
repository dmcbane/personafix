import { useState } from "react";
import type { ComputedCharacter, Condition, Pool, SkillPool, Sr6Reminder, Sr6State } from "../../store/types";
import { Button, Check, Stepper } from "../magic/parts";
import { gainEdge, noMoreEdge } from "./edgeRules";

type Change = (part: Partial<Condition>) => void;

function gain({ computed_attributes: { edge }, condition }: ComputedCharacter, more: number, change: Change) {
  change(gainEdge(edge, condition, more));
}

/** States that are on. */
const inStates = ({ sr6, condition }: ComputedCharacter) =>
  (sr6?.play.states ?? []).filter((s) => (condition.states?.[s.id] ?? 0) > 0);

const diceNow = (s: Sr6State, step: number) => s.dice + s.step * (step - 1);

/** Dice from the states that are on, for a test with these names: its own, and codes of attributes. */
export function stateDice(saved: ComputedCharacter, names: string[]): number {
  const fits = (s: Sr6State) =>
    (s.only.length === 0 || s.only.some((o) => names.includes(o))) && !s.except.some((e) => names.includes(e));
  return inStates(saved).filter(fits).reduce((sum, s) => sum + diceNow(s, saved.condition.states![s.id]), 0);
}

function ReminderLine({ of: r, saved, change }: { of: Sr6Reminder; saved: ComputedCharacter; change: Change }) {
  const full = noMoreEdge(saved.computed_attributes.edge, saved.condition);
  return (
    <p className="text-xs text-cyber-text-dim flex flex-wrap items-baseline gap-x-2">
      {r.edge > 0 && (
        <button
          aria-label={`Gain ${r.edge} Edge from ${r.source}`}
          disabled={full !== ""}
          title={full}
          onClick={() => gain(saved, r.edge, change)}
          className="font-mono text-cyber-green hover:underline disabled:opacity-40"
        >
          +{r.edge} Edge
        </button>
      )}
      {r.no_edge && <span className="font-mono text-cyber-red">No Edge</span>}
      <span><span className="text-cyber-text">{r.source}</span>{r.text && `: ${r.text}`}</span>
    </p>
  );
}

/** What to remember with any of these: skills, tests, codes of attributes, or places. */
export function Reminders({ saved, change, at }: { saved: ComputedCharacter; change: Change; at: string[] }) {
  const found = (saved.sr6?.play.reminders ?? []).filter((r) => r.at.some((a) => at.includes(a)));
  if (found.length === 0) return null;
  return <div className="mt-2 space-y-1">{found.map((r, i) => <ReminderLine key={i} of={r} saved={saved} change={change} />)}</div>;
}

/** Switches for states such as being ill. They stay on until switched off. */
export function States({ saved, change }: { saved: ComputedCharacter; change: Change }) {
  const states = saved.sr6?.play.states ?? [];
  if (states.length === 0) return null;
  const now = saved.condition.states ?? {};
  const set = (id: string, step: number) => change({ states: { ...now, [id]: step } });
  return (
    <div className="mt-4 bg-cyber-card border border-cyber-border rounded-lg p-4">
      <h2 className="text-sm font-semibold text-cyber-heading font-mono mb-3">// Now</h2>
      <div className="space-y-1">
        {states.map((s) => {
          const step = now[s.id] ?? 0;
          const dice = diceNow(s, Math.max(1, step));
          const tests = s.only.length ? `on tests with ${s.only.filter((o) => /^[A-Z]{3}$/.test(o)).join(", ")}` : "on every test";
          const except = s.except.length ? `, except ${s.except.join(", ")}` : "";
          const does = [dice !== 0 && `${dice > 0 ? "+" : ""}${dice} ${tests}${except}`, s.no_edge && "no Edge", s.text];
          return (
            <div key={s.id} className="flex flex-wrap items-center gap-3">
              <Check checked={step > 0} onChange={(on) => set(s.id, on ? 1 : 0)}>
                <span className={step > 0 ? "text-cyber-red" : "text-cyber-text"}>{s.label}</span>
              </Check>
              {step > 0 && s.most > 1 && (
                <Stepper name={s.label} value={step} min={1} max={s.most} onChange={(n) => set(s.id, n)} />
              )}
              <span className="text-xs text-cyber-text-dim">
                {does.filter(Boolean).join("; ")} <span className="opacity-70">({s.source})</span>
              </span>
            </div>
          );
        })}
      </div>
    </div>
  );
}

/** Why Edge can't be used now. */
export function EdgeBlocked({ saved }: { saved: ComputedCharacter }) {
  return inStates(saved).filter((s) => s.no_edge).map((s) => (
    <p key={s.id} className="mt-2 text-xs text-cyber-red">No Edge: {s.label}</p>
  ));
}

interface TestsProps {
  saved: ComputedCharacter;
  /** Dice from damage. */
  wounds: number;
  /** Dice from spells that are sustained. */
  sustained: number;
  change: Change;
  roll: (pool: number, label: string) => void;
}

/** Damage takes no dice from these (p. 38, 121). */
const unhurt = (name: string) => name === "Resist damage" || name.startsWith("Healing");

function Test({ saved, wounds, sustained, change, roll, of }: TestsProps & { of: SkillPool | Pool }) {
  const [used, setUsed] = useState<number[]>([]);
  const skill = "attribute" in of;
  const base = skill ? of.pool : of.value;
  const names = skill ? [of.name, of.attribute] : [of.name];
  const more = of.situational.reduce((sum, s, i) => sum + (used.includes(i) ? s.value : 0), 0);
  const less = (unhurt(of.name) ? 0 : wounds + sustained) + stateDice(saved, names);
  const pool = Math.max(0, (base ?? 0) + more + less);
  return (
    <div className="border-t border-cyber-border py-2 break-inside-avoid">
      <div className="flex flex-wrap items-center gap-2 text-sm">
        <span className="flex-1 text-cyber-text">
          {of.name} {skill && <span className="text-xs font-mono text-cyber-text-dim">{of.attribute}</span>}
        </span>
        {base === null
          ? <span className="text-xs font-mono text-cyber-text-dim">can't be tried</span>
          : <Button label={`Roll ${of.name}`} disabled={pool === 0} onClick={() => roll(pool, `${of.name} (${pool})`)}>{pool} dice</Button>}
      </div>
      {of.situational.map((s, i) => (
        <Check key={i} checked={used.includes(i)} onChange={(on) => setUsed(on ? [...used, i] : used.filter((u) => u !== i))}>
          {s.value > 0 ? "+" : ""}{s.value} {s.when} <span className="opacity-70">({s.source})</span>
        </Check>
      ))}
      <Reminders saved={saved} change={change} at={[of.name]} />
    </div>
  );
}

const ATTRIBUTES = ["BOD", "AGI", "REA", "STR", "WIL", "LOG", "INT", "CHA", "MAG", "RES"];

/** Every skill and every other test, with what the character's qualities say about it. */
export function Tests(props: TestsProps) {
  const { saved, change } = props;
  const [all, setAll] = useState(false);
  const skills = saved.pools.skills.filter((s) => !s.knowledge && (all || s.rating > 0 || about(saved, s)));
  const general = ATTRIBUTES.filter((a) => saved.sr6?.play.reminders.some((r) => r.at.includes(a)));
  return (
    <div className="mt-4 bg-cyber-card border border-cyber-border rounded-lg p-4">
      <div className="flex items-center justify-between mb-3">
        <h2 className="text-sm font-semibold text-cyber-heading font-mono">// Tests</h2>
        <Check checked={all} onChange={setAll}>Untrained skills too</Check>
      </div>
      {general.map((a) => (
        <div key={a} className="mb-3">
          <h3 className="text-cyber-blue font-mono text-xs font-semibold">Every test with {a}</h3>
          <Reminders saved={saved} change={change} at={[a]} />
        </div>
      ))}
      <div className="md:columns-2 gap-6">
        {[...skills, ...saved.pools.tests].map((t) => <Test key={t.name} {...props} of={t} />)}
      </div>
    </div>
  );
}

const about = (saved: ComputedCharacter, s: SkillPool) =>
  s.situational.length > 0 || !!saved.sr6?.play.reminders.some((r) => r.at.includes(s.name));

const TITLES: Record<string, string> = {
  Session: "Between fights and sessions",
  Others: "What others roll",
  Money: "Money",
  Contacts: "Contacts",
};

/** What belongs to no other card. */
export function Remember({ saved, change, places }: { saved: ComputedCharacter; change: Change; places: string[] }) {
  const all = saved.sr6?.play.reminders ?? [];
  const shown = places.filter((p) => all.some((r) => r.at.includes(p)));
  if (shown.length === 0) return null;
  return (
    <div className="mt-4 bg-cyber-card border border-cyber-border rounded-lg p-4 space-y-3">
      <h2 className="text-sm font-semibold text-cyber-heading font-mono">// Remember</h2>
      {shown.map((p) => (
        <div key={p}>
          <h3 className="text-cyber-blue font-mono text-xs font-semibold">{TITLES[p] ?? p}</h3>
          <Reminders saved={saved} change={change} at={[p]} />
        </div>
      ))}
    </div>
  );
}
