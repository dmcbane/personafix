import { useState, type Dispatch, type RefObject, type SetStateAction } from "react";
import { type ComputedCharacter } from "../../store/characterStore";
import { situationalText } from "../../store/helpers";
import type { Pools, Situational } from "../../store/types";
import { type RollResult, DieIcon } from "../DiceRoller";

interface Roll {
  name: string;
  pool: number;
  situational: Situational[];
}

function Shortcuts({ title, rolls, roll }: { title: string; rolls: Roll[]; roll: (r: Roll) => void }) {
  if (rolls.length === 0) return null;
  return (
    <div>
      <p className="text-xs font-mono text-cyber-text-dim mb-2">{title}</p>
      <div className="flex flex-wrap gap-1.5 max-h-40 overflow-y-auto">
        {rolls.map((r) => (
          <button key={r.name} onClick={() => roll(r)} title={situationalText(r.situational)}
            className={`px-2 py-1 text-xs font-mono border rounded transition-colors hover:border-cyber-blue hover:text-cyber-blue ${r.situational.length > 0 ? "border-dashed border-cyber-yellow/60" : "border-cyber-border"}`}>
            {r.name} ({r.pool})
          </button>
        ))}
      </div>
    </div>
  );
}

export default function DiceRollerSection({
  attrs,
  showDice,
  setShowDice,
  dicePool,
  setDicePool,
  rollResults,
  diceScrollRef,
  handleRoll,
  pools,
}: {
  attrs: ComputedCharacter["computed_attributes"];
  showDice: boolean;
  setShowDice: Dispatch<SetStateAction<boolean>>;
  dicePool: number;
  setDicePool: Dispatch<SetStateAction<number>>;
  rollResults: RollResult[];
  diceScrollRef: RefObject<HTMLDivElement | null>;
  handleRoll: (pool: number, label: string) => void;
  pools: Pools;
}) {
  const [showAll, setShowAll] = useState(false);
  const possible = pools.skills.flatMap((s) => (s.pool === null ? [] : [{ ...s, pool: s.pool }]));
  const trained = possible.filter((s) => s.rating > 0).flatMap((s) => [
    s,
    ...s.specializations.map((x) => ({ ...s, name: `${s.name}: ${x.name}`, pool: s.pool + x.bonus })),
  ]);
  const untrained = possible.filter((s) => s.rating === 0);
  const tests = pools.tests.filter((t) => !t.immune).map((t) => ({ ...t, pool: t.value }));
  const roll = (r: Roll) => {
    setDicePool(r.pool);
    handleRoll(r.pool, `${r.name} (${r.pool})`);
  };
  return (
    <div className="bg-cyber-card border border-cyber-border rounded-lg p-4 mb-4">
      <button onClick={() => setShowDice((s) => !s)}
        className="text-lg font-semibold text-cyber-heading font-mono flex items-center gap-2 w-full text-left">
        // Dice Roller
        <span className="text-xs text-cyber-text-dim ml-auto">{showDice ? "▲ collapse" : "▼ expand"}</span>
      </button>

      {showDice && (
        <div className="mt-4">
          {/* Manual pool */}
          <div className="flex gap-2 items-end mb-3">
            <div>
              <label className="text-xs font-mono text-cyber-text-dim block mb-1">Pool</label>
              <input type="number" min={1} max={40} value={dicePool}
                onChange={(e) => setDicePool(Math.min(40, Math.max(1, Number(e.target.value))))}
                className="w-16 bg-cyber-surface border border-cyber-border rounded px-2 py-1.5 text-sm text-center" />
            </div>
            <button onClick={() => handleRoll(dicePool, `${dicePool}d6`)}
              className="px-4 py-1.5 text-sm font-mono border border-cyber-green text-cyber-green hover:bg-cyber-green/10 rounded transition-colors">
              Roll
            </button>
            <button onClick={() => handleRoll(dicePool + (attrs.edge ?? 0), `${dicePool + (attrs.edge ?? 0)}d6 (edge)`)}
              title={`Roll with +${attrs.edge} Edge`}
              className="px-4 py-1.5 text-sm font-mono border border-cyber-yellow text-cyber-yellow hover:bg-cyber-yellow/10 rounded transition-colors">
              Edge ({attrs.edge})
            </button>
          </div>

          <div className="mb-3 space-y-2">
            <Shortcuts title="Skills" rolls={trained} roll={roll} />
            <button onClick={() => setShowAll((s) => !s)}
              className="text-xs font-mono text-cyber-text-dim hover:text-cyber-text">
              {showAll ? "▲ fewer rolls" : "▼ untrained skills and other tests"}
            </button>
            {showAll && (<>
              <Shortcuts title="Untrained" rolls={untrained} roll={roll} />
              <Shortcuts title="Other tests" rolls={tests} roll={roll} />
            </>)}
            <p className="text-xs text-cyber-text-dim">
              Dotted ones have bonuses that apply only sometimes; hover to see them. Wounds aren't included.
            </p>
          </div>

          {/* Roll results */}
          <div ref={diceScrollRef} className="space-y-3">
            {rollResults.map((r, i) => (
              <div key={i} className={`bg-cyber-surface border rounded px-3 py-2 ${r.isCriticalGlitch ? "border-cyber-red" : r.isGlitch ? "border-cyber-yellow" : "border-cyber-border"}`}>
                <div className="flex items-center justify-between mb-1.5">
                  <span className="text-xs font-mono text-cyber-text-dim">{r.label}</span>
                  <span className="flex items-center gap-3">
                    <span className="text-sm font-bold text-cyber-green font-mono">{r.hits} hit{r.hits !== 1 ? "s" : ""}</span>
                    {r.isCriticalGlitch && <span className="text-xs font-mono text-cyber-red font-bold">CRITICAL GLITCH</span>}
                    {!r.isCriticalGlitch && r.isGlitch && <span className="text-xs font-mono text-cyber-yellow font-bold">GLITCH</span>}
                  </span>
                </div>
                <div className="flex flex-wrap gap-1">
                  {r.dice.map((d, j) => <DieIcon key={j} value={d} />)}
                </div>
              </div>
            ))}
            {rollResults.length === 0 && (
              <p className="text-xs font-mono text-cyber-text-dim">No rolls yet.</p>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
