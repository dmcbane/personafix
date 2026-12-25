import { useMemo, useState } from "react";
import { useCharacterStore } from "../../store/characterStore";
import type { ComputedCharacter, LedgerEvent, OwnedItem } from "../../store/types";
import { fmtErr } from "../../utils";
import Awakened from "../magic/Awakened";
import { MagicOwnerContext, SCHOOLING, type MagicOwner } from "../magic/owner";

/** Magic in play: what is learned, bonded, bound and initiated goes in the ledger. */
export default function MagicSection({ saved }: { saved: ComputedCharacter }) {
  const applyEvents = useCharacterStore((s) => s.applyEvents);
  const [open, setOpen] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const { base, magic } = saved;

  const owner = useMemo<MagicOwner>(() => {
    const apply = async (...events: LedgerEvent[]) => {
      setBusy(true);
      setError("");
      try {
        await applyEvents(base.id, events);
      } catch (err) {
        setError(fmtErr(err));
      } finally {
        setBusy(false);
      }
    };
    const acquired = (item: OwnedItem, karma: number, parent_id: string | null = null): LedgerEvent => ({
      ItemAcquired: { item, parent_id, nuyen: 0, karma },
    });
    return {
      // The attributes as they are now, with what Essence loss took.
      character: { ...base, attributes: saved.computed_attributes, creation_points_spent: 0, nuyen_spent: 0 },
      magic,
      karma: saved.total_karma_earned - saved.total_karma_spent,
      nuyen: saved.nuyen,
      busy,
      addSpell: (spell, karma_cost) => apply({ SpellLearned: { spell, karma_cost } }),
      removeSpell: null,
      setPower: (power) => apply({ PowerChanged: { power } }),
      removePower: (power) => apply({ PowerRemoved: { power_id: power.id, power_name: power.name } }),
      setPowerPoints: (points) => apply({ PowerPointsChanged: { points: points ?? 0, karma_cost: 0 } }),
      addItem: (item, karma, holderId) => apply(acquired(item, karma, holderId)),
      changeItem: (item, change, karma) =>
        apply({ ItemChanged: { item_id: item.id, item_name: item.name, change, nuyen: 0, karma } }),
      removeItem: (item) =>
        apply({ ItemRemoved: { item_id: item.id, item_name: item.name, nuyen: 0, reason: "Left behind" } }),
      initiate: (step, lesson, karma_cost) => {
        const new_grade = (base.purchases.initiations?.length ?? 0) + 1;
        const grade: LedgerEvent = {
          Initiated: { new_grade, karma_cost, step, nuyen: step.schooling ? SCHOOLING : 0 },
        };
        return apply(grade, ...(lesson ? [acquired(lesson, 0)] : []));
      },
      undoGrade: null,
    };
  }, [saved, base, magic, busy, applyEvents]);

  if (!base.magic_tradition || base.magic_tradition === "Technomancer") return null;
  return (
    <div className="bg-cyber-card border border-cyber-border rounded-lg p-4 mb-4">
      <button
        onClick={() => setOpen((o) => !o)}
        className="text-lg font-semibold text-cyber-heading font-mono flex items-center gap-2 w-full text-left"
      >
        // Magic
        <span className="text-xs text-cyber-text-dim ml-auto">{open ? "▲ collapse" : "▼ expand"}</span>
      </button>
      {open && (
        <div className="mt-4">
          <p className="text-xs text-cyber-text-dim font-mono mb-3">
            Available: <span className="text-cyber-green">{owner.karma}</span> karma
          </p>
          {error && <p className="text-cyber-red text-xs font-mono mb-3">{error}</p>}
          <MagicOwnerContext.Provider value={owner}>
            <Awakened />
          </MagicOwnerContext.Provider>
        </div>
      )}
    </div>
  );
}
