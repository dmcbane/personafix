import type { Dispatch, SetStateAction } from "react";
import { type ComputedCharacter } from "../../store/characterStore";
import StatBox from "./StatBox";
import { num, t } from "../../lang";

/** Stored in English while the player writes nothing else. */
export const REWARD = "Run reward";
export const EXPENSE = "Gear";
export const INCOME = "Monthly income";

export default function CareerSection({
  saved,
  karmaAmount,
  setKarmaAmount,
  karmaReason,
  setKarmaReason,
  nuyenReceiveAmount,
  setNuyenReceiveAmount,
  nuyenReceiveReason,
  setNuyenReceiveReason,
  nuyenSpendAmount,
  setNuyenSpendAmount,
  nuyenSpendReason,
  setNuyenSpendReason,
  applying,
  eventError,
  handleKarmaReceived,
  handleNuyenReceived,
  handleIncome,
  handleNuyenSpent,
}: {
  saved: ComputedCharacter;
  karmaAmount: number;
  setKarmaAmount: Dispatch<SetStateAction<number>>;
  karmaReason: string | null;
  setKarmaReason: Dispatch<SetStateAction<string | null>>;
  nuyenReceiveAmount: number;
  setNuyenReceiveAmount: Dispatch<SetStateAction<number>>;
  nuyenReceiveReason: string | null;
  setNuyenReceiveReason: Dispatch<SetStateAction<string | null>>;
  nuyenSpendAmount: number;
  setNuyenSpendAmount: Dispatch<SetStateAction<number>>;
  nuyenSpendReason: string | null;
  setNuyenSpendReason: Dispatch<SetStateAction<string | null>>;
  applying: boolean;
  eventError: string | null;
  handleKarmaReceived: () => Promise<void>;
  handleNuyenReceived: () => Promise<void>;
  handleIncome: () => Promise<void>;
  handleNuyenSpent: () => void;
}) {
  return (
    <div className="bg-cyber-card border border-cyber-border rounded-lg p-4 mb-4">
      <h2 className="text-lg font-semibold mb-3 text-cyber-heading font-mono">// {t("Career")}</h2>
      <div className="grid grid-cols-3 gap-2 mb-4">
        <StatBox label={t("Karma Earned")} value={saved.total_karma_earned} accent="green" />
        <StatBox label={t("Karma Spent")} value={saved.total_karma_spent} />
        <StatBox label={t("Nuyen")} value={`¥${num(saved.nuyen)}`} accent="green" />
      </div>

      <div className="border-t border-cyber-border pt-3 space-y-3">
        <h3 className="text-xs font-mono text-cyber-text-dim">{t("Apply Event")}</h3>

        {/* Karma received */}
        <div className="flex gap-2 items-end">
          <div className="flex-1">
            <label className="text-xs text-cyber-text-dim font-mono block mb-1">{t("Karma +")}</label>
            <div className="flex gap-1">
              <input type="number" min={1} value={karmaAmount}
                onChange={(e) => setKarmaAmount(Math.max(1, Number(e.target.value)))}
                className="w-16 bg-cyber-surface border border-cyber-border rounded px-2 py-1.5 text-sm text-center" />
              <input type="text" value={karmaReason ?? t(REWARD)}
                onChange={(e) => setKarmaReason(e.target.value)}
                placeholder={t("Reason")}
                className="flex-1 bg-cyber-surface border border-cyber-border rounded px-2 py-1.5 text-sm" />
            </div>
          </div>
          <button onClick={handleKarmaReceived} disabled={applying}
            className="px-3 py-1.5 text-xs font-mono border border-cyber-green text-cyber-green hover:bg-cyber-green/10 rounded transition-colors disabled:opacity-40 shrink-0">
            {t("Apply")}
          </button>
        </div>

        {/* Nuyen received */}
        <div className="flex gap-2 items-end">
          <div className="flex-1">
            <label className="text-xs text-cyber-text-dim font-mono block mb-1">{t("Nuyen +")}</label>
            <div className="flex gap-1">
              <input type="number" min={1} value={nuyenReceiveAmount}
                onChange={(e) => setNuyenReceiveAmount(Math.max(1, Number(e.target.value)))}
                className="w-24 bg-cyber-surface border border-cyber-border rounded px-2 py-1.5 text-sm text-center" />
              <input type="text" value={nuyenReceiveReason ?? t(REWARD)}
                onChange={(e) => setNuyenReceiveReason(e.target.value)}
                placeholder={t("Reason")}
                className="flex-1 bg-cyber-surface border border-cyber-border rounded px-2 py-1.5 text-sm" />
            </div>
          </div>
          <button onClick={handleNuyenReceived} disabled={applying}
            className="px-3 py-1.5 text-xs font-mono border border-cyber-green text-cyber-green hover:bg-cyber-green/10 rounded transition-colors disabled:opacity-40 shrink-0">
            {t("Apply")}
          </button>
        </div>

        {saved.people.income > 0 && (
          <button onClick={handleIncome} disabled={applying}
            className="px-3 py-1.5 text-xs font-mono border border-cyber-green text-cyber-green hover:bg-cyber-green/10 rounded transition-colors disabled:opacity-40">
            {t("Receive the income of a month (¥{amount})", { amount: num(saved.people.income) })}
          </button>
        )}

        {/* Nuyen spent */}
        <div className="flex gap-2 items-end">
          <div className="flex-1">
            <label className="text-xs text-cyber-text-dim font-mono block mb-1">{t("Nuyen −")}</label>
            <div className="flex gap-1">
              <input type="number" min={1} value={nuyenSpendAmount}
                onChange={(e) => setNuyenSpendAmount(Math.max(1, Number(e.target.value)))}
                className="w-24 bg-cyber-surface border border-cyber-border rounded px-2 py-1.5 text-sm text-center" />
              <input type="text" value={nuyenSpendReason ?? t(EXPENSE)}
                onChange={(e) => setNuyenSpendReason(e.target.value)}
                placeholder={t("Description")}
                className="flex-1 bg-cyber-surface border border-cyber-border rounded px-2 py-1.5 text-sm" />
            </div>
          </div>
          <button onClick={handleNuyenSpent} disabled={applying || nuyenSpendAmount > saved.nuyen}
            className="px-3 py-1.5 text-xs font-mono border border-cyber-red text-cyber-red hover:bg-cyber-red/10 rounded transition-colors disabled:opacity-40 shrink-0">
            {t("Spend")}
          </button>
        </div>

        {eventError && <p className="text-cyber-red text-xs font-mono">{eventError}</p>}
      </div>
    </div>
  );
}
