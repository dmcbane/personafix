import { type ComputedCharacter } from "../../store/characterStore";

export default function AttributesSection({
  attrs,
}: {
  attrs: ComputedCharacter["computed_attributes"];
}) {
  return (
    <div className="bg-cyber-card border border-cyber-border rounded-lg p-4 mb-4">
      <h2 className="text-lg font-semibold mb-3 text-cyber-heading font-mono">// Attributes</h2>
      <div className="grid grid-cols-3 sm:grid-cols-5 gap-2">
        {(
          [
            ["BOD", attrs.body],
            ["AGI", attrs.agility],
            ["REA", attrs.reaction],
            ["STR", attrs.strength],
            ["WIL", attrs.willpower],
            ["LOG", attrs.logic],
            ["INT", attrs.intuition],
            ["CHA", attrs.charisma],
            ["EDG", attrs.edge],
          ] as [string, number][]
        ).map(([label, value]) => (
          <div key={label} className="bg-cyber-surface border border-cyber-border rounded px-3 py-2 text-center">
            <div className="text-cyber-blue text-xs font-mono">{label}</div>
            <div className="text-xl font-bold text-cyber-heading">{value}</div>
          </div>
        ))}
      </div>
    </div>
  );
}
