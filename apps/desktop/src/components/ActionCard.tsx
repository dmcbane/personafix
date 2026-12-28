import { About } from "./BookText";
import { useState } from "react";
import type { CombatAction, ComputedCharacter, Way } from "../store/types";
import { canDo, defense, edgeOf, type Turn } from "../turn";
import { anything, name as named, t, tIn } from "../lang";
import { Button, Text } from "./magic/parts";
import { pageShown } from "./sr6/ui";
import { useScene } from "../store/scene";
import Why from "./place/Why";

const shown = (action: string) => tIn("action", action);
const signed = (n: number) => (n < 0 ? `−${-n}` : `+${n}`);
/** "[Physical 5]" */
const limited = (way: Way | null) => (way?.limit_name ? ` [${t(way.limit_name)} ${way.limit}]` : "");
const withWhat = (way: Way) => (way.quality ? named("qualities/qualities", way.with) : anything(way.with));

const KINDS: Record<string, () => string> = {
  Free: () => t("Free actions"),
  Simple: () => t("Simple actions"),
  Complex: () => t("Complex actions"),
};

interface Props {
  saved: ComputedCharacter;
  turn: Turn;
  /** What is left of the Initiative Score. null: it wasn't rolled. */
  score: number | null;
  edge: number;
  /** Dice lost to wounds and so on, as a negative number. */
  wounds: number;
  lucky: boolean;
  doIt: (action: CombatAction, way?: Way) => void;
  /** Interrupts of the table's own. */
  pay: (initiative: number) => void;
  takeBack: () => void;
  endTurn: () => void;
  roll: (dice: number, label: string) => void;
  /** Rolls a defense, which uses up what is for one test. */
  defend: (melee: boolean, dice: number, label: string) => void;
}

/** What can be done in a fight in SR5, and what it costs (core p. 163-168 and 188-192). */
export default function ActionCard(p: Props) {
  const [open, setOpen] = useState(false);
  const { saved, turn } = p;
  const ready = saved.actions.filter((a) => !a.untrained && !a.lacking);
  const costly = ready.filter((a) => a.initiative > 0);
  const other = ready.filter((a) => a.initiative === 0);
  const missing = saved.actions.filter((a) => a.untrained || a.lacking);
  const base = saved.pools.tests.find((test) => test.name === "Defense")?.value ?? 0;
  const least = p.lucky ? -Infinity : 0;

  const scene = useScene();
  const defenseButton = (melee: boolean) => {
    const { dice, limit } = defense(turn, melee);
    const pool = Math.max(least, base + p.wounds + scene.extra("defense") + dice);
    const label = `${melee ? t("Defense in close combat") : t("Defense against shots")} (${pool})${limited(limit)}`;
    return <Button disabled={pool < 1 && !p.lucky} onClick={() => p.defend(melee, pool, label)}>{label}</Button>;
  };

  /** With a weapon it is an attack: such as "Called Shot". */
  const less = (way: Way) => {
    const weapon = saved.arms.weapons.find((w) => w.name === way.with);
    return p.wounds + (weapon ? scene.extra(weapon.reach === null ? "ranged" : "melee") : 0);
  };

  const line = (action: CombatAction) => {
    const able = canDo(turn, p.score, p.edge, action);
    const edge = edgeOf(action);
    const costs = [
      action.initiative > 0 && t("−{n} Initiative", { n: action.initiative }),
      edge > 0 && t("{n} Edge", { n: edge }),
    ].filter(Boolean).join(", ");
    const use = (way?: Way) => {
      p.doIt(action, way);
      if (!way || action.adds) return;
      const pool = Math.max(least, way.dice + less(way));
      p.roll(pool, `${shown(action.name)} (${pool})${limited(way)}`);
    };
    const wayShown = (way: Way) => {
      const dice = action.adds ? t("{n} dice", { n: signed(way.dice) }) : `(${Math.max(least, way.dice + less(way))})`;
      return `${way.with ? `${withWhat(way)} ` : ""}${dice}${limited(way)}`;
    };
    return (
      <li key={action.name} className="flex flex-wrap items-center gap-2 text-xs font-mono">
        <span className="text-cyber-text">{shown(action.name)}<About of={{ kinds: "actions/actions", name: action.name, source: action.source }} /></span>
        {costs && <span className="text-cyber-yellow">{costs}</span>}
        {action.ways.map((way) => (
          <Button key={way.with} disabled={!able} label={`${shown(action.name)}: ${wayShown(way)}`} onClick={() => use(way)}>{wayShown(way)}</Button>
        ))}
        {costs && action.ways.length === 0 && !action.lacking && !action.unread && (
          <Button disabled={!able} label={`${shown(action.name)}: ${costs}`} onClick={() => use()}>{t("Do it")}</Button>
        )}
        <Text>
          {action.threshold > 0 && `${t("{n} hits needed", { n: action.threshold })}, `}
          {action.adds && `${action.adds.whole_turn ? t("for the whole turn") : t("for one defense")}, `}
          {action.untrained && `${t("not learned, so with luck once a turn")}, `}
          {action.lacking && `${t("the skill or weapon for it is missing")}, `}
          {action.source !== "SR5" && `${action.source} `}{pageShown(action.page)}
        </Text>
        {action.unread && <span className="text-cyber-red">{t("Its test isn't understood: {test}", { test: action.unread })}</span>}
      </li>
    );
  };

  const notes = saved.actions.filter((a) => a.note && turn.done.includes(a.name));
  return (
    <div className="mt-4 bg-cyber-card border border-cyber-border rounded-lg p-4 space-y-3" data-actions>
      <h2 className="text-sm font-semibold text-cyber-heading font-mono">// {t("Actions")}</h2>
      <div className="flex flex-wrap items-center gap-2">
        {defenseButton(false)}
        {defenseButton(true)}
        <Why test="defense" />
      </div>
      {turn.boosts.map((b) => (
        <p key={b.name} className="text-xs font-mono text-cyber-green">
          {shown(b.name)}: {t("{n} dice", { n: signed(b.way.dice) })}, {b.whole_turn ? t("for the whole turn") : t("for one defense")}
          {b.against === "Matrix" && ` (${t("Matrix")})`}
        </p>
      ))}
      {notes.map((a) => <p key={a.name} className="text-xs font-mono text-cyber-yellow">{shown(a.name)}: {t(a.note)}</p>)}
      <div className="flex flex-wrap items-center gap-2">
        {turn.before && <Button onClick={p.takeBack}>{t("Take back the last action")}</Button>}
        {(p.score !== null || turn.done.length + turn.paid > 0) && <Button onClick={p.endTurn}>{t("End the turn")}</Button>}
        {p.score !== null && <>
          <Text>{t("Another interrupt")}</Text>
          {[5, 10].map((n) => <Button key={n} disabled={p.score! < n} label={t("Pay {n} Initiative", { n })} onClick={() => p.pay(n)}>−{n}</Button>)}
        </>}
      </div>
      <ul className="space-y-1.5">{costly.map(line)}</ul>
      <button aria-expanded={open} onClick={() => setOpen(!open)} className="text-xs font-mono text-cyber-heading hover:text-cyber-green">
        {open ? "▲" : "▼"} {t("Other actions")}
      </button>
      {open && missing.length > 0 && (
        <div>
          <h3 className="text-xs font-mono text-cyber-blue mb-1">{t("Not learned, or something is missing")}</h3>
          <ul className="space-y-1.5">{missing.map(line)}</ul>
        </div>
      )}
      {open && Object.keys(KINDS).map((kind) => (
        <div key={kind}>
          <h3 className="text-xs font-mono text-cyber-blue mb-1">{KINDS[kind]()}</h3>
          <ul className="space-y-1.5">{other.filter((a) => a.kind === kind).map(line)}</ul>
        </div>
      ))}
    </div>
  );
}
