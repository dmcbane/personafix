import { About } from "./BookText";
import { useState } from "react";
import type { OwnedItem } from "../store/types";
import AlterItem from "./AlterItem";
import { useItemOwner } from "./itemOwner";
import { isMountOption, partKinds, placeShown } from "./itemKinds";
import { gradeShown } from "../store/helpers";
import { anything, decimal, name as named, num, t } from "../lang";

function details(item: OwnedItem): string {
  const grade = item.grade && item.grade.name !== "Standard" ? gradeShown(item.grade.name) : "";
  const quantity = item.quantity !== 1 ? `×${decimal(item.quantity)}` : "";
  const rating = item.rating > 0 ? t("Rating {n}", { n: item.rating }) : "";
  const mount = /^weapons\/(accessories|mods)$/.test(item.kind) && typeof item.data.mount === "string" ? placeShown(item.data.mount) : "";
  return [rating, mount, item.choice && anything(item.choice), grade, quantity, item.included ? t("included") : "", item.stored && t("left at {place}", { place: item.stored })]
    .filter(Boolean)
    .join(" · ");
}

/** Whether it does something only while it is on. */
const switchedOn = (item: OwnedItem) =>
  [item.data.effects].flat().some((e) => (e as { when?: string } | undefined)?.when === "active");

function Row({ item, depth, onFit }: { item: OwnedItem; depth: number; onFit: (i: OwnedItem) => void }) {
  const { character, costs, busy, update, remove, wearOut } = useItemOwner();
  const [altering, setAltering] = useState(false);
  const edition = character.edition;
  const called = named(item.kind, item.name);
  const cost = costs[item.id];
  const wearable = depth === 0 && item.kind === "armor/armors";
  const inVehicle = item.kind === "vehicles/mods" || item.kind === "vehicles/weaponmounts";
  const onWeapon = item.kind === "weapons/accessories" || item.kind === "weapons/mods";
  const inUse = wearable ? t("Worn") : onWeapon ? t("In use") : inVehicle && !item.included ? t("Fitted") : "";
  const wireless =
    edition === "SR6"
      ? /^(weapons\/(weapons|accessories|mods)|armor|cyberware|gear)/.test(item.kind)
      : edition === "SR5" && (onWeapon || item.kind === "weapons/weapons");
  const toggles = [
    ...(inUse ? [["equipped", inUse] as const] : []),
    ...(wireless ? [["wireless", t("Wireless")] as const] : []),
    ...(edition === "SR6" && switchedOn(item) ? [["active", t("On")] as const] : []),
  ];
  return (
    <>
      <div
        style={{ marginLeft: `${depth * 1.25}rem` }}
        className="flex items-center gap-3 bg-cyber-card border border-cyber-border rounded px-3 py-1.5 text-sm"
      >
        <div className="flex-1 min-w-0">
          <span className="text-cyber-text">{item.by_hand?.name ? `${item.by_hand.name} (${called})` : called}</span>
          <About of={{ kinds: item.kind, id: item.catalog_id, name: item.name }} />
          <span className="text-cyber-text-dim font-mono text-xs ml-2">{details(item)}</span>
          {item.by_hand?.notes && <p className="text-xs text-cyber-text-dim">{item.by_hand.notes}</p>}
        </div>
        {toggles.map(([field, label]) => (
          <label key={field} className="flex items-center gap-1 text-xs text-cyber-text-dim">
            <input
              type="checkbox"
              aria-label={`${label}: ${called}`}
              checked={item[field]}
              disabled={busy}
              onChange={(e) => update(item, { [field]: e.target.checked }, 0)}
            />
            {label}
          </label>
        ))}
        {wearable && wearOut && <ArmorDamage item={item} busy={busy} save={(damage) => wearOut(item, damage)} />}
        {cost !== undefined && (
          <span className="font-mono text-xs text-cyber-blue">{num(cost)}¥</span>
        )}
        {partKinds(item, edition).length > 0 && (
          <button
            onClick={() => onFit(item)}
            aria-label={t("Add a part to {name}", { name: called })}
            className="text-xs font-mono text-cyber-green hover:underline"
          >
            + {t("part")}
          </button>
        )}
        <button
          onClick={() => setAltering((a) => !a)}
          aria-label={t("Change {name}", { name: called })}
          className="text-xs font-mono text-cyber-blue hover:underline"
        >
          {t("change")}
        </button>
        <button
          onClick={() => remove(item)}
          disabled={busy}
          aria-label={t("Remove {name}", { name: called })}
          className="text-cyber-red hover:text-cyber-red/80 transition-colors"
        >
          X
        </button>
      </div>
      {altering && <AlterItem item={item} onDone={() => setAltering(false)} />}
      {item.children.filter((c) => !isMountOption(c)).map((child) => (
        <Row key={child.id} item={child} depth={depth + 1} onFit={onFit} />
      ))}
    </>
  );
}

/** What a piece of armor has lost: ballistic and impact in SR4, one number later. */
function ArmorDamage({ item, busy, save }: { item: OwnedItem; busy: boolean; save: (damage: [number, number]) => void }) {
  const sr4 = "b" in item.data;
  const lost = (field: string) => Number(item.data[field] ?? 0) || 0;
  const now: [number, number] = sr4 ? [lost("bdamage"), lost("idamage")] : [lost("damage"), 0];
  const names = sr4 ? [t("Ballistic damage"), t("Impact damage")] : [t("Damage")];
  return (
    <>
      {names.map((name, i) => (
        <label key={name} className="flex items-center gap-1 text-xs text-cyber-text-dim">
          {name}
          <input
            type="number"
            min={0}
            max={99}
            aria-label={`${name}: ${named(item.kind, item.name)}`}
            value={now[i]}
            disabled={busy}
            onChange={(e) => {
              const next = Math.min(99, Math.max(0, Math.round(Number(e.target.value))));
              save(i === 0 ? [next, now[1]] : [now[0], next]);
            }}
            className="w-14 bg-cyber-surface border border-cyber-border rounded px-1"
          />
        </label>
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
  // Parts taken off a weapon are listed with the weapons.
  const loose = kinds.includes("weapons/weapons") ? ["weapons/accessories", "weapons/mods"] : [];
  const mine = character.items.filter((i) => kinds.includes(i.kind) || loose.includes(i.kind));
  if (mine.length === 0) return <p className="text-cyber-text-dim text-sm font-mono">{t("Nothing yet.")}</p>;
  return (
    <div className="space-y-1">
      {mine.map((item) => (
        <Row key={item.id} item={item} depth={0} onFit={onFit} />
      ))}
    </div>
  );
}
