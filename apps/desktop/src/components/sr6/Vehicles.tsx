import type { ComputedCharacter, Sr6Driver, Sr6Vehicle } from "../../store/types";
import { hindrance, Programs } from "./Matrix";
import { field } from "./ui";
import Weapons, { type Props } from "./Weapons";

interface Damage {
  saved: ComputedCharacter;
  /** Boxes filled, by the vehicle's id. */
  damage?: Record<string, number>;
  onDamage?: (id: string, boxes: number) => void;
}

/** What its roll is called. */
const named = (test: string, d: Sr6Driver) => (d.vr ? `${test}, ${d.vr}` : test);

/** What a living persona is called among the things to be slaved to. */
const LIVING = "living persona";

const WAYS: Record<string, string> = { "": "You drive", remote: "By remote, in VR", "jumped in": "Jumped in" };

/** What it is slaved to: a drone then uses the console's autosofts. */
function Slaving({ vehicle: v, saved, busy, apply }: Pick<Props, "busy" | "apply"> & { saved: ComputedCharacter; vehicle: Sr6Vehicle }) {
  const consoles = saved.sr6!.matrix.devices.filter((d) => d.console);
  const emerged = saved.sr6!.matrix.resonance !== null;
  if (consoles.length === 0 && !emerged) return null;
  const state = saved.condition.sr6_matrix;
  const slave = (id: string) => {
    const { [v.id]: _, ...slaved } = state.slaved;
    if (id) slaved[v.id] = id;
    apply([{ ConditionChanged: { now: { ...saved.condition, sr6_matrix: { ...state, slaved } } } }]);
  };
  return (
    <label className="flex items-center gap-2 text-xs font-mono text-cyber-text-dim">
      Slaved to
      <select aria-label={`Console of ${v.name}`} value={v.console} disabled={busy} onChange={(e) => slave(e.target.value)} className={field}>
        <option value="">nothing</option>
        {emerged && <option value={LIVING}>your living persona</option>}
        {consoles.map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}
      </select>
    </label>
  );
}

function Vehicle({ vehicle: v, saved, damage = {}, onDamage, ...props }: Props & Damage & { vehicle: Sr6Vehicle }) {
  const filled = damage[v.id] ?? 0;
  const worse = Math.floor(filled / 3);
  const { wounds = 0, onRoll } = props;
  // Only in VR is it all done through the Matrix.
  const left = (d: Sr6Driver) => wounds - (d.vr ? hindrance(saved) : 0);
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
        <div key={`${d.itself} ${d.vr}`} className="flex flex-wrap gap-x-4 text-xs font-mono text-cyber-text-dim">
          <span className="text-cyber-text">{d.itself ? "By itself" : WAYS[d.vr]}</span>
          <span>Attack Rating {d.attack_rating}</span>
          <span>Defense Rating {d.defense_rating}</span>
          {d.initiative !== null && <span>Initiative {d.initiative} + {d.initiative_dice}d6</span>}
          {d.itself ? (
            <>
              {d.tests.map((t) => <span key={t.name}>{roll(t.name, t.dice)}</span>)}
            </>
          ) : (
            roll(named("Handling", d), d.handling === null ? null : d.handling + left(d)) ?? <span>No dice to drive it.</span>
          )}
          {d.vr && v.weapons.length > 0 && roll(named("Shoot", d), d.shooting === null ? null : d.shooting + left(d))}
          {d.easier > 0 && <span>thresholds -{d.easier}, 1 Edge</span>}
          {d.needs.length > 0 && <span className="text-cyber-yellow">needs {d.needs.join(", ")}</span>}
        </div>
      ))}
      {v.matrix && (
        <p className="text-xs font-mono text-cyber-text-dim">
          {[
            "In the Matrix, by itself", `Device Rating ${v.matrix.device_rating}`, `Defense Rating ${v.matrix.defense_rating}`,
            `${v.matrix.condition_monitor} boxes`, v.matrix.noise_reduction > 0 && `noise reduction ${v.matrix.noise_reduction}`,
            v.matrix.more_damage > 0 && `${v.matrix.more_damage} more damage from each hit`,
          ].filter(Boolean).join(" · ")}
          {" · "}{roll("Matrix defense", v.matrix.defense)}
        </p>
      )}
      {(v.programs.length > 0 || v.console) && (
        v.console
          ? <p className="text-xs font-mono text-cyber-text-dim">It uses what runs on {v.console === LIVING ? "your living persona" : "the console"}.</p>
          : <Programs programs={v.programs} slots={v.slots ?? 0} busy={props.busy} apply={props.apply} />
      )}
      <Slaving vehicle={v} saved={saved} busy={props.busy} apply={props.apply} />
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
export default function Vehicles(props: Props & Damage) {
  const vehicles = props.saved.sr6?.vehicles ?? [];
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
