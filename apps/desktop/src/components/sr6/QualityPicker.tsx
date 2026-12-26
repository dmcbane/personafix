import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { infectionPrice, rulesOf } from "../../store/sr6Qualities";
import type { MagicTradition, Quality, Sr6QualityList } from "../../store/types";
import { fmtErr } from "../../utils";
import Suggest from "../Suggest";
import InfectionPicker, { isPicked, noPicks } from "./InfectionPicker";
import { button, field } from "./ui";

/** Chooses a quality, how severe it is and what it is about. */
export default function QualityPicker({
  price,
  blocked,
  onAdd,
  offered = () => true,
  metatype,
  talent,
}: {
  /** Karma to pay for it; negative if it gives some. */
  price: (quality: Quality) => number;
  /** Why it can't be had; empty if it can. */
  blocked: (quality: Quality) => string;
  onAdd: (quality: Quality) => void;
  /** Whether it is in the list at all. */
  offered?: (quality: Quality) => boolean;
  metatype: string;
  talent: MagicTradition | null;
}) {
  const [list, setList] = useState<Sr6QualityList | null>(null);
  const [error, setError] = useState("");
  const [search, setSearch] = useState("");
  const [id, setId] = useState("");
  const [level, setLevel] = useState(0);
  const [choice, setChoice] = useState("");
  const [picks, setPicks] = useState(noPicks);

  useEffect(() => {
    invoke<Sr6QualityList>("list_sr6_qualities").then(setList).catch((err) => setError(fmtErr(err)));
  }, []);
  if (error) return <p className="text-cyber-red text-sm">{error}</p>;
  if (!list) return <p className="text-cyber-text-dim text-sm">Loading…</p>;

  const wanted = search.trim().toLowerCase();
  const found = list.offers.filter((o) => offered(o.quality) && o.quality.name.toLowerCase().includes(wanted));
  const kinds = ["Positive", "Negative"] as const;
  const offer = list.offers.find((o) => o.quality.id === id);
  const paid = offer?.prices[level];
  const about = choice.trim();
  const infects = !!offer && !!rulesOf(offer.quality).infection;
  const quality: Quality | null = offer && paid
    ? {
        ...offer.quality,
        id: about ? `${offer.quality.id}:${about}` : offer.quality.id,
        cost: infects ? infectionPrice(offer.quality, metatype, talent) : paid.karma,
        level: paid.level, choice: about,
        // What isn't a level says how bad it is, or which kind.
        option: paid.level ? "" : paid.label,
        ...(infects && { data: { ...offer.quality.data, picks: { ...picks, was: talent } } }),
      }
    : null;
  const asks = offer?.ask;
  const unknown = !!asks && !!about && /^(skill|attribute)$/i.test(asks.what) && !asks.options.includes(about);
  const reason = unknown ? `Choose a listed ${asks.what.toLowerCase()}.` : quality ? blocked(quality) : "";
  const pick = (next: string) => {
    setId(next);
    setLevel(0);
    setChoice("");
    setPicks(noPicks);
  };
  return (
    <div className="mb-4">
      <div className="flex flex-wrap items-center gap-2">
        <input value={search} onChange={(e) => setSearch(e.target.value)} placeholder="Search qualities" className={field} />
        <select aria-label="Quality" value={id} onChange={(e) => pick(e.target.value)} className={`${field} flex-1`}>
          <option value="">Choose a quality ({found.length})…</option>
          {kinds.map((kind) => (
            <optgroup key={kind} label={kind}>
              {found.filter((o) => o.quality.quality_type === kind).map((o) => (
                <option key={o.quality.id} value={o.quality.id}>{o.quality.name}</option>
              ))}
            </optgroup>
          ))}
        </select>
        {offer && offer.prices.length > 1 && (
          <select aria-label="Level" value={level} onChange={(e) => setLevel(Number(e.target.value))} className={field}>
            {offer.prices.map((p, i) => <option key={p.label} value={i}>{p.label}</option>)}
          </select>
        )}
        {offer && (
          <Suggest value={choice} onChange={setChoice} options={offer.ask?.options ?? []}
            placeholder={offer.ask ? `Which one? (${offer.ask.what})` : "For what, if it asks"} />
        )}
        <button
          aria-label="Add quality"
          disabled={!quality || !!reason || (!!offer?.ask && !about) || (infects && !isPicked(picks, offer.powers))}
          onClick={() => {
            if (quality) onAdd(quality);
            pick("");
          }}
          className={button}
        >
          Add{quality && ` for ${price(quality)} karma`}
        </button>
      </div>
      {infects && <InfectionPicker picks={picks} powers={offer.powers} onChange={setPicks} />}
      {offer && (
        <p className="text-xs text-cyber-text-dim mt-1">
          What it does and who can have it: {offer.quality.source} p. {offer.quality.page}.
          {reason && <span className="text-cyber-yellow"> {reason}</span>}
        </p>
      )}
      <details className="mt-2 text-xs text-cyber-text-dim">
        <summary className="cursor-pointer">{list.unavailable.length} qualities can't be chosen</summary>
        <ul className="mt-1 max-h-40 overflow-y-auto font-mono">
          {list.unavailable.map((u, i) => <li key={i}>{u.name}: {u.reason}</li>)}
        </ul>
      </details>
    </div>
  );
}
