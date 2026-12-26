import type { WeaponStats } from "../store/types";
import { name, t } from "../lang";
import { weaponShown } from "./weaponNumbers";

/** Picks what a weapon is loaded with. "" takes it out. */
export default function Loaded({
  weapon: w,
  busy,
  onLoad,
}: {
  weapon: WeaponStats;
  busy: boolean;
  onLoad: (weapon: WeaponStats, ammunition: string) => void;
}) {
  if (!w.id || w.loadable.length === 0) return null;
  return (
    <label className="flex items-center gap-2 mt-1 text-xs font-mono text-cyber-text-dim">
      {t("Loaded with")}
      <select
        aria-label={t("Ammunition in {name}", { name: weaponShown(w.name) })}
        value={w.loaded}
        disabled={busy}
        onChange={(e) => onLoad(w, e.target.value)}
        className="bg-cyber-card border border-cyber-border rounded px-2 py-0.5 text-cyber-text"
      >
        <option value="">{t("Plain rounds")}</option>
        {w.loadable.map((a) => (
          <option key={a.id} value={a.id}>{name("gear/gears", a.label)}</option>
        ))}
      </select>
    </label>
  );
}
