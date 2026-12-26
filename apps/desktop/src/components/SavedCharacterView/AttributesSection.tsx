import { type ComputedCharacter } from "../../store/characterStore";
import { t } from "../../lang";

export default function AttributesSection({
  attrs,
  natural,
}: {
  attrs: ComputedCharacter["computed_attributes"];
  /** Without augmentations, to show where they differ. */
  natural?: ComputedCharacter["computed_attributes"];
}) {
  return (
    <div className="bg-cyber-card border border-cyber-border rounded-lg p-4 mb-4">
      <h2 className="text-lg font-semibold mb-3 text-cyber-heading font-mono">// {t("Attributes")}</h2>
      <div className="grid grid-cols-3 sm:grid-cols-5 gap-2">
        {(
          [
            ["BOD", "body"],
            ["AGI", "agility"],
            ["REA", "reaction"],
            ["STR", "strength"],
            ["WIL", "willpower"],
            ["LOG", "logic"],
            ["INT", "intuition"],
            ["CHA", "charisma"],
            ["EDG", "edge"],
          ] as const
        ).map(([label, field]) => (
          <div key={label} className="bg-cyber-surface border border-cyber-border rounded px-3 py-2 text-center">
            <div className="text-cyber-blue text-xs font-mono">{t(label)}</div>
            <div className="text-xl font-bold text-cyber-heading">{attrs[field]}</div>
            {natural && natural[field] !== attrs[field] && (
              <div className="text-xs font-mono text-cyber-text-dim">{t("natural {n}", { n: natural[field] })}</div>
            )}
          </div>
        ))}
      </div>
    </div>
  );
}
