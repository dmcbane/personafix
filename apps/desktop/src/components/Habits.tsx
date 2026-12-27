import { useState } from "react";
import type { ComputedCharacter, HabitSheet, HabitStep, LedgerEvent, Quality } from "../store/types";
import { useGameDataStore } from "../store/gameDataStore";
import { useTrait } from "./useTrait";
import { qualityShown } from "../store/helpers";
import { Button, Check, Count, FIELD, Text } from "./magic/parts";
import { pageShown } from "./sr6/ui";
import { name, t, tn } from "../lang";

const ADDICTION = /^Addiction \((Mild|Moderate|Severe|Burnout)\)$/;
const shown = (called: string) => name(["drugs/drugs", "gear/gears"], called);

type Common = { saved: ComputedCharacter; busy: boolean; apply: (events: LedgerEvent[]) => void; onRoll: (dice: number, label: string) => void };

/** Tests against addiction, and what comes of them: SR5 core p. 77-78 and 414-415, SR4A p. 93 and 256-257.
 *  It only says what is due; nothing happens by itself. */
export default function Habits(props: Common) {
  const { saved } = props;
  const { habits } = saved.people;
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

function One({ habit: h, saved, busy, apply, onRoll }: Common & { habit: HabitSheet }) {
  const sr5 = saved.base.edition === "SR5";
  const { substance: s } = h;
  const [coin, setCoin] = useState("");
  const step = (step: HabitStep) => apply([{ Habit: { step } }]);
  const called = shown(s.name);
  const own = saved.base.qualities.find((q) => q.id === h.quality);
  const others = saved.base.qualities.filter((q) => ADDICTION.test(q.name));
  const worse = useWorse(saved, h);
  const pays = h.pays.includes(coin) ? coin : h.pays[0] ?? "";

  // The dice against addiction, more of them for some who are addicted already.
  const dice = (kind: "physical" | "mental") => {
    const of = (test: string) => saved.pools.tests.find((x) => x.name === test);
    return (own && of(`Resist ${kind} addiction: addicted`)) || of(`Resist ${kind} addiction`);
  };
  const kinds = (["physical", "mental"] as const).filter((kind) => s[kind] || (!s.physical && !s.mental));
  const rolls = (label: string, less: number) => kinds.map((kind) => {
    const pool = dice(kind);
    if (!pool) return null;
    const n = Math.max(0, pool.value + less);
    const what = kind === "physical" ? t("{label}: physical", { label }) : t("{label}: mental", { label });
    return (
      <Button key={kind} label={`${what}, ${called}`} disabled={busy || pool.immune} onClick={() => onRoll(n, `${what} (${called})`)}>
        {pool.immune ? t("{what}: immune", { what }) : t("{what}: {n} dice", { what, n })}
      </Button>
    );
  });
  const result = (failed: boolean) =>
    step({ Tested: { substance: s, failed, quality: failed ? worse : null, attribute: failed ? pays : "" } });

  return (
    <div className="bg-cyber-surface border border-cyber-border rounded px-3 py-2 space-y-2">
      <div className="flex flex-wrap items-center gap-3">
        <span className="text-cyber-text">{called}</span>
        <span className="flex-1 text-xs text-cyber-red">{own && qualityShown(own)}</span>
        {!h.quality && others.length > 0 && (
          <select aria-label={t("Which addiction {name} belongs to", { name: called })} value="" disabled={busy} className={FIELD}
            onChange={(e) => step({ Belongs: { substance: s.name, quality: e.target.value } })}>
            <option value="">{t("Belongs to an addiction…")}</option>
            {others.map((q) => <option key={q.id} value={q.id}>{qualityShown(q)}</option>)}
          </select>
        )}
        <Button label={t("Used {name} again", { name: called })} disabled={busy} onClick={() => step({ Used: { substance: s } })}>{t("Used again")}</Button>
        <Button label={t("Stop following {name}", { name: called })} disabled={busy} onClick={() => step({ Dropped: { substance: s.name } })}>{t("Stop following")}</Button>
      </div>
      <p className={`text-xs ${h.due_in !== null && h.due_in <= 0 ? "text-cyber-yellow" : "text-cyber-text-dim"}`}>
        {due(h, saved)}
      </p>
      <div className="flex flex-wrap items-center gap-3">
        {rolls(t("Addiction Test"), 0)}
        {h.threshold > 0 && <Text>{t("Threshold {n}", { n: h.threshold })}</Text>}
        {!sr5 && h.threshold === 0 && <Text>{t("The gamemaster sets the threshold.")}</Text>}
        <Button label={t("Passed: {name}", { name: called })} disabled={busy} onClick={() => result(false)}>{t("Passed")}</Button>
        {h.pays.length > 1 && (
          <select aria-label={t("What the coin says")} value={pays} onChange={(e) => setCoin(e.target.value)} className={FIELD}>
            {h.pays.map((code) => <option key={code} value={code}>{t(code)}</option>)}
          </select>
        )}
        <Button label={t("Failed: {name}", { name: called })} disabled={busy || (h.worse !== "" && !worse)} onClick={() => result(true)}>
          {h.worse ? t("Failed: {quality}", { quality: name("qualities/qualities", h.worse) }) : pays ? t("Failed: {attribute} −1 for good", { attribute: t(pays) }) : t("Failed")}
        </Button>
        {h.worse !== "" && !worse && <Text>{t("The game data has no such quality.")}</Text>}
      </div>
      {own && (
        <div className="flex flex-wrap items-center gap-3">
          <Text>{cravings(h, saved)}</Text>
          {/* In SR5 the dice show what withdrawal takes already. */}
          {rolls(t("Craving"), sr5 && h.withdrawal ? 0 : h.craving)}
          <Button label={h.withdrawal ? t("Withdrawal is over: {name}", { name: called }) : t("Withdrawal: {name}", { name: called })} disabled={busy}
            onClick={() => step({ Withdrawal: { substance: s.name, on: !h.withdrawal } })}>
            {h.withdrawal ? t("Withdrawal is over") : t("Go into withdrawal")}
          </Button>
          {h.withdrawal && sr5 && <span className="text-xs text-cyber-red">{penalty(h)}</span>}
          {h.withdrawal && !sr5 && <Text>{t("The gamemaster can take dice from all actions, as many as the threshold.")} ({pageShown(257)})</Text>}
        </div>
      )}
      {own && h.clean_in !== null && (
        <div className="flex flex-wrap items-center gap-3">
        <Text>
          {h.beaten ? t("The addiction can be bought off with karma, under Change Qualities.") : h.clean_in > 0
            ? tn(h.clean_in, "After {n} more week without, a passed test allows buying the addiction off.", "After {n} more weeks without, a passed test allows buying the addiction off.")
            : t("Clean for long enough: a passed test allows buying the addiction off. A failed one starts the weeks anew.")} ({pageShown(415)})
        </Text>
        {!h.beaten && h.clean_in <= 0 && <>
          <Text>{t("Threshold {n}", { n: s.threshold })}</Text>
          <Button label={t("Stayed clean: {name}", { name: called })} disabled={busy} onClick={() => step({ StayedClean: { substance: s.name, failed: false } })}>{t("Passed")}</Button>
          <Button label={t("Couldn't stay clean: {name}", { name: called })} disabled={busy} onClick={() => step({ StayedClean: { substance: s.name, failed: true } })}>{t("Failed")}</Button>
        </>}
        </div>
      )}
    </div>
  );
}

function due(h: HabitSheet, saved: ComputedCharacter) {
  if (saved.base.edition === "SR4") return `${t("The gamemaster says when a test is due.")} (${pageShown(256)})`;
  if (h.due_in !== null) {
    const when = h.due_in > 0 ? tn(h.due_in, "An Addiction Test is due in {n} week.", "An Addiction Test is due in {n} weeks.") : t("An Addiction Test is due.");
    return `${when} ${t("Each week without lowers the threshold by 1.")} (${pageShown(414)})`;
  }
  if (saved.people.calendar.length === 0) return t("With weeks in the calendar it says here when a test is due.");
  return h.threshold > 0 || h.quality ? t("No test is due.") : t("Off the hook until it is used again.");
}

function cravings(h: HabitSheet, saved: ComputedCharacter) {
  if (saved.base.edition === "SR4") return `${t("Cravings: a test against each")} (${pageShown(257)})`;
  const often = h.every === 0 ? t("Cravings every day") : tn(h.every ?? 1, "Cravings every week", "Cravings every {n} weeks");
  return `${often} (${pageShown(77)})`;
}

function penalty(h: HabitSheet) {
  const { physical, mental } = h.substance;
  if (physical && mental) return t("−{n} on tests with Physical or Mental attributes", { n: h.penalty });
  if (mental) return t("−{n} on tests with Mental attributes", { n: h.penalty });
  if (physical) return t("−{n} on tests with Physical attributes", { n: h.penalty });
  return "";
}

/** The quality that a failed test brings, as the game data has it. */
function useWorse(saved: ComputedCharacter, h: HabitSheet): Quality | null {
  const offered = useGameDataStore((s) => s.qualities).find((q) => q.name === h.worse);
  const { trait } = useTrait(saved.base.edition, "qualities/qualities", h.worse, offered?.source);
  if (!offered || !trait) return null;
  const id = offered.name.toLowerCase().replace(/ /g, "_").replace(/[()]/g, "");
  const taken = new Set(saved.base.qualities.map((q) => q.id));
  let copy = 1;
  while (taken.has(copy > 1 ? `${id}#${copy}` : id)) copy += 1;
  return {
    id: copy > 1 ? `${id}#${copy}` : id,
    name: offered.name,
    quality_type: "Negative",
    cost: offered.cost,
    source: offered.source,
    page: offered.page,
    improvements: [],
    incompatible_with: offered.incompatible_with,
    outside_limit: offered.outside_limit,
    data: trait.data,
    choice: h.substance.name,
  };
}

/** Something that isn't on the list of drugs, such as hot-sim. */
function Other({ saved, busy, apply }: Common) {
  const [open, setOpen] = useState(false);
  const [called, setCalled] = useState("");
  const [rating, setRating] = useState(1);
  const [threshold, setThreshold] = useState(1);
  const [physical, setPhysical] = useState(false);
  const [mental, setMental] = useState(true);
  const sr5 = saved.base.edition === "SR5";
  if (!open) return <Button disabled={busy} onClick={() => setOpen(true)}>{t("Something else that is addictive…")}</Button>;
  const add = () => {
    apply([{ Habit: { step: { Used: { substance: { name: called.trim(), rating: sr5 ? rating : 0, threshold, physical, mental } } } } }]);
    setCalled("");
    setOpen(false);
  };
  return (
    <div className="flex flex-wrap items-center gap-3">
      <input value={called} onChange={(e) => setCalled(e.target.value)} placeholder={t("What it is, such as hot-sim")} className={FIELD} />
      {sr5 && <Count label={t("Addiction Rating")} value={rating} min={1} max={12} onChange={setRating} />}
      <Count label={t("Threshold")} value={threshold} min={1} max={10} onChange={setThreshold} />
      <Check checked={physical} onChange={setPhysical}>{t("physical")}</Check>
      <Check checked={mental} onChange={setMental}>{t("mental")}</Check>
      <Button disabled={busy || !called.trim()} onClick={add}>{t("Used it")}</Button>
      <Text>{pageShown(sr5 ? 414 : 257)}</Text>
    </div>
  );
}
