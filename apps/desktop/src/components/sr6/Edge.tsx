import { About } from "../BookText";
import { useEffect, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { ComputedCharacter, Condition, LedgerEvent, Sr6EdgeUse } from "../../store/types";
import { fmtErr } from "../../utils";
import { edgeCost, edgeForbidden, edgeNow, gainEdge, noMoreEdge, withEdge } from "./edgeRules";
import { Check, Stepper as Count } from "../magic/parts";
import { button, field, pageShown, Stepper } from "./ui";
import { k, name, t, tn } from "../../lang";

const small = "text-xs font-mono text-cyber-text-dim";
const WHEN: Record<Sr6EdgeUse["when"], string> = { before: k("before the roll"), after: k("after the roll"), any: "" };

interface Props {
  saved: ComputedCharacter;
  busy: boolean;
  change: (part: Partial<Condition>) => void;
  apply: (events: LedgerEvent[]) => void;
  /** null: initiative wasn't rolled yet. */
  addInitiative: ((by: number) => void) | null;
  /** Dice more or fewer for the next roll, where Edge can be dice. */
  nextDice: number;
  setNextDice: (dice: number) => void;
  children?: ReactNode;
}

/** Edge rises and falls in play. It starts at the attribute. */
export default function Edge(props: Props) {
  const { saved, change, nextDice, setNextDice } = props;
  const { most, per_test: perTest, by_scene: byScene, bank, as_dice: asDice } = saved.sr6!.edge;
  const [open, setOpen] = useState(false);
  const { condition } = saved;
  const attribute = saved.computed_attributes.edge;
  const edge = edgeNow(attribute, condition);
  const full = noMoreEdge(saved);
  const forbidden = edgeForbidden(saved);
  const round = condition.edge_round ?? 0;
  const banked = condition.edge_bank ?? 0;
  const fresh = { ...withEdge(attribute, attribute), edge_round: 0, edge_bank: 0 };
  const square = "w-8 h-8 border border-cyber-border rounded text-cyber-text hover:border-cyber-green disabled:opacity-30";
  const link = "text-xs font-mono text-cyber-text-dim hover:text-cyber-text disabled:opacity-40";
  return (
    <div className="bg-cyber-card border border-cyber-border rounded-lg p-4 space-y-3">
      <h2 className="text-sm font-semibold text-cyber-heading font-mono">// {t("Edge")}</h2>
      <div className="flex items-center gap-4">
        <button aria-label={t("Spend Edge")} disabled={edge <= 0 || forbidden !== ""} title={forbidden} onClick={() => change(withEdge(attribute, edge - 1))} className={square}>−</button>
        <span className="text-2xl font-bold font-mono text-cyber-green" data-edge>{edge}</span>
        <button aria-label={t("Gain Edge")} disabled={full !== ""} title={full} onClick={() => change(gainEdge(saved))} className={square}>+</button>
        <span className={small}>{t("of {attribute}", { attribute })}</span>
      </div>
      <p className={small}>{perTest ? t("Gained for this test: {round} of {most}", { round, most }) : t("Gained this round: {round} of {most}", { round, most })}</p>
      {bank && (
        <div className={`${small} flex items-center gap-2`} title={t("Anyone in the team can spend it with a Minor Action, until the round ends")}>
          <span>{t("In the team's bank")}</span>
          <Count name={t("Edge in the bank")} value={banked} min={0} max={99} onChange={(edge_bank) => change({ edge_bank })} />
        </div>
      )}
      {asDice && (
        <div className="flex flex-wrap items-center gap-2">
          <button className={button} disabled={round >= most || forbidden !== ""} onClick={() => { change({ edge_round: round + 1 }); setNextDice(nextDice + 1); }}>{t("A die instead of Edge")}</button>
          {nextDice !== 0 && <span className="text-xs font-mono text-cyber-yellow" data-next-dice={nextDice}>{t("Next roll: {dice} dice", { dice: `${nextDice > 0 ? "+" : ""}${nextDice}` })}</span>}
        </div>
      )}
      <div className="flex flex-wrap gap-x-4 gap-y-1">
        {perTest && <button className={link} disabled={round === 0} onClick={() => change({ edge_round: 0 })}>{t("New test")}</button>}
        <button className={link} disabled={round === 0 && banked === 0} onClick={() => change({ edge_round: 0, edge_bank: 0 })}>{t("New round")}</button>
        <button
          className={link}
          title={t("What is above the attribute goes away, and nothing comes back")}
          onClick={() => change({ ...withEdge(attribute, Math.min(edge, attribute)), edge_round: 0, edge_bank: 0 })}
        >
          {t("End of confrontation")}
        </button>
        <button className={link} onClick={() => change(fresh)}>{byScene ? t("New scene") : t("New session")}</button>
      </div>
      <button aria-expanded={open} onClick={() => setOpen(!open)} className="text-xs font-mono text-cyber-heading hover:text-cyber-green">
        {open ? "▲" : "▼"} {t("What to spend it on")}
      </button>
      {open && <Uses {...props} attribute={attribute} edge={edge} forbidden={forbidden} />}
      {props.children}
    </div>
  );
}

interface Now {
  attribute: number;
  edge: number;
  /** Why none can be spent, or "". */
  forbidden: string;
}

function Uses(props: Props & Now) {
  const [uses, setUses] = useState<Sr6EdgeUse[] | null>(null);
  const [search, setSearch] = useState("");
  const [error, setError] = useState("");
  const [bank, setBank] = useState(false);
  const banked = props.saved.condition.edge_bank ?? 0;
  useEffect(() => {
    invoke<Sr6EdgeUse[]>("list_sr6_edge").then(setUses).catch((err) => setError(fmtErr(err)));
  }, []);
  if (error) return <p className="text-xs text-cyber-red">{error}</p>;
  if (!uses) return null;
  if (uses.length === 0) return <p className="text-xs text-cyber-yellow">{t("This game data was made without them. Build it again.")}</p>;
  const { matrix, edge: rules } = props.saved.sr6!;
  const has: Record<string, boolean> = { "Matrix Edge": matrix.edge_actions, Resonance: matrix.resonance !== null, "Optional rule": rules.actions };
  // Those that this character can never use only take room.
  const wanted = search.trim().toLowerCase();
  const about = (u: Sr6EdgeUse) => [name("", u.name), name("", u.with), u.summary].some((text) => text.toLowerCase().includes(wanted));
  const mine = uses.filter((u) => u.needs.every((n) => has[n]) && about(u));
  return (
    <div className="space-y-2">
      <p className={small}>{t("One of these for each action, though the same one can count several times.")}</p>
      {rules.bank && banked > 0 && <Check checked={bank} onChange={setBank}>{t("Paid from the bank, with a Minor Action")}</Check>}
      <input value={search} onChange={(e) => setSearch(e.target.value)} placeholder={t("Search uses of Edge")} aria-label={t("Search uses of Edge")} className={`${field} w-full`} />
      {[...new Set(mine.map((u) => u.group))].map((group) => (
        <div key={group}>
          <p className="text-xs font-mono text-cyber-blue">{name("", group)}</p>
          {mine.filter((u) => u.group === group).map((u) => <Use key={u.name} use={u} {...props} edge={bank && banked > 0 ? banked : props.edge} banked={bank && banked > 0} />)}
        </div>
      ))}
    </div>
  );
}

/** `banked`: `edge` is what the team has, not this character. */
function Use({ use: u, saved, busy, attribute, edge, banked, forbidden, change, apply, addInitiative, nextDice, setNextDice }: Props & Now & { use: Sr6EdgeUse; banked: boolean }) {
  const [times, setTimes] = useState(1);
  const [sure, setSure] = useState(false);
  const { condition } = saved;
  const shown = name("", u.name);
  const each = edgeCost(saved, u);
  // A technique can have a condition, so the full price stays.
  const prices = [...new Set([each, u.cost])];
  const healed = u.does === "stun" || u.does === "physical" ? condition[u.does] : null;
  const useless = healed !== null ? healed < u.amount * times : u.does === "initiative" && !addInitiative;
  const spend = (cost: number, dice = false) => {
    if (dice) setNextDice(nextDice - cost);
    change({
      ...(dice ? {} : banked ? { edge_bank: edge - cost } : withEdge(attribute, edge - cost)),
      ...(healed !== null && { [u.does as string]: Math.max(0, healed - u.amount * times) }),
    });
    if (u.does === "initiative") addInitiative?.(u.amount * times);
    setTimes(1);
  };
  const burn = () => {
    const { edge: rank } = saved.base.attributes;
    apply([
      { AttributeImproved: { attribute: "edge", from: rank, to: rank - 1, karma_cost: 0 } },
      { ConditionChanged: { now: { ...condition, ...withEdge(attribute - 1, 0) } } },
    ]);
    setSure(false);
  };
  return (
    <div className="border-t border-cyber-border py-1.5" data-edge-use={each}>
      <div className="flex flex-wrap items-center gap-2 text-sm">
        <span className="flex-1 text-cyber-text">{shown}<About of={{ kinds: "edge/uses", name: u.name }} /></span>
        {u.many && (
          <Stepper name={shown} unit={t("times")} value={times} least={1} canRaise={each * (times + 1) <= edge} onChange={(by) => setTimes(times + by)} />
        )}
        {!u.burn ? prices.map((price) => {
          const cost = price * times;
          return (
            <button key={price} disabled={cost > edge || useless || forbidden !== ""} title={forbidden} onClick={() => spend(cost)} aria-label={t("Spend {cost} Edge: {name}", { cost, name: shown })} className={button}>{t("{cost} Edge", { cost })}</button>
          );
        }) : null}
        {!u.burn && saved.sr6!.edge.as_dice && (
          <button disabled={useless || forbidden !== ""} onClick={() => spend(each * times, true)} aria-label={t("Pay {cost} dice: {name}", { cost: each * times, name: shown })} className={button}>{tn(each * times, "{n} die", "{n} dice")}</button>
        )}
        {!u.burn ? null : sure ? (
          <>
            <button disabled={busy} onClick={burn} aria-label={t("Really burn Edge: {name}", { name: shown })} className={button}>{t("Lose a point for good")}</button>
            <button onClick={() => setSure(false)} aria-label={t("Don't burn Edge")} className={button}>{t("No")}</button>
          </>
        ) : (
          <button disabled={busy || saved.base.attributes.edge < 1} onClick={() => setSure(true)} aria-label={t("Burn Edge: {name}", { name: shown })} className={button}>{t("Burn")}</button>
        )}
      </div>
      <p className={small}>{[u.with && t("with {name}", { name: name("", u.with) }), WHEN[u.when] && t(WHEN[u.when]), u.summary, each < u.cost && t("cheaper by a martial arts technique"), `${u.source} ${pageShown(u.page)}`].filter(Boolean).join(" · ")}</p>
    </div>
  );
}
