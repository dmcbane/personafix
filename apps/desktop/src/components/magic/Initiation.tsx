import { useState } from "react";
import type { GradeStep } from "../../store/types";
import ChoiceField, { undecided } from "../ChoiceField";
import { isGranted, SCHOOLING, useMagicOwner } from "./owner";
import { Block, Button, canPay, Check, FIELD, Finder, Line, Problem, Remove, useNames } from "./parts";
import { useOffer } from "./Tradition";

const LESSONS: Record<string, { label: string; karma: number }> = {
  "metamagic/metamagics": { label: "Metamagics", karma: 15 },
  "metamagic/arts": { label: "Arts", karma: 15 },
  "powers/enhancements": { label: "Enhancements", karma: 2 },
};
const ENHANCEMENT = "powers/enhancements";
const PLAIN: GradeStep = { group: false, ordeal: false, schooling: false };

export default function Initiation() {
  const { character, magic, karma, nuyen, busy, addItem, removeItem, initiate, undoGrade } = useMagicOwner();
  const [step, setStep] = useState(PLAIN);
  const [kind, setKind] = useState("metamagic/metamagics");
  const [name, setName] = useState("");
  const [choice, setChoice] = useState("");
  const sr5 = character.edition === "SR5";
  const { options, error } = useNames(character.edition, kind);
  const offer = useOffer(kind, name);
  const grade = character.purchases.initiations?.length ?? 0;
  const learned = character.items.filter((i) => i.kind in LESSONS);
  // One metamagic or art comes free with each grade.
  const used = learned.filter((i) => i.kind !== ENHANCEMENT && !isGranted(i.id)).length;

  const discounts = [step.group, step.ordeal, sr5 && step.schooling].filter(Boolean).length;
  const price = magic.next_grade[discounts] ?? 0;
  const ready = !!offer.answer && !undecided(offer.answer.pick, choice);
  const lesson = offer.answer && ready ? { ...offer.answer.item, choice } : null;
  const extra = (grades: number) => (kind !== ENHANCEMENT && used < grades ? 0 : LESSONS[kind].karma);

  const done = () => {
    setName("");
    setChoice("");
    setStep(PLAIN);
  };
  const takeGrade = () => {
    initiate(step, lesson && { ...lesson, rating: grade + 1 }, price + (lesson ? extra(grade + 1) : 0));
    done();
  };
  const learn = () => {
    if (!lesson) return;
    addItem({ ...lesson, rating: grade }, extra(grade));
    done();
  };
  const total = price + (lesson ? extra(grade + 1) : 0);
  return (
    <Block title="Initiation" note={`Grade ${grade}`}>
      <div className="flex flex-wrap items-center gap-4 mb-3">
        <Check checked={step.group} onChange={(group) => setStep({ ...step, group })}>With a group</Check>
        <Check checked={step.ordeal} onChange={(ordeal) => setStep({ ...step, ordeal })}>Ordeal</Check>
        {sr5 && (
          <Check
            checked={step.schooling}
            disabled={!canPay(nuyen, SCHOOLING)}
            onChange={(schooling) => setStep({ ...step, schooling })}
          >
            Schooling ({SCHOOLING.toLocaleString()}¥)
          </Check>
        )}
      </div>
      <Finder what="lessons" options={options} value={name} onChange={(n) => { setName(n); setChoice(""); }}>
        {sr5 && (
          <select aria-label="Kind of lesson" value={kind} onChange={(e) => { setKind(e.target.value); setName(""); }} className={FIELD}>
            {Object.entries(LESSONS).map(([k, l]) => <option key={k} value={k}>{l.label}</option>)}
          </select>
        )}
      </Finder>
      {offer.answer?.pick && (
        <div className="mb-3 text-xs font-mono text-cyber-text-dim">
          <ChoiceField pick={offer.answer.pick} value={choice} onChange={setChoice} />
        </div>
      )}
      <Problem text={error || offer.error} />
      <div className="flex flex-wrap items-center gap-3 mb-3">
        <Button onClick={takeGrade} disabled={busy || (!!name && !ready) || !canPay(karma, total)}>
          Initiate to grade {grade + 1}{lesson ? ` and learn ${lesson.name}` : ""} ({total} karma)
        </Button>
        {lesson && grade > 0 && (
          <Button onClick={learn} disabled={busy || !canPay(karma, extra(grade))}>
            Only learn {lesson.name} ({extra(grade)} karma)
          </Button>
        )}
        {undoGrade && grade > 0 && <Button onClick={undoGrade}>Undo grade {grade}</Button>}
      </div>
      {used < grade && <p className="text-xs text-cyber-yellow mb-2">{grade - used} free to learn from your grades.</p>}
      {learned.map((i) => (
        <Line key={i.id} name={i.name} details={[i.choice, i.rating > 0 ? `grade ${i.rating}` : "", isGranted(i.id) ? "comes with something else" : ""].filter(Boolean).join(" · ")}>
          {undoGrade && !isGranted(i.id) && <Remove name={i.name} disabled={busy} onClick={() => removeItem(i)} />}
        </Line>
      ))}
    </Block>
  );
}
