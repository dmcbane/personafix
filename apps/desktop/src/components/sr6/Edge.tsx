import { useEffect, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { ComputedCharacter, Condition, LedgerEvent, Sr6EdgeUse } from "../../store/types";
import { fmtErr } from "../../utils";
import { edgeCost, edgeForbidden, edgeNow, gainEdge, MOST_A_ROUND, noMoreEdge, withEdge } from "./edgeRules";
import { button, field, pageShown, Stepper } from "./ui";
import { k, name, t } from "../../lang";

const small = "text-xs font-mono text-cyber-text-dim";
const WHEN: Record<Sr6EdgeUse["when"], string> = { before: k("before the roll"), after: k("after the roll"), any: "" };

interface Props {
  saved: ComputedCharacter;
  busy: boolean;
  change: (part: Partial<Condition>) => void;
  apply: (events: LedgerEvent[]) => void;
  /** null: initiative wasn't rolled yet. */
  addInitiative: ((by: number) => void) | null;
  children?: ReactNode;
}

/** Edge rises and falls in play. It starts at the attribute. */
export default function Edge(props: Props) {
  const { saved, change } = props;
  const [open, setOpen] = useState(false);
  const { condition } = saved;
  const attribute = saved.computed_attributes.edge;
  const edge = edgeNow(attribute, condition);
  const full = noMoreEdge(saved);
  const forbidden = edgeForbidden(saved);
  const round = condition.edge_round ?? 0;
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
      <p className={small}>{t("Gained this round: {round} of {most}", { round, most: MOST_A_ROUND })}</p>
      <div className="flex flex-wrap gap-x-4 gap-y-1">
        <button className={link} disabled={round === 0} onClick={() => change({ edge_round: 0 })}>{t("New round")}</button>
        <button
          className={link}
          title={t("What is above the attribute goes away, and nothing comes back")}
          onClick={() => change({ ...withEdge(attribute, Math.min(edge, attribute)), edge_round: 0 })}
        >
          {t("End of confrontation")}
        </button>
        <button className={link} onClick={() => change({ ...withEdge(attribute, attribute), edge_round: 0 })}>{t("New session")}</button>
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
  useEffect(() => {
    invoke<Sr6EdgeUse[]>("list_sr6_edge").then(setUses).catch((err) => setError(fmtErr(err)));
  }, []);
  if (error) return <p className="text-xs text-cyber-red">{error}</p>;
  if (!uses) return null;
  if (uses.length === 0) return <p className="text-xs text-cyber-yellow">{t("This game data was made without them. Build it again.")}</p>;
  const { matrix } = props.saved.sr6!;
  const has: Record<string, boolean> = { "Matrix Edge": matrix.edge_actions, Resonance: matrix.resonance !== null };
  // Those that this character can never use only take room.
  const wanted = search.trim().toLowerCase();
  const about = (u: Sr6EdgeUse) => [name("", u.name), name("", u.with), u.summary].some((text) => text.toLowerCase().includes(wanted));
  const mine = uses.filter((u) => u.needs.every((n) => has[n]) && about(u));
  return (
    <div className="space-y-2">
      <p className={small}>{t("One of these for each action, though the same one can count several times.")}</p>
      <input value={search} onChange={(e) => setSearch(e.target.value)} placeholder={t("Search uses of Edge")} aria-label={t("Search uses of Edge")} className={`${field} w-full`} />
      {[...new Set(mine.map((u) => u.group))].map((group) => (
        <div key={group}>
          <p className="text-xs font-mono text-cyber-blue">{name("", group)}</p>
          {mine.filter((u) => u.group === group).map((u) => <Use key={u.name} use={u} {...props} />)}
        </div>
      ))}
    </div>
  );
}

function Use({ use: u, saved, busy, attribute, edge, forbidden, change, apply, addInitiative }: Props & Now & { use: Sr6EdgeUse }) {
  const [times, setTimes] = useState(1);
  const [sure, setSure] = useState(false);
  const { condition } = saved;
  const shown = name("", u.name);
  const each = edgeCost(saved, u);
  // A technique can have a condition, so the full price stays.
  const prices = [...new Set([each, u.cost])];
  const healed = u.does === "stun" || u.does === "physical" ? condition[u.does] : null;
  const useless = healed !== null ? healed < u.amount * times : u.does === "initiative" && !addInitiative;
  const spend = (cost: number) => {
    change({
      ...withEdge(attribute, edge - cost),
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
        <span className="flex-1 text-cyber-text">{shown}</span>
        {u.many && (
          <Stepper name={shown} unit={t("times")} value={times} least={1} canRaise={each * (times + 1) <= edge} onChange={(by) => setTimes(times + by)} />
        )}
        {!u.burn ? prices.map((price) => {
          const cost = price * times;
          return (
            <button key={price} disabled={cost > edge || useless || forbidden !== ""} title={forbidden} onClick={() => spend(cost)} aria-label={t("Spend {cost} Edge: {name}", { cost, name: shown })} className={button}>{t("{cost} Edge", { cost })}</button>
          );
        }) : sure ? (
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
