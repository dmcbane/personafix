import type { Arms, WeaponStats } from "../store/types";
import { weaponNumbers } from "./weaponNumbers";

interface Props {
  arms: Arms;
  /** Dice lost to wounds, as a negative number. */
  wounds?: number;
  busy: boolean;
  onRoll: (pool: number, label: string) => void;
  /** Puts ammunition in a weapon; "" takes it out. */
  onLoad: (weapon: WeaponStats, ammunition: string) => void;
}

function Ranges({ weapon, bands }: { weapon: WeaponStats; bands: string[] }) {
  if (weapon.ranges.length === 0) return null;
  return (
    <table className="mt-1 text-xs font-mono text-cyber-text-dim">
      <thead>
        <tr>
          <th className="text-left font-normal pr-4">Range (m)</th>
          {bands.map((b) => (
            <th key={b} className="text-left font-normal pr-4">{b}</th>
          ))}
        </tr>
      </thead>
      <tbody>
        {weapon.ranges.map((r) => (
          <tr key={r.name}>
            <td className="pr-4">{r.name}</td>
            {r.bands.map((b, i) => (
              <td key={i} className="pr-4 text-cyber-text">{b || "—"}</td>
            ))}
          </tr>
        ))}
      </tbody>
    </table>
  );
}

/** Every weapon the character can use, with its final numbers. */
export default function WeaponList({ arms, wounds = 0, busy, onRoll, onLoad }: Props) {
  return (
    <div className="space-y-2">
      {arms.weapons.map((w, i) => {
        const pool = w.pool === null ? null : Math.max(0, w.pool + wounds);
        return (
          <div key={w.id || i} className="bg-cyber-surface border border-cyber-border rounded px-3 py-2 text-sm">
            <div className="flex items-center gap-2">
              <span className="flex-1 text-cyber-text">
                {w.name}
                {w.holder && <span className="text-xs text-cyber-text-dim"> on {w.holder}</span>}
              </span>
              <span className="text-xs font-mono text-cyber-text-dim">
                {[w.skill, w.specialization].filter(Boolean).join(": ")}
              </span>
              {pool !== null ? (
                <button
                  disabled={pool === 0}
                  onClick={() => onRoll(pool, `${w.name} (${pool})`)}
                  aria-label={`Roll ${w.name}`}
                  className="px-2 py-0.5 text-xs font-mono border border-cyber-green-dim text-cyber-green rounded hover:border-cyber-green disabled:opacity-50"
                >
                  {pool} dice
                </button>
              ) : (
                w.skill && <span className="text-xs font-mono text-cyber-yellow">can't be used untrained</span>
              )}
            </div>
            <div className="flex flex-wrap gap-x-4 mt-1 text-xs font-mono text-cyber-text-dim">
              {weaponNumbers(w).map(([label, value]) => (
                <span key={label}>
                  {label} <span className="text-cyber-blue">{value}</span>
                </span>
              ))}
            </div>
            <Ranges weapon={w} bands={arms.range_bands} />
            {w.parts.length > 0 && (
              <p className="mt-1 text-xs text-cyber-text-dim">With {w.parts.join(", ")}</p>
            )}
            {w.id && w.loadable.length > 0 && (
              <label className="flex items-center gap-2 mt-1 text-xs font-mono text-cyber-text-dim">
                Loaded with
                <select
                  aria-label={`Ammunition in ${w.name}`}
                  value={w.loaded}
                  disabled={busy}
                  onChange={(e) => onLoad(w, e.target.value)}
                  className="bg-cyber-card border border-cyber-border rounded px-2 py-0.5 text-cyber-text"
                >
                  <option value="">Plain rounds</option>
                  {w.loadable.map((a) => (
                    <option key={a.id} value={a.id}>{a.label}</option>
                  ))}
                </select>
              </label>
            )}
            {w.problems.map((p) => (
              <p key={p} className="mt-1 text-xs text-cyber-yellow">Not worked out: {p}</p>
            ))}
          </div>
        );
      })}
    </div>
  );
}
