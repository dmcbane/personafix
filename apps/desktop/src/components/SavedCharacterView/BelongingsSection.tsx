import { useMemo, useState } from "react";
import type { ComputedCharacter, LedgerEvent, OwnedItem } from "../../store/types";
import ItemShop from "../ItemShop";
import { Kits, type KitOffer } from "../KitPanel";
import { hasRule } from "../../store/houseRules";
import { Selling, trades } from "../Trade";
import MadeUp from "../MadeUp";
import Homes from "../people/Homes";
import { ItemOwnerContext, type ItemOwner } from "../itemOwner";
import { anything, rich, t } from "../../lang";

const KINDS = [
  "weapons/weapons",
  "armor/armors",
  "gear/gears",
  "cyberware/cyberwares",
  "bioware/biowares",
  "vehicles/vehicles",
  "lifestyles/lifestyles",
  "weapons/ammunitionprices",
  "drugs/drugs",
  "cyberware/suites",
  "bioware/suites",
];

/** Buys, changes and sells what a character in play owns. Each change goes in the ledger. */
export default function BelongingsSection({
  saved,
  applying,
  apply,
}: {
  saved: ComputedCharacter;
  applying: boolean;
  apply: (...events: LedgerEvent[]) => Promise<void>;
}) {
  const [open, setOpen] = useState(false);
  const [leaving, setLeaving] = useState<OwnedItem | null>(null);
  const [price, setPrice] = useState(0);

  const owner = useMemo<ItemOwner>(
    () => ({
      character: { ...saved.base, creation_points_spent: 0, nuyen_spent: 0 },
      costs: {},
      unapplied: saved.unapplied,
      nuyen: saved.nuyen,
      saved,
      busy: applying,
      add: (item, parent_id, cost, also) =>
        void apply(
          { ItemAcquired: { item, parent_id, nuyen: Math.ceil(cost), karma: 0 } },
          ...also.map((i) => ({ ItemAcquired: { item: i, parent_id, nuyen: 0, karma: 0 } })),
        ),
      update: (item, change, cost) =>
        void apply({ ItemChanged: { item_id: item.id, item_name: item.name, change, nuyen: Math.ceil(cost), karma: 0 } }),
      wearOut: hasRule(saved.base.build, "armor_wears")
        ? (item, damage) => void apply({ ItemChanged: { item_id: item.id, item_name: item.name, change: { damage }, nuyen: 0, karma: 0 } })
        : undefined,
      move: (item, parent_id) =>
        void apply({ ItemMoved: { item_id: item.id, item_name: item.name, parent_id } }),
      remove: (item) => {
        setPrice(0);
        setLeaving(item);
      },
      replace: (item, more) =>
        void apply({ ItemAcquired: { item, parent_id: null, nuyen: Math.max(0, Math.ceil(more)), karma: 0 } }),
      pay: (item, months, cost) => {
        const change = saved.base.edition === "SR6" ? { quantity: months, months } : { months };
        void apply({ ItemChanged: { item_id: item.id, item_name: item.name, change, nuyen: Math.ceil(cost), karma: 0 } });
      },
    }),
    [saved, applying, apply],
  );

  const buyKit = (offer: KitOffer) => {
    const mine = new Set(saved.base.items.map((i) => i.id));
    const items = offer.draft.items.filter((i) => !mine.has(i.id));
    void apply(
      ...items.map((item) => ({
        ItemAcquired: { item, parent_id: null, nuyen: Math.ceil(offer.costs[item.id] ?? 0), karma: 0 },
      })),
    );
  };

  const remove = async () => {
    if (!leaving) return;
    const reason = price > 0 ? "Sold" : "Lost or given away";
    await apply({
      ItemRemoved: { item_id: leaving.id, item_name: leaving.name, nuyen: price, reason },
    });
    setLeaving(null);
  };

  return (
    <div className="bg-cyber-card border border-cyber-border rounded-lg p-4 mb-4">
      <button
        onClick={() => setOpen((o) => !o)}
        className="text-lg font-semibold text-cyber-heading font-mono flex items-center gap-2 w-full text-left"
      >
        // {t("Belongings")}
        <span className="text-xs text-cyber-text-dim ml-auto">{open ? t("▲ collapse") : t("▼ expand")}</span>
      </button>
      {open && (
        <div className="mt-4">
          {leaving && (
            <div className="flex items-center gap-3 flex-wrap mb-4 text-sm text-cyber-text border border-cyber-red/50 rounded p-3">
              <span>
                {t("Remove {name}, with everything in it?", { name: anything(leaving.name) })}
                {/^(cyber|bio)ware\//.test(leaving.kind) && ` ${t("The Essence it took stays lost.")}`}
              </span>
              <label className="flex items-center gap-2">
                {rich("Sold for ¥{price}", {
                  price: (
                    <input
                      type="number"
                      min={0}
                      value={price}
                      onChange={(e) => setPrice(Math.max(0, Math.round(Number(e.target.value))))}
                      className="w-24 bg-cyber-surface border border-cyber-border rounded px-2 py-1"
                    />
                  ),
                })}
              </label>
              {trades(saved) && <Selling key={leaving.id} item={leaving} saved={saved} propose={setPrice} />}
              <button onClick={remove} disabled={applying} className="text-cyber-red font-mono hover:underline">
                {t("Remove")}
              </button>
              <button onClick={() => setLeaving(null)} className="text-cyber-text-dim font-mono hover:underline">
                {t("Keep")}
              </button>
            </div>
          )}
          <ItemOwnerContext.Provider value={owner}>
            <ItemShop title={t("Shop")} kinds={KINDS} />
            <Homes />
            <MadeUp />
          </ItemOwnerContext.Provider>
          <div className="mt-6">
            <Kits draft={owner.character} nuyen={saved.nuyen} busy={applying} take={buyKit} />
          </div>
        </div>
      )}
    </div>
  );
}
