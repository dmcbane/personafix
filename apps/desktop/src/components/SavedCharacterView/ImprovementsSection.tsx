import type { Dispatch, SetStateAction } from "react";
import { type ComputedCharacter, type LedgerEvent } from "../../store/characterStore";
import LearningSection from "./LearningSection";
import { rich, t } from "../../lang";

export default function ImprovementsSection({
  saved,
  applying,
  showImprove,
  setShowImprove,
  apply,
}: {
  saved: ComputedCharacter;
  applying: boolean;
  showImprove: boolean;
  setShowImprove: Dispatch<SetStateAction<boolean>>;
  apply: (event: LedgerEvent) => Promise<void>;
}) {
  return (
    <div className="bg-cyber-card border border-cyber-border rounded-lg p-4">
      <button onClick={() => setShowImprove((s) => !s)}
        className="text-lg font-semibold text-cyber-heading font-mono flex items-center gap-2 w-full text-left">
        // {t("Karma Improvements")}
        <span className="text-xs text-cyber-text-dim ml-auto">{showImprove ? t("▲ collapse") : t("▼ expand")}</span>
      </button>
      <p className="text-xs text-cyber-text-dim font-mono mt-1 mb-3">
        {rich("Available: {karma} karma", { karma: <span className="text-cyber-green">{saved.total_karma_earned - saved.total_karma_spent}</span> })}
      </p>

      {showImprove && (
        <>
          <LearningSection saved={saved} applying={applying} apply={apply} />
        </>
      )}
    </div>
  );
}
