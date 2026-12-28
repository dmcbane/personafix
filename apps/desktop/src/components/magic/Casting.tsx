import { useState } from "react";
import type { ComputedCharacter, Sustained } from "../../store/types";
import { lasts } from "./Kept";
import { FIELD } from "./parts";
import { codes, name, t } from "../../lang";
import { useScene } from "../../store/scene";
import Why from "../place/Why";

const SPIRIT_SKILLS = ["Summoning", "Binding", "Banishing"];

/** Dice for casting and for spirits, and the drain at a Force, for use at the table. */
export default function Casting({ saved, wounds, lucky, keep, roll }: { saved: ComputedCharacter; wounds: number; /** Edge goes into the next roll. */ lucky: boolean; keep: (one: Sustained) => void; roll: (dice: number, label: string) => void }) {
  const [force, setForce] = useState(Math.max(1, saved.magic.magician));
  const { base, magic, pools } = saved;
  const skills = pools.skills.filter((s) => SPIRIT_SKILLS.includes(s.name) && s.rating > 0);
  const resist = pools.tests.find((t) => t.name === "Drain");
  if (magic.spells.length === 0 && skills.length === 0) return null;
  // Wounds don't count when resisting damage, which drain is.
  const scene = useScene();
  const die = (own: number, label: string, test: "magic" | "casting" | "drain" = "magic") => {
    const hurts = test !== "drain";
    // Every test has some of it already, with the wounds.
    const more = hurts ? scene.extra(test) : scene.dice(test);
    const dice = own + more;
    return (

    <button
      key={label}
      onClick={() => roll(Math.max(lucky ? -Infinity : 0, dice + (hurts ? wounds : -(pools.load?.dice ?? 0))), label)}
      className="px-2 py-0.5 text-xs font-mono border border-cyber-border rounded hover:border-cyber-blue hover:text-cyber-blue"
    >
      {label} ({own + scene.dice(test)})
    </button>
    );
  };
  return (
    <div className="mt-4 bg-cyber-card border border-cyber-border rounded-lg p-4">
      <div className="flex flex-wrap items-center gap-4 mb-3">
        <h2 className="text-sm font-semibold text-cyber-heading font-mono">// {t("Magic")}</h2>
        {magic.spells.length > 0 && (
          <label className="flex items-center gap-2 text-xs font-mono text-cyber-text-dim">
            {t("Force")}
            <input
              type="number"
              min={1}
              max={Math.max(1, 2 * magic.magician)}
              value={force}
              onChange={(e) => setForce(Math.min(Math.max(1, 2 * magic.magician), Math.max(1, Math.round(Number(e.target.value)))))}
              className={`${FIELD} w-16`}
            />
          </label>
        )}
        {resist && die(resist.value, t("Resist drain"), "drain")}
        {skills.map((s) => s.pool !== null && die(s.pool, name("skills/skills", s.name)))}
      </div>
      <p><Why test="casting" /></p>
      {(magic.reagents ?? []).map((r) => (
        <p key={r.item_id} className="mb-2 text-xs font-mono text-cyber-text-dim">
          {r.tradition ? `${name("gear/gears", r.name)} (${name("traditions/traditions", r.tradition)})` : name("gear/gears", r.name)}: {t("{drams} drams", { drams: r.drams })}
          {r.strength < r.drams && <span className="text-cyber-yellow"> · {t("they are for another tradition and count as {strength}", { strength: r.strength })}</span>}
        </p>
      ))}
      <div className="space-y-1">
        {base.spells.map((s) => {
          const casting = magic.spells.find((c) => c.id === s.id);
          if (!casting) return null;
          const shown = name("spells/spells", s.name);
          const skill = name("skills/skills", casting.skill);
          return (
            <div key={s.id} className="flex items-center gap-3 text-xs font-mono text-cyber-text-dim">
              <span className="flex-1 text-cyber-text">{s.alchemical ? t("{name} (preparation)", { name: shown }) : shown}</span>
              <span>{t("drain {drain}", { drain: casting.drain_by_force[force - 1] ?? codes("formula", casting.drain) })}</span>
              {casting.pool === null ? <span>{t("needs {skill}", { skill })}</span> : die(casting.pool, `${skill}: ${shown}`, "casting")}
              {lasts(s.duration) && !s.alchemical && (
                <button
                  aria-label={t("Keep up {name}", { name: shown })}
                  onClick={() => keep({ name: s.name, category: s.category, drain: 0, focus: "", force: force, of: s.id })}
                  className="px-2 py-0.5 border border-cyber-border rounded hover:border-cyber-blue hover:text-cyber-blue"
                >
                  {t("Keep up")}
                </button>
              )}
            </div>
          );
        })}
      </div>
    </div>
  );
}
