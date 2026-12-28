import { useEffect, useRef, useState } from "react";
import { metatypeLabel, saveCondition, useCharacterStore } from "../store/characterStore";
import { act, defended, edgeOf, NEW_TURN, pay, scoreNow } from "../turn";
import ActionCard from "./ActionCard";
import { hasRule } from "../store/houseRules";
import { initiativeShown, oneMonitor, sustainPenalty, woundModifier } from "../store/helpers";
import Kept from "./magic/Kept";
import { Check } from "./magic/parts";
import Casting from "./magic/Casting";
import type { Condition, LedgerEvent, Sustained, WeaponStats } from "../store/types";
import DrugList from "./DrugList";
import { HomeNode } from "./Ai";
import Maneuvers from "./Maneuvers";
import MatrixCard from "./MatrixCard";
import Matrix5, { Consoles, Slaving } from "./Matrix5";
import { defending, noiseLeft, vehicleDice } from "../matrix5";
import { PowerLines } from "./CritterPowers";
import LoadLine from "./LoadLine";
import MovementLines from "./MovementLines";
import Feeding from "./Feeding";
import Habits from "./Habits";
import Preparations from "./magic/Preparations";
import Threading from "./resonance/Threading";
import Edge from "./sr6/Edge";
import { PlayCard } from "./sr6/Sheet";
import { EdgeBlocked, Reminders } from "./sr6/Traits";
import { OnFoot } from "./sr6/Statuses";
import { afterWounds } from "./sr6/wounds";
import { boxesFrom, shiftOf, statusInitiative } from "./sr6/states";
import { Shortcuts } from "./SavedCharacterView/DiceRollerSection";
import VehicleCard, { vehicleShown } from "./VehicleCard";
import { pushBefore, rollPool, rollSum, type RollResult } from "../dice";
import { Dice } from "./DiceRoller";
import EdgeUses, { BLITZ_DICE, EdgeOnRoll, NO_LUCK } from "./EdgeCard";
import WeaponList from "./WeaponList";
import { fmtErr } from "../utils";
import { k, rich, t, within } from "../lang";

/** Where projecting magicians act. */
const ASTRAL = k("Astral plane");

interface Props {
  onBack: () => void;
}

function ConditionBox({ filled }: { filled: boolean }) {
  return (
    <span
      className={`inline-flex w-6 h-6 border rounded items-center justify-center text-xs font-bold transition-colors ${
        filled
          ? "bg-cyber-red/20 border-cyber-red text-cyber-red"
          : "bg-cyber-surface border-cyber-border text-cyber-text-dim"
      }`}
    >
      {filled ? "✕" : "○"}
    </span>
  );
}

export default function PlayView({ onBack }: Props) {
  const saved = useCharacterStore((s) => s.savedCharacter);
  const applyEvents = useCharacterStore((s) => s.applyEvents);
  const setCondition = useCharacterStore((s) => s.setCondition);
  const conditionError = useCharacterStore((s) => s.conditionError);
  if (!saved) return null;

  const attrs = saved.computed_attributes;
  const physBoxes = saved.physical_condition_monitor + boxesFrom(saved, "BOD", attrs.body);
  const stunBoxes = saved.stun_condition_monitor + boxesFrom(saved, "WIL", attrs.willpower);
  const edgeMax = attrs.edge;

  const { condition } = saved;
  const { physical: physFilled, stun: stunFilled } = condition;
  // Burning Edge can leave less than what was spent.
  const edgeSpent = Math.min(edgeMax, condition.edge_spent);
  const change = (part: Partial<Condition>) => {
    const next = { ...condition, ...part };
    const rules = { bleeding: hasRule(saved.base.build, "bleeding"), dying: hasRule(saved.base.build, "deaths_door") };
    const wounds = rules.bleeding || rules.dying;
    setCondition(wounds ? { ...next, states: afterWounds(condition, next, { body: attrs.body, boxes: physBoxes }, rules) } : next);
  };
  useEffect(() => () => void saveCondition(), []);
  const [dicePool, setDicePool] = useState(saved.initiative);
  const [rollResults, setRollResults] = useState<RollResult[]>([]);
  const [initScore, setInitScore] = useState<number | null>(null);
  const [initPass, setInitPass] = useState(1);
  /** The roll that the score came from: Edge can still change it. */
  const [initRoll, setInitRoll] = useState<RollResult | null>(null);
  const [luck, setLuck] = useState(NO_LUCK);
  /** SR6: the next roll has a wild die. */
  const [wild, setWild] = useState(false);
  /** SR6, by an optional rule: dice that Edge adds to the next roll, or that pay for it. */
  const [nextDice, setNextDice] = useState(0);
  const [turn, setTurn] = useState(NEW_TURN);
  /** Initiative Scores of drones that act by themselves. */
  const [flying, setFlying] = useState<Record<string, number>>({});
  const rollScrollRef = useRef<HTMLDivElement>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState("");

  const woundMod = woundModifier(saved.pools, physFilled, stunFilled, saved.sr6?.play.wounds);
  const sr6 = saved.base.edition === "SR6";
  const sustained = condition.sustained ?? [];
  const sustainMod = sr6 ? 0 : sustainPenalty(saved.pools, sustained);
  // What takes dice from every test. Resisting damage loses only those of the load.
  const loadDice = saved.pools.load?.dice ?? 0;
  const lessDice = woundMod + sustainMod - loadDice;
  // With Edge even what is below nothing counts (SR5 p. 56).
  const fewest = luck.next && !sr6 ? -Infinity : 0;
  const otherTests = saved.pools.tests.filter((test) => !test.immune).map((test) => (
    { ...test, name: t(test.name), pool: Math.max(fewest, test.value + (test.unhurt ? -loadDice : lessDice)) }));
  const keep = (one: Sustained) => change({ sustained: [...sustained, one] });
  const sr4 = saved.base.edition === "SR4";
  const sr5 = saved.base.edition === "SR5";
  const noise = sr5 ? condition.sr5_matrix.noise : 0;
  const reduction = saved.matrix.noise_reduction.reduce((all, n) => all + n.value, 0);
  // Another initiative counts in VR: a living persona's, or that of the device in use.
  const device = saved.matrix.initiative.filter((i) => i.mode !== "AR").map((i) => ({ ...i, name: i.mode }));
  const vr = saved.sr6?.matrix.modes.filter((m) => m.name !== "AR").map((m) => ({ name: m.name, score: m.initiative, dice: m.dice }));
  const matrix = saved.ai ? [] : vr ?? (saved.matrix.devices.some((d) => d.active) ? device : saved.resonance.persona?.initiatives ?? []);
  const away = saved.sr6?.magic?.astral?.projection;
  const projected = away ? { score: away.initiative, dice: away.initiative_dice } : saved.magic.astral;
  const astral = projected ? [{ ...projected, name: ASTRAL }] : [];
  const places = [...matrix, ...astral];
  const [chosen, setChosen] = useState("");
  const where = sr6 ? condition.sr6_matrix.mode : chosen;
  const setWhere = (mode: string) => (sr6 ? change({ sr6_matrix: { ...condition.sr6_matrix, mode } }) : setChosen(mode));
  const here = places.find((i) => i.name === where) ?? { name: "", score: saved.initiative, dice: saved.initiative_dice };
  const bodily = here.name === "" ? shiftOf(saved, "REA") + shiftOf(saved, "INT") : 0;
  const initiative = Math.max(0, here.score + (sr6 ? bodily : woundMod));
  // It counts from now on, also for a score that was rolled before.
  const slowed = sr6 ? statusInitiative(saved) : 0;
  const play = saved.sr6?.play;
  const glitches = { twos: !!play?.twos_glitch, critical: !!play?.glitches_critical, half: sr4 };
  const edgeRemaining = edgeMax - edgeSpent;

  const passes = here.dice + (luck.pass ? 1 : 0);
  const goToPass = (pass: number) => {
    setInitPass(pass);
    // In SR4 going first is for one pass (p. 145).
    if (sr4) setLuck({ ...luck, first: false });
  };
  const spendEdge = (n = 1) => {
    // An action and its roll can both take a point.
    const now = useCharacterStore.getState().savedCharacter?.condition ?? condition;
    setCondition({ ...now, edge_spent: Math.max(0, Math.min(edgeMax, Math.min(edgeMax, now.edge_spent) + n)) });
  };
  /** With Edge, if that was said before. SR6 has its own ways. */
  const thrown = (dice: number, label: string) => {
    if (sr6 || !luck.next || edgeRemaining < 1) return rollPool(dice, label, glitches);
    spendEdge();
    return pushBefore(dice, edgeMax, label, glitches, sr4);
  };

  const rollInitiative = (blitz = false) => {
    // SR4 rolls its Initiative and adds the hits; SR5 adds up its dice.
    const dice = sr4 ? initiative : blitz ? BLITZ_DICE : here.dice;
    const label = `${here.name === ASTRAL ? t("Astral initiative") : here.name ? t("Matrix initiative") : t("Initiative")} (${t("{dice}d6", { dice })})`;
    const r = sr4 ? thrown(dice, label) : rollSum(dice, label);
    if (blitz) spendEdge();
    setInitScore(initiative + r.hits);
    setInitRoll(r);
    // A new turn. SR5 adds its dice up, so Edge waits for the next test.
    setLuck({ ...NO_LUCK, next: !sr4 && luck.next });
    setInitPass(1);
    setTurn(NEW_TURN);
    setRollResults((prev) => [...prev, r]);
    setTimeout(() => rollScrollRef.current?.scrollTo({ top: 0, behavior: "smooth" }), 50);
  };

  const apply = async (events: LedgerEvent[]) => {
    setLoading(true);
    setError("");
    try {
      await applyEvents(saved.base.id, events);
      return true;
    } catch (err) {
      setError(fmtErr(err));
      return false;
    } finally {
      setLoading(false);
    }
  };

  const load = (weapon: WeaponStats, loaded: string) =>
    void apply([{ ItemChanged: { item_id: weapon.id, item_name: weapon.name, change: { loaded }, nuyen: 0, karma: 0 } }]);

  const hand = (weapon: WeaponStats, off_hand: boolean) =>
    void apply([{ ItemChanged: { item_id: weapon.id, item_name: weapon.name, change: { off_hand }, nuyen: 0, karma: 0 } }]);

  const rollDice = (label = t("{dice}d6", { dice: dicePool }), dice = dicePool, edge = true, wildly = false) => {
    const paid = nextDice === 0 ? label : t("{what}, {dice} by Edge", { what: label, dice: `${nextDice > 0 ? "+" : ""}${nextDice}` });
    const r = sr6 ? rollPool(Math.max(0, dice + nextDice), paid, glitches, undefined, wild || wildly) : edge ? thrown(dice, label) : rollPool(dice, label, glitches);
    setWild(false);
    setNextDice(0);
    if (edge && luck.next) setLuck({ ...luck, next: false });
    setRollResults((prev) => [...prev, r]);
    setTimeout(() => rollScrollRef.current?.scrollTo({ top: 0, behavior: "smooth" }), 50);
    return r;
  };

  /** Dice that are added up. Edge has no part in it. */
  const addUp = (dice: number, label: string) => {
    const r = rollSum(dice, label);
    setRollResults((prev) => [...prev, r]);
    return r.hits;
  };

  /** Edge changed the last roll. */
  const better = (now: RollResult) => {
    const before = rollResults[rollResults.length - 1];
    spendEdge();
    setRollResults((prev) => [...prev.slice(0, -1), now]);
    if (before === initRoll) {
      setInitScore((s) => (s ?? 0) + now.hits - before.hits);
      setInitRoll(now);
    }
  };

  /** The burned point is one that is left, if there is one. */
  const burnEdge = async () => {
    const { edge } = saved.base.attributes;
    await apply([{ AttributeImproved: { attribute: "edge", from: edge, to: edge - 1, karma_cost: 0 } }]);
  };

  const togglePhys = (i: number) => change({ physical: physFilled === i + 1 ? i : i + 1 });
  const toggleStun = (i: number) => change({ stun: stunFilled === i + 1 ? i : i + 1 });

  return (
    <div className="min-h-screen p-6 max-w-4xl mx-auto">
      {/* Header */}
      <div className="flex items-center justify-between mb-6">
        <div>
          <h1 className="text-2xl font-bold text-cyber-heading">{saved.base.name}</h1>
          <p className="text-cyber-text-dim text-sm font-mono">
            {t("{edition} {metatype} // Play Mode", { edition: saved.base.edition, metatype: metatypeLabel(saved.base.metatype, saved.base.racial_limits?.metavariant) })}
          </p>
        </div>
        <button
          onClick={onBack}
          className="px-4 py-2 bg-cyber-card border border-cyber-border hover:border-cyber-border-bright rounded text-sm text-cyber-text transition-colors"
        >
          ← {t("Sheet")}
        </button>
      </div>

      {conditionError && <p className="text-cyber-red text-sm font-mono mb-4">{conditionError}</p>}
      <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
        {/* Column 1: Condition Monitors */}
        <div className="space-y-4">
          {/* Physical CM */}
          <div className="bg-cyber-card border border-cyber-border rounded-lg p-4">
            <div className="flex items-center justify-between mb-3">
              <h2 className="text-sm font-semibold text-cyber-heading font-mono">// {saved.ai ? t("Core") : play?.paces.length === 0 ? t("Matrix") : t("Physical")}</h2>
              <span className="text-xs font-mono text-cyber-text-dim">
                {physFilled}/{physBoxes}
              </span>
            </div>
            <div className="flex flex-wrap gap-1 mb-2">
              {Array.from({ length: physBoxes }).map((_, i) => (
                <button key={i} aria-label={t("Physical damage box {n}", { n: i + 1 })} onClick={() => togglePhys(i)}>
                  <ConditionBox filled={i < physFilled} />
                </button>
              ))}
            </div>
            <button
              onClick={() => change({ physical: 0 })}
              className="text-xs font-mono text-cyber-text-dim hover:text-cyber-text transition-colors"
            >
              {t("Clear")}
            </button>
          </div>

          {/* Stun CM */}
          {!oneMonitor(saved) && (
            <div className="bg-cyber-card border border-cyber-border rounded-lg p-4">
              <div className="flex items-center justify-between mb-3">
                <h2 className="text-sm font-semibold text-cyber-heading font-mono">// {saved.ai ? t("Matrix") : t("Stun")}</h2>
                <span className="text-xs font-mono text-cyber-text-dim">
                  {stunFilled}/{stunBoxes}
                </span>
              </div>
              <div className="flex flex-wrap gap-1 mb-2">
                {Array.from({ length: stunBoxes }).map((_, i) => (
                  <button key={i} aria-label={t("Stun damage box {n}", { n: i + 1 })} onClick={() => toggleStun(i)}>
                    <ConditionBox filled={i < stunFilled} />
                  </button>
                ))}
              </div>
              <button
                onClick={() => change({ stun: 0 })}
                className="text-xs font-mono text-cyber-text-dim hover:text-cyber-text transition-colors"
              >
                {t("Clear")}
              </button>
            </div>
          )}

          {sr6 && <Reminders saved={saved} change={change} at={["Damage", "Healing"]} />}
          {play && play.paces.length > 0 && physFilled >= physBoxes && (
            <p className="text-xs font-mono text-cyber-red">{t("Dies at {n} boxes of Overflow", { n: play.overflow })}</p>
          )}

          {/* Wound modifier */}
          {woundMod < 0 && (
            <div className="bg-cyber-red-dim/20 border border-cyber-red/30 rounded p-3 text-center">
              <span className="text-cyber-red font-mono font-bold text-lg">{woundMod}</span>
              <p className="text-cyber-red text-xs font-mono">{t("wound modifier")}</p>
            </div>
          )}
        </div>

        {/* Column 2: Initiative + Edge */}
        <div className="space-y-4">
          {/* Initiative */}
          <div className="bg-cyber-card border border-cyber-border rounded-lg p-4">
            <h2 className="text-sm font-semibold text-cyber-heading font-mono mb-3">// {t("Initiative")}</h2>
            <div className="text-xs text-cyber-text-dim font-mono mb-3">
              {sr4 && `${t("Initiative")} `}{initiativeShown(saved.base.edition, initiative, here.dice)}
            </div>
            {places.length > 0 && (
              <select
                aria-label={t("Where initiative is rolled")}
                value={where}
                onChange={(e) => { setWhere(e.target.value); setInitScore(null); setTurn(NEW_TURN); }}
                className="w-full mb-3 bg-cyber-card border border-cyber-border rounded px-2 py-1 text-xs font-mono text-cyber-text"
              >
                <option value="">{t("Physical world")}</option>
                {places.map((i) => <option key={i.name} value={i.name}>{i.name === ASTRAL ? t(ASTRAL) : t("Matrix, {mode}", { mode: within(t(i.name)) })}</option>)}
              </select>
            )}
            <button
              onClick={() => rollInitiative()}
              className="w-full px-4 py-2 bg-cyber-green-dim hover:bg-cyber-green/20 border border-cyber-green-dim hover:border-cyber-green rounded text-sm font-mono text-cyber-green transition-all mb-3"
            >
              {t("Roll Initiative")}
            </button>
            {initScore !== null && (
              <div className="space-y-2">
                <div className="text-center">
                  <span className="text-2xl font-bold font-mono text-cyber-green" data-initiative>{Math.max(0, initScore - turn.paid + slowed)}</span>
                  <span className="text-cyber-text-dim text-sm font-mono ml-2">{t("score")}</span>
                  {slowed !== 0 && <p className="text-xs font-mono text-cyber-yellow">{t("{by} from statuses", { by: slowed })}</p>}
                </div>
                {!sr6 && <><div className="flex items-center justify-between">
                  <span className="text-xs text-cyber-text-dim font-mono">{t("Pass")}</span>
                  <div className="flex items-center gap-2">
                    <button
                      onClick={() => goToPass(Math.max(1, initPass - 1))}
                      className="w-6 h-6 border border-cyber-border rounded text-cyber-text-dim hover:text-cyber-text text-sm"
                    >
                      −
                    </button>
                    <span className="font-mono text-cyber-text w-4 text-center">{initPass}</span>
                    <button
                      onClick={() => goToPass(initPass + 1)}
                      className="w-6 h-6 border border-cyber-border rounded text-cyber-text-dim hover:text-cyber-text text-sm"
                    >
                      +
                    </button>
                  </div>
                </div>
                <div className="text-center">
                  <span className="text-lg font-bold font-mono text-cyber-blue">
                    {sr4 ? (initPass <= passes ? initScore : 0) : Math.max(0, scoreNow(initScore, turn, initPass))}
                  </span>
                  <span className="text-cyber-text-dim text-xs font-mono ml-1">{t("this pass")}</span>
                </div></>}
              </div>
            )}
            {sr6 && <OnFoot saved={saved} />}
            {sr6 && <Reminders saved={saved} change={change} at={["Initiative", "Movement"]} />}
          </div>

          {/* Edge */}
          {sr6 ? <Edge saved={saved} nextDice={nextDice} setNextDice={setNextDice} busy={loading} change={change} apply={apply} addInitiative={initScore === null ? null : (by) => setInitScore((s) => (s ?? 0) + by)}>
            <EdgeBlocked saved={saved} />
            <Reminders saved={saved} change={change} at={["Edge"]} />
          </Edge> : <div className="bg-cyber-card border border-cyber-border rounded-lg p-4">
            <div className="flex items-center justify-between mb-3">
              <h2 className="text-sm font-semibold text-cyber-heading font-mono">// {t("Edge")}</h2>
              <span className="text-xs font-mono text-cyber-text-dim">
                {edgeRemaining}/{edgeMax}
              </span>
            </div>
            <div className="flex flex-wrap gap-1 mb-2">
              {Array.from({ length: edgeMax }).map((_, i) => (
                <button
                  key={i}
                  aria-label={t("Edge {n}", { n: i + 1 })}
                  onClick={() => change({ edge_spent: i < edgeSpent ? i : i + 1 })}
                >
                  <ConditionBox filled={i < edgeSpent} />
                </button>
              ))}
            </div>
            <button
              onClick={() => change({ edge_spent: 0 })}
              className="text-xs font-mono text-cyber-text-dim hover:text-cyber-text transition-colors"
            >
              {t("Reset")}
            </button>
            <EdgeUses
              sr4={sr4} rating={edgeMax} left={edgeRemaining} luck={luck} setLuck={setLuck} spend={(points) => spendEdge(points)} combat={saved.actions.some((a) => a.source === "RG")}
              passes={here.dice} rolled={initScore !== null} blitz={() => rollInitiative(true)}
              deadMan={() => {
                spendEdge();
                const pool = Math.max(0, attrs.body + attrs.willpower + lessDice);
                setRollResults((prev) => [...prev, rollPool(pool, `${t("Dead Man's Trigger")} (${pool})`, glitches)]);
              }}
              busy={loading} burn={() => void burnEdge()}
            />
          </div>}
        </div>

        {/* Column 3: Dice Roller */}
        <div className="bg-cyber-card border border-cyber-border rounded-lg p-4">
          <h2 className="text-sm font-semibold text-cyber-heading font-mono mb-3">// {t("Dice Roller")}</h2>
          <div className="flex items-center gap-2 mb-3">
            <input
              type="number"
              min={sr6 ? 1 : 0}
              max={30}
              value={dicePool}
              onChange={(e) => setDicePool(Math.max(sr6 ? 1 : 0, Math.min(30, Number(e.target.value))))}
              className="w-16 bg-cyber-card border border-cyber-border rounded px-2 py-1 text-sm font-mono text-center"
            />
            <span className="text-cyber-text-dim text-xs font-mono">{t("dice")}</span>
            <button
              onClick={() => rollDice()}
              className="px-4 py-1 bg-cyber-green-dim hover:bg-cyber-green/20 border border-cyber-green-dim hover:border-cyber-green rounded text-sm font-mono text-cyber-green transition-all"
            >
              {t("Roll")}
            </button>
          </div>
          {sr6 && <Check checked={wild} onChange={setWild}>{t("The next roll has a wild die (p. 48)")}</Check>}

          {rollResults.length > 0 && (
            <div ref={rollScrollRef} className="max-h-64 overflow-y-auto space-y-2 pr-1">
              {[...rollResults].reverse().map((r, i) => (
                <div key={i} className="bg-cyber-surface border border-cyber-border rounded p-2 space-y-1">
                  <div className="flex items-center justify-between">
                    <span className="text-xs font-mono text-cyber-text-dim truncate">{r.label}</span>
                    <span
                      className={`text-sm font-bold font-mono shrink-0 ml-1 ${
                        r.isCriticalGlitch
                          ? "text-cyber-red"
                          : r.isGlitch
                            ? "text-cyber-yellow"
                            : "text-cyber-green"
                      }`}
                    >
                      {r.sum ? r.hits : t("{n}h", { n: r.hits })}
                      {r.isCriticalGlitch ? ` ${t("CG")}` : r.isGlitch ? ` ${t("G")}` : ""}
                    </span>
                  </div>
                  <Dice of={r} />
                  {i === 0 && !sr6 && edgeRemaining > 0 && <EdgeOnRoll of={r} sr4={sr4} rating={edgeMax} glitches={glitches} done={better} />}
                </div>
              ))}
            </div>
          )}
        </div>
      </div>

      {sr6 && error && <p className="text-cyber-red text-xs font-mono mt-4">{error}</p>}
      {sr6 ? <PlayCard
        saved={saved}
        wounds={woundMod - (saved.sr6?.matrix.resonance?.sustaining ?? 0)}
        busy={loading}
        apply={(events) => void apply(events)}
        onRoll={(dice, label, wildly) => rollDice(label, dice, true, wildly)}
        onDamage={(id, boxes) => change({ vehicles: { ...condition.vehicles, [id]: boxes } })}
        change={change}
      /> : <>
      <Feeding saved={saved} busy={loading} apply={(events) => void apply(events)} />
      <Kept saved={saved} sustained={sustained} penalty={sustainMod} change={(sustained) => change({ sustained })} busy={loading} apply={apply} />
      <Casting
        saved={saved}
        wounds={lessDice}
        keep={keep}
        lucky={luck.next}
        roll={(dice, label) => rollDice(label, dice)}
      />
      <Preparations
        saved={saved}
        less={lessDice}
        busy={loading}
        made={condition.preparations ?? []}
        change={(preparations) => change({ preparations })}
        apply={apply}
        roll={(dice, label, edge) => rollDice(label, dice, edge).hits}
      />
      <Threading
        saved={saved}
        wounds={lessDice}
        keep={keep}
        lucky={luck.next}
        roll={(dice, label) => rollDice(label, dice)}
      />
      <div className="mt-4 bg-cyber-card border border-cyber-border rounded-lg p-4">
        <h2 className="text-sm font-semibold text-cyber-heading font-mono mb-3">// {t("Weapons")}</h2>
        {error && <p className="text-cyber-red text-xs font-mono mb-2">{error}</p>}
        <WeaponList arms={saved.arms} lucky={luck.next} wounds={lessDice} busy={loading} onRoll={(dice, label) => rollDice(label, dice)} onLoad={load} onHand={hand} />
      </div>
      {saved.actions.length > 0 && (
        <ActionCard
          saved={saved}
          turn={turn}
          score={initScore === null ? null : scoreNow(initScore, turn, initPass)}
          edge={edgeRemaining}
          wounds={lessDice}
          lucky={luck.next}
          doIt={(action, way) => {
            if (edgeOf(action) > 0) spendEdge(edgeOf(action));
            setTurn(act(turn, action, way));
          }}
          pay={(n) => setTurn(pay(turn, n))}
          takeBack={() => {
            if (!turn.before) return;
            if (turn.before.edge > 0) spendEdge(-turn.before.edge);
            setTurn(turn.before.turn);
          }}
          endTurn={() => {
            setTurn(NEW_TURN);
            setInitScore(null);
            setLuck({ ...NO_LUCK, next: luck.next });
          }}
          roll={(dice, label) => rollDice(label, dice)}
          defend={(melee, dice, label) => {
            rollDice(label, dice);
            if (melee) setTurn(defended(turn));
          }}
        />
      )}
      <div className="mt-4 bg-cyber-card border border-cyber-border rounded-lg p-4">
        <Shortcuts title={t("Other tests")} rolls={otherTests} roll={(r) => rollDice(`${r.name} (${r.pool})`, r.pool)} />
      </div>
      {sr5 && <Maneuvers saved={saved} wounds={lessDice} lucky={luck.next} roll={(dice, label) => rollDice(label, dice)} />}
      </>}
      {saved.ai && (
        <div className="mt-4 bg-cyber-card border border-cyber-border rounded-lg p-4">
          <HomeNode saved={saved} busy={loading} apply={(events) => void apply(events)} />
        </div>
      )}
      {(saved.matrix.devices.length > 0 || saved.matrix.pools.length > 0) && (
        <div className="mt-4 bg-cyber-card border border-cyber-border rounded-lg p-4">
          <h2 className="text-sm font-semibold text-cyber-heading font-mono mb-3">// {t("Matrix")}</h2>
          <MatrixCard
            saved={saved}
            wounds={lessDice}
            busy={loading}
            apply={(events) => void apply(events)}
            onRoll={(dice, label) => rollDice(label, dice)}
            lucky={luck.next && !sr6}
            damage={condition.matrix}
            onDamage={(id, boxes) => change({ matrix: { ...condition.matrix, [id]: boxes } })}
            noise={noiseLeft(noise, reduction)}
            defending={defending(turn)}
          >
            {sr5 && <Matrix5 saved={saved} change={(sr5_matrix) => change({ sr5_matrix })} sum={addUp} />}
          </MatrixCard>
        </div>
      )}
      {saved.critter.powers.length > 0 && (
        <div className="mt-4 bg-cyber-card border border-cyber-border rounded-lg p-4">
          <h2 className="text-sm font-semibold text-cyber-heading font-mono mb-3">// {t("Critter Powers")}</h2>
          <PowerLines powers={saved.critter.powers} />
        </div>
      )}
      {saved.drugs.length > 0 && (
        <div className="mt-4 bg-cyber-card border border-cyber-border rounded-lg p-4">
          <h2 className="text-sm font-semibold text-cyber-heading font-mono mb-3">// {t("Drugs")}</h2>
          <DrugList drugs={saved.drugs} busy={loading} apply={(events) => void apply(events)} />
          {sr6 && <Reminders saved={saved} change={change} at={["Drugs"]} />}
        </div>
      )}
      {!sr6 && <Habits saved={saved} busy={loading} apply={(events) => void apply(events)} onRoll={(dice, label) => rollDice(label, dice)} />}
      {saved.vehicles.length > 0 && (
        <div className="mt-4 bg-cyber-card border border-cyber-border rounded-lg p-4 space-y-3">
          <h2 className="text-sm font-semibold text-cyber-heading font-mono">// {t("Vehicles")}</h2>
          {sr5 && <Consoles saved={saved} busy={loading} apply={(events) => void apply(events)} />}
          {saved.vehicles.map((v) => {
            const name = vehicleShown(v.name);
            const hit = condition.matrix[v.item_id] ?? 0;
            const left = noiseLeft(noise, v.noise_reduction ?? reduction);
            const filled = condition.vehicles[v.item_id] ?? v.damage;
            const fill = (boxes: number) => change({ vehicles: { ...condition.vehicles, [v.item_id]: boxes } });
            return (
              <VehicleCard key={v.item_id} vehicle={v} onRoll={rollDice} busy={loading} onLoad={load} left={(pool) => vehicleDice(pool, lessDice, left)}>
                <div className="flex flex-wrap items-center gap-1">
                  {Array.from({ length: v.condition_monitor }).map((_, i) => (
                    <button
                      key={i}
                      onClick={() => fill(filled === i + 1 ? i : i + 1)}
                      aria-label={t("{name}: damage box {n}", { name: vehicleShown(v.name), n: i + 1 })}
                    >
                      <ConditionBox filled={i < filled} />
                    </button>
                  ))}
                  <span className="ml-2 text-xs font-mono text-cyber-text-dim">
                    {filled}/{v.condition_monitor}
                    {filled >= v.condition_monitor && ` ${t("wrecked")}`}
                  </span>
                </div>
                {v.matrix_monitor !== null && (
                  <div className="flex flex-wrap items-center gap-1">
                    <span className="mr-1 text-xs font-mono text-cyber-text-dim">{t("Matrix damage")}</span>
                    {Array.from({ length: v.matrix_monitor }).map((_, i) => (
                      <button
                        key={i}
                        onClick={() => change({ matrix: { ...condition.matrix, [v.item_id]: hit === i + 1 ? i : i + 1 } })}
                        aria-label={t("{name}: Matrix damage box {n}", { name, n: i + 1 })}
                      >
                        <ConditionBox filled={i < hit} />
                      </button>
                    ))}
                    <span className="ml-2 text-xs font-mono text-cyber-text-dim">
                      {hit}/{v.matrix_monitor}
                      {hit >= v.matrix_monitor && ` ${t("destroyed")}`}
                    </span>
                  </div>
                )}
                {v.initiative && (
                  <div className="flex flex-wrap items-center gap-2 text-xs font-mono text-cyber-text-dim">
                    {t("Initiative by itself")}
                    <button
                      onClick={() => {
                        const { score, dice } = v.initiative!;
                        const label = `${name}: ${t("Initiative")}`;
                        const r = sr4 ? rollPool(score, label, glitches) : rollSum(dice, label);
                        setRollResults((prev) => [...prev, r]);
                        setFlying({ ...flying, [v.item_id]: score + r.hits });
                      }}
                      aria-label={t("Roll Initiative of {name}", { name })}
                      className="text-cyber-green font-bold hover:underline"
                    >
                      {initiativeShown(saved.base.edition, v.initiative.score, v.initiative.dice)}
                    </button>
                    {flying[v.item_id] !== undefined && <span data-flying className="text-cyber-green font-bold">{flying[v.item_id]}</span>}
                  </div>
                )}
                {sr5 && v.drone && <Slaving vehicle={v} name={name} saved={saved} busy={loading} apply={(events) => void apply(events)} />}
              </VehicleCard>
            );
          })}
        </div>
      )}

      {/* Quick stats bar */}
      <div className="mt-4 bg-cyber-card border border-cyber-border rounded-lg p-3">
        <div className="flex flex-wrap gap-4 text-xs font-mono">
          {(
            [
              ["BOD", attrs.body],
              ["AGI", attrs.agility],
              ["REA", attrs.reaction],
              ["STR", attrs.strength],
              ["WIL", attrs.willpower],
              ["LOG", attrs.logic],
              ["INT", attrs.intuition],
              ["CHA", attrs.charisma],
              ["EDG", attrs.edge],
              ...(attrs.magic != null ? [["MAG", attrs.magic] as [string, number]] : []),
              ...(attrs.depth != null ? [["DEP", attrs.depth] as [string, number]] : []),
              ...(attrs.resonance != null ? [["RES", attrs.resonance] as [string, number]] : []),
            ] as [string, number][]
          ).map(([label, val]) => (
            <span key={label} className="text-cyber-text-dim">
              {t(label)} <span className="text-cyber-text font-bold">{val}</span>
            </span>
          ))}
          {woundMod < 0 && (
            <span className="text-cyber-red">
              {rich("Wound {dice}", { dice: <span className="font-bold">{woundMod}</span> })}
            </span>
          )}
        </div>
        <div className="mt-3"><MovementLines saved={saved} />
          <LoadLine saved={saved} /></div>
      </div>
    </div>
  );
}
