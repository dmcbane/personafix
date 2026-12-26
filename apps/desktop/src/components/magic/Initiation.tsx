import { useState } from "react";
import { hasRule } from "../../store/houseRules";
import type { GradeStep } from "../../store/types";
import ChoiceField, { undecided } from "../ChoiceField";
import { ECHO, isGranted, SCHOOLING, useMagicOwner } from "./owner";
import { Block, Button, canPay, Check, FIELD, Finder, Line, Problem, Remove, useNames } from "./parts";
import { useOffer } from "./Tradition";

type Lessons = Record<string, string>;
const LESSONS: Lessons = {
  "metamagic/metamagics": "Metamagics",
  "metamagic/arts": "Arts",
  "powers/enhancements": "Enhancements",
};
const ECHOES: Lessons = { [ECHO]: "Echoes" };
const ENHANCEMENT = "powers/enhancements";
const PLAIN: GradeStep = { group: false, ordeal: false, schooling: false };

/** Grades of initiation, or of a technomancer's submersion. */
export default function Initiation({ submersion = false }: { submersion?: boolean }) {
  const lessons = submersion ? ECHOES : LESSONS;
  const { character, magic, resonance, karma, nuyen, busy, addItem, removeItem, setGroupMember, initiate, undoGrade } = useMagicOwner();
  const [step, setStep] = useState(PLAIN);
  const [kind, setKind] = useState(Object.keys(lessons)[0]);
  const [name, setName] = useState("");
  const [choice, setChoice] = useState("");
  const sr5 = character.edition === "SR5";
  const schools = sr5 && (!submersion || hasRule(character.build, "technomancer_schooling"));
  // A draft has no karma of its own to pay with.
  const waits = sr5 && karma === null && !hasRule(character.build, "initiation_at_creation");
  const { options: all, error } = useNames(character.edition, kind);
  // Some traditions say what is learned at which grade.
  const taught = (at: number) => (kind === "metamagic/metamagics" ? magic.metamagics : []).filter(([g]) => g === at).map(([, n]) => n);
  const teaches = (at: number, lesson: string) => taught(at).length === 0 || taught(at).includes(lesson);
  const offer = useOffer(kind, name);
  const grade = (submersion ? character.purchases.submersions : character.purchases.initiations)?.length ?? 0;
  const options = all.filter((o) => teaches(grade + 1, o.name) || (grade > 0 && teaches(grade, o.name)));
  const learned = character.items.filter((i) => i.kind in lessons);
  // One metamagic, art, echo or complex form comes free with each grade.
  const forms = character.complex_forms.filter((f) => f.free).length;
  const used = learned.filter((i) => i.kind !== ENHANCEMENT && !isGranted(i.id)).length + forms;

  const discounts = [step.group, step.ordeal, schools && step.schooling].filter(Boolean).length;
  const price = submersion ? resonance.next_grade[Number(step.group) + 2 * Number(step.ordeal) + 4 * Number(schools && step.schooling)] : magic.next_grade[discounts] ?? 0;
  const strength = (submersion ? character.attributes.resonance : character.attributes.magic) ?? 0;
  const tooHigh = grade + 1 > strength;
  const ready = !!offer.answer && !undecided(offer.answer.pick, choice);
  const lesson = offer.answer && ready ? { ...offer.answer.item, choice } : null;
  const { prices } = magic;
  const extra = (grades: number) => (kind === ENHANCEMENT ? prices.enhancement : used < grades ? 0 : prices.lesson);
  const member = !!character.purchases.group_member;
  const membership = member ? prices.leave_group : prices.join_group;

  const done = () => {
    setName("");
    setChoice("");
    setStep(PLAIN);
  };
  const takeGrade = () => {
    initiate(step, lesson && { ...lesson, rating: grade + 1 }, price, lesson ? extra(grade + 1) : 0);
    done();
  };
  const learn = () => {
    if (!lesson) return;
    addItem({ ...lesson, rating: grade }, extra(grade));
    done();
  };
  const total = price + (lesson ? extra(grade + 1) : 0);
  return (
    <Block title={submersion ? "Submersion" : "Initiation"} note={`Grade ${grade}`}>
      <div className="flex flex-wrap items-center gap-4 mb-3">
        <Check checked={step.group} onChange={(group) => setStep({ ...step, group })}>With a group</Check>
        <Check checked={step.ordeal} onChange={(ordeal) => setStep({ ...step, ordeal })}>{submersion ? "Task" : "Ordeal"}</Check>
        {schools && (
          <Check
            checked={step.schooling}
            disabled={!canPay(nuyen, SCHOOLING)}
            onChange={(schooling) => setStep({ ...step, schooling })}
          >
            Schooling ({SCHOOLING.toLocaleString()}¥)
          </Check>
        )}
      </div>
      <Finder what={submersion ? "echoes" : "lessons"} options={options} value={name} onChange={(n) => { setName(n); setChoice(""); }}>
        {!submersion && sr5 && (
          <select aria-label="Kind of lesson" value={kind} onChange={(e) => { setKind(e.target.value); setName(""); }} className={FIELD}>
            {Object.entries(lessons).map(([k, l]) => <option key={k} value={k}>{l}</option>)}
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
        <Button onClick={takeGrade} disabled={busy || waits || tooHigh || (!!name && !teaches(grade + 1, name)) || (!!name && !ready) || !canPay(karma, total)}>
          {submersion ? "Submerge" : "Initiate"} to grade {grade + 1}{lesson ? ` and learn ${lesson.name}` : ""} ({total} karma)
        </Button>
        {lesson && grade > 0 && (
          <Button onClick={learn} disabled={busy || !teaches(grade, name) || !canPay(karma, extra(grade))}>
            Only learn {lesson.name} ({extra(grade)} karma)
          </Button>
        )}
        {undoGrade && grade > 0 && <Button onClick={undoGrade}>Undo grade {grade}</Button>}
        {/* In creation it is just crossed out again. */}
        <Button onClick={() => setGroupMember(!member, membership)} disabled={busy || !canPay(karma, membership)}>
          {member ? "Leave" : "Join"} a {submersion ? "network" : "magical group"}{undoGrade && member ? "" : ` (${membership} karma)`}
        </Button>
      </div>
      {waits && <p className="text-xs text-cyber-text-dim mb-2">Grades wait until play. House rules can allow them before.</p>}
      {member && <p className="text-xs text-cyber-text-dim mb-2">Belongs to a {submersion ? "network" : "magical group"}.</p>}
      {taught(grade + 1).length > 0 && (
        <p className="text-xs text-cyber-text-dim mb-2">The tradition teaches {taught(grade + 1).join(" or ")} at grade {grade + 1}.</p>
      )}
      {tooHigh && (
        <p className="text-xs text-cyber-yellow mb-2">
          Grade {grade + 1} needs {submersion ? "RES" : "MAG"} of at least {grade + 1}.
        </p>
      )}
      {used < grade && <p className="text-xs text-cyber-yellow mb-2">{grade - used} free to learn from your grades.</p>}
      {learned.map((i) => (
        <Line key={i.id} name={i.name} details={[i.choice, i.rating > 0 ? `grade ${i.rating}` : "", isGranted(i.id) ? "comes with something else" : ""].filter(Boolean).join(" · ")}>
          {undoGrade && !isGranted(i.id) && <Remove name={i.name} disabled={busy} onClick={() => removeItem(i)} />}
        </Line>
      ))}
    </Block>
  );
}
