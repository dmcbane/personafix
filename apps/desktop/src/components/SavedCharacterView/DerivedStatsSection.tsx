import { type ComputedCharacter } from "../../store/characterStore";
import { armorText } from "./items";
import StatBox from "./StatBox";

export default function DerivedStatsSection({
  saved,
  attrs,
}: {
  saved: ComputedCharacter;
  attrs: ComputedCharacter["computed_attributes"];
}) {
  const { belongings } = saved;
  return (
    <div className="bg-cyber-card border border-cyber-border rounded-lg p-4 mb-4">
      <h2 className="text-lg font-semibold mb-3 text-cyber-heading font-mono">// Derived Stats</h2>
      <div className="grid grid-cols-2 sm:grid-cols-4 gap-2">
        <StatBox label="Physical CM" value={saved.physical_condition_monitor} />
        <StatBox label="Stun CM" value={saved.stun_condition_monitor} />
        <StatBox label="Initiative" value={`${saved.initiative} + ${saved.initiative_dice}d6`} />
        <StatBox label="Essence" value={(attrs.essence / 100).toFixed(2)} accent="blue" />
        {attrs.magic !== null && <StatBox label="Magic" value={attrs.magic} accent="purple" />}
        {attrs.resonance !== null && <StatBox label="Resonance" value={attrs.resonance} accent="blue" />}
        {saved.initiation_grade > 0 && <StatBox label="Init. Grade" value={saved.initiation_grade} accent="purple" />}
        {saved.submersion_grade > 0 && <StatBox label="Subm. Grade" value={saved.submersion_grade} accent="blue" />}
        {belongings.armor.length > 0 && (
          <StatBox
            label={saved.impact_armor !== null ? "Armor (B/I)" : "Armor"}
            value={armorText(saved)}
          />
        )}
      </div>
    </div>
  );
}
