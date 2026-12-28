import { About } from "../BookText";
import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { infectionPrice, rulesOf } from "../../store/sr6Qualities";
import type { MagicTradition, Quality, Sr6QualityList } from "../../store/types";
import { fmtErr } from "../../utils";
import Suggest from "../Suggest";
import InfectionPicker, { isPicked, noPicks } from "./InfectionPicker";
import { button, field } from "./ui";
import { anything, finds, k, name, said, sorted, t, tn } from "../../lang";

const shown = (q: Quality) => name("qualities/qualities", q.name);

/** Chooses a quality, how severe it is and what it is about. */
export default function QualityPicker({
  price,
  blocked,
  onAdd,
  offered = () => true,
  metatype,
  talent,
  contacts = [],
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
  /** Names of the contacts, for a quality that is about one of them. */
  contacts?: string[];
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
  if (!list) return <p className="text-cyber-text-dim text-sm">{t("Loading…")}</p>;

  const wanted = search.trim();
  const found = list.offers.filter((o) => offered(o.quality) && finds(wanted, o.quality.name, shown(o.quality)));
  const kinds = [k("Positive"), k("Negative")];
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
  const reason = unknown ? (/^skill$/i.test(asks.what) ? t("Choose a listed skill.") : t("Choose a listed attribute.")) : quality ? blocked(quality) : "";
  const pick = (next: string) => {
    setId(next);
    setLevel(0);
    setChoice("");
    setPicks(noPicks);
  };
  return (
    <div className="mb-4">
      <div className="flex flex-wrap items-center gap-2">
        <input value={search} onChange={(e) => setSearch(e.target.value)} placeholder={t("Search qualities")} className={field} />
        <select aria-label={t("Quality")} value={id} onChange={(e) => pick(e.target.value)} className={`${field} flex-1 min-w-[14rem]`}>
          <option value="">{t("Choose a quality ({n})…", { n: found.length })}</option>
          {kinds.map((kind) => (
            <optgroup key={kind} label={t(kind)}>
              {sorted(found.filter((o) => o.quality.quality_type === kind), (o) => shown(o.quality)).map((o) => (
                <option key={o.quality.id} value={o.quality.id}>{shown(o.quality)}</option>
              ))}
            </optgroup>
          ))}
        </select>
        {offer && <About of={{ kinds: "qualities/qualities", name: offer.quality.name, source: offer.quality.source }} />}
        {offer && offer.prices.length > 1 && (
          <select aria-label={t("Level")} value={level} onChange={(e) => setLevel(Number(e.target.value))} className={field}>
            {offer.prices.map((p, i) => <option key={p.label} value={i}>{p.level > 0 ? t("level {n}", { n: p.level }) : anything(p.label)}</option>)}
          </select>
        )}
        {offer && (
          <Suggest value={choice} onChange={setChoice} options={offer.ask?.what === "contact" ? contacts : offer.ask?.options ?? []}
            placeholder={offer.ask ? t("Which one? ({what})", { what: anything(offer.ask.what) }) : t("For what, if it asks")} />
        )}
        <button
          aria-label={t("Add quality")}
          disabled={!quality || !!reason || (!!offer?.ask && !about) || (infects && !isPicked(picks, offer.powers))}
          onClick={() => {
            if (quality) onAdd(quality);
            pick("");
          }}
          className={button}
        >
          {quality ? t("Add for {cost} karma", { cost: price(quality) }) : t("Add")}
        </button>
      </div>
      {infects && <InfectionPicker picks={picks} powers={offer.powers} onChange={setPicks} />}
      {offer && (
        <p className="text-xs text-cyber-text-dim mt-1">
          {t("What it does and who can have it: {source} p. {page}.", { source: offer.quality.source, page: offer.quality.page })}
          {reason && <span className="text-cyber-yellow"> {reason}</span>}
        </p>
      )}
      <details className="mt-2 text-xs text-cyber-text-dim">
        <summary className="cursor-pointer">{tn(list.unavailable.length, "{n} quality can't be chosen", "{n} qualities can't be chosen")}</summary>
        <ul className="mt-1 max-h-40 overflow-y-auto font-mono">
          {list.unavailable.map((u, i) => <li key={i}>{name("qualities/qualities", u.name)}: {said(u.reason)}</li>)}
        </ul>
      </details>
    </div>
  );
}
