import { useState } from "react";
import { useGameDataStore } from "../../store/gameDataStore";
import { hasRule } from "../../store/houseRules";
import type { DraftComplexForm, FormDice } from "../../store/types";
import ChoiceField, { type Pick } from "../ChoiceField";
import { useMagicOwner } from "../magic/owner";
import { Block, Button, canPay, Check, FIELD, Finder, forKarma, Line, Problem, Remove, Stepper, useAnswer, Value } from "../magic/parts";
import FormOptions from "./FormOptions";
import { formDetails, formLabel, formNumbers } from "./text";

export const FormNumbers = ({ dice }: { dice?: FormDice }) => formNumbers(dice).map((n) => <Value key={n}>{n}</Value>);

export default function Forms() {
  const { character, resonance, karma, busy, setForm, removeForm } = useMagicOwner();
  const known = useGameDataStore((s) => s.complexForms);
  const [category, setCategory] = useState("");
  const [name, setName] = useState("");
  const [choice, setChoice] = useState("");
  const [free, setFree] = useState(false);
  const { edition, complex_forms: mine } = character;
  const found = useAnswer<{ learned: DraftComplexForm; pick: Pick | null }>("new_complex_form", name ? { edition, name } : null);
  const offered = known.filter((f) => f.category !== "Autosoft" || hasRule(character.build, "autosoft_forms"));
  const categories = [...new Set(offered.map((f) => f.category))].filter(Boolean);
  const options = offered
    .filter((f) => !category || f.category === category)
    .map((f) => ({ name: f.name, details: f.category || [f.target, f.duration, f.fading].join(", ") }));

  const form = found.answer?.learned;
  const usual = (form?.category === "Skillsofts" ? resonance.new_skillsoft : undefined) ?? resonance.new_form;
  const cost = free ? 0 : usual;
  const twice = mine.some((f) => f.name === name && (f.choice ?? "") === choice);
  // SR5: a grade of submersion can teach one in place of an echo.
  const submerged = edition === "SR5" && resonance.free_lessons > 0;
  const pick = found.answer?.pick;

  const add = () => {
    if (!form) return;
    setForm({ ...form, choice, free }, cost);
    setName("");
    setChoice("");
    setFree(false);
  };
  return (
    <Block title="Complex Forms" note={`${mine.length} of ${resonance.form_limit} known`}>
      <Finder what="complex forms" options={options} value={name} onChange={(n) => { setName(n); setChoice(""); }}>
        {categories.length > 0 && (
          <select aria-label="Kind of complex form" value={category} onChange={(e) => { setCategory(e.target.value); setName(""); }} className={FIELD}>
            <option value="">All kinds</option>
            {categories.map((c) => <option key={c}>{c}</option>)}
          </select>
        )}
        <Button
          label="Learn complex form"
          onClick={add}
          disabled={busy || !found.answer || (!!pick && !choice.trim()) || twice || !canPay(karma, cost)}
        >
          Learn{forKarma(karma, cost)}
        </Button>
      </Finder>
      {form && (
        <div className="flex flex-wrap items-center gap-4 mb-3 text-xs font-mono text-cyber-text-dim">
          {pick && <ChoiceField pick={pick} value={choice} onChange={setChoice} />}
          {submerged && <Check checked={free} onChange={setFree}>In place of an echo</Check>}
          {twice && <span className="text-cyber-yellow">Known already.</span>}
        </div>
      )}
      <Problem text={found.error} />
      {mine.map((f) => {
        const dice = resonance.forms.find((d) => d.id === f.id);
        const highest = dice?.highest ?? f.rating;
        return (
          <Line key={f.id} name={formLabel(f)} details={[formDetails(f), f.free && "free with a grade"].filter(Boolean).join(" · ")}>
            <FormNumbers dice={dice} />
            {f.rating > 0 && removeForm && (
              <Stepper name={f.name} value={f.rating} min={1} max={highest} disabled={busy} onChange={(rating) => setForm({ ...f, rating }, 0)} />
            )}
            {f.rating > 0 && !removeForm && dice && f.rating < highest && (
              <Button
                label={`Raise ${f.name}`}
                disabled={busy || !canPay(karma, dice.next_karma)}
                onClick={() => setForm({ ...f, rating: f.rating + 1 }, dice.next_karma)}
              >
                To {f.rating + 1} ({dice.next_karma} karma)
              </Button>
            )}
            {removeForm && <Remove name={f.name} disabled={busy} onClick={() => removeForm(f.id)} />}
            {f.rating > 0 && dice && <FormOptions form={f} dice={dice} />}
          </Line>
        );
      })}
    </Block>
  );
}
