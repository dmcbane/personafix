import type { ComputedCharacter, Condition, LedgerEvent, Sr6Device, Sr6MatrixState, Sr6Program } from "../../store/types";
import type { ReactNode } from "react";
import Emerged from "./Emerged";
import MatrixActions from "./MatrixActions";
import { field } from "./ui";

export interface Props {
  saved: ComputedCharacter;
  /** Dice lost to wounds, as a negative number. */
  wounds?: number;
  busy: boolean;
  apply: (events: LedgerEvent[]) => void;
  onRoll: (pool: number, label: string) => void;
  /** What follows from being thrown out of VR, in play. */
  dumpshock?: ReactNode;
  /** Marks damage and the like. Without it they are only shown. */
  change?: (part: Partial<Condition>) => void;
}

export const changed = (id: string, name: string, change: object): LedgerEvent => ({
  ItemChanged: { item_id: id, item_name: name, change, nuyen: 0, karma: 0 },
});

const small = "text-xs font-mono text-cyber-text-dim";

/** The Overwatch Score at which it ends badly (p. 176). */
const CONVERGENCE = 40;

/** What Matrix damage takes from tests with a device. */
const worse = (boxes: number) => Math.floor(boxes / 3);

/** Dice that noise and damage to the devices take in the Matrix. */
export function hindrance({ sr6, condition }: ComputedCharacter): number {
  const { persona, devices } = sr6!.matrix;
  const noise = Math.max(0, condition.sr6_matrix.noise - (persona?.noise_reduction ?? 0));
  const damaged = devices.filter((d) => d.used).map((d) => worse(condition.matrix[d.id] ?? 0));
  return noise + Math.max(0, ...damaged);
}

/** Programs or autosofts, and which of them run. */
export function Programs({ programs, slots, busy, apply }: {
  programs: Sr6Program[]; slots: number; busy: boolean; apply: Props["apply"];
}) {
  const running = programs.filter((p) => p.running).length;
  if (programs.length === 0) return null;
  return (
    <div className={small}>
      <p className={running > slots ? "text-cyber-yellow" : ""}>Running {running} of {slots}</p>
      {programs.map((p) => (
        <label key={p.id} className="flex items-center gap-2">
          <input
            type="checkbox"
            aria-label={`Run ${p.name}`}
            checked={p.running}
            disabled={busy}
            onChange={(e) => apply([changed(p.id, p.name, { active: e.target.checked })])}
          />
          <span className="text-cyber-text">{p.name}</span>
          <span>{p.summary}{p.less > 0 && ` · ${p.less} dice fewer when used`}</span>
        </label>
      ))}
    </div>
  );
}

function Device({ device: d, saved, busy, apply, change }: Props & { device: Sr6Device }) {
  const { matrix } = saved.condition;
  const filled = matrix[d.id] ?? 0;
  const bricked = filled >= d.condition_monitor;
  // One device gives Attack and Sleaze, one Data Processing and Firewall.
  const hacks = (of: Sr6Device) => of.attributes[0] + of.attributes[1] > 0;
  const use = () =>
    apply(
      saved.sr6!.matrix.devices
        .filter((other) => hacks(other) === hacks(d))
        .map((other) => changed(other.id, other.name, { active: other.id === d.id })),
    );
  return (
    <div className="bg-cyber-surface border border-cyber-border rounded px-3 py-2 space-y-1">
      <div className={`flex flex-wrap items-center gap-x-4 gap-y-1 ${small}`}>
        <span className="flex-1 text-sm text-cyber-text">{d.name}</span>
        <span>Device Rating {d.device_rating}</span>
        <span>A/S/D/F {d.attributes.join("/")}</span>
        {d.used ? (
          <span className="text-cyber-green">in use</span>
        ) : (
          <button disabled={busy} onClick={use} aria-label={`Use ${d.name}`} className="text-cyber-blue hover:underline">
            use this
          </button>
        )}
      </div>
      <div className={`flex flex-wrap items-center gap-1 ${small}`}>
        {change
          ? Array.from({ length: d.condition_monitor }).map((_, i) => (
              <button
                key={i}
                aria-label={`${d.name}: Matrix damage box ${i + 1}`}
                onClick={() => change({ matrix: { ...matrix, [d.id]: filled === i + 1 ? i : i + 1 } })}
                className={`w-5 h-5 rounded border ${i < filled ? "bg-cyber-red/40 border-cyber-red" : "border-cyber-border"}`}
              />
            ))
          : <span>Matrix damage</span>}
        <span className="ml-1">
          {filled}/{d.condition_monitor}
          {bricked ? " · bricked" : worse(filled) > 0 && ` · ${worse(filled)} dice fewer`}
        </span>
      </div>
      <Programs programs={d.programs} slots={d.slots ?? 0} busy={busy} apply={apply} />
      {d.console && <p className={small}>Up to {d.most_slaves} vehicles can be slaved to it. One Minor action commands any number of them.</p>}
    </div>
  );
}

/** The persona, its devices and programs, and what can be done in the Matrix. */
export default function Matrix(props: Props) {
  const { saved, busy, apply, change, wounds = 0 } = props;
  const { persona, devices, modes, edge_actions, resonance } = saved.sr6!.matrix;
  const state = saved.condition.sr6_matrix;
  if (!persona) return <p className={small}>Nothing here to go into the Matrix with.</p>;
  // The server works out what follows from these.
  const set = (part: Partial<Sr6MatrixState>) =>
    apply([{ ConditionChanged: { now: { ...saved.condition, sr6_matrix: { ...state, ...part } } } }]);
  const swap = (a: number, b: number) => {
    const order = state.order.length === 4 ? [...state.order] : [0, 1, 2, 3];
    [order[a], order[b]] = [order[b], order[a]];
    set({ order });
  };
  const later = (part: Partial<Sr6MatrixState>) => change?.({ sr6_matrix: { ...state, ...part } });
  const noise = Math.max(0, state.noise - persona.noise_reduction);
  const used = devices.filter((d) => d.used);
  const there = persona.attributes.filter((a) => a.base > 0).length;
  return (
    <div className="space-y-3">
      <div className={`flex flex-wrap items-center gap-x-4 gap-y-1 ${small}`}>
        <span className="text-sm text-cyber-text">{persona.name}</span>
        {persona.attributes.map((a, i) => (
          <span key={a.name} className="flex items-center gap-1">
            {a.name} <span className="text-cyber-blue font-bold" data-attribute={a.name}>{a.value}</span>
            {persona.devices.length > 0 && a.base > 0 && there > 1 && (
              <select
                aria-label={`Swap ${a.name}`}
                value=""
                disabled={busy}
                onChange={(e) => swap(i, Number(e.target.value))}
                className={`${field} w-16`}
              >
                <option value="">swap</option>
                {persona.attributes.map((b, j) => j !== i && b.base > 0 && <option key={b.name} value={j}>with {b.name}</option>)}
              </select>
            )}
          </span>
        ))}
        <span>Attack Rating {persona.attack_rating}</span>
        <span>Defense Rating {persona.defense_rating}</span>
      </div>
      <div className={`flex flex-wrap items-center gap-x-4 gap-y-1 ${small}`}>
        {change && (
          <select
            aria-label="Connected with"
            value={state.mode}
            onChange={(e) => later({ mode: e.target.value })}
            className={field}
          >
            <option value="">not in VR</option>
            {modes.filter((m) => m.name !== "AR").map((m) => (
              <option key={m.name} disabled={m.needs.length > 0 && m.name !== state.mode}>{m.name}</option>
            ))}
          </select>
        )}
        {modes.map((m) => (
          <span key={m.name} className={m.needs.length > 0 ? "opacity-60" : state.mode === m.name ? "text-cyber-green" : ""}>
            {m.name} {m.initiative} + {m.dice}d6, {m.minor_actions} Minor
            {m.needs.length > 0 && ` (needs ${m.needs.join(", ")})`}
          </span>
        ))}
        {edge_actions && <span>Edge actions of the Matrix: p. 175</span>}
      </div>
      {change && (
        <div className={`flex flex-wrap items-center gap-x-6 gap-y-2 ${small}`}>
          <label className="flex items-center gap-2">
            Noise
            <input
              type="number"
              aria-label="Noise"
              min={0}
              max={99}
              value={state.noise}
              onChange={(e) => later({ noise: Math.min(99, Math.max(0, Math.round(Number(e.target.value)))) })}
              className={`${field} w-16`}
            />
            {persona.noise_reduction > 0 && `- ${persona.noise_reduction} = ${noise}`}
          </label>
          <span className="flex items-center gap-2">
            Overwatch Score
            <span data-overwatch className={state.overwatch >= CONVERGENCE ? "text-cyber-red font-bold" : "text-cyber-text font-bold"}>
              {state.overwatch}/{CONVERGENCE}
            </span>
            {[-1, 1, 3].map((by) => (
              <button
                key={by}
                aria-label={`Overwatch Score ${by > 0 ? "+" : ""}${by}`}
                onClick={() => later({ overwatch: Math.max(0, state.overwatch + by) })}
                className="border border-cyber-border rounded px-2 hover:border-cyber-green"
              >
                {by > 0 && "+"}{by}
              </button>
            ))}
            <button onClick={() => later({ overwatch: 0 })} className="hover:text-cyber-text">Reboot</button>
          </span>
          {state.overwatch >= CONVERGENCE && (
            <span className="text-cyber-red">Convergence: the device is bricked, you are thrown out and your place is reported.</span>
          )}
        </div>
      )}
      {props.dumpshock}
      {used.filter((d) => noise > d.device_rating).map((d) => (
        <p key={d.id} className="text-xs text-cyber-yellow">Too much noise: {d.name} has no connection.</p>
      ))}
      {resonance && <Emerged {...props} resonance={resonance} set={set} later={later} />}
      {devices.map((d) => <Device key={d.id} device={d} {...props} />)}
      <MatrixActions matrix={saved.sr6!.matrix} less={hindrance(saved) - wounds} onRoll={props.onRoll} />
    </div>
  );
}
