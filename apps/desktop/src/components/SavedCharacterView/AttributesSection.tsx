import { type ComputedCharacter } from "../../store/characterStore";
import { initiativeShown } from "../../store/helpers";
import { weaponNumbers, weaponShown } from "../weaponNumbers";
import StatBox from "./StatBox";
import { t } from "../../lang";

export default function AttributesSection({
  attrs,
  natural,
  animal,
}: {
  attrs: ComputedCharacter["computed_attributes"];
  /** Without augmentations, to show where they differ. */
  natural?: ComputedCharacter["computed_attributes"];
  animal?: ComputedCharacter["animal"];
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
      {animal && (
        <>
          <h3 className="text-sm text-cyber-text-dim font-mono mt-4 mb-2">{t("Animal form")}</h3>
          <div className="grid grid-cols-3 sm:grid-cols-5 gap-2" data-testid="animal-form">
            {["BOD", "AGI", "REA", "STR", "WIL", "LOG", "INT", "CHA"].map((label, i) => (
              <StatBox key={label} label={t(label)} value={animal.attributes[i]} />
            ))}
            <StatBox label={t("Physical CM")} value={animal.physical_condition_monitor} />
            <StatBox label={t("Stun CM")} value={animal.stun_condition_monitor} />
            <StatBox label={t("Initiative")} value={initiativeShown("SR5", animal.initiative, animal.initiative_dice)} />
            <StatBox label={t("Physical limit")} value={animal.physical_limit} />
            <StatBox label={t("Mental limit")} value={animal.mental_limit} />
            <StatBox label={t("Social limit")} value={animal.social_limit} />
          </div>
          {animal.weapons.map((w) => (
            <p key={w.name} className="text-xs font-mono text-cyber-text-dim mt-1">
              <span className="text-cyber-text">{weaponShown(w.name)}</span>{" "}
              {[w.pool !== null && t("{n} dice", { n: w.pool }), ...weaponNumbers(w).map(([label, value]) => `${t(label)} ${value}`)].filter(Boolean).join(" · ")}
            </p>
          ))}
        </>
      )}
    </div>
  );
}
