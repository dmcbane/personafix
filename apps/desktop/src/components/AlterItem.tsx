import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { OwnedItem } from "../store/types";
import { fmtErr } from "../utils";
import ChoiceField, { type Pick as Choices } from "./ChoiceField";
import ByHandForm from "./ByHandForm";
import { useItemOwner } from "./itemOwner";
import { gradeShown } from "../store/helpers";
import { name, num, rich, said, t, type Said } from "../lang";

interface Alteration {
  rating_range: [number, number] | null;
  grades: string[];
  pick: Choices | null;
  places: { id: string; name: string }[];
  comes_out: boolean;
  can_store: boolean;
  bonus_counts: boolean;
  rating: number;
  grade: OwnedItem["grade"];
  cost: number;
  /** In hundredths. */
  essence: number;
  notes: Said[];
  /** What takes its place on an old vehicle, and the price of the vehicle. */
  modernized: [OwnedItem, number] | null;
}

const FIELD = "bg-cyber-surface border border-cyber-border rounded px-2 py-0.5 text-xs text-cyber-text";
const DO = "text-xs font-mono text-cyber-green hover:underline disabled:opacity-50 disabled:no-underline";

/** Another rating or grade for an item, and other places to keep it. */
export default function AlterItem({ item, onDone }: { item: OwnedItem; onDone: () => void }) {
  const { character: draft, nuyen, busy, update, move, replace } = useItemOwner();
  const [rating, setRating] = useState<number | null>(null);
  const [grade, setGrade] = useState<string | null>(null);
  const [place, setPlace] = useState("");
  const [stored, setStored] = useState(item.stored);
  const [can, setCan] = useState<Alteration | null>(null);
  const [choice, setChoice] = useState(item.choice);
  const [share, setShare] = useState(100);
  const [error, setError] = useState("");
  const career = nuyen !== null;
  const called = name(item.kind, item.name);

  useEffect(() => {
    let current = true;
    setError("");
    invoke<Alteration>("alter_item", { draft, item: item.id, rating, grade, career })
      .then((a) => current && setCan(a))
      .catch((err) => current && setError(fmtErr(err)));
    return () => {
      current = false;
    };
  }, [draft, item.id, rating, grade, career]);

  const poor = nuyen !== null && can !== null && can.cost > nuyen;
  const same = rating === null && grade === null;
  const apply = () => {
    if (!can) return;
    update(item, { ...(rating !== null && { rating: can.rating }), ...(grade !== null && { grade: can.grade }) }, can.cost);
    onDone();
  };
  const work = Math.ceil(((can?.modernized?.[1] ?? 0) * share) / 100);
  const nothing =
    can && !can.rating_range && can.grades.length === 0 && can.places.length === 0 && !can.pick && !can.comes_out && !can.can_store && !can.modernized;

  return (
    <div className="border border-cyber-border rounded px-3 py-2 ml-5 space-y-2 text-xs text-cyber-text-dim">
      {error && <p className="text-cyber-red font-mono">{error}</p>}
      {nothing && <p>{t("The rules change nothing about {name}.", { name: called })}</p>}
      {can && (can.rating_range || can.grades.length > 0) && (
        <div className="flex items-center gap-3 flex-wrap">
          {can.rating_range && (
            <label className="flex items-center gap-2">
              {t("Rating")}
              <input
                type="number"
                aria-label={t("New rating of {name}", { name: called })}
                min={can.rating_range[0]}
                max={can.rating_range[1]}
                value={can.rating}
                onChange={(e) => setRating(Math.max(0, Math.min(255, Math.round(Number(e.target.value)))))}
                className={`${FIELD} w-16`}
              />
            </label>
          )}
          {can.grades.length > 0 && (
            <label className="flex items-center gap-2">
              {t("Grade")}
              <select
                aria-label={t("New grade of {name}", { name: called })}
                value={can.grade?.name ?? ""}
                onChange={(e) => setGrade(e.target.value)}
                className={FIELD}
              >
                {can.grades.map((g) => (
                  <option key={g} value={g}>{gradeShown(g)}</option>
                ))}
              </select>
            </label>
          )}
          {!same && (
            <span className="font-mono">
              {can.essence === 0
                ? t("Costs {cost}¥", { cost: num(can.cost) })
                : t("Costs {cost}¥, Essence {essence}", {
                    cost: num(can.cost),
                    essence: `${can.essence > 0 ? "−" : "+"}${num(Math.abs(can.essence) / 100, 2)}`,
                  })}
            </span>
          )}
          <button onClick={apply} disabled={same || busy || poor} className={DO}>
            {t("Change {name}", { name: called })}
          </button>
          {poor && <span className="text-cyber-red">{t("Only {nuyen}¥ left.", { nuyen: num(nuyen!) })}</span>}
        </div>
      )}
      {can?.pick && (
        <div className="flex items-center gap-3 flex-wrap">
          <ChoiceField pick={can.pick} value={choice} onChange={setChoice} />
          <button
            disabled={!choice || choice === item.choice || busy}
            onClick={() => {
              update(item, { choice }, 0);
              onDone();
            }}
            className={DO}
          >
            {t("Choose for {name}", { name: called })}
          </button>
        </div>
      )}
      {can && (can.places.length > 0 || can.comes_out) && (
        <div className="flex items-center gap-3 flex-wrap">
          <label className="flex items-center gap-2">
            {t("Move to")}
            <select aria-label={t("New place of {name}", { name: called })} value={place} onChange={(e) => setPlace(e.target.value)} className={FIELD}>
              <option value="">{t("Choose…")}</option>
              {can.comes_out && <option value="out">{t("On its own")}</option>}
              {can.places.map((p) => (
                <option key={p.id} value={p.id}>{p.name}</option>
              ))}
            </select>
          </label>
          <button
            disabled={!place || busy}
            onClick={() => {
              move(item, place === "out" ? null : place);
              onDone();
            }}
            className={DO}
          >
            {t("Move {name}", { name: called })}
          </button>
        </div>
      )}
      {can?.can_store && (
        <div className="flex items-center gap-3 flex-wrap">
          <label className="flex items-center gap-2">
            {t("Left at")}
            <input
              type="text"
              value={stored}
              onChange={(e) => setStored(e.target.value)}
              placeholder={t("Carried; or home, the car…")}
              className={`${FIELD} w-48`}
            />
          </label>
          <button
            disabled={stored.trim() === item.stored || busy}
            onClick={() => {
              update(item, { stored: stored.trim() }, 0);
              onDone();
            }}
            className={DO}
          >
            {stored.trim() ? t("Leave it there") : t("Carry it")}
          </button>
        </div>
      )}
      {can?.modernized && (
        <div className="flex items-center gap-3 flex-wrap">
          <label className="flex items-center gap-2">
            {rich("Modernize the vehicle for {share} % of its price", {
              share: (
                <input
                  type="number"
                  aria-label={t("Share of the vehicle's price")}
                  min={0}
                  max={1000}
                  value={share}
                  onChange={(e) => setShare(Math.max(0, Math.min(1000, Math.round(Number(e.target.value)))))}
                  className={`${FIELD} w-20`}
                />
              ),
            })}
          </label>
          <button
            disabled={busy || (nuyen !== null && work > nuyen)}
            onClick={() => {
              const [made] = can.modernized!;
              replace({ ...made, data: { ...made.data, cost: String(work) } }, work);
              onDone();
            }}
            className={DO}
          >
            {t("Pay {cost}¥", { cost: num(work) })}
          </button>
        </div>
      )}
      <ByHandForm
        edition={draft.edition}
        item={item}
        useful={can?.bonus_counts ?? false}
        busy={busy}
        onSave={(by_hand) => {
          update(item, { by_hand }, 0);
          onDone();
        }}
      />
      {can?.notes.map((n) => (
        <p key={n.english} className="text-cyber-yellow">{said(n)}</p>
      ))}
    </div>
  );
}
