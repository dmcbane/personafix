import { About } from "../BookText";
import { useCharacterStore } from "../../store/characterStore";
import { cameWith, qualityShown } from "../../store/helpers";
import { infectionBlocked, atTable, rulesOf, talentBefore, withoutQuality, withQuality } from "../../store/sr6Qualities";
import Unapplied from "../Unapplied";
import QualityPicker from "./QualityPicker";
import { change, RemoveButton, row, Title } from "./ui";
import { anything, name, t } from "../../lang";

export default function QualityPanel() {
  const draft = useCharacterStore((s) => s.draft);
  const unapplied = useCharacterStore((s) => s.unapplied);
  if (!draft) return null;
  const has = (id: string) => draft.qualities.some((q) => q.id === id);
  return (
    <div>
      <Title>{t("Qualities")}</Title>
      <QualityPicker
        price={(q) => q.cost}
        blocked={(q) => (has(q.id) ? t("The character has it already.") : infectionBlocked(draft, q))}
        onAdd={(q) => change((d) => withQuality(d, q))}
        metatype={draft.metatype}
        talent={talentBefore(draft)}
        contacts={draft.contacts.map((c) => c.name.trim()).filter(Boolean)}
        offered={(q) => !rulesOf(q).infectedPower && atTable(q, draft.build)}
      />
      <div className="space-y-1">
        {draft.qualities.map((q) => (
          <div key={q.id} className={row}>
            <span className="flex-1 text-cyber-text">
              {qualityShown(q)}<About of={{ kinds: "qualities/qualities", name: q.name, source: q.source }} /> {q.option && <span className="text-xs text-cyber-text-dim">{anything(q.option)}</span>}
            </span>
            <span className="text-xs font-mono text-cyber-text-dim">
              {q.free ? cameWith(q) : t("{cost} karma", { cost: q.cost })}
            </span>
            {!q.free && (
              <RemoveButton
                name={name("qualities/qualities", q.name)}
                onClick={() => change((d) => withoutQuality(d, q))}
              />
            )}
          </div>
        ))}
      </div>
      <Unapplied unapplied={unapplied} />
    </div>
  );
}
