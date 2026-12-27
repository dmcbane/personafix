import type { ComputedCharacter } from "../../store/types";
import { said, t } from "../../lang";
import { Text } from "../magic/parts";
import { pageShown } from "../sr6/ui";

const dim = "text-xs text-cyber-text-dim";

/** What was learned since the last run and how long it takes. The book's limits are only notes. */
export default function Downtime({ saved }: { saved: ComputedCharacter }) {
  const { edition } = saved.base;
  const { downtime } = saved.people;
  const { times } = saved.learning;
  const { magic, resonance } = saved.computed_attributes;
  const others = [
    magic !== null && [t("A spell, ritual or preparation"), times.spell] as const,
    resonance !== null && [t("A complex form"), times.form] as const,
    magic !== null && [t("The next grade of initiation"), times.initiation] as const,
    resonance !== null && [t("The next grade of submersion"), times.submersion] as const,
    [t("A quality"), times.quality] as const,
  ].filter((o) => o !== false);
  return (
    <div className="space-y-1 mb-2" data-downtime>
      {downtime ? (
        <>
          <p className="text-sm text-cyber-text">{t("Since the run “{name}”", { name: downtime.run })}{downtime.least.english && `: ${t("at least {time}", { time: said(downtime.least) })}`}</p>
          {downtime.trained.length === 0 && <Text>{t("Nothing learned yet.")}</Text>}
          {downtime.trained.map((one, i) => <p key={i} className={dim}>{said(one.what)}: {said(one.takes)}</p>)}
          {downtime.notes.map((n) => <p key={n.english} className="text-xs text-cyber-yellow">{said(n)}</p>)}
        </>
      ) : (
        <Text>{t("Write down a finished run in the calendar to see what fits between two runs.")}</Text>
      )}
      <p className={dim}>
        {edition === "SR4" && `${t("A teacher adds a die for every 2 hits with Instruction + Charisma.")} (${pageShown(134)})`}
        {edition === "SR5" && `${t("With a teacher a skill takes a quarter less time.")} (${pageShown(105)})`}
        {edition === "SR6" && `${t("The times are only a guide. Three things can be learned at once, and a teacher takes off a day for each net hit.")} (${pageShown("68, 96")})`}
      </p>
      <details className={dim}>
        <summary className="cursor-pointer">{t("How long other things take")}</summary>
        {others.map(([what, time]) => <p key={what}>{what}: {said(time)}</p>)}
      </details>
    </div>
  );
}
