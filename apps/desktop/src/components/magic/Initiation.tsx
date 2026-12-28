import { useState } from "react";
import { hasRule } from "../../store/houseRules";
import type { GradeStep } from "../../store/types";
import ChoiceField, { undecided } from "../ChoiceField";
import { ECHO, isGranted, SCHOOLING, useBlocked, useMagicOwner } from "./owner";
import { Block, Button, canPay, Check, FIELD, Finder, Line, Problem, Remove, useNames } from "./parts";
import ArtLesson from "./ArtLesson";
import { useOffer } from "./Tradition";
import { anything, k, name as named, num, t } from "../../lang";

type Lessons = Record<string, string>;
const LESSONS: Lessons = {
  "metamagic/metamagics": k("Metamagics"),
  "metamagic/arts": k("Arts"),
  "powers/enhancements": k("Enhancements"),
};
const ECHOES: Lessons = { [ECHO]: k("Echoes") };
/** For initiation and submersion, each without a lesson and with one. */
const TAKE = [
  [k("Initiate to grade {grade} ({total} karma)"), k("Initiate to grade {grade} and learn {name} ({total} karma)")],
  [k("Submerge to grade {grade} ({total} karma)"), k("Submerge to grade {grade} and learn {name} ({total} karma)")],
];
const MEMBER = [
  { join: k("Join a magical group"), leave: k("Leave a magical group"), is: k("Belongs to a magical group.") },
  { join: k("Join a network"), leave: k("Leave a network"), is: k("Belongs to a network.") },
];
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
  // As at the next grade, since that can teach it.
  const next = submersion ? "submersions" : "initiations";
  const blocked = useBlocked(kind, { ...character, purchases: { ...character.purchases, [next]: [...(character.purchases[next] ?? []), step] } });
  const options = all.map((o) => ({ ...o, blocked: blocked.why(o.name) })).filter((o) => teaches(grade + 1, o.name) || (grade > 0 && teaches(grade, o.name)));
  const learned = character.items.filter((i) => i.kind in lessons);
  // One metamagic, art, echo or complex form comes free with each grade.
  const forms = character.complex_forms.filter((f) => f.free).length;
  const used = learned.filter((i) => i.kind !== ENHANCEMENT && !isGranted(i.id) && !i.included).length + forms;

  const discounts = [step.group, step.ordeal, schools && step.schooling].filter(Boolean).length;
  const price = submersion ? resonance.next_grade[Number(step.group) + 2 * Number(step.ordeal) + 4 * Number(schools && step.schooling)] : magic.next_grade[discounts] ?? 0;
  const strength = (submersion ? character.attributes.resonance : character.attributes.magic) ?? 0;
  const tooHigh = grade + 1 > strength;
  const ready = !!offer.answer && !blocked.why(name) && !undecided(offer.answer.pick, choice);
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
  const lessonName = lesson && named(kind, lesson.name);
  const total = price + (lesson ? extra(grade + 1) : 0);
  return (
    <Block title={submersion ? t("Submersion") : t("Initiation")} note={t("Grade {grade}", { grade })}>
      <div className="flex flex-wrap items-center gap-4 mb-3">
        <Check checked={step.group} onChange={(group) => setStep({ ...step, group })}>{t("With a group")}</Check>
        <Check checked={step.ordeal} onChange={(ordeal) => setStep({ ...step, ordeal })}>{submersion ? t("Task") : t("Ordeal")}</Check>
        {schools && (
          <Check
            checked={step.schooling}
            disabled={!canPay(nuyen, SCHOOLING)}
            onChange={(schooling) => setStep({ ...step, schooling })}
          >
            {t("Schooling ({cost}¥)", { cost: num(SCHOOLING) })}
          </Check>
        )}
      </div>
      <Finder what={submersion ? t("echoes") : t("lessons")} kinds={kind} options={options} value={name} onChange={(n) => { setName(n); setChoice(""); }}>
        {!submersion && sr5 && (
          <select aria-label={t("Kind of lesson")} value={kind} onChange={(e) => { setKind(e.target.value); setName(""); }} className={FIELD}>
            {Object.entries(lessons).map(([of, l]) => <option key={of} value={of}>{t(l)}</option>)}
          </select>
        )}
      </Finder>
      {offer.answer?.pick && (
        <div className="mb-3 text-xs font-mono text-cyber-text-dim">
          <ChoiceField pick={offer.answer.pick} value={choice} onChange={setChoice} />
        </div>
      )}
      <Problem text={error || offer.error || blocked.error} />
      <div className="flex flex-wrap items-center gap-3 mb-3">
        <Button onClick={takeGrade} disabled={busy || waits || tooHigh || (!!name && !teaches(grade + 1, name)) || (!!name && !ready) || !canPay(karma, total)}>
          {t(TAKE[Number(submersion)][Number(!!lesson)], { grade: grade + 1, name: lessonName ?? "", total })}
        </Button>
        {lesson && grade > 0 && (
          <Button onClick={learn} disabled={busy || !teaches(grade, name) || !canPay(karma, extra(grade))}>
            {t("Only learn {name} ({cost} karma)", { name: lessonName ?? "", cost: extra(grade) })}
          </Button>
        )}
        {undoGrade && grade > 0 && <Button onClick={undoGrade}>{t("Undo grade {grade}", { grade })}</Button>}
        {/* In creation it is just crossed out again. */}
        <Button onClick={() => setGroupMember(!member, membership)} disabled={busy || !canPay(karma, membership)}>
          {t(MEMBER[Number(submersion)][member ? "leave" : "join"])}{undoGrade && member ? "" : ` (${t("{n} karma", { n: membership })})`}
        </Button>
      </div>
      {waits && <p className="text-xs text-cyber-text-dim mb-2">{t("Grades wait until play. House rules can allow them before.")}</p>}
      {member && <p className="text-xs text-cyber-text-dim mb-2">{t(MEMBER[Number(submersion)].is)}</p>}
      {taught(grade + 1).length > 0 && (
        <p className="text-xs text-cyber-text-dim mb-2">{t("The tradition teaches {lessons} at grade {grade}.", { lessons: taught(grade + 1).map((n) => named(kind, n)).join(t(" or ")), grade: grade + 1 })}</p>
      )}
      {tooHigh && (
        <p className="text-xs text-cyber-yellow mb-2">
          {t("Grade {grade} needs {attribute} of at least {grade}.", { grade: grade + 1, attribute: submersion ? t("RES") : t("MAG") })}
        </p>
      )}
      {used < grade && <p className="text-xs text-cyber-yellow mb-2">{t("{n} free to learn from your grades.", { n: grade - used })}</p>}
      {!submersion && magic.open_arts.map((art) => <ArtLesson key={art} art={art} grade={grade} />)}
      {learned.map((i) => (
        <Line key={i.id} about={{ kinds: i.kind, id: i.catalog_id, name: i.name }} name={named(i.kind, i.name)} details={[i.choice && anything(i.choice), i.rating > 0 ? t("grade {n}", { n: i.rating }) : "", isGranted(i.id) || i.included ? t("comes with something else") : ""].filter(Boolean).join(" · ")}>
          {undoGrade && !isGranted(i.id) && <Remove name={named(i.kind, i.name)} disabled={busy} onClick={() => removeItem(i)} />}
        </Line>
      ))}
    </Block>
  );
}
