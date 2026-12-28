import { useState } from "react";
import type { ComputedCharacter, DraftComplexForm, Sustained } from "../../store/types";
import { lasts } from "../magic/Kept";
import Why from "../place/Why";
import { FIELD } from "../magic/parts";
import LivingPersona from "./LivingPersona";
import { formLabel } from "./text";
import { codes, name, t } from "../../lang";

const SPRITE_SKILLS = ["Compiling", "Registering", "Decompiling"];

/** What is stored is English. */
const formKept = (f: DraftComplexForm) => (f.choice ? `${f.name} (${f.choice})` : f.name);

/** Dice for complex forms and sprites, and the fading at a level, for use at the table. */
export default function Threading({ saved, wounds, lucky, keep, roll }: { saved: ComputedCharacter; wounds: number; /** Edge goes into the next roll. */ lucky: boolean; keep: (one: Sustained) => void; roll: (dice: number, label: string) => void }) {
  const { base, resonance, pools } = saved;
  const own = saved.computed_attributes.resonance ?? 0;
  const most = Math.max(1, 2 * own);
  const [level, setLevel] = useState(Math.max(1, own));
  if (!resonance.persona) return null;
  const skills = pools.skills.filter((s) => SPRITE_SKILLS.includes(s.name) && s.rating > 0);
  const resist = pools.tests.find((t) => t.name === "Fading");
  const byLevel = resonance.forms.some((f) => f.fading_by_level.length > 0);
  const sr4 = base.edition === "SR4";
  // Wounds don't count when resisting damage, which fading is.
  const die = (dice: number, label: string, hurts = true) => (
    <button
      key={label}
      onClick={() => roll(Math.max(lucky ? -Infinity : 0, dice + (hurts ? wounds : -(pools.load?.dice ?? 0))), label)}
      className="px-2 py-0.5 text-xs font-mono border border-cyber-border rounded hover:border-cyber-blue hover:text-cyber-blue"
    >
      {label} ({dice})
    </button>
  );
  return (
    <div className="mt-4 bg-cyber-card border border-cyber-border rounded-lg p-4">
      <div className="flex flex-wrap items-center gap-4 mb-3">
        <h2 className="text-sm font-semibold text-cyber-heading font-mono">// {t("Resonance")}</h2>
        {byLevel && (
          <label className="flex items-center gap-2 text-xs font-mono text-cyber-text-dim">
            {t("Level")}
            <input
              type="number"
              min={1}
              max={most}
              value={level}
              onChange={(e) => setLevel(Math.min(most, Math.max(1, Math.round(Number(e.target.value)))))}
              className={`${FIELD} w-16`}
            />
          </label>
        )}
        {resist && die(resist.value, t("Resist fading"), false)}
        <Why test="matrix" />
        {sr4 && resonance.threading !== null && die(resonance.threading, t("Threading"))}
        {skills.map((s) => s.pool !== null && die(s.pool, name("skills/skills", s.name)))}
      </div>
      <div className="space-y-1 mb-4">
        {base.complex_forms.map((f) => {
          const dice = resonance.forms.find((d) => d.id === f.id);
          if (!dice) return null;
          const skill = dice.skill && name("skills/skills", dice.skill);
          const by = dice.by_attribute ?? [];
          return (
            <div key={f.id} className="flex items-center gap-3 text-xs font-mono text-cyber-text-dim">
              <span className="flex-1 text-cyber-text">{formLabel(f)}</span>
              {f.rating > 0 && <span>{t("rating {n}", { n: f.rating })}</span>}
              {dice.fading && <span>{t("fading {fading}", { fading: dice.fading_by_level[level - 1] ?? codes("formula", dice.fading) })}</span>}
              {dice.skill && (dice.pool === null ? <span>{t("needs {skill}", { skill })}</span> : by.length === 0 && die(dice.pool, `${skill}: ${formLabel(f)}`))}
              {by.map(([code, n]) => die(n, t("{skill} with {attribute}: {name}", { skill, attribute: t(code), name: formLabel(f) })))}
              {!sr4 && lasts(f.duration) && (
                <button
                  aria-label={t("Keep up {name}", { name: formLabel(f) })}
                  onClick={() => keep({ name: formKept(f), category: "", drain: 0, focus: "", force: level, of: f.id })}
                  className="px-2 py-0.5 border border-cyber-border rounded hover:border-cyber-blue hover:text-cyber-blue"
                >
                  {t("Keep up")}
                </button>
              )}
            </div>
          );
        })}
      </div>
      {resonance.free_sustained > 0 && (
        <p className="text-xs text-cyber-text-dim mb-3">{t("Sustained without a penalty: {n}", { n: resonance.free_sustained })}</p>
      )}
      <LivingPersona resonance={resonance} edition={base.edition} />
    </div>
  );
}
