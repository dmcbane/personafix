import { useState } from "react";
import { useGameDataStore } from "../../store/gameDataStore";
import { hasRule } from "../../store/houseRules";
import type { DraftComplexForm, FormDice } from "../../store/types";
import ChoiceField, { type Pick } from "../ChoiceField";
import { FORM, useBlocked, useMagicOwner } from "../magic/owner";
import { Block, Button, canPay, Check, FIELD, Finder, forKarma, Line, Problem, Remove, Stepper, useAnswer, Value } from "../magic/parts";
import FormOptions from "./FormOptions";
import { formDetails, formLabel, formNumbers } from "./text";
import { codes, name as named, sorted, t } from "../../lang";

export const FormNumbers = ({ dice }: { dice?: FormDice }) => formNumbers(dice).map((n) => <Value key={n}>{n}</Value>);

const ofKind = (category: string) => named("programs/categories", category);

export default function Forms() {
  const { character, resonance, karma, busy, setForm, removeForm } = useMagicOwner();
  const known = useGameDataStore((s) => s.complexForms);
  const [category, setCategory] = useState("");
  const [name, setName] = useState("");
  const [choice, setChoice] = useState("");
  const [free, setFree] = useState(false);
  const { edition, complex_forms: mine } = character;
  const found = useAnswer<{ learned: DraftComplexForm; pick: Pick | null }>("new_complex_form", name ? { edition, name } : null);
  const blocked = useBlocked(FORM[edition === "SR4" ? 1 : 0]);
  const offered = known.filter((f) => f.category !== "Autosoft" || hasRule(character.build, "autosoft_forms"));
  const categories = [...new Set(offered.map((f) => f.category))].filter(Boolean);
  const options = offered
    .filter((f) => !category || f.category === category)
    .map((f) => ({
      name: f.name,
      shown: named(FORM, f.name),
      details: f.category ? ofKind(f.category) : [codes("range", f.target), codes("duration", f.duration), codes("formula", f.fading)].join(", "),
      blocked: blocked.why(f.name),
    }));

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
    <Block title={t("Complex Forms")} note={t("{n} of {most} known", { n: mine.length, most: resonance.form_limit })}>
      <Finder what={t("complex forms")} kinds={FORM} options={options} value={name} onChange={(n) => { setName(n); setChoice(""); }}>
        {categories.length > 0 && (
          <select aria-label={t("Kind of complex form")} value={category} onChange={(e) => { setCategory(e.target.value); setName(""); }} className={FIELD}>
            <option value="">{t("All kinds")}</option>
            {sorted(categories, ofKind).map((c) => <option key={c} value={c}>{ofKind(c)}</option>)}
          </select>
        )}
        <Button
          label={t("Learn complex form")}
          onClick={add}
          disabled={busy || !found.answer || !!blocked.why(name) || (!!pick && !choice.trim()) || twice || !canPay(karma, cost)}
        >
          {t("Learn")}{forKarma(karma, cost)}
        </Button>
      </Finder>
      {form && (
        <div className="flex flex-wrap items-center gap-4 mb-3 text-xs font-mono text-cyber-text-dim">
          {pick && <ChoiceField pick={pick} value={choice} onChange={setChoice} />}
          {submerged && <Check checked={free} onChange={setFree}>{t("In place of an echo")}</Check>}
          {twice && <span className="text-cyber-yellow">{t("Known already.")}</span>}
        </div>
      )}
      <Problem text={found.error || blocked.error} />
      {mine.map((f) => {
        const dice = resonance.forms.find((d) => d.id === f.id);
        const highest = dice?.highest ?? f.rating;
        return (
          <Line key={f.id} about={{ kinds: FORM, name: f.name, source: f.source }} name={formLabel(f)} details={[formDetails(f), f.free && t("free with a grade")].filter(Boolean).join(" · ")}>
            <FormNumbers dice={dice} />
            {f.rating > 0 && removeForm && (
              <Stepper name={named(FORM, f.name)} value={f.rating} min={1} max={highest} disabled={busy} onChange={(rating) => setForm({ ...f, rating }, 0)} />
            )}
            {f.rating > 0 && !removeForm && dice && f.rating < highest && (
              <Button
                label={t("Raise {name}", { name: named(FORM, f.name) })}
                disabled={busy || !canPay(karma, dice.next_karma)}
                onClick={() => setForm({ ...f, rating: f.rating + 1 }, dice.next_karma)}
              >
                {t("To {n}", { n: f.rating + 1 })} ({t("{n} karma", { n: dice.next_karma })})
              </Button>
            )}
            {removeForm && <Remove name={named(FORM, f.name)} disabled={busy} onClick={() => removeForm(f.id)} />}
            {f.rating > 0 && dice && <FormOptions form={f} dice={dice} />}
          </Line>
        );
      })}
    </Block>
  );
}
