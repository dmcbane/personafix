import { AboutOwned } from "./BookText";
import type { Arms, WeaponStats } from "../store/types";
import Loaded from "./Loaded";
import { Check } from "./magic/parts";
import { weaponNumbers, weaponShown } from "./weaponNumbers";
import { anything, name, said, t } from "../lang";
import { useScene } from "../store/scene";
import Why from "./place/Why";

interface Props {
  arms: Arms;
  /** Dice lost to wounds, as a negative number. */
  wounds?: number;
  /** Edge goes into the next roll, so no dice are no reason not to try. */
  lucky?: boolean;
  busy: boolean;
  onRoll: (pool: number, label: string) => void;
  /** Puts ammunition in a weapon; "" takes it out. */
  onLoad: (weapon: WeaponStats, ammunition: string) => void;
  /** Puts a weapon in the worse hand, or back in the better one. */
  onHand: (weapon: WeaponStats, offHand: boolean) => void;
}

/** "Short", or "Medium (-1)" with what it does to the dice. */
const bandShown = (band: string) => band.replace(/^\w+/, (word) => t(word));

function Ranges({ weapon, bands }: { weapon: WeaponStats; bands: string[] }) {
  if (weapon.ranges.length === 0) return null;
  return (
    <table className="mt-1 text-xs font-mono text-cyber-text-dim">
      <thead>
        <tr>
          <th className="text-left font-normal pr-4">{t("Range (m)")}</th>
          {bands.map((b) => (
            <th key={b} className="text-left font-normal pr-4">{bandShown(b)}</th>
          ))}
        </tr>
      </thead>
      <tbody>
        {weapon.ranges.map((r) => (
          <tr key={r.name}>
            <td className="pr-4">{name(["weapons/categories", "ranges/ranges"], r.name)}</td>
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
export default function WeaponList({ arms, wounds = 0, lucky = false, busy, onRoll, onLoad, onHand }: Props) {
  const scene = useScene();
  return (
    <div className="space-y-2">
      {arms.weapons.map((w, i) => {
        const test = w.reach === null ? "ranged" : "melee";
        const called = weaponShown(w.name);
        const pool = w.pool === null ? null : Math.max(lucky ? -Infinity : 0, w.pool + wounds + scene.extra(test));
        return (
          <div key={w.id || i} className="bg-cyber-surface border border-cyber-border rounded px-3 py-2 text-sm">
            <div className="flex items-center gap-2">
              <span className="flex-1 text-cyber-text">
                {called}
                <AboutOwned id={w.id} />
                {w.holder && <span className="text-xs text-cyber-text-dim"> {t("on {holder}", { holder: anything(w.holder) })}</span>}
              </span>
              <span className="text-xs font-mono text-cyber-text-dim">
                {[name("skills/skills", w.skill), name(["skills/specs", ""], w.specialization)].filter(Boolean).join(": ")}
              </span>
              <Why test={test} />
              {pool !== null ? (
                <button
                  disabled={pool === 0 && !lucky}
                  onClick={() => onRoll(pool, `${called} (${pool})`)}
                  aria-label={t("Roll {name}", { name: called })}
                  className="px-2 py-0.5 text-xs font-mono border border-cyber-green-dim text-cyber-green rounded hover:border-cyber-green disabled:opacity-50"
                >
                  {t("{dice} dice", { dice: pool })}
                </button>
              ) : (
                w.skill && <span className="text-xs font-mono text-cyber-yellow">{t("can't be used untrained")}</span>
              )}
            </div>
            <div className="flex flex-wrap gap-x-4 mt-1 text-xs font-mono text-cyber-text-dim">
              {weaponNumbers(w).map(([label, value]) => (
                <span key={label}>
                  {t(label)} <span className="text-cyber-blue">{value}</span>
                </span>
              ))}
            </div>
            <Ranges weapon={w} bands={arms.range_bands} />
            {w.parts.length > 0 && (
              <p className="mt-1 text-xs text-cyber-text-dim">{t("With {names}", { names: w.parts.map(anything).join(", ") })}</p>
            )}
            <Loaded weapon={w} busy={busy} onLoad={onLoad} />
            {w.off_hand !== null && (
              <Check label={t("{name} in the off hand", { name: called })} checked={w.off_hand} disabled={busy} onChange={(off) => onHand(w, off)}>
                {t("In the off hand (-2 dice)")}
              </Check>
            )}
            {w.problems.map((p) => (
              <p key={p.english} className="mt-1 text-xs text-cyber-yellow">{t("Not worked out: {problem}", { problem: said(p) })}</p>
            ))}
          </div>
        );
      })}
    </div>
  );
}
