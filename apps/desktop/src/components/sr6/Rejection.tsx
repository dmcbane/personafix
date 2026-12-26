import type { AtRisk, LedgerEvent, Sr6Infected } from "../../store/types";
import { Button, Line, Text } from "../magic/parts";
import { hurt } from "./damage";
import type { PowersProps } from "./Powers";
import { anything, t } from "../../lang";

/** Hits for the body to keep an implant, and what its drugs cost a month (Companion p. 105). */
const THRESHOLD = 3;
const DRUGS = 100;

/** What is known about an implant is kept with the states. */
const key = (item: AtRisk) => `virus:${item.id}`;
const KEPT = 1;
const REJECTED = 2;

/** What the virus does to augmentations that were there before it. */
export default function Rejection({ saved, infected, busy, apply, change, roll }: PowersProps & { infected: Sr6Infected }) {
  const states = saved.condition.states ?? {};
  const state = (r: AtRisk) => states[key(r)] ?? (r.harm === "rejected" ? REJECTED : 0);
  const open = infected.at_risk.filter((r) => state(r) === 0);
  const rejected = infected.at_risk.filter((r) => state(r) === REJECTED);
  const known = (r: AtRisk, value: number): LedgerEvent =>
    ({ ConditionChanged: { now: { ...saved.condition, states: { ...states, [key(r)]: value } } } });
  const shown = (r: AtRisk) => anything(r.name);
  const harm = (r: AtRisk) => {
    const own = { item_id: r.id, item_name: r.name, nuyen: 0 };
    if (r.harm === "lost") return apply([{ ItemRemoved: { ...own, reason: "Lost to the infection" } }]);
    if (r.harm === "worse") return apply([{ ItemChanged: { ...own, change: { rating: r.rating - 1 }, karma: 0 } }, known(r, KEPT)]);
    const { hits } = roll(infected.acceptance, `${t("Keep {name}", { name: shown(r) })} (${infected.acceptance})`);
    apply([known(r, hits >= THRESHOLD ? KEPT : REJECTED)]);
  };
  if (open.length === 0 && rejected.length === 0) return null;
  return (
    <div className="mb-3">
      <h3 className="text-cyber-blue font-mono text-xs font-semibold mb-2">{t("Augmentations and the virus")}</h3>
      {open.map((r) => (
        <Line key={r.id} name={shown(r)}>
          <Button label={t("Virus: {name}", { name: shown(r) })} disabled={busy} onClick={() => harm(r)}>
            {r.harm === "worse" ? t("Loses a point of rating") : r.harm === "lost" ? t("Is lost") : t("Roll {dice} dice, {hits} hits keep it", { dice: infected.acceptance, hits: THRESHOLD })}
          </Button>
        </Line>
      ))}
      {rejected.map((r) => (
        <Line key={r.id} name={shown(r)} details={t("rejected by the body")}>
          <Button label={t("Take out {name}", { name: shown(r) })} disabled={busy} onClick={() => apply([{ ItemRemoved: { item_id: r.id, item_name: r.name, nuyen: 0, reason: "Rejected by the body" } }])}>
            {t("Take it out")}
          </Button>
        </Line>
      ))}
      {rejected.length > 0 && (
        <div className="flex flex-wrap items-center gap-3 mt-2">
          <Button onClick={() => change(hurt(saved, rejected.length, true))}>{t("A day passes: {n} Physical", { n: rejected.length })}</Button>
          <Button disabled={busy || saved.nuyen < DRUGS} onClick={() => apply([{ NuyenSpent: { amount: DRUGS, description: "Immunosuppressants for a month" } }])}>
            {t("A month of immunosuppressants ({cost}¥)", { cost: DRUGS })}
          </Button>
          <Text>{t("They stop the damage, and take 2 dice from resisting diseases.")}</Text>
        </div>
      )}
    </div>
  );
}
