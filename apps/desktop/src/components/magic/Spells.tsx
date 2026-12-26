import { useState } from "react";
import { useGameDataStore } from "../../store/gameDataStore";
import { hasRule } from "../../store/houseRules";
import type { Casting, DraftSpell } from "../../store/types";
import ChoiceField, { undecided, type Pick } from "../ChoiceField";
import { isGranted, useMagicOwner } from "./owner";
import { Block, Button, canPay, Check, FIELD, Finder, forKarma, Line, Problem, Remove, useAnswer, Value } from "./parts";

/** What sort of thing a spell is, beyond its name. */
export function spellDetails(s: DraftSpell): string {
  const kinds = [s.category, s.alchemical && "preparation", s.limited && "limited", s.extended && "extended"];
  return [...kinds, s.choice].filter(Boolean).join(" · ");
}

export function CastingNumbers({ casting }: { casting?: Casting }) {
  if (!casting) return null;
  const { pool, skill, drain, damage_bonus: damage } = casting;
  return (
    <>
      <Value>{pool === null ? `needs ${skill}` : `${skill} ${pool}`}</Value>
      {damage !== 0 && <Value>damage {damage > 0 ? `+${damage}` : damage}</Value>}
      <Value>drain {drain}</Value>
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
  const extendAny = edition === "SR4" && hasRule(character.build, "extend_any_detection");
  // Those are the others, extended.
  const spells = extendAny ? known.filter((s) => !s.name.includes(", Extended")) : known;
  const learnable = spells.filter((s) => !allowed.answer || allowed.answer.includes(s.name));
  const categories = [...new Set(learnable.map((s) => s.category))];
  const options = learnable
    .filter((s) => !category || s.category === category)
    .map((s) => ({ name: s.name, details: `${s.category}, ${s.drain}` }));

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
    <Block title="Spells" note={`${character.spells.length} known`}>
      <Finder what="spells" options={options} value={name} onChange={(n) => { setName(n); setChoice(""); }}>
        <select aria-label="Kind of spell" value={category} onChange={(e) => { setCategory(e.target.value); setName(""); }} className={FIELD}>
          <option value="">All kinds</option>
          {categories.map((c) => <option key={c}>{c}</option>)}
        </select>
        <Button
          label="Learn spell"
          onClick={add}
          disabled={busy || !found.answer || undecided(found.answer.pick, choice) || twice || !canPay(karma, cost)}
        >
          Learn{forKarma(karma, cost)}
        </Button>
      </Finder>
      {spell && (
        <div className="flex flex-wrap items-center gap-4 mb-3 text-xs font-mono text-cyber-text-dim">
          {found.answer?.pick && <ChoiceField pick={found.answer.pick} value={choice} onChange={setChoice} />}
          {cast && <Check checked={how.limited} onChange={(limited) => setHow({ ...how, limited })}>Limited, with a fetish</Check>}
          {extendable && <Check checked={how.extended} onChange={(extended) => setHow({ ...how, extended })}>Extended area</Check>}
          {cast && edition === "SR5" && (
            <Check checked={how.alchemical} onChange={(alchemical) => setHow({ ...how, alchemical })}>As a preparation</Check>
          )}
          {twice && <span className="text-cyber-yellow">Known already.</span>}
        </div>
      )}
      <Problem text={found.error || allowed.error} />
      {character.spells.map((s) => (
        <Line key={s.id} name={s.name} details={spellDetails(s)}>
          <CastingNumbers casting={magic.spells.find((c) => c.id === s.id)} />
          {removeSpell && !isGranted(s.id) && <Remove name={s.name} disabled={busy} onClick={() => removeSpell(s.id)} />}
        </Line>
      ))}
    </Block>
  );
}
