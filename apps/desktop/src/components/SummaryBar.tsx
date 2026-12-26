import { Fragment } from "react";
import { useCharacterStore } from "../store/characterStore";
import { num, said, t, tn } from "../lang";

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
              {t("[error] [{field}] {message}", { field: e.field, message: said(e.said ?? e.message) })}
            </p>
          ))}
          {warnings.map((e, i) => (
            <p key={`w-${i}`} className="text-cyber-yellow text-xs font-mono">
              {t("[warn] [{field}] {message}", { field: e.field, message: said(e.said ?? e.message) })}
            </p>
          ))}
        </div>
      )}
    </div>
  );
}
