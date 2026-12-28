import { useState } from "react";
import type { ComputedCharacter, FeedStep, LedgerEvent } from "../store/types";
import { Button, FIELD, Text } from "./magic/parts";
import { pageShown } from "./sr6/ui";
import { num, rich, t, tn } from "../lang";

/**
 * What the Infected drain, lose and use. SR5: core p. 396-397 and 401, Run Faster p. 134 and 139-141.
 * SR4: core p. 294-295 and 298, Runner's Companion p. 77 and 81.
 */
export default function Feeding({ saved, busy, apply }: { saved: ComputedCharacter; busy: boolean; apply: (events: LedgerEvent[]) => void }) {
  const [into, setInto] = useState("");
  const f = saved.critter.feeding;
  if (!f) return null;
  const drained = (by: number, reason: string): LedgerEvent =>
    ({ EssenceDrained: { now: Math.min(f.most, Math.max(0, f.now + by)), reason } });
  const step = (step: FeedStep) => apply([{ Fed: { step } }]);
  const [code, boost] = f.boosts.find(([code]) => code === into) ?? f.boosts[0];
  const boosted = f.boosts.filter(([, n]) => n > 0);
  const { magic } = saved.computed_attributes;
  const sr4 = saved.base.edition === "SR4";
  const other = f.one_boost && boosted.some(([mine]) => mine !== code);
  return (
    <div className="mt-4 bg-cyber-card border border-cyber-border rounded-lg p-4 text-sm space-y-2" data-feeding>
      <h2 className="text-sm font-semibold text-cyber-heading font-mono">// {t("Essence")}</h2>
      <div className="flex flex-wrap items-center gap-3">
        <span className="text-cyber-text">
          {rich("Essence: {now} of {most}", {
            now: <span className="font-mono text-cyber-green">{num(f.now / 100, 2)}</span>, most: num(f.most / 100, 2),
          })}
        </span>
        <Button disabled={busy || f.now >= f.most} onClick={() => apply([drained(100, "Drained")])}>{t("Drain a point")}</Button>
        <Button disabled={busy || f.now <= 0} onClick={() => apply([drained(-100, "Lost over time")])}>{t("Lose a point")}</Button>
        <Button disabled={busy || f.now < 100} onClick={() => apply([{ EssenceLost: { amount: 100, reason: "Lost for good" } }])}>{t("Lose a point for good")}</Button>
      </div>
      <Text>
        {f.months > 1
          ? tn(f.months, "A point goes every month.", "A point goes every {n} months.")
          : sr4 ? t("A point goes every lunar month.") : t("A point goes every lunar month, a week sooner for each use of a power that takes an action.")}{" "}
        ({pageShown(sr4 ? 298 : 401)})
      </Text>
      {sr4 && (
        <div><Text>{t("Draining a point: Charisma + Magic, Extended Test (10 − the victim's Essence, 1 minute). The victim resists addiction with Willpower (2).")} ({pageShown(294)})</Text></div>
      )}
      {!sr4 && f.now + 100 > f.normal && (
        <div><Text>{t("Each point drained beyond {normal} takes an Addiction Test (2) against the victim's Essence + 2.", { normal: num(f.normal / 100, 2) })} (RF {pageShown(134)})</Text></div>
      )}
      {f.now <= 0 && <p className="text-xs text-cyber-red">{t("Dies in {days} days without new Essence.", { days: f.days })}</p>}
      {magic === 0 && <p className="text-xs text-cyber-red">{sr4
        ? <>{t("Without Magic no powers work but Enhanced Senses and Natural Weapon.")} (RC {pageShown(77)})</>
        : <>{t("Without Magic no powers work but Armor, Enhanced Senses and Natural Weapon.")} (RF {pageShown(141)})</>}</p>}
      {!f.reconnects && (
        <div><Text>{t("Magic above Essence and the grade of initiation is lost, and has to be raised again with karma.")} (RC {pageShown(77)})</Text></div>
      )}
      {f.shut > 0 && (
        <div className="flex flex-wrap items-center gap-3">
          <span className="text-cyber-yellow">{t("Magic out of reach: {n}", { n: f.shut })}</span>
          <Button disabled={busy || f.reconnect === null} onClick={() => step({ Reconnected: { karma: f.reconnect! } })}>
            {f.reconnect === null ? t("Reconnect a point") : t("Reconnect a point for {karma} karma", { karma: f.reconnect })}
          </Button>
          <Button disabled={busy || f.reconnect === null} onClick={() => step({ Reconnected: { karma: 0 } })}>{t("Reconnect a point with a geas")}</Button>
          <Text>{t("Or drain a point beyond the normal for each.")} (RF {pageShown(141)})</Text>
        </div>
      )}
      <div className="flex flex-wrap items-center gap-3">
        <select aria-label={t("Attribute to boost")} value={code} onChange={(e) => setInto(e.target.value)} className={FIELD}>
          {f.boosts.map(([code, n]) => <option key={code} value={code}>{t(code)}{n > 0 && ` +${n}`}</option>)}
        </select>
        <Button label={t("Boost it")} disabled={busy || f.now < 100 || other || boost >= f.most_boost} onClick={() => step({ Boosted: { attribute: code } })}>
          {tn(f.boost_cost, "Boost it for a point", "Boost it for {n} points")}
        </Button>
        {boosted.length > 0 && <>
          <span className="font-mono text-xs text-cyber-green">{boosted.map(([code, n]) => `${t(code)} +${n}`).join(", ")}</span>
          <Button label={t("End of the boosts")} disabled={busy} onClick={() => step("BoostsOver")}>{t("12 hours are over")}</Button>
        </>}
        {sr4 && <Text>{t("One attribute at a time, with Essence drained in the last hour. Half the points are lost at the end.")} ({pageShown(295)})</Text>}
      </div>
    </div>
  );
}
