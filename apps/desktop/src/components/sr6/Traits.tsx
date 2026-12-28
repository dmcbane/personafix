import { About } from "../BookText";
import { useState } from "react";
import type { ComputedCharacter, Condition, Pool, SkillPool, Sr6Reminder } from "../../store/types";
import { Button, Check, Stepper } from "../magic/parts";
import { edgeForbidden, gainEdge, noMoreEdge } from "./edgeRules";
import { diceNow, inStates, stateDice } from "./states";
import Statuses, { useAsked, type Playing } from "./Statuses";
import { anything, k, name, said, t } from "../../lang";
import { useScene } from "../../store/scene";
import Why from "../place/Why";
import { kindOf, kindOfTest, type Kind } from "../../surroundings";

/** What brings it: something with a name, or a page of the rulebook. */
const from = (source: string) => {
  const page = /^p\. (\d+)$/.exec(source)?.[1];
  return page ? t("p. {page}", { page }) : anything(source);
};

/** Codes of attributes, and names of skills and tests. */
const listed = (all: string[]) => all.map(anything).join(", ");

type Change = (part: Partial<Condition>) => void;

function ReminderLine({ of: r, saved, change }: { of: Sr6Reminder; saved: ComputedCharacter; change: Change }) {
  const full = noMoreEdge(saved);
  return (
    <p className="text-xs text-cyber-text-dim flex flex-wrap items-baseline gap-x-2">
      {r.edge > 0 && (
        <button
          aria-label={t("Gain {edge} Edge from {source}", { edge: r.edge, source: anything(r.source) })}
          disabled={full !== ""}
          title={full}
          onClick={() => change(gainEdge(saved, r.edge))}
          className="font-mono text-cyber-green hover:underline disabled:opacity-40"
        >
          {t("+{edge} Edge", { edge: r.edge })}
        </button>
      )}
      {r.no_edge && <span className="font-mono text-cyber-red">{t("No Edge")}</span>}
      <span><span className="text-cyber-text">{anything(r.source)}</span>{r.text.english && `: ${said(r.text)}`}{r.fleeting && ` · ${t("only for a skill test, and lost if it isn't used there")}`}</span>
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
export function States(props: Playing) {
  const { saved, change } = props;
  const now = saved.condition.states ?? {};
  // Attributes are boosted where the Essence for it is.
  const states = (saved.sr6?.play.states ?? []).filter((s) => !s.status && (!s.id.startsWith("boost:") || now[s.id] > 0));
  const set = (id: string, step: number) => change({ states: { ...now, [id]: step } });
  return (
    <div className="mt-4 bg-cyber-card border border-cyber-border rounded-lg p-4">
      <h2 className="text-sm font-semibold text-cyber-heading font-mono mb-3">// {t("Now")}</h2>
      <div className="space-y-1">
        {states.map((s) => {
          const step = now[s.id] ?? 0;
          const dice = diceNow(s, Math.max(1, step));
          const codes = s.only.filter((o) => /^[A-Z]{3}$/.test(o));
          const parts = { dice: `${dice > 0 ? "+" : ""}${dice}`, tests: listed(codes), except: listed(s.except) };
          const onTests = s.only.length
            ? s.except.length ? t("{dice} on tests with {tests}, except {except}", parts) : t("{dice} on tests with {tests}", parts)
            : s.except.length ? t("{dice} on every test, except {except}", parts) : t("{dice} on every test", parts);
          const noEdge = s.only.length ? t("no Edge for {tests}", { tests: listed(codes.length ? codes : s.only) }) : t("no Edge");
          const attributes = s.shifts.map((x) => `${anything(x.names[0])} ${x.by > 0 ? "+" : ""}${x.by * Math.max(1, step)}`);
          const does = [attributes.join(", "), dice !== 0 && onTests, s.no_edge && noEdge, said(s.text)];
          return (
            <div key={s.id} className="flex flex-wrap items-center gap-3">
              <Check checked={step > 0} onChange={(on) => set(s.id, on ? 1 : 0)}>
                <span className={step > 0 ? "text-cyber-red" : "text-cyber-text"}>{anything(s.label)}</span>
              </Check>
              {step > 0 && s.most > 1 && (
                <Stepper name={anything(s.label)} value={step} min={1} max={s.most} onChange={(n) => set(s.id, n)} />
              )}
              <span className="text-xs text-cyber-text-dim">
                {does.filter(Boolean).join("; ")} <span className="opacity-70">({from(s.source)})</span>
              </span>
            </div>
          );
        })}
      </div>
      <div className="mt-3"><Statuses {...props} /></div>
    </div>
  );
}

/** Why Edge can't be used now. */
export function EdgeBlocked({ saved }: { saved: ComputedCharacter }) {
  const all = edgeForbidden(saved);
  const some = inStates(saved).filter((s) => s.no_edge && (s.only.length > 0 || s.except.length > 0));
  return (
    <>
      {all && <p className="mt-2 text-xs text-cyber-red">{all}</p>}
      {some.map((s) => (
        <p key={s.id} className="mt-2 text-xs text-cyber-yellow">
          {s.only.length > 0
            ? t("No Edge for {tests}: {why}", { tests: listed(s.only), why: anything(s.label) })
            : t("No Edge for anything but {tests}: {why}", { tests: listed(s.except), why: anything(s.label) })}
        </p>
      ))}
    </>
  );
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
export const unhurt = (name: string) => name === "Resist damage" || name.startsWith("Healing");

function Test({ saved, wounds, sustained, change, roll, of }: TestsProps & { of: SkillPool | Pool }) {
  const [used, setUsed] = useState<number[]>([]);
  const skill = "attribute" in of;
  const base = skill ? of.pool : of.value;
  const names = skill ? [of.name, of.attribute] : [of.name];
  const more = of.situational.reduce((sum, s, i) => sum + (used.includes(i) ? s.value : 0), 0);
  const asked = useAsked(saved, names);
  const scene = useScene();
  const test: Kind = skill ? kindOf(of) : (kindOfTest(of) ?? "other");
  const less = (unhurt(of.name) ? 0 : wounds + sustained + scene.extra(test)) + stateDice(saved, names) + asked.dice;
  const pool = asked.failed ? 0 : Math.max(0, (base ?? 0) + more + less);
  const shown = skill ? name("skills/skills", of.name) : anything(of.name);
  return (
    <div className="border-t border-cyber-border py-2 break-inside-avoid">
      <div className="flex flex-wrap items-center gap-2 text-sm">
        <span className="flex-1 text-cyber-text">
          {shown}{skill && <About of={{ kinds: "skills/skills", name: of.name }} />} {skill && <span className="text-xs font-mono text-cyber-text-dim">{t(of.attribute)}</span>}
        </span>
        {base === null
          ? <span className="text-xs font-mono text-cyber-text-dim">{t("can't be tried")}</span>
          : <Button label={t("Roll {name}", { name: shown })} disabled={pool === 0} onClick={() => roll(pool, `${shown} (${pool})`)}>{t("{dice} dice", { dice: pool })}</Button>}
      </div>
      {of.situational.map((s, i) => (
        <Check key={i} checked={used.includes(i)} onChange={(on) => setUsed(on ? [...used, i] : used.filter((u) => u !== i))}>
          {s.value > 0 ? "+" : ""}{s.value} {said(s.when)} <span className="opacity-70">({from(s.source)})</span>
        </Check>
      ))}
      {!unhurt(of.name) && <Why test={test} />}
      {asked.list}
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
        <h2 className="text-sm font-semibold text-cyber-heading font-mono">// {t("Tests")}</h2>
        <Check checked={all} onChange={setAll}>{t("Untrained skills too")}</Check>
      </div>
      {general.map((a) => (
        <div key={a} className="mb-3">
          <h3 className="text-cyber-blue font-mono text-xs font-semibold">{t("Every test with {attribute}", { attribute: t(a) })}</h3>
          <Reminders saved={saved} change={change} at={[a]} />
        </div>
      ))}
      <div className="md:columns-2 gap-6">
        {[...skills, ...saved.pools.tests].map((one) => <Test key={one.name} {...props} of={one} />)}
      </div>
    </div>
  );
}

const about = (saved: ComputedCharacter, s: SkillPool) =>
  s.situational.length > 0 || !!saved.sr6?.play.reminders.some((r) => r.at.includes(s.name));

const TITLES: Record<string, string> = {
  Session: k("Between fights and sessions"),
  Others: k("What others roll"),
  Money: k("Money"),
  Contacts: k("Contacts"),
};

/** What belongs to no other card. */
export function Remember({ saved, change, places }: { saved: ComputedCharacter; change: Change; places: string[] }) {
  const all = saved.sr6?.play.reminders ?? [];
  const shown = places.filter((p) => all.some((r) => r.at.includes(p)));
  if (shown.length === 0) return null;
  return (
    <div className="mt-4 bg-cyber-card border border-cyber-border rounded-lg p-4 space-y-3">
      <h2 className="text-sm font-semibold text-cyber-heading font-mono">// {t("Remember")}</h2>
      {shown.map((p) => (
        <div key={p}>
          <h3 className="text-cyber-blue font-mono text-xs font-semibold">{t(TITLES[p] ?? p)}</h3>
          <Reminders saved={saved} change={change} at={[p]} />
        </div>
      ))}
    </div>
  );
}
