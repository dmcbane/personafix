import { useState } from "react";
import { cameWith, qualityLabel } from "../../store/helpers";
import { canLeave, priceInPlay, rulesOf } from "../../store/sr6Qualities";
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
import { Remember, Reminders, Tests } from "./Traits";
import { stateDice } from "./states";
import { RemoveButton, row } from "./ui";
import { byLimb, LimbSkills, useLimb } from "./Limbs";
import Vehicles from "./Vehicles";
import Weapons from "./Weapons";

export function sr6Stats({ sr6 }: ComputedCharacter): [string, string | number][] {
  if (!sr6) return [];
  return [
    ["Defense Rating", sr6.defense_rating],
    ["Unarmed Attack Rating", sr6.unarmed_attack_rating],
    ["Major / Minor Actions", `${sr6.major_actions} / ${sr6.minor_actions}`],
    ["Lift / Overhead", `${sr6.lift_kg} / ${sr6.lift_overhead_kg} kg`],
    ...sr6.limbs.map((l): [string, string] => [`${l.name}: AGI / STR`, `${l.agility} / ${l.strength}`]),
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
  onRoll: (pool: number, label: string) => RollResult;
  /** Saves how many boxes of a vehicle are filled. */
  onDamage: (id: string, boxes: number) => void;
  change: (part: Partial<Condition>) => void;
}) {
  const magic = saved.sr6?.magic ?? null;
  const { limb, list } = useLimb(saved);
  const sustained = sustainPenalty(magic, saved.condition.sustained ?? []);
  const hindered = wounds + sustained;
  const state = (attribute: string) => stateDice(saved, [attribute]);
  const elsewhere = ["Session", "Others", "Money", "Contacts"];
  if (!magic) elsewhere.push("Magic", "Astral");
  if (saved.drugs.length === 0) elsewhere.push("Drugs");
  return (
    <>
    <Tests saved={saved} wounds={wounds} sustained={sustained} change={change} roll={onRoll} />
    <div className="mt-4 bg-cyber-card border border-cyber-border rounded-lg p-4 space-y-3">
      <h2 className="text-sm font-semibold text-cyber-heading font-mono">// Combat</h2>
      <div className="grid grid-cols-2 sm:grid-cols-4 gap-2">
        {sr6Stats(saved).map(([label, value]) => <StatBox key={label} label={label} value={value} />)}
      </div>
      {list}
      {limb && <LimbSkills saved={saved} limb={limb} wounds={hindered + state("AGI")} onRoll={onRoll} />}
      <Weapons weapons={saved.sr6?.weapons ?? []} shift={byLimb(saved, limb)} wounds={hindered + state("AGI")} busy={busy} apply={apply} onRoll={onRoll} playing />
      <Vehicles saved={saved} wounds={hindered + state("REA")} busy={busy} apply={apply} onRoll={onRoll} damage={saved.condition.vehicles} onDamage={onDamage} playing />
      <Reminders saved={saved} change={change} at={["Attacks", "Vehicles"]} />
    </div>
    <div className="mt-4 bg-cyber-card border border-cyber-border rounded-lg p-4">
      <h2 className="text-sm font-semibold text-cyber-heading font-mono mb-3">// Matrix</h2>
      <Matrix saved={saved} wounds={hindered + state("LOG")} busy={busy} apply={apply} onRoll={onRoll} change={change} dumpshock={<Dumpshock saved={saved} change={change} roll={onRoll} />} />
      <Reminders saved={saved} change={change} at={["Matrix"]} />
    </div>
    <Powers saved={saved} wounds={hindered} busy={busy} apply={apply} change={change} roll={onRoll} />
    {magic && <MagicPlay saved={saved} magic={magic} wounds={wounds + state("MAG")} busy={busy} apply={apply} change={change} roll={onRoll} />}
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
    if (qualities.some((own) => own.id === q.id)) return "The character has it already.";
    // An infection comes whether it can be paid for or not.
    if (rulesOf(q).infection) return arts?.infected ? "There can only be one kind of infection." : "";
    return inPlay(q, false) > left ? "Not enough karma." : "";
  };
  return (
    <div className="bg-cyber-card border border-cyber-border rounded-lg p-4 mb-4">
      <button
        onClick={() => setOpen((o) => !o)}
        className="text-lg font-semibold text-cyber-heading font-mono flex items-center gap-2 w-full text-left"
      >
        // Change Qualities
        <span className="text-xs text-cyber-text-dim ml-auto">{open ? "▲ collapse" : "▼ expand"}</span>
      </button>
      {open && (
        <div className="mt-4">
          <p className="text-xs text-cyber-text-dim font-mono mb-3">
            Available: <span className="text-cyber-green">{left}</span> karma
          </p>
          <QualityPicker
            price={(q) => inPlay(q, false)}
            blocked={blocked}
            metatype={saved.base.metatype}
            talent={saved.base.magic_tradition}
            offered={(q) => !rulesOf(q).infectedPower || !!arts?.infected?.optional.includes(q.id)}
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
              <span className="flex-1">Remove {qualityLabel(leaving)} for {inPlay(leaving, true)} karma?</span>
              <button
                disabled={applying || inPlay(leaving, true) > left}
                title={inPlay(leaving, true) > left ? "Not enough karma" : undefined}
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
                Remove
              </button>
              <button onClick={() => setLeaving(null)} className="text-cyber-text-dim font-mono">Keep</button>
            </div>
          )}
          <div className="space-y-1">
            {qualities.map((q) => (
              <div key={q.id} className={row}>
                <span className="flex-1 text-cyber-text">
              {qualityLabel(q)} {q.option && <span className="text-xs text-cyber-text-dim">{q.option}</span>}
            </span>
                {q.free
                  ? <span className="text-xs font-mono text-cyber-text-dim">{cameWith(q)}</span>
                  : canLeave(q) && <RemoveButton name={q.name} onClick={() => setLeaving(q)} />}
              </div>
            ))}
          </div>
          <PathSteps saved={saved} applying={applying} apply={apply} />
          {arts?.warnings.map((w) => <p key={w} className="text-xs text-cyber-yellow mt-1">{w}</p>)}
          <Unapplied unapplied={saved.unapplied} />
        </div>
      )}
    </div>
  );
}
