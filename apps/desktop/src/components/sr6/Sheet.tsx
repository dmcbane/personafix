import { useState } from "react";
import { qualityLabel } from "../../store/helpers";
import type { ComputedCharacter, Condition, LedgerEvent, Quality } from "../../store/types";
import StatBox from "../SavedCharacterView/StatBox";
import type { RollResult } from "../DiceRoller";
import Unapplied from "../Unapplied";
import MagicPlay from "./MagicPlay";
import { sustainPenalty } from "./magicText";
import Matrix from "./Matrix";
import QualityPicker from "./QualityPicker";
import { RemoveButton, row } from "./ui";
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
  const hindered = wounds + sustainPenalty(magic, saved.condition.sustained ?? []);
  return (
    <>
    <div className="mt-4 bg-cyber-card border border-cyber-border rounded-lg p-4 space-y-3">
      <h2 className="text-sm font-semibold text-cyber-heading font-mono">// Combat</h2>
      <div className="grid grid-cols-2 sm:grid-cols-4 gap-2">
        {sr6Stats(saved).map(([label, value]) => <StatBox key={label} label={label} value={value} />)}
      </div>
      <Weapons weapons={saved.sr6?.weapons ?? []} wounds={hindered} busy={busy} apply={apply} onRoll={onRoll} playing />
      <Vehicles saved={saved} wounds={hindered} busy={busy} apply={apply} onRoll={onRoll} damage={saved.condition.vehicles} onDamage={onDamage} playing />
    </div>
    <div className="mt-4 bg-cyber-card border border-cyber-border rounded-lg p-4">
      <h2 className="text-sm font-semibold text-cyber-heading font-mono mb-3">// Matrix</h2>
      <Matrix saved={saved} wounds={hindered} busy={busy} apply={apply} onRoll={onRoll} change={change} />
    </div>
    {magic && <MagicPlay saved={saved} magic={magic} wounds={wounds} busy={busy} apply={apply} change={change} roll={onRoll} />}
    </>
  );
}

/** Edge rises and falls in play. It starts at the attribute, and can't go above 7. */
export function EdgeCounter({ attribute, condition, change }: {
  attribute: number;
  condition: Condition;
  change: (part: Partial<Condition>) => void;
}) {
  const edge = Math.max(0, attribute - condition.edge_spent + (condition.edge_gained ?? 0));
  const setEdge = (now: number) =>
    change({ edge_spent: Math.max(0, attribute - now), edge_gained: Math.max(0, now - attribute) });
  const small = "w-8 h-8 border border-cyber-border rounded text-cyber-text hover:border-cyber-green disabled:opacity-30";
  return (
    <div className="bg-cyber-card border border-cyber-border rounded-lg p-4">
      <h2 className="text-sm font-semibold text-cyber-heading font-mono mb-3">// Edge</h2>
      <div className="flex items-center gap-4">
        <button aria-label="Spend Edge" disabled={edge <= 0} onClick={() => setEdge(edge - 1)} className={small}>−</button>
        <span className="text-2xl font-bold font-mono text-cyber-green">{edge}</span>
        <button aria-label="Gain Edge" disabled={edge >= 7} onClick={() => setEdge(edge + 1)} className={small}>+</button>
        <button onClick={() => setEdge(attribute)} className="text-xs font-mono text-cyber-text-dim hover:text-cyber-text">
          Back to {attribute}
        </button>
      </div>
    </div>
  );
}

/** Twice the price of creation, to gain a positive quality or to lose a negative one. */
const inPlay = (q: Quality, removing: boolean) =>
  (q.quality_type === "Negative") === removing ? 2 * Math.abs(q.cost) : 0;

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
  const blocked = (q: Quality) => {
    if (qualities.some((own) => own.id === q.id)) return "The character has it already.";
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
                <span className="flex-1 text-cyber-text">{qualityLabel(q)}</span>
                {q.free
                  ? <span className="text-xs font-mono text-cyber-text-dim">from the metatype</span>
                  : <RemoveButton name={q.name} onClick={() => setLeaving(q)} />}
              </div>
            ))}
          </div>
          <Unapplied unapplied={saved.unapplied} />
        </div>
      )}
    </div>
  );
}
