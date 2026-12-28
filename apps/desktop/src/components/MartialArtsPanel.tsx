import { About } from "./BookText";
import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { MartialArtPrices, MartialArts, OwnedItem } from "../store/types";
import { fmtErr } from "../utils";
import { name as named, sorted, t } from "../lang";

const itemShown = (item: OwnedItem) => named(item.kind, item.name);

export const ART = "martialarts/martialarts";
export const MANEUVER = "martialarts/maneuvers";
const MOST_SR4 = 4;

const small =
  "text-xs px-2 py-0.5 border border-cyber-border hover:border-cyber-green text-cyber-text hover:text-cyber-green rounded transition-colors disabled:opacity-30";
const picker =
  "flex-1 min-w-0 bg-cyber-surface border border-cyber-border rounded px-2 py-1 text-sm text-cyber-text";

/** Learns martial arts and what they teach. The rules engine checks it all, prices included. */
export default function MartialArtsPanel({
  edition,
  items,
  prices,
  unit,
  left = Infinity,
  busy = false,
  onAdd,
  onRate,
  onRemove,
}: {
  edition: string;
  items: OwnedItem[];
  prices: MartialArtPrices;
  unit: string;
  /** What can still be spent. */
  left?: number;
  busy?: boolean;
  /** Learn an art or maneuver, or what an art teaches. */
  onAdd: (item: OwnedItem, artId: string | null, price: number) => void;
  onRate: (art: OwnedItem, rating: number, price: number) => void;
  /** Left out once it is paid for. */
  onRemove?: (item: OwnedItem) => void;
}) {
  const [known, setKnown] = useState<MartialArts>({ arts: [], maneuvers: [] });
  const [error, setError] = useState("");

  useEffect(() => {
    let current = true;
    invoke<MartialArts>("list_martial_arts", { edition })
      .then((all) => current && setKnown(all))
      .catch((err) => current && setError(fmtErr(err)));
    return () => {
      current = false;
    };
  }, [edition]);

  const sr4 = edition === "SR4";
  const arts = items.filter((i) => i.kind === ART);
  const maneuvers = items.filter((i) => i.kind === MANEUVER);
  const learned = (list: OwnedItem[], item: OwnedItem) => list.some((i) => i.name === item.name);
  const granted = (art: OwnedItem) => prices.free.includes(art.name);
  const artPrice = (art: OwnedItem) => (granted(art) ? 0 : Number(art.data.cost ?? prices.art));
  const add = (item: OwnedItem, artId: string | null, price: number) =>
    onAdd({ ...item, id: crypto.randomUUID() }, artId, price);
  const shown = (price: number) => (price ? `${price} ${unit}` : t("free"));

  const removal = (item: OwnedItem) =>
    onRemove && (
      <button
        aria-label={t("Remove {name}", { name: itemShown(item) })}
        onClick={() => onRemove(item)}
        className="text-cyber-red hover:text-cyber-red/80 ml-1"
      >
        ×
      </button>
    );

  if (error) return <p className="text-cyber-red text-xs font-mono">{error}</p>;
  return (
    <div className="space-y-2">
      <Choose
        label={t("Learn a martial art")}
        options={known.arts
          .map((a) => a.item)
          .filter((a) => !learned(arts, a) && (a.data.isquality !== "True" || granted(a)))}
        price={artPrice}
        {...{ shown, left, busy }}
        onPick={(art) => add(art, null, artPrice(art))}
      />
      {arts.map((art) => {
        const options = known.arts.find((a) => a.item.name === art.name)?.options ?? [];
        const price = art.children.length > 0 ? prices.technique : 0;
        // An SR4 art teaches one advantage for each rating.
        const full = sr4 && art.children.length >= art.rating;
        return (
          <div key={art.id} className="bg-cyber-card border border-cyber-border rounded px-3 py-2 space-y-1.5">
            <div className="flex items-center gap-2 text-sm">
              <span className="flex-1 text-cyber-text">
                {itemShown(art)}
                <About of={{ kinds: art.kind, id: art.catalog_id, name: art.name }} />
                {removal(art)}
              </span>
              {sr4 && (
                <>
                  {onRemove && (
                    <button
                      aria-label={t("Lower {name}", { name: itemShown(art) })}
                      disabled={art.rating <= 1}
                      onClick={() => onRate(art, art.rating - 1, 0)}
                      className={small}
                    >
                      -
                    </button>
                  )}
                  <span className="font-mono text-cyber-heading">{art.rating}</span>
                  <button
                    aria-label={t("Raise {name}", { name: itemShown(art) })}
                    disabled={busy || art.rating >= MOST_SR4 || prices.art > left}
                    title={art.rating >= MOST_SR4 ? t("{most} is the highest", { most: MOST_SR4 }) : `${prices.art} ${unit}`}
                    onClick={() => onRate(art, art.rating + 1, prices.art)}
                    className={small}
                  >
                    + ({prices.art} {unit})
                  </button>
                </>
              )}
            </div>
            {art.children.map((technique) => (
              <div key={technique.id} className="text-xs font-mono text-cyber-blue ml-3">
                ↳ {itemShown(technique)}
                <About of={{ kinds: technique.kind, id: technique.catalog_id, name: technique.name }} />
                {removal(technique)}
              </div>
            ))}
            {full ? (
              <p className="text-xs text-cyber-text-dim ml-3">{t("Raise it to choose another advantage.")}</p>
            ) : (
              <Choose
                label={sr4 ? t("Advantage of {name}", { name: itemShown(art) }) : t("Technique of {name}", { name: itemShown(art) })}
                options={options.filter((o) => !learned(art.children, o))}
                price={() => price}
                {...{ shown, left, busy }}
                onPick={(technique) => add(technique, art.id, price)}
              />
            )}
          </div>
        );
      })}
      {sr4 && arts.length > 0 && (
        <div className="space-y-1">
          {maneuvers.map((m) => (
            <div key={m.id} className="text-sm text-cyber-text">
              {t("Maneuver: {name}", { name: itemShown(m) })}
              <About of={{ kinds: m.kind, id: m.catalog_id, name: m.name }} />
              {removal(m)}
            </div>
          ))}
          <Choose
            label={t("Learn a maneuver")}
            options={known.maneuvers.filter((m) => !learned(maneuvers, m))}
            price={() => prices.maneuver}
            {...{ shown, left, busy }}
            onPick={(m) => add(m, null, prices.maneuver)}
          />
        </div>
      )}
    </div>
  );
}

function Choose({
  label,
  options,
  price,
  shown,
  left,
  busy,
  onPick,
}: {
  label: string;
  options: OwnedItem[];
  price: (item: OwnedItem) => number;
  shown: (price: number) => string;
  left: number;
  busy: boolean;
  onPick: (item: OwnedItem) => void;
}) {
  const [name, setName] = useState("");
  const item = options.find((o) => o.name === name);
  if (options.length === 0) return null;
  return (
    <div className="flex gap-2">
      <select aria-label={label} value={item ? name : ""} onChange={(e) => setName(e.target.value)} className={picker}>
        <option value="">{label}…</option>
        {sorted(options, itemShown).map((o) => (
          <option key={o.name} value={o.name}>
            {itemShown(o)} ({shown(price(o))})
          </option>
        ))}
      </select>
      {item && <span className="self-center"><About of={{ kinds: item.kind, id: item.catalog_id, name: item.name }} /></span>}
      <button
        aria-label={t("Confirm: {label}", { label })}
        disabled={!item || busy || price(item) > left}
        title={item && price(item) > left ? t("Not enough karma") : undefined}
        onClick={() => {
          if (!item) return;
          onPick(item);
          setName("");
        }}
        className={small}
      >
        {t("Learn")}
      </button>
    </div>
  );
}
