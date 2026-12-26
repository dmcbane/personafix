import type { AttackRatings, LedgerEvent, Sr6Weapon } from "../../store/types";
import { button } from "./ui";

const RANGES = ["Close", "Near", "Medium", "Far", "Extreme"];

const change = (id: string, name: string, change: object): LedgerEvent => ({
  ItemChanged: { item_id: id, item_name: name, change, nuyen: 0, karma: 0 },
});

function Ratings({ of }: { of: AttackRatings }) {
  return (
    <>
      {of.map((r, i) => (
        <td key={i} className="pr-4 text-cyber-text">{r ?? "—"}</td>
      ))}
    </>
  );
}

function Weapon({ weapon: w, wounds, shift, busy, apply, onRoll, playing }: Props & { weapon: Sr6Weapon }) {
  const pool = w.pool === null ? null : Math.max(0, w.pool + (wounds ?? 0) + (shift?.(w.skill) ?? 0));
  const inside = w.ammunition.find((a) => a.id === w.loaded);
  const modes = [{ name: "", rounds: 1, attack_ratings: w.attack_ratings, damage: w.damage }, ...w.modes];
  // Rounds count as used once they are fired, not when they are loaded.
  const fire = (rounds: number) =>
    inside &&
    apply([
      change(w.id, w.name, { rounds: w.rounds - rounds }),
      change(inside.id, inside.name, { quantity: inside.left - rounds }),
    ]);
  const load = (id: string) => {
    const left = w.ammunition.find((a) => a.id === id)?.left ?? 0;
    apply([change(w.id, w.name, { loaded: id, rounds: Math.min(w.magazine, left) })]);
  };
  return (
    <div className="bg-cyber-surface border border-cyber-border rounded px-3 py-2 text-sm">
      <div className="flex items-center gap-2">
        <span className="flex-1 text-cyber-text">
          {w.name}
          {w.holder && <span className="text-xs text-cyber-text-dim"> on {w.holder}</span>}
        </span>
        <span className="text-xs font-mono text-cyber-text-dim">
          {[w.skill, w.specialization].filter(Boolean).join(": ")}
        </span>
        {pool === null ? (
          <span className="text-xs font-mono text-cyber-yellow">no dice</span>
        ) : (
          <button
            disabled={pool === 0}
            onClick={() => onRoll(pool, `${w.name} (${pool})`)}
            aria-label={`Roll ${w.name}`}
            className={button}
          >
            {pool} dice
          </button>
        )}
      </div>
      <table className="mt-1 text-xs font-mono text-cyber-text-dim">
        <thead>
          <tr>
            <th className="text-left font-normal pr-4">Attack Rating</th>
            {RANGES.map((r) => (
              <th key={r} className="text-left font-normal pr-4">{r}</th>
            ))}
            <th className="text-left font-normal pr-4">Damage</th>
          </tr>
        </thead>
        <tbody>
          {modes.map((m) => (
            <tr key={m.name}>
              <td className="pr-4">{m.name || (w.magazine > 1 ? "SS" : "")}</td>
              <Ratings of={m.attack_ratings} />
              <td className="pr-4 text-cyber-blue">{m.damage}</td>
              <td>
                {playing && w.magazine > 0 && (
                  <button
                    disabled={busy || !inside || w.rounds < m.rounds}
                    onClick={() => fire(m.rounds)}
                    aria-label={`Fire ${w.name} ${m.name || "SS"}`}
                    className="text-cyber-green hover:underline disabled:opacity-30"
                  >
                    fire {m.rounds}
                  </button>
                )}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      {w.magazine > 0 && (
        <div className="flex flex-wrap items-center gap-3 mt-1 text-xs font-mono text-cyber-text-dim">
          <span>
            Loaded: <span className="text-cyber-green">{w.rounds}</span>/{w.magazines.join(" or ") || w.magazine}
          </span>
          {w.ammunition.length === 0 && <span className="text-cyber-yellow">No ammunition for it.</span>}
          {w.ammunition.length > 0 && w.id && (
            <select
              aria-label={`Ammunition in ${w.name}`}
              value={w.loaded}
              disabled={busy}
              onChange={(e) => load(e.target.value)}
              className="bg-cyber-card border border-cyber-border rounded px-2 py-0.5 text-cyber-text"
            >
              <option value="">Empty</option>
              {w.ammunition.map((a) => (
                <option key={a.id} value={a.id}>{a.name}: {a.left} left</option>
              ))}
            </select>
          )}
          {inside && (
            <button disabled={busy || w.rounds >= Math.min(w.magazine, inside.left)} onClick={() => load(w.loaded)} aria-label={`Reload ${w.name}`} className={button}>
              Reload
            </button>
          )}
        </div>
      )}
      {w.thrown !== null && (
        <div className="flex items-center gap-3 mt-1 text-xs font-mono text-cyber-text-dim">
          <span><span className="text-cyber-green">{w.thrown}</span> left</span>
          {playing && (
            <button
              disabled={busy || w.thrown < 1}
              onClick={() => apply([change(w.id, w.name, { quantity: (w.thrown ?? 1) - 1 })])}
              aria-label={`Throw ${w.name}`}
              className={button}
            >
              Throw one
            </button>
          )}
        </div>
      )}
      {w.parts.length > 0 && <p className="mt-1 text-xs text-cyber-text-dim">With {w.parts.join(", ")}</p>}
      {w.notes.map((n) => <p key={n} className="mt-1 text-xs text-cyber-yellow">{n}</p>)}
    </div>
  );
}

export interface Props {
  wounds?: number;
  /** Dice more or fewer for the skill, by the limb that is used. */
  shift?: (skill: string) => number;
  busy: boolean;
  apply: (events: LedgerEvent[]) => void;
  onRoll: (pool: number, label: string) => void;
  /** Whether it can be fired. */
  playing?: boolean;
}

/** Everything the character can attack with. */
export default function Weapons({ weapons, ...props }: Props & { weapons: Sr6Weapon[] }) {
  return (
    <div className="space-y-2">
      {weapons.map((w, i) => <Weapon key={w.id || i} weapon={w} {...props} />)}
    </div>
  );
}
