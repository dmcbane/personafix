import type { OwnedItem } from "../store/types";
import { useItemOwner } from "./itemOwner";
import { isMountOption, partKinds } from "./itemKinds";

function details(item: OwnedItem): string {
  const grade = item.grade && item.grade.name !== "Standard" ? item.grade.name : "";
  const quantity = item.quantity !== 1 ? `×${item.quantity}` : "";
  const rating = item.rating > 0 ? `Rating ${item.rating}` : "";
  return [rating, item.choice, grade, quantity, item.included ? "included" : ""]
    .filter(Boolean)
    .join(" · ");
}

function Row({ item, depth, onFit }: { item: OwnedItem; depth: number; onFit: (i: OwnedItem) => void }) {
  const { character, costs, busy, update, remove } = useItemOwner();
  const edition = character.edition;
  const cost = costs[item.id];
  const wearable = depth === 0 && item.kind === "armor/armors";
  const fitted = item.kind === "vehicles/mods" || item.kind === "vehicles/weaponmounts";
  return (
    <>
      <div
        style={{ marginLeft: `${depth * 1.25}rem` }}
        className="flex items-center gap-3 bg-cyber-card border border-cyber-border rounded px-3 py-1.5 text-sm"
      >
        <div className="flex-1 min-w-0">
          <span className="text-cyber-text">{item.name}</span>
          <span className="text-cyber-text-dim font-mono text-xs ml-2">{details(item)}</span>
        </div>
        {(wearable || (fitted && !item.included)) && (
          <label className="flex items-center gap-1 text-xs text-cyber-text-dim">
            <input
              type="checkbox"
              checked={item.equipped}
              disabled={busy}
              onChange={(e) => update(item, { equipped: e.target.checked })}
            />
            {wearable ? "Worn" : "Fitted"}
          </label>
        )}
        {cost !== undefined && (
          <span className="font-mono text-xs text-cyber-blue">{cost.toLocaleString()}¥</span>
        )}
        {partKinds(item, edition).length > 0 && (
          <button
            onClick={() => onFit(item)}
            aria-label={`Add a part to ${item.name}`}
            className="text-xs font-mono text-cyber-green hover:underline"
          >
            + part
          </button>
        )}
        <button
          onClick={() => remove(item)}
          disabled={busy}
          aria-label={`Remove ${item.name}`}
          className="text-cyber-red hover:text-cyber-red/80 transition-colors"
        >
          X
        </button>
      </div>
      {item.children.filter((c) => !isMountOption(c)).map((child) => (
        <Row key={child.id} item={child} depth={depth + 1} onFit={onFit} />
      ))}
    </>
  );
}

/** The draft's items of these kinds, with what is fitted in them. */
export default function ItemTree({
  kinds,
  onFit,
}: {
  kinds: string[];
  onFit: (item: OwnedItem) => void;
}) {
  const { character } = useItemOwner();
  const mine = character.items.filter((i) => kinds.includes(i.kind));
  if (mine.length === 0) return <p className="text-cyber-text-dim text-sm font-mono">Nothing yet.</p>;
  return (
    <div className="space-y-1">
      {mine.map((item) => (
        <Row key={item.id} item={item} depth={0} onFit={onFit} />
      ))}
    </div>
  );
}
