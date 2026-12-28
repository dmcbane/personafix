import { useState } from "react";
import { traditionLabel } from "../../store/helpers";
import type { ComputedCharacter, LedgerEvent } from "../../store/types";
import { Block, Button, FIELD, Text } from "../magic/parts";
import { t } from "../../lang";

/** What optional rules can make of someone in play: a transhumanist, one of the Awakened, a burnout (Companion p. 146). */
export default function Changes({ saved, applying, apply }: {
  saved: ComputedCharacter;
  applying: boolean;
  apply: (event: LedgerEvent) => Promise<void>;
}) {
  const [chosen, setChosen] = useState(0);
  const change = saved.sr6?.change;
  if (!change) return null;
  const { transhuman, next, awakenings, burned_out: burnedOut } = change;
  if (!transhuman && !next && awakenings.length === 0 && !burnedOut) return null;
  const left = saved.total_karma_earned - saved.total_karma_spent;
  const talent = awakenings[chosen] ?? awakenings[0];
  return (
    <div className="bg-cyber-card border border-cyber-border rounded-lg p-4 mb-4">
      {burnedOut && <p className="text-sm text-cyber-yellow">{t("Burned out: Magic and Resonance are gone for good.")}</p>}
      {(next || transhuman > 0) && (
        <Block title={t("Transhumanism")} note={t("Grade {grade}", { grade: transhuman })}>
          <div className="flex flex-wrap items-center gap-3">
            {next && (
              <Button
                disabled={applying || next.karma > left}
                onClick={() => void apply({ Transhumanized: { new_grade: next.grade, karma_cost: next.karma } })}
              >
                {t("Train for grade {grade} ({karma} karma)", { grade: next.grade, karma: next.karma })}
              </Button>
            )}
            <Text>{t("Takes a week. Each grade makes room for another point of Essence, which the next augmentations fill first.")}</Text>
          </div>
        </Block>
      )}
      {talent && (
        <Block title={t("Late awakening")}>
          <div className="flex flex-wrap items-center gap-3">
            <select aria-label={t("Talent")} value={chosen} onChange={(e) => setChosen(Number(e.target.value))} className={FIELD}>
              {awakenings.map((a, at) => <option key={a.talent} value={at}>{traditionLabel(a.talent)}</option>)}
            </select>
            <Button
              disabled={applying || talent.karma > left}
              onClick={() => void apply({ Awakened: { talent: talent.talent, karma_cost: talent.karma } })}
            >
              {t("Awaken ({karma} karma)", { karma: talent.karma })}
            </Button>
            <Text>{t("Magic or Resonance starts at 0 and is raised with karma, up to the Essence that is left.")}</Text>
          </div>
        </Block>
      )}
    </div>
  );
}
