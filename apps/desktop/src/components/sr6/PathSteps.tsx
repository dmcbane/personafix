import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { qualityShown } from "../../store/helpers";
import type { ComputedCharacter, LedgerEvent, Quality, Sr6StepOffer } from "../../store/types";
import { fmtErr } from "../../utils";
import Suggest from "../Suggest";
import QualityPicker from "./QualityPicker";
import { button, field, row } from "./ui";
import { anything, name, said, sorted, t, tIn } from "../../lang";

/** Takes steps on quality paths. */
export default function PathSteps({ saved, applying, apply }: {
  saved: ComputedCharacter;
  applying: boolean;
  apply: (event: LedgerEvent) => Promise<void>;
}) {
  const [offers, setOffers] = useState<Sr6StepOffer[]>([]);
  const [error, setError] = useState("");
  const [open, setOpen] = useState("");
  useEffect(() => {
    let current = true;
    invoke<Sr6StepOffer[]>("list_sr6_path_steps", { characterId: saved.base.id })
      .then((all) => current && setOffers(all))
      .catch((err) => current && setError(fmtErr(err)));
    return () => { current = false; };
  }, [saved]);
  if (error) return <p className="text-cyber-red text-sm">{error}</p>;
  const key = (o: Sr6StepOffer) => `${o.path}: ${o.name}`;
  const chosen = offers.find((o) => key(o) === open);
  return (
    <div className="mt-4">
      <h3 className="text-sm font-semibold text-cyber-heading font-mono mb-2">// {t("Quality Paths")}</h3>
      {offers.length === 0 && (
        <p className="text-sm text-cyber-text-dim">{t("No step can be taken now. Some need a certain quality, or enough Heat.")}</p>
      )}
      <select aria-label={t("Path step")} value={chosen ? open : ""} onChange={(e) => setOpen(e.target.value)} className={`${field} w-full`}>
        <option value="">{t("Take a step ({n})…", { n: offers.length })}</option>
        {[...new Set(offers.map((o) => o.path))].map((path) => (
          <optgroup key={path} label={name("qualities/paths", path)}>
            {offers.filter((o) => o.path === path).map((o) => <option key={key(o)} value={key(o)}>{name("qualities/paths", o.name)}</option>)}
          </optgroup>
        ))}
      </select>
      {chosen && (
        <Step key={open} offer={chosen} saved={saved} applying={applying}
          onTake={(event) => void apply(event).then(() => setOpen(""))} />
      )}
    </div>
  );
}

function Step({ offer, saved, applying, onTake }: {
  offer: Sr6StepOffer;
  saved: ComputedCharacter;
  applying: boolean;
  onTake: (event: LedgerEvent) => void;
}) {
  const [choice, setChoice] = useState("");
  const [levels, setLevels] = useState(offer.gains.map(() => 0));
  const [karma, setKarma] = useState("");
  const [nuyen, setNuyen] = useState(String(offer.nuyen_at_least));
  const [bought, setBought] = useState<Quality | null>(null);
  const [left, setLeft] = useState("");
  const about = choice.trim();
  const negative = saved.base.qualities.filter((q) => q.quality_type === "Negative" && !q.free);
  const off = negative.find((q) => q.id === left);
  const reward = bought ?? off;
  const extra = reward && offer.buys ? Math.max(0, Math.abs(reward.cost) - offer.buys.credit) : 0;
  const cost = (offer.open_karma ? Number(karma) : offer.karma) + extra;
  const gained = offer.gains.map(({ gain, qualities }, i) => ({
    ...qualities[levels[i]],
    choice: gain.named ? about : "",
  }));
  const missing = (offer.asks && !about) || (offer.open_karma && !(Number(karma) > 0)) || Number(nuyen) < offer.nuyen_at_least;
  return (
    <div className="mt-2 border border-cyber-border rounded p-3 space-y-2 text-sm">
      <p className="text-cyber-text-dim">
        {offer.when && `${t("When: {when}.", { when: offer.when })} `}({said(offer.place)})
        {["by", "half"].some((key) => key in ((offer.data.heat ?? {}) as object)) && ` ${t("The app changes your Heat.")}`}
      </p>
      <div className="flex flex-wrap gap-2 items-center">
        {offer.asks && (offer.options.length > 0 ? (
          <select aria-label={tIn("topic", "About")} value={choice} onChange={(e) => setChoice(e.target.value)} className={field}>
            <option value="">{anything(offer.asks)}…</option>
            {sorted(offer.options, anything).map((o) => <option key={o} value={o}>{anything(o)}</option>)}
          </select>
        ) : <Suggest value={choice} onChange={setChoice} options={[]} placeholder={offer.asks && anything(offer.asks)} />)}
        {offer.gains.map(({ qualities }, i) => qualities.length > 1 && (
          <select key={i} aria-label={t("Level of {name}", { name: name("qualities/qualities", qualities[0].name) })} value={levels[i]}
            onChange={(e) => setLevels(levels.map((l, at) => (at === i ? Number(e.target.value) : l)))} className={field}>
            {qualities.map((q, at) => <option key={at} value={at}>{qualityShown(q)}</option>)}
          </select>
        ))}
        {offer.open_karma && (
          <label className="text-xs text-cyber-text-dim">{t("Karma")} <input type="number" min={1} value={karma} onChange={(e) => setKarma(e.target.value)} className={`${field} w-20`} /></label>
        )}
        {offer.nuyen_at_least > 0 && (
          <label className="text-xs text-cyber-text-dim">{t("Nuyen")} <input type="number" min={offer.nuyen_at_least} value={nuyen} onChange={(e) => setNuyen(e.target.value)} className={`${field} w-28`} /></label>
        )}
      </div>
      {gained.length > 0 && <p className="text-cyber-text">{t("Brings: {names}", { names: gained.map(qualityShown).join(", ") })}</p>}
      {offer.buys && (reward ? (
        <div className={row}>
          <span className="flex-1">{bought ? t("Buys {name}", { name: qualityShown(reward) }) : t("Rid of {name}", { name: qualityShown(reward) })}</span>
          <button onClick={() => { setBought(null); setLeft(""); }} className={button}>{t("Change")}</button>
        </div>
      ) : (
        <>
          <QualityPicker price={(q) => Math.max(0, q.cost - (offer.buys?.credit ?? 0))}
            blocked={(q) => (saved.base.qualities.some((own) => own.id === q.id) ? t("The character has it already.") : "")}
            offered={(q) => q.quality_type === "Positive" && !q.data?.infected && !(q.data?.arts as { infectedPower?: boolean } | undefined)?.infectedPower}
            metatype={saved.base.metatype} talent={saved.base.magic_tradition} onAdd={setBought} />
          {offer.buys.buyOff && (
            <select aria-label={t("Buy off")} value={left} onChange={(e) => setLeft(e.target.value)} className={field}>
              <option value="">{t("Or be rid of…")}</option>
              {negative.map((q) => <option key={q.id} value={q.id}>{qualityShown(q)}</option>)}
            </select>
          )}
        </>
      ))}
      <button
        aria-label={t("Take the step")}
        disabled={applying || !!missing}
        onClick={() => onTake({
          PathStepped: {
            step: {
              name: offer.name, data: offer.data, choice: about, gained: bought ? [...gained, bought] : gained,
              bought_off: off?.id ?? "", karma: cost, nuyen: Number(nuyen),
            },
          },
        })}
        className={button}
      >
        {cost > 0
          ? t("Take the step for {cost} karma", { cost })
          : cost < 0 ? t("Take the step and get {karma} karma", { karma: -cost }) : t("Take the step")}
      </button>
    </div>
  );
}
