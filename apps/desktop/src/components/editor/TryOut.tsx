import { anything, said, t } from "../../lang";
import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Edition } from "../../store/types";
import type { TriedOut, Work } from "../../store/editor";
import { fmtErr } from "../../utils";
import ChoiceField, { type Pick } from "../ChoiceField";
import { button, field } from "../sr6/ui";

/** "Skills: Juggling, Knots". */
const placeOf = (all: string[][]) => {
  const names = all.map((path) => path.slice(1).map(anything).join(": ")).join(", ");
  return [all[0]?.[0] && anything(all[0][0]), names].filter(Boolean).join(": ");
};

/** What an entry does to a character, before it is saved. The character stays as it is. */
export default function TryOut({ edition, work, ready }: { edition: Edition; work: Work; ready: boolean }) {
  /** null: this kind can't be tried. */
  const [people, setPeople] = useState<{ id: string; name: string }[] | null>(null);
  const [who, setWho] = useState("");
  const [choice, setChoice] = useState("");
  const [pick, setPick] = useState<Pick | null>(null);
  const [done, setDone] = useState<TriedOut | null>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const asked = JSON.stringify(work);

  useEffect(() => {
    invoke<typeof people>("who_can_try", { edition, kind: work.kind })
      .then(setPeople)
      .catch((err) => setError(fmtErr(err)));
  }, [edition, work.kind]);
  // It was about something else.
  useEffect(() => setDone(null), [asked, who, choice]);

  const run = async () => {
    setBusy(true);
    try {
      const result = await invoke<TriedOut>("try_entry", { work, who, choice });
      setDone(result);
      setPick(result.pick);
      setError("");
    } catch (err) {
      setDone(null);
      setError(fmtErr(err));
    }
    setBusy(false);
  };

  if (!people) return error ? <p className="text-cyber-red">{error}</p> : null;
  return (
    <section className="border-t border-cyber-border pt-3 space-y-2">
      <h3 className="text-cyber-heading font-mono text-xs">{t("Try it")}</h3>
      <div className="flex flex-wrap gap-2">
        <select className={`${field} flex-1 min-w-48`} aria-label={t("Try it on")} value={who} onChange={(e) => setWho(e.target.value)}>
          <option value="">{t("Somebody ordinary")}</option>
          {people.map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}
        </select>
        <button className={button} disabled={busy || !ready} onClick={run}>{busy ? t("Trying…") : t("Try")}</button>
      </div>
      {pick && <ChoiceField pick={pick} value={choice} onChange={setChoice} />}
      {error && <p className="text-cyber-red">{error}</p>}
      {done && (
        <div className="space-y-2">
          <p>{t(done.person)}: {said(done.how)}{done.choice && ` (${anything(done.choice)})`}</p>
          {done.differences.length === 0 && <p className="text-cyber-text-dim">{t("Nothing on the sheet changes.")}</p>}
          <ul aria-label={t("What changes")} className="space-y-1">
            {done.differences.map((d, i) => (
              <li key={i}>
                <span className="text-cyber-text-dim">{[t(d.part), placeOf(d.what)].filter(Boolean).join(" · ")}</span>
                <br />
                {d.before ? anything(d.before) : t("nothing")} → <span className="text-cyber-green">{d.after ? anything(d.after) : t("nothing")}</span>
              </li>
            ))}
          </ul>
          <ul className="list-disc ml-5 text-cyber-yellow">{done.notes.map((n, i) => <li key={i}>{said(n)}</li>)}</ul>
        </div>
      )}
    </section>
  );
}
