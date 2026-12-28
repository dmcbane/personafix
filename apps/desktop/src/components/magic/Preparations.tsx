import { useState } from "react";
import type { ComputedCharacter, LedgerEvent, Preparation } from "../../store/types";
import { makingLimit, physicalDrain, potency, potencyAfter, TRIGGERS, triggersFor, type Trigger } from "../../preparations";
import { lasts } from "./Kept";
import Why from "../place/Why";
import { Button, Count, FIELD, Line, Text } from "./parts";
import { k, name, t } from "../../lang";

const TRIGGER_NAMES: Record<Trigger, string> = { Command: k("On command"), Contact: k("On contact"), Time: k("After a time") };
const SPELLS = "spells/spells";

interface Props {
  saved: ComputedCharacter;
  /** Dice lost to wounds and the like. */
  less: number;
  busy: boolean;
  made: Preparation[];
  change: (made: Preparation[]) => void;
  apply: (events: LedgerEvent[]) => Promise<boolean>;
  /** The hits. `edge`: Edge may go into it. */
  roll: (dice: number, label: string, edge: boolean) => number;
}

/** SR5: making alchemical preparations and setting them off (core p. 304-306). */
export default function Preparations(props: Props) {
  const { saved, made } = props;
  if (saved.base.edition !== "SR5" || (made.length === 0 && !saved.base.spells.some((s) => s.alchemical))) return null;
  return (
    <div className="mt-4 bg-cyber-card border border-cyber-border rounded-lg p-4 space-y-3">
      <h2 className="text-sm font-semibold text-cyber-heading font-mono">// {t("Preparations")}</h2>
      <Why test="magic" />
      <Make {...props} />
      {made.map((p) => <Made key={p.id} one={p} {...props} />)}
    </div>
  );
}

function Make({ saved, less, busy, made, change, apply, roll }: Props) {
  const spells = saved.base.spells.filter((s) => s.alchemical);
  const [id, setId] = useState("");
  const [wanted, setForce] = useState(Math.max(1, saved.magic.magician));
  const [picked, setTrigger] = useState<Trigger>("Command");
  const [from, setFrom] = useState("");
  const [drams, setDrams] = useState(0);
  const [result, setResult] = useState<{ hits: number; against: number } | null>(null);
  const spell = spells.find((s) => s.id === id) ?? spells[0];
  const casting = saved.magic.spells.find((c) => c.id === spell?.id);
  if (!spell || !casting) return null;

  const force = Math.min(Math.max(1, 2 * saved.magic.magician), wanted);
  const triggers = triggersFor(spell.category);
  const trigger = triggers.includes(picked) ? picked : triggers[0];
  const stocks = saved.magic.reagents ?? [];
  const stock = stocks.find((r) => r.item_id === from) ?? stocks[0];
  const used = stock ? Math.min(drams, Math.floor(stock.drams)) : 0;
  const limit = makingLimit(force, stock ? (used * stock.strength) / stock.drams : 0);
  const drain = casting.drain_by_force[force - 1];
  const shown = name(SPELLS, spell.name);

  const make = async () => {
    if (used > 0 && !(await apply([{ ItemChanged: { item_id: stock.item_id, item_name: stock.name, change: { quantity: stock.drams - used }, nuyen: 0, karma: 0 } }]))) return;
    setDrams(0);
    const hits = roll(Math.max(0, (casting.pool ?? 0) + less), t("Alchemy: {name}", { name: shown }), true);
    setResult({ hits, against: roll(force, t("Force of the preparation"), false) });
  };
  const strong = result ? potency(result.hits, limit, result.against) : 0;
  const keep = () => {
    change([...made, { id: crypto.randomUUID(), name: spell.name, category: spell.category, force, potency: strong, trigger, hours: 0 }]);
    setResult(null);
  };
  const set = <T,>(to: (value: T) => void) => (value: T) => {
    setResult(null);
    to(value);
  };
  return (
    <div className="space-y-2 text-xs font-mono text-cyber-text-dim" data-make-preparation>
      <div className="flex flex-wrap items-center gap-3">
        <select aria-label={t("Spell to prepare")} value={spell.id} onChange={(e) => set(setId)(e.target.value)} className={FIELD}>
          {spells.map((s) => <option key={s.id} value={s.id}>{name(SPELLS, s.name)}</option>)}
        </select>
        <Count label={t("Force")} value={force} min={1} max={Math.max(1, 2 * saved.magic.magician)} onChange={set(setForce)} />
        <select aria-label={t("Trigger")} value={trigger} onChange={(e) => set(setTrigger)(e.target.value as Trigger)} className={FIELD}>
          {triggers.map((one) => <option key={one} value={one}>{t(TRIGGER_NAMES[one])}</option>)}
        </select>
        {stock && !result && (
          <>
            {stocks.length > 1 && (
              <select aria-label={t("Reagents")} value={stock.item_id} onChange={(e) => setFrom(e.target.value)} className={FIELD}>
                {stocks.map((r) => <option key={r.item_id} value={r.item_id}>{name("gear/gears", r.name)}</option>)}
              </select>
            )}
            <Count label={t("Drams of reagents")} value={used} min={0} max={Math.floor(stock.drams)} onChange={setDrams} />
          </>
        )}
        {!result && (
          <Button label={t("Make the preparation")} onClick={() => void make()} disabled={busy || casting.pool === null || limit < 1}>
            {casting.pool === null ? t("needs {skill}", { skill: name("skills/skills", casting.skill) }) : t("Make it ({n} dice, limit {limit})", { n: Math.max(0, casting.pool + less), limit })}
          </Button>
        )}
      </div>
      {result ? (
        <Result result={result} setResult={setResult} strong={strong} keep={keep}
          drain={(drain === undefined ? "" : physicalDrain(result.hits, limit, saved.magic.magician) ? t("{n} Physical", { n: drain + TRIGGERS[trigger] }) : t("{n} Stun", { n: drain + TRIGGERS[trigger] }))} />
      ) : (
        <Text>
          {t("It takes {n} minutes.", { n: force })} {drain !== undefined && t("Drain {n}, with the trigger.", { n: drain + TRIGGERS[trigger] })}
        </Text>
      )}
    </div>
  );
}

function Result({ result, setResult, strong, keep, drain }: { result: { hits: number; against: number }; setResult: (to: { hits: number; against: number } | null) => void; strong: number; keep: () => void; drain: string }) {
  return (
    <div className="flex flex-wrap items-center gap-3">
      <Count label={t("Hits")} value={result.hits} min={0} max={99} onChange={(hits) => setResult({ ...result, hits })} />
      <Count label={t("Hits against it")} value={result.against} min={0} max={99} onChange={(against) => setResult({ ...result, against })} />
      <span className={strong > 0 ? "text-cyber-green" : "text-cyber-red"}>{strong > 0 ? t("Potency {n}", { n: strong }) : t("It failed")}</span>
      {drain && <span>{t("Drain to resist: {drain}", { drain })}</span>}
      {strong > 0 && <Button label={t("Keep the preparation")} onClick={keep}>{t("Keep the preparation")}</Button>}
      <Button label={t("Done with it")} onClick={() => setResult(null)}>{t("Close")}</Button>
    </div>
  );
}

function Made({ one: p, saved, busy, made, change, roll }: Props & { one: Preparation }) {
  const shown = name(SPELLS, p.name);
  const now = potencyAfter(p.potency, p.hours);
  const spell = saved.base.spells.find((s) => s.name === p.name);
  const drop = () => change(made.filter((o) => o.id !== p.id));
  const release = () => {
    roll(now + p.force, t("{name}, limit {limit}", { name: shown, limit: p.force }), false);
    drop();
  };
  const trigger = p.trigger in TRIGGER_NAMES ? t(TRIGGER_NAMES[p.trigger as Trigger]) : p.trigger;
  return (
    <Line name={shown} details={[t("Force {n}", { n: p.force }), t("Potency {n}", { n: now }), trigger, now > 0 && spell && lasts(spell.duration) ? t("lasts {n} minutes", { n: now }) : ""].filter(Boolean).join(" · ")}>
      <Count label={t("Hours since")} value={p.hours} min={0} max={3 * p.potency} onChange={(hours) => change(made.map((o) => (o.id === p.id ? { ...o, hours } : o)))} />
      <Button label={t("Set off {name}", { name: shown })} disabled={busy || now === 0} onClick={release}>{t("Set off ({n} dice)", { n: now + p.force })}</Button>
      <Button label={t("Drop {name}", { name: shown })} onClick={drop}>{t("Drop")}</Button>
    </Line>
  );
}
