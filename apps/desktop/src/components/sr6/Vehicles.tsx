import type { Sr6Vehicle } from "../../store/types";
import Weapons, { type Props } from "./Weapons";

interface Damage {
  /** Boxes filled, by the vehicle's id. */
  damage?: Record<string, number>;
  onDamage?: (id: string, boxes: number) => void;
}

function Vehicle({ vehicle: v, damage = {}, onDamage, ...props }: Props & Damage & { vehicle: Sr6Vehicle }) {
  const filled = damage[v.id] ?? 0;
  const worse = Math.floor(filled / 3);
  const { wounds = 0, onRoll } = props;
  const roll = (what: string, dice: number | null) => {
    if (dice === null) return null;
    const now = Math.max(0, dice);
    return (
      <button
        disabled={now === 0}
        onClick={() => onRoll(now, `${v.name}: ${what} (${now})`)}
        aria-label={`Roll ${what} for ${v.name}`}
        className="text-cyber-green hover:underline disabled:opacity-30"
      >
        {what} {now} dice
      </button>
    );
  };
  return (
    <div className="bg-cyber-surface border border-cyber-border rounded px-3 py-2 text-sm space-y-2">
      <div className="flex items-baseline gap-2">
        <span className="flex-1 text-cyber-text font-medium">{v.name}</span>
        <span className="text-xs font-mono text-cyber-text-dim">{v.category}</span>
      </div>
      {v.parts.length > 0 && <p className="text-xs text-cyber-text-dim">With {v.parts.join(", ")}</p>}
      <div className="flex flex-wrap gap-x-4 gap-y-1 text-xs font-mono text-cyber-text-dim">
        {[...v.stats, { name: "Damage boxes", value: `${v.condition_monitor}` }, { name: "Ramming", value: v.ram }].map((s) => (
          <span key={s.name}>
            {s.name} <span className="text-cyber-blue font-bold">{s.value}</span>
          </span>
        ))}
      </div>
      {v.drivers.map((d) => (
        <div key={`${d.itself}`} className="flex flex-wrap gap-x-4 text-xs font-mono text-cyber-text-dim">
          <span className="text-cyber-text">{d.itself ? "By itself" : "You drive"}</span>
          <span>Attack Rating {d.attack_rating}</span>
          <span>Defense Rating {d.defense_rating}</span>
          {d.initiative !== null && <span>Initiative {d.initiative} + {d.initiative_dice}d6</span>}
          {d.itself ? (
            <>
              {roll("Pilot", d.handling)}
              {v.weapons.length > 0 && roll("Shoot", d.shooting)}
              <span>Autosofts aren't counted.</span>
            </>
          ) : (
            roll("Handling", d.handling === null ? null : d.handling + wounds) ?? <span>No dice to drive it.</span>
          )}
        </div>
      ))}
      {onDamage && (
        <div className="flex flex-wrap items-center gap-1">
          {Array.from({ length: v.condition_monitor }).map((_, i) => (
            <button
              key={i}
              aria-label={`${v.name} damage ${i + 1}`}
              onClick={() => onDamage(v.id, i < filled ? i : i + 1)}
              className={`w-6 h-6 rounded border ${i < filled ? "bg-cyber-red/40 border-cyber-red" : "border-cyber-border"}`}
            />
          ))}
          <span className="text-xs font-mono text-cyber-text-dim">
            {filled}/{v.condition_monitor}
            {worse > 0 && ` · Handling is ${worse} harder`}
            {filled >= v.condition_monitor && " · broken down"}
          </span>
        </div>
      )}
      {v.weapons.length > 0 && <Weapons {...props} weapons={v.weapons} />}
    </div>
  );
}

/** The character's vehicles and drones. */
export default function Vehicles({ vehicles, ...props }: Props & Damage & { vehicles: Sr6Vehicle[] }) {
  return (
    <div className="space-y-2">
      {vehicles.length > 0 && (
        <p className="text-xs text-cyber-text-dim">
          Each speed interval you pass takes 1 die from handling and shooting. Every 3 boxes of damage add 1 to Handling.
        </p>
      )}
      {vehicles.map((v) => <Vehicle key={v.id} vehicle={v} {...props} />)}
    </div>
  );
}
