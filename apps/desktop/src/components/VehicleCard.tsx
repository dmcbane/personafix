import { said } from "../lang";
import type { ReactNode } from "react";
import type { VehiclePool, VehicleSheet, WeaponStats } from "../store/types";
import Loaded from "./Loaded";
import { weaponNumbers } from "./weaponNumbers";

const pair = (first: number, second: number) => (first === second ? `${first}` : `${first}/${second}`);

function numbers({ stats, matrix }: VehicleSheet): [string, string | number][] {
  return [
    ["Handling", pair(stats.handling, stats.offroad_handling)],
    ["Speed", pair(stats.speed, stats.offroad_speed)],
    ["Accel", pair(stats.accel, stats.offroad_accel)],
    ["Body", stats.body],
    ["Armor", stats.armor],
    ["Pilot", stats.pilot],
    ["Sensor", stats.sensor],
    ...(matrix
      ? ([
          ["Response", matrix.response],
          ["System", matrix.system],
          ["Firewall", matrix.firewall],
          ["Signal", matrix.signal],
        ] as [string, number][])
      : ([["Seats", stats.seats]] as [string, number][])),
    ["Device", stats.device_rating],
  ];
}

type Roll = (label: string, dice: number) => void;

function PoolRow({ pool, of, onRoll }: { pool: VehiclePool; of: string; onRoll?: Roll }) {
  const { dice } = pool;
  const name = said(pool.name);
  return (
    <div className="flex items-center gap-2 text-xs font-mono text-cyber-text-dim">
      <span className="text-cyber-text">{name}</span>
      <span className="flex-1">
        {said(pool.made_of)}
        {pool.limit.english && ` [${said(pool.limit)}]`}
      </span>
      {dice !== null && onRoll ? (
        <button
          onClick={() => onRoll(`${of}: ${name}`, dice)}
          aria-label={`Roll ${name} for ${of}`}
          className="text-cyber-green font-bold hover:underline"
        >
          {dice} dice
        </button>
      ) : (
        <span className="text-cyber-blue font-bold">{dice ?? "–"}</span>
      )}
    </div>
  );
}

/** A vehicle or drone: its numbers, room, dice and weapons. */
export default function VehicleCard({
  vehicle,
  parts = [],
  onRoll,
  busy = false,
  onLoad,
  children,
}: {
  vehicle: VehicleSheet;
  /** What is fitted in it. */
  parts?: string[];
  onRoll?: Roll;
  busy?: boolean;
  onLoad?: (weapon: WeaponStats, ammunition: string) => void;
  children?: ReactNode;
}) {
  const v = vehicle;
  const slots = v.slots.filter((s) => s.total > 0 || s.used > 0);
  return (
    <div className="bg-cyber-surface border border-cyber-border rounded px-3 py-2 text-sm space-y-2">
      <div className="flex items-baseline gap-2">
        <span className="flex-1 text-cyber-text font-medium">{v.name}</span>
        <span className="text-xs font-mono text-cyber-text-dim">{v.category}</span>
      </div>
      {parts.length > 0 && <p className="text-xs text-cyber-text-dim">with {parts.join(", ")}</p>}
      <div className="flex flex-wrap gap-x-4 gap-y-1 text-xs font-mono text-cyber-text-dim">
        {numbers(v).map(([label, value]) => (
          <span key={label}>
            {label} <span className="text-cyber-blue font-bold">{value}</span>
          </span>
        ))}
      </div>
      {children ?? (
        <p className="text-xs font-mono text-cyber-text-dim">
          Damage boxes {v.condition_monitor}
          {v.matrix_monitor !== null && ` · Matrix ${v.matrix_monitor}`}
        </p>
      )}
      {!onRoll && slots.length > 0 && (
        <p className="text-xs font-mono text-cyber-text-dim">
          Slots used: {slots.map((s) => `${s.name} ${s.used}/${s.total}`.trim()).join(" · ")}
        </p>
      )}
      <div className="space-y-1">
        {v.pools.map((p) => (
          <PoolRow key={p.name.english} pool={p} of={v.name} onRoll={onRoll} />
        ))}
      </div>
      {v.weapons.map((w) => (
        <div key={w.item_id} className="border-t border-cyber-border pt-2 space-y-1">
          <div className="flex items-baseline gap-2 text-xs font-mono">
            <span className="text-cyber-text">{w.name}</span>
            <span className="flex-1 text-cyber-text-dim">{w.mount && `in ${w.mount}`}</span>
            <span className="text-cyber-yellow">
              {w.damage} AP {w.ap} {w.mode}
            </span>
          </div>
          <div className="flex flex-wrap gap-x-4 text-xs font-mono text-cyber-text-dim">
            {weaponNumbers(w.numbers)
              .filter(([label]) => !["Damage", "AP", "Mode"].includes(label))
              .map(([label, value]) => (
                <span key={label}>
                  {label} <span className="text-cyber-blue">{value}</span>
                </span>
              ))}
          </div>
          {w.numbers.parts.length > 0 && (
            <p className="text-xs text-cyber-text-dim">With {w.numbers.parts.join(", ")}</p>
          )}
          {onLoad && <Loaded weapon={w.numbers} busy={busy} onLoad={onLoad} />}
          {w.pools.map((p) => (
            <PoolRow key={p.name.english} pool={p} of={w.name} onRoll={onRoll} />
          ))}
        </div>
      ))}
      {v.problems.map((p) => (
        <p key={p} className="text-xs text-cyber-yellow">
          {p}
        </p>
      ))}
    </div>
  );
}
