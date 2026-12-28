import { AboutOwned } from "./BookText";
import { anything, k, name, said, t, tIn } from "../lang";
import type { ReactNode } from "react";
import type { VehiclePool, VehicleSheet, WeaponStats } from "../store/types";
import Loaded from "./Loaded";
import { initiativeShown } from "../store/helpers";
import { weaponNumbers, weaponShown } from "./weaponNumbers";

const pair = (first: number, second: number) => (first === second ? `${first}` : `${first}/${second}`);

function numbers({ stats, matrix }: VehicleSheet): [string, string | number][] {
  return [
    [k("Handling"), pair(stats.handling, stats.offroad_handling)],
    [k("Speed"), pair(stats.speed, stats.offroad_speed)],
    [k("Accel"), pair(stats.accel, stats.offroad_accel)],
    ["Body", stats.body],
    [k("Armor"), stats.armor],
    [k("Pilot"), stats.pilot],
    [k("Sensor"), stats.sensor],
    ...(matrix
      ? ([
          [k("Response"), matrix.response],
          [k("System"), matrix.system],
          [k("Firewall"), matrix.firewall],
          [k("Signal"), matrix.signal],
        ] as [string, number][])
      : ([[k("Seats"), stats.seats]] as [string, number][])),
    [k("Device"), stats.device_rating],
  ];
}

/** Its Body is another word than that of a character. */
const labelShown = (label: string) => (label === "Body" ? tIn("vehicle", "Body") : t(label));
export const vehicleShown = (vehicle: string) => name(["vehicles/vehicles", ""], vehicle);

type Roll = (label: string, dice: number) => void;

type Left = (pool: VehiclePool) => number | null;

function PoolRow({ pool, of, onRoll, left = (p) => p.dice }: { pool: VehiclePool; of: string; onRoll?: Roll; left?: Left }) {
  const dice = left(pool);
  const rolled = said(pool.name);
  return (
    <div className="flex items-center gap-2 text-xs font-mono text-cyber-text-dim">
      <span className="text-cyber-text">{rolled}</span>
      <span className="flex-1">
        {said(pool.made_of)}
        {pool.limit.english && ` [${said(pool.limit)}]`}
      </span>
      {dice !== null && onRoll ? (
        <button
          onClick={() => onRoll(`${of}: ${rolled}`, dice)}
          aria-label={t("Roll {name} for {of}", { name: rolled, of })}
          className="text-cyber-green font-bold hover:underline"
        >
          {t("{dice} dice", { dice })}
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
  left,
  edition = "",
  children,
}: {
  vehicle: VehicleSheet;
  /** What is fitted in it. */
  parts?: string[];
  onRoll?: Roll;
  busy?: boolean;
  onLoad?: (weapon: WeaponStats, ammunition: string) => void;
  /** The dice of a test after wounds and noise. */
  left?: Left;
  edition?: string;
  children?: ReactNode;
}) {
  const v = vehicle;
  const slots = v.slots.filter((s) => s.total > 0 || s.used > 0);
  return (
    <div className="bg-cyber-surface border border-cyber-border rounded px-3 py-2 text-sm space-y-2">
      <div className="flex items-baseline gap-2">
        <span className="flex-1 text-cyber-text font-medium">{vehicleShown(v.name)}<AboutOwned id={v.item_id} /></span>
        <span className="text-xs font-mono text-cyber-text-dim">{name("vehicles/categories", v.category)}</span>
      </div>
      {parts.length > 0 && <p className="text-xs text-cyber-text-dim">{t("with {names}", { names: parts.map(anything).join(", ") })}</p>}
      <div className="flex flex-wrap gap-x-4 gap-y-1 text-xs font-mono text-cyber-text-dim">
        {numbers(v).map(([label, value]) => (
          <span key={label}>
            {labelShown(label)} <span className="text-cyber-blue font-bold">{value}</span>
          </span>
        ))}
      </div>
      {!children && v.initiative && (
        <p className="text-xs font-mono text-cyber-text-dim">{t("Initiative by itself")} {initiativeShown(edition, v.initiative.score, v.initiative.dice)}</p>
      )}
      {children ?? (
        <p className="text-xs font-mono text-cyber-text-dim">
          {t("Damage boxes {n}", { n: v.condition_monitor })}
          {v.matrix_monitor !== null && ` · ${t("Matrix {n}", { n: v.matrix_monitor })}`}
        </p>
      )}
      {!onRoll && slots.length > 0 && (
        <p className="text-xs font-mono text-cyber-text-dim">
          {t("Slots used:")} {slots.map((s) => `${s.name && labelShown(s.name)} ${s.used}/${s.total}`.trim()).join(" · ")}
        </p>
      )}
      <div className="space-y-1">
        {v.pools.map((p) => (
          <PoolRow key={p.name.english} pool={p} of={vehicleShown(v.name)} onRoll={onRoll} left={left} />
        ))}
      </div>
      {v.weapons.map((w) => (
        <div key={w.item_id} className="border-t border-cyber-border pt-2 space-y-1">
          <div className="flex items-baseline gap-2 text-xs font-mono">
            <span className="text-cyber-text">{weaponShown(w.name)}</span>
            <span className="flex-1 text-cyber-text-dim">{w.mount && t("in {mount}", { mount: anything(w.mount) })}</span>
            <span className="text-cyber-yellow">
              {t("{damage} AP {ap} {mode}", { damage: w.damage, ap: w.ap, mode: w.mode })}
            </span>
          </div>
          <div className="flex flex-wrap gap-x-4 text-xs font-mono text-cyber-text-dim">
            {weaponNumbers(w.numbers)
              .filter(([label]) => !["Damage", "AP", "Mode"].includes(label))
              .map(([label, value]) => (
                <span key={label}>
                  {t(label)} <span className="text-cyber-blue">{value}</span>
                </span>
              ))}
          </div>
          {w.numbers.parts.length > 0 && (
            <p className="text-xs text-cyber-text-dim">{t("With {names}", { names: w.numbers.parts.map(anything).join(", ") })}</p>
          )}
          {onLoad && <Loaded weapon={w.numbers} busy={busy} onLoad={onLoad} />}
          {w.pools.map((p) => (
            <PoolRow key={p.name.english} pool={p} of={weaponShown(w.name)} onRoll={onRoll} left={left} />
          ))}
        </div>
      ))}
      {v.problems.map((p) => (
        <p key={p.english} className="text-xs text-cyber-yellow">
          {said(p)}
        </p>
      ))}
    </div>
  );
}
