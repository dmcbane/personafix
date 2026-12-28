import { About } from "../BookText";
import { useMemo, useState } from "react";
import type { ComputedCharacter, LedgerEvent, Quality } from "../../store/types";
import { qualityShown } from "../../store/helpers";
import { AiPrograms } from "../Ai";
import CritterPowersBlock from "../CritterPowers";
import QualityPicker from "../QualityPicker";
import Unapplied from "../Unapplied";
import { name, rich, t } from "../../lang";

/** Gains, and buys off, qualities in play. Each change goes in the ledger. */
export default function QualitiesSection({
  saved,
  applying,
  apply,
}: {
  saved: ComputedCharacter;
  applying: boolean;
  apply: (event: LedgerEvent) => Promise<void>;
}) {
  const [open, setOpen] = useState(false);
  const [leaving, setLeaving] = useState<Quality | null>(null);
  const [price, setPrice] = useState(0);
  const { base } = saved;
  const karma = saved.total_karma_earned - saved.total_karma_spent;
  const character = useMemo(
    () => ({ ...base, creation_points_spent: 0, nuyen_spent: 0 }),
    [base],
  );

  // Mostly twice what it costs at creation; drawbacks gained in play give nothing.
  const inPlay = (q: { name: string; game_id?: string; cost: number; quality_type: string; double_career?: boolean }) =>
    saved.effects.some((e) => e.kind === "FreeQuality" && [q.name, q.game_id].includes(e.name)) ? 0 : q.quality_type === "Positive" ? Math.max(0, q.cost) * (q.double_career === false ? saved.learning.single_quality_karma : saved.learning.quality_karma) : 0;

  const startRemoving = (q: Quality) => {
    setPrice(q.quality_type === "Negative" && !q.free ? Math.abs(q.cost) * saved.learning.buy_off_karma : 0);
    setLeaving(q);
  };

  const remove = async () => {
    if (!leaving) return;
    await apply({
      QualityRemoved: { quality_id: leaving.id, quality_name: leaving.name, karma_cost: price },
    });
    setLeaving(null);
  };

  return (
    <div className="bg-cyber-card border border-cyber-border rounded-lg p-4 mb-4">
      <button
        onClick={() => setOpen((o) => !o)}
        className="text-lg font-semibold text-cyber-heading font-mono flex items-center gap-2 w-full text-left"
      >
        // {t("Change Qualities")}
        <span className="text-xs text-cyber-text-dim ml-auto">{open ? t("▲ collapse") : t("▼ expand")}</span>
      </button>
      {open && (
        <div className="mt-4">
          <p className="text-xs text-cyber-text-dim font-mono mb-3">
            {rich("Available: {karma} karma", { karma: <span className="text-cyber-green">{karma}</span> })}
          </p>
          {leaving && (
            <div className="flex items-center gap-3 flex-wrap mb-4 text-sm text-cyber-text border border-cyber-red/50 rounded p-3">
              <span>{t("Remove {name}, with anything it brought?", { name: qualityShown(leaving) })}</span>
              <label className="flex items-center gap-2">
                {rich("For {price} karma", {
                  price: (
                    <input
                      type="number"
                      min={0}
                      value={price}
                      onChange={(e) => setPrice(Math.max(0, Math.round(Number(e.target.value))))}
                      className="w-20 bg-cyber-surface border border-cyber-border rounded px-2 py-1"
                    />
                  ),
                })}
              </label>
              <button
                onClick={remove}
                disabled={applying || price > karma}
                className="text-cyber-red font-mono hover:underline disabled:opacity-30"
              >
                {t("Remove")}
              </button>
              <button onClick={() => setLeaving(null)} className="text-cyber-text-dim font-mono hover:underline">
                {t("Keep")}
              </button>
            </div>
          )}
          <QualityPicker
            character={character}
            career
            busy={applying}
            affordable={(q) => inPlay(q) <= karma}
            price={(q) => t("{n} karma", { n: inPlay(q) })}
            onAdd={(quality, offered) => {
              void apply({
                QualityAdded: {
                  quality_id: quality.id,
                  quality_name: quality.name,
                  karma_cost: inPlay(offered),
                  quality,
                },
              });
            }}
          />
          <ul className="space-y-1">
            {base.qualities.map((q) => (
              <li
                key={q.id}
                className="flex items-center gap-2 bg-cyber-surface border border-cyber-border rounded px-3 py-1.5 text-sm"
              >
                <span className={q.quality_type === "Positive" ? "text-cyber-green" : "text-cyber-red"}>
                  {q.quality_type === "Positive" ? "+" : "−"}
                </span>
                <span className="flex-1">{qualityShown(q)}<About of={{ kinds: "qualities/qualities", name: q.name, source: q.source }} /></span>
                <button
                  aria-label={t("Remove {name}", { name: name("qualities/qualities", q.name) })}
                  disabled={applying}
                  onClick={() => startRemoving(q)}
                  className="text-cyber-red hover:text-cyber-red/80 disabled:opacity-30"
                >
                  X
                </button>
              </li>
            ))}
          </ul>
          {saved.ai && saved.base.edition === "SR5" && (
            <div className="mt-4">
              <AiPrograms
                character={character}
                known={saved.ai.programs.filter((p) => !p.item_id).map((p) => p.name)}
                karma={karma}
                busy={applying}
                add={(item, cost) => void apply({ ItemAcquired: { item, parent_id: null, nuyen: 0, karma: cost } })}
                remove={(i) => void apply({ ItemRemoved: { item_id: i.id, item_name: i.name, nuyen: 0, reason: "Forgotten" } })}
              />
            </div>
          )}
          <div className="mt-4">
            <CritterPowersBlock
              character={character}
              critter={saved.critter}
              karma={karma}
              busy={applying}
              career
              add={(item, cost) => void apply({ ItemAcquired: { item, parent_id: null, nuyen: 0, karma: cost } })}
              choose={(item, choice) => void apply({ ItemChanged: { item_id: item.id, item_name: item.name, change: { choice }, nuyen: 0, karma: 0 } })}
              remove={(p) => void apply({ ItemRemoved: { item_id: p.item_id, item_name: p.name, nuyen: 0, reason: "Left behind" } })}
            />
          </div>
          <Unapplied unapplied={saved.unapplied} />
        </div>
      )}
    </div>
  );
}
