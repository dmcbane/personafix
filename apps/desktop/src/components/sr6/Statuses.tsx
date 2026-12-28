import { useState } from "react";
import type { ComputedCharacter, Condition, Sr6State } from "../../store/types";
import type { RollResult } from "../DiceRoller";
import { Button, Check, Count, Stepper, Text } from "../magic/parts";
import { hurt } from "./damage";
import { harming, keptOff, linesAt, onFoot, stateDice, statusLines, withState } from "./states";
import { field, pageShown } from "./ui";
import { anything, decimal, k, said, t } from "../../lang";

type Change = (part: Partial<Condition>) => void;

export interface Playing {
  saved: ComputedCharacter;
  change: Change;
  roll: (pool: number, label: string) => RollResult;
  /** Dice from damage and from what is sustained. */
  hindered: number;
}

const signed = (n: number) => (n > 0 ? `+${n}` : String(n));

const KINDS: Record<string, string> = { Shot: k("with firearms and crossbows") };

/** "Firing Squad p. 106", or only the page for the core rules. */
function from(source: string): string {
  const [, book, page] = /^(.*?) ?p\. (\d+)$/.exec(source)!;
  return [book, pageShown(Number(page))].filter(Boolean).join(" ");
}

/** What it does at this level, in short. */
function effects(s: Sr6State, level: number): string {
  const d = s.status!;
  const kinds = d.attack_with.map((w) => t(KINDS[w])).join(", ");
  return [
    ...linesAt(s, level).map((l) => (l.dice === 0 ? said(l.on) : `${l.failed ? t("fails") : signed(l.now)} ${said(l.on)}`)),
    d.initiative !== 0 && t("Initiative Score {by}", { by: signed(d.initiative) }),
    d.defense_rating !== 0 && t("Defense Rating {by}", { by: signed(d.defense_rating * level) }),
    d.attack_rating !== 0 && [t("Attack Rating {by}", { by: signed(d.attack_rating) }), kinds].filter(Boolean).join(" "),
    d.no_reaction && t("Defense without Reaction"),
    d.walk !== null && t("Move {metres} m", { metres: d.walk }),
    d.sprint !== null && (d.sprint > 0 ? t("Sprint {metres} m", { metres: d.sprint }) : t("no Sprint")),
    d.halved && t("half as far on foot"),
    d.damage !== "" && t("{damage} {type} at the end of each round", { damage: level, type: t(d.damage) }),
    d.fades && t("1 less each round"),
    s.no_edge && (s.only.length > 0 ? t("no Edge for {tests}", { tests: s.only.map(anything).join(", ") }) : t("no Edge")),
    said(s.text),
  ].filter(Boolean).join("; ");
}

/** A status that is on. */
function Row({ of: s, saved, change, roll, hindered }: Playing & { of: Sr6State }) {
  const [hits, setHits] = useState<number | null>(null);
  const level = saved.condition.states![s.id];
  const label = anything(s.label);
  const set = (n: number) => change({ states: withState(saved, s, n) });
  const test = s.status!.test;
  const attributes: Record<string, number> = {
    AGI: saved.computed_attributes.agility, REA: saved.computed_attributes.reaction,
    BOD: saved.computed_attributes.body, WIL: saved.computed_attributes.willpower,
  };
  const pool = test ? Math.max(0, test.attributes.reduce((sum, a) => sum + attributes[a], hindered + stateDice(saved, test.attributes))) : 0;
  const tried = () => {
    const got = roll(pool, `${label} (${pool})`).hits;
    if (test!.ends && got >= test!.hits) set(0);
    else setHits(got);
  };
  return (
    <div className="flex flex-wrap items-center gap-3" data-status={s.id}>
      <span className="text-xs text-cyber-red">{label}</span>
      {s.most > 1 && <Stepper name={label} value={level} min={1} max={s.most} onChange={set} />}
      <span className="flex-1 text-xs text-cyber-text-dim">{effects(s, level)} <span className="opacity-70">({from(s.source)})</span></span>
      {test && (
        <Button label={t("Roll against {name}", { name: label })} disabled={pool === 0} onClick={tried}>
          {t("{attributes} ({hits}): {dice} dice", { attributes: test.attributes.map((a) => t(a)).join(" + "), hits: test.hits, dice: pool })}
        </Button>
      )}
      {test && hits !== null && <Text>{hits >= test.hits ? t("passed") : t("failed")}</Text>}
      <Button label={t("End {name}", { name: label })} onClick={() => set(0)}>{t("End")}</Button>
    </div>
  );
}

/** The count of the rounds until death, by an optional rule. */
const DOOR = "deaths-door";

/** What burning, acid and poison do when a round ends (p. 51). */
function RoundEnd({ saved, change, roll }: Playing) {
  /** Boxes that are left of each, by id. null: not rolled yet. */
  const [left, setLeft] = useState<Record<string, number> | null>(null);
  const all = harming(saved);
  const door = (saved.sr6?.play.states ?? []).find((s) => s.id === DOOR);
  const dying = door ? saved.condition.states?.[DOOR] ?? 0 : 0;
  if (all.length === 0 && dying === 0) return null;
  const resisted = all.some(({ does }) => !does.unresisted);
  const last = !!door && dying >= door.most;
  const body = saved.pools.tests.find((p) => p.name === "Resist damage");
  const dice = Math.max(0, (body?.value ?? saved.computed_attributes.body) + stateDice(saved, ["Resist damage"]));
  const resist = () => setLeft(Object.fromEntries(all.map(({ state, does, level }) => {
    if (does.unresisted) return [state.id, level];
    const label = anything(state.label);
    return [state.id, Math.max(0, level - (dice > 0 ? roll(dice, `${label} (${dice})`).hits : 0))];
  })));
  const take = () => {
    let next = saved.condition;
    for (const { state, does, level } of all) {
      const boxes = left?.[state.id] ?? level;
      next = { ...next, ...hurt({ ...saved, condition: next }, boxes, does.damage === "Physical") };
      if (does.fades) next = { ...next, states: { ...next.states, [state.id]: level - 1 } };
    }
    if (door && dying > 0) next = { ...next, states: { ...next.states, [DOOR]: Math.min(door.most, dying + 1) } };
    change({ physical: next.physical, stun: next.stun, states: next.states, edge_round: 0, edge_bank: 0 });
    setLeft(null);
  };
  return (
    <div className="border border-cyber-yellow/50 rounded p-3 flex flex-wrap items-center gap-3">
      <span className="text-sm text-cyber-yellow">{t("End of the round")}</span>
      {last && <span className="text-xs text-cyber-red">{t("Death comes with the end of this round, unless a box of overflow is healed or Edge is burned.")}</span>}
      {resisted && <Button label={t("Resist what the statuses do")} onClick={resist}>{t("Resist with {dice} dice", { dice })}</Button>}
      {left && all.map(({ state, does }) => (
        <span key={state.id} className="flex items-center gap-2">
          <Count
            label={`${anything(state.label)}: ${t(does.damage)}`} value={left[state.id] ?? 0} max={99}
            onChange={(n) => setLeft({ ...left, [state.id]: n })}
          />
        </span>
      ))}
      {(left || !resisted) && <Button onClick={take}>{t("Take it and start the next round")}</Button>}
    </div>
  );
}

/** Statuses of the rulebooks: those that are on, and a list to choose more from. */
export default function Statuses(props: Playing) {
  const { saved, change } = props;
  const now = saved.condition.states ?? {};
  const all = (saved.sr6?.play.states ?? []).filter((s) => s.status);
  if (all.length === 0) return null;
  const free = all.filter((s) => !(now[s.id] > 0)).map((s) => ({ s, label: anything(s.label), kept: keptOff(saved, s.id) }));
  const begin = (id: string) => {
    const state = all.find((s) => s.id === id);
    if (state) change({ states: withState(saved, state, 1) });
  };
  return (
    <div className="space-y-2">
      {all.filter((s) => now[s.id] > 0).map((s) => <Row key={s.id} {...props} of={s} />)}
      <RoundEnd {...props} />
      <select aria-label={t("Add a status")} value="" onChange={(e) => begin(e.target.value)} className={field}>
        <option value="">{t("Add a status")}</option>
        {free.sort((a, b) => a.label.localeCompare(b.label)).map(({ s, label, kept }) => (
          <option key={s.id} value={s.id} disabled={kept !== ""}>{kept ? t("{name}: not while {other}", { name: label, other: anything(kept) }) : label}</option>
        ))}
      </select>
    </div>
  );
}

/** Lets the player say which statuses count for a test with these names, as that depends on what it is about. */
export function useAsked(saved: ComputedCharacter | undefined, names: string[]) {
  const [used, setUsed] = useState<string[]>([]);
  const all = saved ? statusLines(saved, names).filter((l) => l.ask) : [];
  const on = all.filter((l) => used.includes(l.key));
  const list = all.map((l) => (
    <Check key={l.key} checked={used.includes(l.key)} onChange={(yes) => setUsed(yes ? [...used, l.key] : used.filter((u) => u !== l.key))}>
      {l.failed ? t("fails") : signed(l.now)} {said(l.on)} <span className="opacity-70">({anything(l.label)})</span>
    </Check>
  ));
  return { dice: on.reduce((sum, l) => sum + l.now, 0), failed: on.some((l) => l.failed), list };
}

/** How far a character gets (p. 42, 44). A sprite has no body, and nothing is shown. */
export function OnFoot({ saved }: { saved: ComputedCharacter }) {
  return onFoot(saved).map(({ way, walk, sprint, per_hit, halved }) => {
    const parts = { metres: sprint, more: decimal(per_hit / 100) };
    const run = halved ? t("Sprint: half of {metres} m and {more} m a hit, rounded up", parts) : t("Sprint: {metres} m and {more} m a hit", parts);
    return (
      <p key={way} className="mt-2 text-xs font-mono text-cyber-text-dim" data-on-foot={walk}>
        {way && `${t(way)}: `}{t("Move: {metres} m", { metres: walk })} · {sprint > 0 ? run : t("no Sprint")}
      </p>
    );
  });
}
