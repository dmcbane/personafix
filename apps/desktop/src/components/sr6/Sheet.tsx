import { About } from "../BookText";
import { useState } from "react";
import { cameWith, qualityLabel, qualityShown } from "../../store/helpers";
import { canLeave, priceInPlay, atTable, rulesOf } from "../../store/sr6Qualities";
import type { ComputedCharacter, Condition, LedgerEvent, Quality } from "../../store/types";
import StatBox from "../SavedCharacterView/StatBox";
import type { RollResult } from "../DiceRoller";
import Unapplied from "../Unapplied";
import Powers from "./Powers";
import MagicPlay from "./MagicPlay";
import { sustainPenalty } from "./magicText";
import Dumpshock from "./Dumpshock";
import Matrix from "./Matrix";
import PathSteps from "./PathSteps";
import QualityPicker from "./QualityPicker";
import { Remember, Reminders, States, Tests } from "./Traits";
import { attackRating, defenseRating, stateDice } from "./states";
import { RemoveButton, row } from "./ui";
import { byLimb, LimbSkills, useLimb } from "./Limbs";
import Grapple from "./Grapple";
import { hasRule } from "../../store/houseRules";
import Addiction from "./Addiction";
import Healing from "./Healing";
import Vehicles from "./Vehicles";
import Weapons from "./Weapons";
import { anything, name, rich, said, t } from "../../lang";

export function sr6Stats({ sr6 }: ComputedCharacter): [string, string | number][] {
  if (!sr6) return [];
  return [
    [t("Defense Rating"), sr6.defense_rating],
    [t("Unarmed Attack Rating"), sr6.unarmed_attack_rating],
    ...(sr6.social_rating == null ? [] : [[t("Social Rating"), sr6.social_rating] as [string, number]]),
    // Companion p. 149
    ...(sr6.armor_stuns ? [[t("Physical to Stun / from blasts"), `${Math.floor(sr6.defense_rating / 8)} / ${Math.floor(sr6.defense_rating / 4)}`] as [string, string]] : []),
    [t("Major / Minor Actions"), `${sr6.major_actions} / ${sr6.minor_actions}`],
    [t("Lift / Overhead"), `${sr6.lift_kg} / ${sr6.lift_overhead_kg} kg`],
    ...sr6.limbs.map((l): [string, string] => [`${anything(l.name)}: ${t("AGI")} / ${t("STR")}`, `${l.agility} / ${l.strength}`]),
  ];
}

/** In play view, what stands in for the cards of weapons, magic and the Matrix. */
export function PlayCard({
  saved,
  wounds,
  busy,
  apply,
  onRoll,
  onDamage,
  change,
}: {
  saved: ComputedCharacter;
  wounds: number;
  busy: boolean;
  apply: (events: LedgerEvent[]) => void;
  onRoll: (pool: number, label: string, wild?: boolean) => RollResult;
  /** Saves how many boxes of a vehicle are filled. */
  onDamage: (id: string, boxes: number) => void;
  change: (part: Partial<Condition>) => void;
}) {
  const magic = saved.sr6?.magic ?? null;
  const { limb, list } = useLimb(saved);
  const sustained = sustainPenalty(magic, saved.condition.sustained ?? []);
  const hindered = wounds + sustained;
  const state = (attribute: string) => stateDice(saved, [attribute]);
  // Statuses change them for a while.
  const now = saved.sr6 && {
    ...saved,
    sr6: {
      ...saved.sr6,
      defense_rating: defenseRating(saved, saved.sr6.defense_rating),
      unarmed_attack_rating: attackRating(saved, "Melee", saved.sr6.unarmed_attack_rating) ?? 0,
    },
  };
  /** For resisting something: statuses that only hinder actions don't count. */
  const resisting = (attribute: string) => stateDice(saved, [attribute, "Resisting"]) - state(attribute);
  const elsewhere = ["Session", "Others", "Money", "Contacts"];
  if (!magic) elsewhere.push("Magic", "Astral");
  if (saved.drugs.length === 0) elsewhere.push("Drugs");
  return (
    <>
    <States saved={saved} change={change} roll={onRoll} hindered={hindered} />
    <Tests saved={saved} wounds={wounds} sustained={sustained} change={change} roll={onRoll} />
    <div className="mt-4 bg-cyber-card border border-cyber-border rounded-lg p-4 space-y-3">
      <h2 className="text-sm font-semibold text-cyber-heading font-mono">// {t("Combat")}</h2>
      <div className="grid grid-cols-2 sm:grid-cols-4 gap-2">
        {sr6Stats(now ?? saved).map(([label, value]) => <StatBox key={label} label={label} value={value} />)}
      </div>
      {list}
      {limb && <LimbSkills saved={saved} limb={limb} wounds={hindered + state("AGI")} onRoll={onRoll} />}
      <Weapons saved={saved} weapons={saved.sr6?.weapons ?? []} shift={byLimb(saved, limb)} wounds={hindered} busy={busy} apply={apply} onRoll={onRoll} playing />
      {saved.sr6?.grapple && <Grapple saved={saved} of={saved.sr6.grapple} wounds={hindered} onRoll={onRoll} />}
      <Vehicles saved={saved} wounds={hindered + state("REA")} busy={busy} apply={apply} onRoll={onRoll} damage={saved.condition.vehicles} onDamage={onDamage} playing />
      <Reminders saved={saved} change={change} at={["Attacks", "Vehicles"]} />
    </div>
    <div className="mt-4 bg-cyber-card border border-cyber-border rounded-lg p-4">
      <h2 className="text-sm font-semibold text-cyber-heading font-mono mb-3">// {t("Matrix")}</h2>
      <Matrix saved={saved} wounds={hindered + state("LOG")} resisting={resisting("LOG")} busy={busy} apply={apply} onRoll={onRoll} change={change} dumpshock={<Dumpshock saved={saved} change={change} roll={onRoll} />} />
      <Reminders saved={saved} change={change} at={["Matrix"]} />
    </div>
    {(saved.sr6?.play.paces.length ?? 0) > 0 && <Healing saved={saved} wounds={hindered} change={change} onRoll={onRoll} />}
    {hasRule(saved.base.build, "addiction_tests") && <Addiction saved={saved} busy={busy} hindered={hindered} apply={apply} roll={onRoll} />}
    <Powers saved={saved} wounds={hindered} busy={busy} apply={apply} change={change} roll={onRoll} />
    {magic && <MagicPlay saved={saved} magic={magic} wounds={wounds + state("MAG")} resisting={resisting("MAG")} busy={busy} apply={apply} change={change} roll={onRoll} />}
    <Remember saved={saved} change={change} places={elsewhere} />
    </>
  );
}


/** Gains and loses qualities in play. */
export function Qualities({
  saved,
  applying,
  apply,
}: {
  saved: ComputedCharacter;
  applying: boolean;
  apply: (event: LedgerEvent) => Promise<void>;
}) {
  const [open, setOpen] = useState(false);
  const [leaving, setLeaving] = useState<Quality | null>(null);
  const { qualities } = saved.base;
  const left = saved.total_karma_earned - saved.total_karma_spent;
  const inPlay = (q: Quality, removing: boolean) => priceInPlay(q, removing, saved.base);
  const arts = saved.sr6?.arts;
  const blocked = (q: Quality) => {
    if (qualities.some((own) => own.id === q.id)) return t("The character has it already.");
    // An infection comes whether it can be paid for or not.
    if (rulesOf(q).infection) return arts?.infected ? t("There can only be one kind of infection.") : "";
    return inPlay(q, false) > left ? t("Not enough karma.") : "";
  };
  return (
    <div className="bg-cyber-card border border-cyber-border rounded-lg p-4 mb-4">
      <button
        onClick={() => setOpen((o) => !o)}
        className="text-lg font-semibold text-cyber-heading font-mono flex items-center gap-2 w-full text-left"
      >
        // {t("Change Qualities")}
        <span className="text-xs text-cyber-text-dim ml-auto">{open ? t("▲ collapse") : t("▼ expand")}</span>
      </button>
      {open && (
        <div className="mt-4">
          <p className="text-xs text-cyber-text-dim font-mono mb-3">
            {rich("Available: {karma} karma", { karma: <span className="text-cyber-green">{left}</span> })}
          </p>
          <QualityPicker
            price={(q) => inPlay(q, false)}
            blocked={blocked}
            metatype={saved.base.metatype}
            talent={saved.base.magic_tradition}
            offered={(q) => atTable(q, saved.base.build) && (!rulesOf(q).infectedPower || !!arts?.infected?.optional.includes(q.id))}
            onAdd={(quality) =>
              void apply({
                QualityAdded: {
                  quality_id: quality.id, quality_name: qualityLabel(quality),
                  karma_cost: inPlay(quality, false), quality,
                },
              })
            }
          />
          {leaving && (
            <div className="flex gap-4 mb-2 text-sm border border-cyber-red/50 rounded p-3">
              <span className="flex-1">{t("Remove {name} for {cost} karma?", { name: qualityShown(leaving), cost: inPlay(leaving, true) })}</span>
              <button
                disabled={applying || inPlay(leaving, true) > left}
                title={inPlay(leaving, true) > left ? t("Not enough karma") : undefined}
                onClick={() => {
                  void apply({
                    QualityRemoved: {
                      quality_id: leaving.id, quality_name: qualityLabel(leaving), karma_cost: inPlay(leaving, true),
                    },
                  });
                  setLeaving(null);
                }}
                className="text-cyber-red font-mono disabled:opacity-30"
              >
                {t("Remove")}
              </button>
              <button onClick={() => setLeaving(null)} className="text-cyber-text-dim font-mono">{t("Keep")}</button>
            </div>
          )}
          <div className="space-y-1">
            {qualities.map((q) => (
              <div key={q.id} className={row}>
                <span className="flex-1 text-cyber-text">
              {qualityShown(q)}<About of={{ kinds: "qualities/qualities", name: q.name, source: q.source }} /> {q.option && <span className="text-xs text-cyber-text-dim">{anything(q.option)}</span>}
            </span>
                {q.free
                  ? <span className="text-xs font-mono text-cyber-text-dim">{cameWith(q)}</span>
                  : canLeave(q) && <RemoveButton name={name("qualities/qualities", q.name)} onClick={() => setLeaving(q)} />}
              </div>
            ))}
          </div>
          <PathSteps saved={saved} applying={applying} apply={apply} />
          {arts?.warnings.map((w) => <p key={w.english} className="text-xs text-cyber-yellow mt-1">{said(w)}</p>)}
          <Unapplied unapplied={saved.unapplied} />
        </div>
      )}
    </div>
  );
}
