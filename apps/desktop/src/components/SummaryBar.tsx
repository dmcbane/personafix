import { Fragment } from "react";
import { useCharacterStore } from "../store/characterStore";
import { attributeShown } from "../store/helpers";
import { num, said, t, tIn, tn } from "../lang";

/** Where a problem is. English shows the code itself. */
const FIELDS: Record<string, () => string> = {
  adept_powers: () => tIn("field", "adept_powers"),
  adjustment: () => tIn("field", "adjustment"),
  arms: () => tIn("field", "arms"),
  attributes: () => tIn("field", "attributes"),
  augmentations: () => tIn("field", "augmentations"),
  availability: () => tIn("field", "availability"),
  bp_total: () => tIn("field", "bp_total"),
  complex_forms: () => tIn("field", "complex_forms"),
  contacts: () => tIn("field", "contacts"),
  critter: () => tIn("field", "critter"),
  critter_powers: () => tIn("field", "critter_powers"),
  depth: () => tIn("field", "depth"),
  drugs: () => tIn("field", "drugs"),
  enemies: () => tIn("field", "enemies"),
  essence: () => tIn("field", "essence"),
  foci: () => tIn("field", "foci"),
  forms: () => tIn("field", "forms"),
  free_skills: () => tIn("field", "free_skills"),
  free_groups: () => tIn("field", "free_groups"),
  gear: () => tIn("field", "gear"),
  incompatible: () => tIn("field", "incompatible"),
  initiation: () => tIn("field", "initiation"),
  initiations: () => tIn("field", "initiations"),
  items: () => tIn("field", "items"),
  karma: () => tIn("field", "karma"),
  knowledge: () => tIn("field", "knowledge"),
  knowledge_points: () => tIn("field", "knowledge_points"),
  knowledge_skills: () => tIn("field", "knowledge_skills"),
  ledger: () => tIn("field", "ledger"),
  life: () => tIn("field", "life"),
  life_modules: () => tIn("field", "life_modules"),
  magic: () => tIn("field", "magic"),
  magic_resonance: () => tIn("field", "magic_resonance"),
  magic_tradition: () => tIn("field", "magic_tradition"),
  martial_arts: () => tIn("field", "martial_arts"),
  matrix: () => tIn("field", "matrix"),
  maximum: () => tIn("field", "maximum"),
  mentor: () => tIn("field", "mentor"),
  metagenic: () => tIn("field", "metagenic"),
  metatype: () => tIn("field", "metatype"),
  negative: () => tIn("field", "negative"),
  nuyen: () => tIn("field", "nuyen"),
  paragon: () => tIn("field", "paragon"),
  points: () => tIn("field", "points"),
  positive: () => tIn("field", "positive"),
  preparations: () => tIn("field", "preparations"),
  priority: () => tIn("field", "priority"),
  priority_selection: () => tIn("field", "priority_selection"),
  qualities: () => tIn("field", "qualities"),
  resonance: () => tIn("field", "resonance"),
  resources: () => tIn("field", "resources"),
  skill_groups: () => tIn("field", "skill_groups"),
  skills: () => tIn("field", "skills"),
  special: () => tIn("field", "special"),
  special_attribute_pool: () => tIn("field", "special_attribute_pool"),
  spells: () => tIn("field", "spells"),
  spirits: () => tIn("field", "spirits"),
  sprites: () => tIn("field", "sprites"),
  submersion: () => tIn("field", "submersion"),
  submersions: () => tIn("field", "submersions"),
  tradition: () => tIn("field", "tradition"),
  vehicles: () => tIn("field", "vehicles"),
};

/** Some name one thing of the kind: "attributes.Body". */
const fieldShown = (field: string) => {
  const [kind, one] = field.split(".").map((part) => FIELDS[part]?.() ?? attributeShown(part));
  return one ? t("{kind}.{one}", { kind, one }) : kind;
};

export default function SummaryBar() {
  const draft = useCharacterStore((s) => s.draft);
  const budget = useCharacterStore((s) => s.budget);
  const essenceRemaining = useCharacterStore((s) => s.essence);
  const errors = useCharacterStore((s) => s.validationErrors);

  if (!draft) return null;

  const realErrors = errors.filter((e) => e.severity === "Error");
  const warnings = errors.filter((e) => e.severity === "Warning");

  return (
    <div className="bg-cyber-surface border-t border-cyber-border px-6 py-3">
      <div className="flex flex-wrap items-center gap-x-6 gap-y-1 text-sm font-mono">
        {budget.map((line) => {
          if (line.available === null) {
            return line.spent === 0 ? null : (
              <div key={line.key} className="text-cyber-text-dim">
                {t(line.label)}: <span className="text-cyber-text">{num(line.spent)}</span>
              </div>
            );
          }
          const over = line.spent > line.available;
          const color = !over
            ? "text-cyber-green"
            : line.soft
              ? "text-cyber-yellow"
              : "text-cyber-red";
          return (
            <Fragment key={line.key}>
              <div>
                <span className="text-cyber-text-dim">{t(line.label)}: </span>
                <span className={`font-bold ${color}`}>{num(line.spent)}</span>
                <span className="text-cyber-text-dim">/{num(line.available)}</span>
              </div>
              <div className="text-cyber-border">|</div>
            </Fragment>
          );
        })}
        <div className="text-cyber-text-dim">
          {t("Essence")}:{" "}
          <span
            className={
              essenceRemaining <= 0 ? "text-cyber-red" : "text-cyber-blue"
            }
          >
            {num(essenceRemaining / 100, 2)}
          </span>
        </div>
        <div className="flex-1" />
        {warnings.length > 0 && (
          <div className="text-cyber-yellow text-xs">
            {tn(warnings.length, "{n} warning", "{n} warnings")}
          </div>
        )}
        {realErrors.length > 0 && (
          <div className="text-cyber-red text-xs">
            {tn(realErrors.length, "{n} error", "{n} errors")}
          </div>
        )}
      </div>
      {(realErrors.length > 0 || warnings.length > 0) && (
        <div className="mt-2 space-y-0.5">
          {realErrors.map((e, i) => (
            <p key={`e-${i}`} className="text-cyber-red text-xs font-mono">
              {t("[error] [{field}] {message}", { field: fieldShown(e.field), message: said(e.said ?? e.message) })}
            </p>
          ))}
          {warnings.map((e, i) => (
            <p key={`w-${i}`} className="text-cyber-yellow text-xs font-mono">
              {t("[warn] [{field}] {message}", { field: fieldShown(e.field), message: said(e.said ?? e.message) })}
            </p>
          ))}
        </div>
      )}
    </div>
  );
}
