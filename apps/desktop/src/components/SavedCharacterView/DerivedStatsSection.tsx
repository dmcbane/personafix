import { type ComputedCharacter } from "../../store/characterStore";
import { initiativeText, situationalText } from "../../store/helpers";
import { armorText } from "./items";
import MovementLines from "../MovementLines";
import StatBox from "./StatBox";
import LivingPersona from "../resonance/LivingPersona";
import { oneMonitor } from "../../store/helpers";
import { sr6Stats } from "../sr6/Sheet";
import { anything, k, num, t } from "../../lang";

/** Tests without "Resist". */
export const IMMUNITIES = [
  k("toxin: contact"),
  k("toxin: ingested"),
  k("toxin: inhaled"),
  k("toxin: injected"),
  k("disease: contact"),
  k("disease: ingested"),
  k("disease: inhaled"),
  k("disease: injected"),
];

export default function DerivedStatsSection({
  saved,
  attrs,
}: {
  saved: ComputedCharacter;
  attrs: ComputedCharacter["computed_attributes"];
}) {
  const { belongings, pools } = saved;
  const immune = pools.tests.filter((test) => test.immune).map((test) => test.name.replace("Resist ", ""));
  const limitShown = (limit: string) => {
    const label = `${limit} limit`;
    return t(label);
  };
  return (
    <div className="bg-cyber-card border border-cyber-border rounded-lg p-4 mb-4">
      <h2 className="text-lg font-semibold mb-3 text-cyber-heading font-mono">// {t("Derived Stats")}</h2>
      <div className="grid grid-cols-2 sm:grid-cols-4 gap-2">
        <StatBox label={saved.ai ? t("Core CM") : oneMonitor(saved) ? t("Condition Monitor") : t("Physical CM")} value={saved.physical_condition_monitor} />
        {!oneMonitor(saved) && <StatBox label={saved.ai ? t("Matrix CM") : t("Stun CM")} value={saved.stun_condition_monitor} />}
        <StatBox label={t("Initiative")} value={initiativeText(saved)} />
        <StatBox label={t("Essence")} value={num(attrs.essence / 100, 2)} accent="blue" />
        {attrs.magic !== null && <StatBox label={t("Magic")} value={attrs.magic} accent="purple" />}
        {attrs.resonance !== null && <StatBox label={t("Resonance")} value={attrs.resonance} accent="blue" />}
        {attrs.depth != null && <StatBox label={t("Depth")} value={attrs.depth} accent="purple" />}
        {saved.initiation_grade > 0 && <StatBox label={t("Init. Grade")} value={saved.initiation_grade} accent="purple" />}
        {saved.submersion_grade > 0 && <StatBox label={t("Subm. Grade")} value={saved.submersion_grade} accent="blue" />}
        {belongings.armor.length > 0 && (
          <StatBox
            label={saved.impact_armor !== null ? t("Armor (B/I)") : t("Armor")}
            value={armorText(saved)}
          />
        )}
        {saved.arms.special_armor.map((a) => (
          <StatBox key={a.against} label={t("Armor vs {what}", { what: anything(a.against) })} value={a.rating} />
        ))}
        {sr6Stats(saved).map(([label, value]) => <StatBox key={label} label={label} value={value} />)}
        {pools.limits.map((l) => (
          <StatBox key={l.name} label={limitShown(l.name)} value={l.value} />
        ))}
      </div>
      <div className="mt-4"><MovementLines saved={saved} /></div>
      <div className="mt-4"><LivingPersona resonance={saved.resonance} edition={saved.base.edition} /></div>
      {pools.limits.some((l) => l.situational.length > 0) && (
        <ul className="mt-3 text-xs font-mono text-cyber-text-dim">
          {pools.limits.filter((l) => l.situational.length > 0).map((l) => (
            <li key={l.name}>{`${limitShown(l.name)}: ${situationalText(l.situational)}`}</li>
          ))}
        </ul>
      )}
      {immune.length > 0 && (
        <p className="mt-2 text-xs font-mono text-cyber-green">{t("Immune to {list}", { list: immune.map((what) => t(what)).join(", ") })}</p>
      )}
    </div>
  );
}
