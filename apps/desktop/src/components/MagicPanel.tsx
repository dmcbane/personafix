import { useCharacterStore, isPointBuy, isSr4Priority } from "../store/characterStore";
import { traditionLabel } from "../store/helpers";
import DraftMagic from "./magic/DraftMagic";
import { t } from "../lang";

export default function MagicPanel() {
  const draft = useCharacterStore((s) => s.draft);
  if (!draft) return null;
  const tradition = draft.magic_tradition;

  // SR5 with no tradition: show guidance
  if (draft.edition === "SR5" && !tradition) {
    return (
      <div>
        <h2 className="text-xl font-semibold mb-4 text-cyber-heading">// {t("Magic")}</h2>
        <div className="text-cyber-yellow text-sm font-mono bg-cyber-yellow-dim/20 border border-cyber-yellow/30 rounded px-3 py-2">
          {isPointBuy(draft)
            ? t("Take the Magician, Adept, Mystic Adept or Technomancer quality to unlock Magic options.")
            : t("Choose an awakened tradition in the Priority tab to unlock Magic options.")}
        </div>
      </div>
    );
  }

  return (
    <div>
      <h2 className="text-xl font-semibold mb-4 text-cyber-heading">
        // {t("Magic")}
        {tradition && (
          <span className="ml-2 text-sm text-cyber-blue font-mono">
            [{traditionLabel(tradition)}]
          </span>
        )}
      </h2>

      {/* Warning if not awakened (SR4 only) */}
      {draft.edition === "SR4" && !tradition && (
        <div className="text-cyber-yellow text-sm font-mono mb-4 bg-cyber-yellow-dim/20 border border-cyber-yellow/30 rounded px-3 py-2">
          {isSr4Priority(draft)
            ? t("Choose an awakened tradition in the Priority tab to unlock Magic options.")
            : t("Take the Magician, Adept, Mystic Adept or Technomancer quality to use magic or resonance")}
        </div>
      )}

      {tradition && <DraftMagic />}
    </div>
  );
}
