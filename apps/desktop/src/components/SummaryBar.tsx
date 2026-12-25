import { Fragment } from "react";
import { GRADE_MULTIPLIER, useCharacterStore } from "../store/characterStore";

export default function SummaryBar() {
  const draft = useCharacterStore((s) => s.draft);
  const budget = useCharacterStore((s) => s.budget);
  const errors = useCharacterStore((s) => s.validationErrors);

  if (!draft) return null;

  const augEssenceUsed = draft.augmentations.reduce((sum, a) => {
    const mult = GRADE_MULTIPLIER[a.grade] ?? 100;
    return sum + Math.floor((a.essence_cost * mult) / 100);
  }, 0);
  const essenceRemaining = 600 - augEssenceUsed;

  const realErrors = errors.filter((e) => e.severity === "Error");
  const warnings = errors.filter((e) => e.severity === "Warning");

  return (
    <div className="bg-cyber-surface border-t border-cyber-border px-6 py-3">
      <div className="flex flex-wrap items-center gap-x-6 gap-y-1 text-sm font-mono">
        {budget.map((line) => {
          if (line.available === null) {
            return line.spent === 0 ? null : (
              <div key={line.key} className="text-cyber-text-dim">
                {line.label}: <span className="text-cyber-text">{line.spent.toLocaleString()}</span>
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
                <span className="text-cyber-text-dim">{line.label}: </span>
                <span className={`font-bold ${color}`}>{line.spent.toLocaleString()}</span>
                <span className="text-cyber-text-dim">/{line.available.toLocaleString()}</span>
              </div>
              <div className="text-cyber-border">|</div>
            </Fragment>
          );
        })}
        <div className="text-cyber-text-dim">
          Essence:{" "}
          <span
            className={
              essenceRemaining <= 0 ? "text-cyber-red" : "text-cyber-blue"
            }
          >
            {(essenceRemaining / 100).toFixed(2)}
          </span>
        </div>
        <div className="flex-1" />
        {warnings.length > 0 && (
          <div className="text-cyber-yellow text-xs">
            {warnings.length} warning{warnings.length > 1 ? "s" : ""}
          </div>
        )}
        {realErrors.length > 0 && (
          <div className="text-cyber-red text-xs">
            {realErrors.length} error{realErrors.length > 1 ? "s" : ""}
          </div>
        )}
      </div>
      {(realErrors.length > 0 || warnings.length > 0) && (
        <div className="mt-2 space-y-0.5">
          {realErrors.map((e, i) => (
            <p key={`e-${i}`} className="text-cyber-red text-xs font-mono">
              [error] [{e.field}] {e.message}
            </p>
          ))}
          {warnings.map((e, i) => (
            <p key={`w-${i}`} className="text-cyber-yellow text-xs font-mono">
              [warn] [{e.field}] {e.message}
            </p>
          ))}
        </div>
      )}
    </div>
  );
}
