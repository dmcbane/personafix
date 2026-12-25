import type { Dispatch, SetStateAction } from "react";
import { type ComputedCharacter, type LedgerEvent } from "../../store/characterStore";
import LearningSection from "./LearningSection";

export default function ImprovementsSection({
  base,
  saved,
  applying,
  setApplying,
  showImprove,
  setShowImprove,
  apply,
  handleContactImprove,
  submerge,
}: {
  base: ComputedCharacter["base"];
  saved: ComputedCharacter;
  applying: boolean;
  setApplying: Dispatch<SetStateAction<boolean>>;
  showImprove: boolean;
  setShowImprove: Dispatch<SetStateAction<boolean>>;
  apply: (event: LedgerEvent) => Promise<void>;
  handleContactImprove: (
    contactId: string,
    contactName: string,
    currentConnection: number,
    currentLoyalty: number,
    field: "connection" | "loyalty",
  ) => Promise<void>;
  submerge: (characterId: string, currentGrade: number) => Promise<void>;
}) {
  return (
    <div className="bg-cyber-card border border-cyber-border rounded-lg p-4">
      <button onClick={() => setShowImprove((s) => !s)}
        className="text-lg font-semibold text-cyber-heading font-mono flex items-center gap-2 w-full text-left">
        // Karma Improvements
        <span className="text-xs text-cyber-text-dim ml-auto">{showImprove ? "▲ collapse" : "▼ expand"}</span>
      </button>
      <p className="text-xs text-cyber-text-dim font-mono mt-1 mb-3">
        Available: <span className="text-cyber-green">{saved.total_karma_earned - saved.total_karma_spent}</span> karma
      </p>

      {showImprove && (
        <>
          <LearningSection saved={saved} applying={applying} apply={apply} />

          {base.contacts.length > 0 && (
            <>
              <h3 className="text-xs font-mono text-cyber-text-dim mb-2 mt-4">
                Contacts (cost = new rating in karma)
              </h3>
              <div className="space-y-1 max-h-48 overflow-y-auto">
                {base.contacts.map((c) => {
                  const connCost = c.connection + 1;
                  const loyalCost = c.loyalty + 1;
                  const available = saved.total_karma_earned - saved.total_karma_spent;
                  const canConn = available >= connCost && c.connection < 6;
                  const canLoyal = available >= loyalCost && c.loyalty < 6;
                  return (
                    <div key={c.id} className="bg-cyber-surface border border-cyber-border rounded px-2 py-1.5 flex items-center justify-between">
                      <div className="flex-1 min-w-0">
                        <span className="text-sm text-cyber-text">{c.name}</span>
                        {c.archetype && <span className="text-cyber-text-dim font-mono text-xs ml-2">{c.archetype}</span>}
                      </div>
                      <div className="flex items-center gap-2 shrink-0">
                        <span className="text-xs font-mono text-cyber-text-dim">C{c.connection}</span>
                        <button
                          onClick={() => handleContactImprove(c.id, c.name, c.connection, c.loyalty, "connection")}
                          disabled={applying || !canConn}
                          title={`${connCost}k → Connection ${c.connection + 1}`}
                          className="text-xs px-1.5 py-0.5 border border-cyber-border hover:border-cyber-green text-cyber-text hover:text-cyber-green rounded transition-colors disabled:opacity-30">
                          +C{connCost}k
                        </button>
                        <span className="text-xs font-mono text-cyber-text-dim">L{c.loyalty}</span>
                        <button
                          onClick={() => handleContactImprove(c.id, c.name, c.connection, c.loyalty, "loyalty")}
                          disabled={applying || !canLoyal}
                          title={`${loyalCost}k → Loyalty ${c.loyalty + 1}`}
                          className="text-xs px-1.5 py-0.5 border border-cyber-border hover:border-cyber-green text-cyber-text hover:text-cyber-green rounded transition-colors disabled:opacity-30">
                          +L{loyalCost}k
                        </button>
                      </div>
                    </div>
                  );
                })}
              </div>
            </>
          )}

          {(saved.submersion_grade > 0 || base.magic_tradition === "Technomancer") && (
            <>
              <h3 className="text-xs font-mono text-cyber-text-dim mb-2 mt-4">
                Submersion (grade {saved.submersion_grade} → {saved.submersion_grade + 1}, cost {10 + (saved.submersion_grade + 1) * 3}k)
              </h3>
              <button
                onClick={async () => { setApplying(true); try { await submerge(base.id, saved.submersion_grade); } finally { setApplying(false); } }}
                disabled={applying || saved.total_karma_earned - saved.total_karma_spent < 10 + (saved.submersion_grade + 1) * 3}
                className="text-xs px-3 py-1.5 border border-cyber-border hover:border-cyber-blue text-cyber-text hover:text-cyber-blue rounded transition-colors disabled:opacity-30 font-mono">
                Submerge to Grade {saved.submersion_grade + 1}
              </button>
            </>
          )}
        </>
      )}
    </div>
  );
}
