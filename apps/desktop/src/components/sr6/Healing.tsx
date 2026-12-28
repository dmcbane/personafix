import { useState } from "react";
import type { ComputedCharacter, Condition } from "../../store/types";
import type { RollResult } from "../DiceRoller";
import { Check, Count, Text } from "../magic/parts";
import { boxesFrom, stateDice } from "./states";
import { button, field } from "./ui";
import { t, tn } from "../../lang";

/** Patching someone up (p. 119): first aid within a minute, a medkit within an hour. */
export default function Healing({ saved, wounds, change, onRoll }: {
  saved: ComputedCharacter;
  wounds: number;
  change: (part: Partial<Condition>) => void;
  onRoll: (pool: number, label: string) => RollResult;
}) {
  const own = saved.sr6!.healing;
  const [medkit, setMedkit] = useState(false);
  const [alone, setAlone] = useState(false);
  const [rating, setRating] = useState(1);
  const [bare, setBare] = useState(false);
  const [self, setSelf] = useState(true);
  const [essence, setEssence] = useState(6);
  const [bioware, setBioware] = useState(0);
  const [implants, setImplants] = useState(false);
  const [hits, setHits] = useState(0);
  const [used, setUsed] = useState(0);
  // Optional rules of the Companion (p. 145): treating the implants, and bioware that does no harm.
  const ports = implants ? own.ports : null;
  const whole = (n: number) => Math.max(0, Math.floor(n + 1e-6));
  const usual = self ? own.threshold : whole(5 - essence - (own.bioware === null ? 0 : bioware));
  const threshold = ports ? (self ? ports.threshold : whole(essence)) : usual;
  const natural = self ? own.natural : essence >= 6;
  const left = Math.max(0, hits + (natural ? 1 : 0) - threshold - used);
  const base = medkit && alone ? rating + own.logic + (ports ? 2 : 0) : ports ? ports.pool : own.pool;
  const names = medkit && alone ? ["LOG"] : ["LOG", "Biotech"];
  const pool = base === null ? null : Math.max(0, base + wounds + stateDice(saved, names) - (!medkit && bare ? 2 : 0));
  const label = medkit ? t("Medkit") : t("First aid");
  const count = (n: number) => {
    setHits(n);
    setUsed(0);
  };
  const { physical, stun } = saved.condition;
  // p. 119: what is beyond the monitor heals first.
  const overflow = physical > saved.physical_condition_monitor + boxesFrom(saved, "BOD", saved.computed_attributes.body);
  const price = medkit ? 1 : 2;
  const heal = (part: Partial<Condition>, cost: number) => {
    change(part);
    setUsed(used + cost);
  };
  return (
    <details className="mt-4 bg-cyber-card border border-cyber-border rounded-lg p-4 text-sm">
      <summary className="cursor-pointer text-sm font-semibold text-cyber-heading font-mono">// {t("First aid and medkits")}</summary>
      <div className="mt-3 space-y-2">
        <div className="flex flex-wrap items-center gap-3">
          <select aria-label={t("Treatment")} value={medkit ? "medkit" : "aid"} onChange={(e) => { setMedkit(e.target.value === "medkit"); count(0); }} className={field}>
            <option value="aid">{t("First aid, within a minute")}</option>
            <option value="medkit">{t("Medkit, within an hour")}</option>
          </select>
          {medkit
            ? <Check checked={alone} onChange={setAlone}>{t("with its rating instead of Biotech")}</Check>
            : <Check checked={bare} onChange={setBare}>{t("without a kit: 2 dice less and no Edge")}</Check>}
          {medkit && alone && <Count label={t("Rating of the medkit")} value={rating} min={1} max={12} onChange={setRating} />}
        </div>
        <div className="flex flex-wrap items-center gap-3">
          <Check checked={self} onChange={(yes) => { setSelf(yes); count(0); }}>{t("This character is the patient")}</Check>
          {!self && (
            <label className="flex items-center gap-1 text-xs font-mono text-cyber-text-dim">
              {t("Essence of the patient")}
              <input
                type="number" min={0} max={6} step={0.1} value={essence}
                onChange={(e) => setEssence(Math.min(6, Math.max(0, Number(e.target.value))))}
                className={`${field} w-20`}
              />
            </label>
          )}
          {!self && own.bioware !== null && (
            <label className="flex items-center gap-1 text-xs font-mono text-cyber-text-dim">
              {t("Essence in bioware")}
              <input
                type="number" min={0} max={6} step={0.1} value={bioware}
                onChange={(e) => setBioware(Math.min(6, Math.max(0, Number(e.target.value))))}
                className={`${field} w-20`}
              />
            </label>
          )}
          {own.ports && <Check checked={implants} onChange={(yes) => { setImplants(yes); count(0); }}>{t("treating the implants")}</Check>}
          <Text>{t("Threshold {n}", { n: threshold })}{natural && ` · ${t("a hit more, as nothing was ever put in")}`}</Text>
        </div>
        <div className="flex flex-wrap items-center gap-3">
          {pool === null
            ? <Text>{t("The character can't do this alone.")}</Text>
            : <button disabled={pool === 0} onClick={() => count(onRoll(pool, `${label} (${pool})`).hits)} className={button}>{label} ({pool})</button>}
          <Count label={t("Hits of the treatment")} value={hits} max={40} onChange={count} />
          <span className="text-xs font-mono text-cyber-green" data-healing={left}>
            {medkit
              ? tn(left, "heals {n} box", "heals {n} boxes")
              : t("heals {stun} of Stun, or {physical} of Physical", { stun: left, physical: Math.floor(left / 2) })}
          </span>
          {self && (
            <>
              <button disabled={left < 1 || stun < 1 || overflow} onClick={() => heal({ stun: stun - 1 }, 1)} className={button}>{t("Heal a box of Stun")}</button>
              <button disabled={left < price || physical < 1} onClick={() => heal({ physical: physical - 1 }, price)} className={button}>{t("Heal a box of Physical")}</button>
            </>
          )}
        </div>
        <Text>
          {t("Each works once for the same injuries, and not on Stun from drain.")} {medkit && t("It uses up one supply.")} {t("Someone with Biotech at the bedside gives 2 dice to natural recovery (p. 120).")}
        </Text>
      </div>
    </details>
  );
}
