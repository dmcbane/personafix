import { useState } from "react";
import type { DraftSpell } from "../../store/types";
import ChoiceField, { undecided, type Pick } from "../ChoiceField";
import { useMagicOwner } from "./owner";
import { Button, Finder, Problem, useAnswer } from "./parts";
import { useOffer } from "./Tradition";
import { name as named, t } from "../../lang";

const SPELL = "spells/spells";

/** SR5: whoever enters an art learns one of its lessons along with it (Street Grimoire p. 139). */
export default function ArtLesson({ art, grade }: { art: string; grade: number }) {
  const { character, karma, busy, addItem, addSpell } = useMagicOwner();
  const [name, setName] = useState("");
  const [choice, setChoice] = useState("");
  const found = useAnswer<{ kind: string; name: string }[]>("art_lessons", { draft: character, art, career: karma !== null });
  const kind = found.answer?.find((l) => l.name === name)?.kind ?? "";
  const spell = useAnswer<{ learned: DraftSpell; pick: Pick | null }>("new_spell", kind === SPELL ? { edition: character.edition, name } : null);
  const offer = useOffer(kind, kind && kind !== SPELL ? name : "");
  const pick = kind === SPELL ? spell.answer?.pick : offer.answer?.pick;
  const ready = !!(kind === SPELL ? spell.answer : offer.answer) && !undecided(pick ?? null, choice);
  const learn = () => {
    if (kind === SPELL && spell.answer) addSpell({ ...spell.answer.learned, choice, free: true }, 0);
    else if (offer.answer) addItem({ ...offer.answer.item, choice, rating: grade, included: true }, 0);
    setName("");
    setChoice("");
  };
  const shown = (l: { kind: string; name: string }) => named(l.kind, l.name);
  const called = named("metamagic/arts", art);
  if (found.answer?.length === 0) {
    return <p className="text-xs text-cyber-yellow mb-3">{t("{art} brings a lesson along, but none of its lessons can be learned now.", { art: called })}</p>;
  }
  return (
    <div className="mb-3 border border-cyber-yellow/40 rounded p-3" data-testid="art-lesson">
      <p className="text-xs text-cyber-yellow mb-2">{t("{art} brings one of its metamagics, rituals or enchantments along (Street Grimoire p. 139).", { art: called })}</p>
      <Finder
        what={t("lessons of {art}", { art: called })}
        kinds={kind || SPELL}
        options={(found.answer ?? []).map((l) => ({ name: l.name, shown: shown(l), details: l.kind === SPELL ? "" : t("metamagic") }))}
        value={name}
        onChange={(n) => { setName(n); setChoice(""); }}
      >
        <Button onClick={learn} disabled={busy || !ready}>{t("Learn it with the art")}</Button>
      </Finder>
      {pick && <div className="text-xs font-mono text-cyber-text-dim"><ChoiceField pick={pick} value={choice} onChange={setChoice} /></div>}
      <Problem text={found.error || spell.error || offer.error} />
    </div>
  );
}
