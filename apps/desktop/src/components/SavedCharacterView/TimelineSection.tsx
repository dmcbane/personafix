import type { Dispatch, SetStateAction } from "react";
import { type LedgerEvent } from "../../store/characterStore";
import { formatEvent } from "./formatEvent";
import { t } from "../../lang";

/** Only the last of several notes on damage in a row. */
const foldDamage = (events: LedgerEvent[]) =>
  events.filter((e, i) => !("ConditionChanged" in e && events[i + 1] && "ConditionChanged" in events[i + 1]));

export default function TimelineSection({
  showLedger,
  setShowLedger,
  ledgerLoading,
  ledgerEvents,
}: {
  showLedger: boolean;
  setShowLedger: Dispatch<SetStateAction<boolean>>;
  ledgerLoading: boolean;
  ledgerEvents: LedgerEvent[];
}) {
  return (
    <div className="bg-cyber-card border border-cyber-border rounded-lg p-4 mb-4">
      <button onClick={() => setShowLedger((s) => !s)}
        className="text-lg font-semibold text-cyber-heading font-mono flex items-center gap-2 w-full text-left">
        // {t("Career Timeline")}
        <span className="text-xs text-cyber-text-dim ml-auto">{showLedger ? t("▲ collapse") : t("▼ expand")}</span>
      </button>

      {showLedger && (
        <div className="mt-3">
          {ledgerLoading && <p className="text-xs text-cyber-text-dim font-mono">{t("Loading...")}</p>}
          {!ledgerLoading && ledgerEvents.length === 0 && (
            <p className="text-xs text-cyber-text-dim font-mono">{t("No events recorded yet.")}</p>
          )}
          {!ledgerLoading && ledgerEvents.length > 0 && (
            <div className="space-y-1 max-h-64 overflow-y-auto">
              {foldDamage(ledgerEvents).map((evt, i) => {
                const { label, detail, color } = formatEvent(evt);
                return (
                  <div key={i} className="bg-cyber-surface border border-cyber-border rounded px-3 py-1.5 flex items-center justify-between">
                    <span className={`text-xs font-mono ${color}`}>{label}</span>
                    <span className="text-xs text-cyber-text-dim ml-3 truncate max-w-xs text-right">{detail}</span>
                  </div>
                );
              })}
            </div>
          )}
        </div>
      )}
    </div>
  );
}
