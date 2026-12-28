import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import type { ComputedCharacter, HabitSheet, HabitStep, LedgerEvent, Quality, Sr6QualityList } from "../../store/types";
import { qualityShown } from "../../store/helpers";
import { fmtErr } from "../../utils";
import type { RollResult } from "../DiceRoller";
import { Button, Count, FIELD, Problem, Text } from "../magic/parts";
import { stateDice } from "./states";
import { name, t, tn } from "../../lang";

/** Of something that has none (Companion p. 154). */
const USUAL_POWER = 5;
/** Karma for a level. */
const LEVEL = 4;
const shown = (called: string) => name(["drugs/drugs", "gear/gears"], called);
const page = (n: number) => t("{book}, p. {page}", { book: name("books/books", "Sixth World Companion"), page: n });

interface Props {
  saved: ComputedCharacter;
  busy: boolean;
  hindered: number;
  apply: (events: LedgerEvent[]) => void;
  roll: (pool: number, label: string) => RollResult;
}

/** Tests against addiction, by an optional rule. It says what is due; the player says what came of it. */
export default function Addiction(props: Props) {
  const { habits } = props.saved.people;
  return (
    <details className="mt-4 bg-cyber-card border border-cyber-border rounded-lg p-4 text-sm" open={habits.length > 0} data-habits>
      <summary className="text-sm font-semibold text-cyber-heading font-mono cursor-pointer">// {t("Addiction")}</summary>
      <div className="mt-3 space-y-3">
        {habits.map((h) => <One key={h.substance.name} habit={h} {...props} />)}
        <Other {...props} />
      </div>
    </details>
  );
}

/** The quality that a first failed test brings, as the game data has it. */
function useAddiction(called: string, about: string) {
  const [list, setList] = useState<Sr6QualityList | null>(null);
  const [error, setError] = useState("");
  useEffect(() => {
    invoke<Sr6QualityList>("list_sr6_qualities").then(setList).catch((err) => setError(fmtErr(err)));
  }, []);
  const offer = list?.offers.find((o) => o.quality.name === called);
  const first = offer?.prices[0];
  const quality: Quality | null = offer && first
    ? { ...offer.quality, id: `${offer.quality.id}:${about}`, cost: first.karma, level: first.level, choice: about, option: "" }
    : null;
  return { quality, error: error || (list && called && !quality ? t("The game data has no such quality.") : "") };
}

function One({ habit: h, saved, busy, hindered, apply, roll }: Props & { habit: HabitSheet }) {
  const { substance: s } = h;
  const [hits, setHits] = useState<number | null>(null);
  const { quality: first, error } = useAddiction(h.worse, s.name);
  const called = shown(s.name);
  const own = saved.base.qualities.find((q) => q.id === h.quality);
  const step = (step: HabitStep) => apply([{ Habit: { step } }]);
  const dice = Math.max(0, h.dice! + hindered + stateDice(saved, ["BOD", "WIL"]));
  const result = (failed: boolean) => {
    step({ Tested: { substance: s, failed, quality: failed && !own ? first : null, attribute: "" } });
    setHits(null);
  };
  const level = own?.level || 1;
  const left = saved.total_karma_earned - saved.total_karma_spent;
  const ease = (karma_cost: number) => step({ Eased: { substance: s.name, karma_cost } });
  return (
    <div className="bg-cyber-surface border border-cyber-border rounded px-3 py-2 space-y-2">
      <div className="flex flex-wrap items-center gap-3">
        <span className="text-cyber-text">{called}</span>
        <Text>{t("Power {n}", { n: s.rating })}</Text>
        <span className="flex-1 text-xs text-cyber-red">{own && qualityShown(own)}</span>
        <Button label={t("Used {name} again", { name: called })} disabled={busy} onClick={() => step({ Used: { substance: s } })}>{t("Used again")}</Button>
        <Button label={t("Stop following {name}", { name: called })} disabled={busy} onClick={() => step({ Dropped: { substance: s.name } })}>{t("Stop following")}</Button>
      </div>
      <p className={`text-xs ${h.due_in === null ? "text-cyber-text-dim" : "text-cyber-yellow"}`}>
        {h.due_in === null ? t("No test is due.") : t("An Addiction Test is due as soon as it wears off.")}{" "}
        {saved.people.calendar.length === 0 && t("Without weeks in the calendar every dose counts as taken within two weeks.")} ({page(154)})
      </p>
      <div className="flex flex-wrap items-center gap-3">
        <Button label={t("Addiction Test: {name}", { name: called })} disabled={busy || dice === 0} onClick={() => setHits(roll(dice, `${t("Addiction Test")} (${called})`).hits)}>
          {t("{what}: {n} dice", { what: t("Addiction Test"), n: dice })}
        </Button>
        <Text>{t("Threshold {n}", { n: h.threshold })}</Text>
        {hits !== null && <Text>{hits >= h.threshold ? t("passed") : t("failed")}</Text>}
        <Button label={t("Passed: {name}", { name: called })} disabled={busy} onClick={() => result(false)}>{t("Passed")}</Button>
        <Button label={t("Failed: {name}", { name: called })} disabled={busy || (!own && !first)} onClick={() => result(true)}>
          {h.worse === "" ? t("Failed") : own ? t("Failed: a level more") : t("Failed: {quality}", { quality: name("qualities/qualities", h.worse) })}
        </Button>
        <Problem text={own ? "" : error} />
      </div>
      {own && h.days && (
        <>
          <Text>{t("The lifestyle costs {percent} % more a month, and at least {nuyen}¥ more.", { percent: 5 * level, nuyen: 100 * level })}</Text>
          <div className="flex flex-wrap items-center gap-3">
            <Button label={t("One level less: {name}", { name: called })} disabled={busy || left < LEVEL} onClick={() => ease(LEVEL)}>
              {tn(h.days[1], "After {n} day without: one level less for {karma} karma", "After {n} days without: one level less for {karma} karma", { karma: LEVEL })}
            </Button>
            {level > 1 && (
              <Button label={t("Rid of it: {name}", { name: called })} disabled={busy || left < LEVEL * level} onClick={() => ease(LEVEL * level)}>
                {tn(h.days[0], "After {n} day without: rid of it for {karma} karma", "After {n} days without: rid of it for {karma} karma", { karma: LEVEL * level })}
              </Button>
            )}
          </div>
        </>
      )}
    </div>
  );
}

/** Something that isn't on the list of drugs, such as simsense or gambling. */
function Other({ busy, apply }: Props) {
  const [open, setOpen] = useState(false);
  const [called, setCalled] = useState("");
  const [power, setPower] = useState(USUAL_POWER);
  if (!open) return <Button disabled={busy} onClick={() => setOpen(true)}>{t("Something else that is addictive…")}</Button>;
  const add = () => {
    apply([{ Habit: { step: { Used: { substance: { name: called.trim(), rating: power, threshold: 0, physical: false, mental: false } } } } }]);
    setCalled("");
    setOpen(false);
  };
  return (
    <div className="flex flex-wrap items-center gap-3">
      <input value={called} onChange={(e) => setCalled(e.target.value)} placeholder={t("What it is, such as hot-sim")} className={FIELD} />
      <Count label={t("Power")} value={power} min={1} max={30} onChange={setPower} />
      <Button disabled={busy || !called.trim()} onClick={add}>{t("Used it")}</Button>
      <Text>{page(154)}</Text>
    </div>
  );
}
