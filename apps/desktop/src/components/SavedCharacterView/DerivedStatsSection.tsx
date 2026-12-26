import { type ComputedCharacter } from "../../store/characterStore";
import { initiativeText, situationalText } from "../../store/helpers";
import { armorText } from "./items";
import MovementLines from "../MovementLines";
import StatBox from "./StatBox";
import LivingPersona from "../resonance/LivingPersona";
import { oneMonitor } from "../../store/helpers";
import { sr6Stats } from "../sr6/Sheet";

export default function DerivedStatsSection({
  saved,
  attrs,
}: {
  saved: ComputedCharacter;
  attrs: ComputedCharacter["computed_attributes"];
}) {
  const { belongings, pools } = saved;
  const immune = pools.tests.filter((t) => t.immune).map((t) => t.name.replace("Resist ", ""));
  return (
    <div className="bg-cyber-card border border-cyber-border rounded-lg p-4 mb-4">
      <h2 className="text-lg font-semibold mb-3 text-cyber-heading font-mono">// Derived Stats</h2>
      <div className="grid grid-cols-2 sm:grid-cols-4 gap-2">
        <StatBox label={saved.ai ? "Core CM" : oneMonitor(saved) ? "Condition Monitor" : "Physical CM"} value={saved.physical_condition_monitor} />
        {!oneMonitor(saved) && <StatBox label={saved.ai ? "Matrix CM" : "Stun CM"} value={saved.stun_condition_monitor} />}
        <StatBox label="Initiative" value={initiativeText(saved)} />
        <StatBox label="Essence" value={(attrs.essence / 100).toFixed(2)} accent="blue" />
        {attrs.magic !== null && <StatBox label="Magic" value={attrs.magic} accent="purple" />}
        {attrs.resonance !== null && <StatBox label="Resonance" value={attrs.resonance} accent="blue" />}
        {attrs.depth != null && <StatBox label="Depth" value={attrs.depth} accent="purple" />}
        {saved.initiation_grade > 0 && <StatBox label="Init. Grade" value={saved.initiation_grade} accent="purple" />}
        {saved.submersion_grade > 0 && <StatBox label="Subm. Grade" value={saved.submersion_grade} accent="blue" />}
        {belongings.armor.length > 0 && (
          <StatBox
            label={saved.impact_armor !== null ? "Armor (B/I)" : "Armor"}
            value={armorText(saved)}
          />
        )}
        {saved.arms.special_armor.map((a) => (
          <StatBox key={a.against} label={`Armor vs ${a.against}`} value={a.rating} />
        ))}
        {sr6Stats(saved).map(([label, value]) => <StatBox key={label} label={label} value={value} />)}
        {pools.limits.map((l) => (
          <StatBox key={l.name} label={`${l.name} limit`} value={l.value} />
        ))}
      </div>
      <div className="mt-4"><MovementLines saved={saved} /></div>
      <div className="mt-4"><LivingPersona resonance={saved.resonance} edition={saved.base.edition} /></div>
      {pools.limits.some((l) => l.situational.length > 0) && (
        <ul className="mt-3 text-xs font-mono text-cyber-text-dim">
          {pools.limits.filter((l) => l.situational.length > 0).map((l) => (
            <li key={l.name}>{l.name} limit: {situationalText(l.situational)}</li>
          ))}
        </ul>
      )}
      {immune.length > 0 && (
        <p className="mt-2 text-xs font-mono text-cyber-green">Immune to {immune.join(", ")}</p>
      )}
    </div>
  );
}
