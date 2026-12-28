import { useState } from "react";
import { useGameDataStore } from "../../store/gameDataStore";
import { hasRule } from "../../store/houseRules";
import type { Casting, DraftSpell } from "../../store/types";
import ChoiceField, { undecided, type Pick } from "../ChoiceField";
import { isGranted, useBlocked, useMagicOwner } from "./owner";
import { Block, Button, canPay, Check, FIELD, Finder, forKarma, Line, Problem, Remove, useAnswer, Value } from "./parts";
import { anything, codes, name as named, sorted, t } from "../../lang";

const shown = (spell: string) => named("spells/spells", spell);
const ofKind = (category: string) => named("spells/categories", category);

/** What sort of thing a spell is, beyond its name. */
export function spellDetails(s: DraftSpell): string {
  const kinds = [s.category && ofKind(s.category), s.alchemical && t("preparation"), s.limited && t("limited"), s.extended && t("extended")];
  return [...kinds, s.choice && anything(s.choice)].filter(Boolean).join(" · ");
}

export function CastingNumbers({ casting }: { casting?: Casting }) {
  if (!casting) return null;
  const { pool, drain, damage_bonus: damage } = casting;
  const skill = named("skills/skills", casting.skill);
  return (
    <>
      <Value>{pool === null ? t("needs {skill}", { skill }) : `${skill} ${pool}`}</Value>
      {damage !== 0 && <Value>{t("damage {n}", { n: damage > 0 ? `+${damage}` : damage })}</Value>}
      <Value>{t("drain {drain}", { drain: codes("formula", drain) })}</Value>
    </>
  );
}

export default function Spells() {
  const { character, magic, karma, busy, addSpell, removeSpell } = useMagicOwner();
  const known = useGameDataStore((s) => s.spells);
  const [category, setCategory] = useState("");
  const [name, setName] = useState("");
  const [choice, setChoice] = useState("");
  const [how, setHow] = useState({ limited: false, extended: false, alchemical: false });
  const { edition } = character;
  const found = useAnswer<{ learned: DraftSpell; pick: Pick | null }>("new_spell", name ? { edition, name } : null);
  // null: every one of them.
  const allowed = useAnswer<string[] | null>("list_spells_allowed", { draft: character });
  const blocked = useBlocked("spells/spells");
  const extendAny = edition === "SR4" && hasRule(character.build, "extend_any_detection");
  // Those are the others, extended.
  const spells = extendAny ? known.filter((s) => !s.name.includes(", Extended")) : known;
  const learnable = spells.filter((s) => !allowed.answer || allowed.answer.includes(s.name));
  const categories = [...new Set(learnable.map((s) => s.category))];
  const options = learnable
    .filter((s) => !category || s.category === category)
    .map((s) => ({ name: s.name, shown: shown(s.name), details: `${ofKind(s.category)}, ${codes("formula", s.drain)}`, blocked: blocked.why(s.name) }));

  const spell = found.answer?.learned;
  const cast = !!spell && !["Rituals", "Enchantments", "Geomancy Ritual"].includes(spell.category);
  const extendable = (extendAny && spell?.category === "Detection") || edition === "SR5" && !!spell?.data && String(spell.data.descriptor ?? "").includes("Area");
  const [plain, ritual, preparation] = magic.new_spell;
  const cost = cast && how.alchemical ? preparation : spell?.category === "Rituals" ? ritual : plain;
  const made: DraftSpell | null = spell
    ? {
        ...spell,
        choice,
        limited: cast && how.limited,
        extended: extendable && how.extended,
        alchemical: cast && edition === "SR5" && how.alchemical,
      }
    : null;
  const twice = character.spells.some((s) => s.name === name && s.choice === choice && !!s.alchemical === !!made?.alchemical);

  const add = () => {
    if (!made) return;
    addSpell(made, cost);
    setName("");
    setChoice("");
    setHow({ limited: false, extended: false, alchemical: false });
  };
  return (
    <Block title={t("Spells")} note={t("{n} known", { n: character.spells.length })}>
      <Finder what={t("spells")} kinds="spells/spells" options={options} value={name} onChange={(n) => { setName(n); setChoice(""); }}>
        <select aria-label={t("Kind of spell")} value={category} onChange={(e) => { setCategory(e.target.value); setName(""); }} className={FIELD}>
          <option value="">{t("All kinds")}</option>
          {sorted(categories, ofKind).map((c) => <option key={c} value={c}>{ofKind(c)}</option>)}
        </select>
        <Button
          label={t("Learn spell")}
          onClick={add}
          disabled={busy || !found.answer || !!blocked.why(name) || undecided(found.answer.pick, choice) || twice || !canPay(karma, cost)}
        >
          {t("Learn")}{forKarma(karma, cost)}
        </Button>
      </Finder>
      {spell && (
        <div className="flex flex-wrap items-center gap-4 mb-3 text-xs font-mono text-cyber-text-dim">
          {found.answer?.pick && <ChoiceField pick={found.answer.pick} value={choice} onChange={setChoice} />}
          {cast && <Check checked={how.limited} onChange={(limited) => setHow({ ...how, limited })}>{t("Limited, with a fetish")}</Check>}
          {extendable && <Check checked={how.extended} onChange={(extended) => setHow({ ...how, extended })}>{t("Extended area")}</Check>}
          {cast && edition === "SR5" && (
            <Check checked={how.alchemical} onChange={(alchemical) => setHow({ ...how, alchemical })}>{t("As a preparation")}</Check>
          )}
          {twice && <span className="text-cyber-yellow">{t("Known already.")}</span>}
        </div>
      )}
      <Problem text={found.error || allowed.error || blocked.error} />
      {character.spells.map((s) => (
        <Line key={s.id} about={{ kinds: "spells/spells", name: s.name, source: s.source }} name={shown(s.name)} details={spellDetails(s)}>
          <CastingNumbers casting={magic.spells.find((c) => c.id === s.id)} />
          {removeSpell && !isGranted(s.id) && <Remove name={shown(s.name)} disabled={busy} onClick={() => removeSpell(s.id)} />}
        </Line>
      ))}
    </Block>
  );
}
