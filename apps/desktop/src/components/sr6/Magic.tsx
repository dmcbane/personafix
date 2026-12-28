import { said } from "../../lang";
import { useState } from "react";
import { hasPowers, isMystic } from "../../store/helpers";
import { lifePath } from "../../store/sr6Draft";
import type { DraftAdeptPower, DraftSpell, OwnedItem, Sr6Magic } from "../../store/types";
import ChoiceField, { undecided, type Pick } from "../ChoiceField";
import { MENTOR, METAMAGIC, TRADITION, useMagicOwner } from "../magic/owner";
import { Block, Button, canPay, Check, FIELD, Finder, forKarma, Line, Problem, Remove, Stepper, useAnswer, useNames, Value } from "../magic/parts";
import { useOffer } from "../magic/Tradition";
import { powerDetails, powerShown, ritualDetails, SPELL, spellDetails, spellKindShown } from "./magicText";
import { name as shown, num, t, tn } from "../../lang";

const points = (hundredths: number) => num(hundredths / 100, 2);
/** Karma for a spell or ritual in play (p. 68). */
const LEARN = 5;

/** What an SR6 character has of magic: chosen before play, learned and bonded in play. */
export default function Magic() {
  const { character, sr6, karma } = useMagicOwner();
  if (!sr6) return null;
  const talent = character.magic_tradition;
  const conjures = talent === "AspectedConjuring";
  const adept = hasPowers(talent);
  return (
    <>
      {karma !== null && sr6.problems.map((p) => <Problem key={p.english} text={said(p)} />)}
      {sr6.lost > 0 && (
        <p className="text-xs font-mono text-cyber-yellow mb-3">{t("Essence loss takes {lost} of Magic: {magic} is left.", { lost: sr6.lost, magic: sr6.magic })}</p>
      )}
      <Tradition sr6={sr6} />
      <Mentor sr6={sr6} />
      {adept && <Powers sr6={sr6} />}
      {talent !== "Adept" && !conjures && <Spells sr6={sr6} />}
      <Foci sr6={sr6} />
      {karma !== null && <Initiation sr6={sr6} />}
    </>
  );
}

/** Asks for something that is learned rather than bought. `what`, `verb` and `label`: in the player's language. */
function ChooseItem({ kind, what, verb, label }: { kind: string; what: string; verb: string; label: string }) {
  const { character, busy, addItem } = useMagicOwner();
  const [name, setName] = useState("");
  const [choice, setChoice] = useState("");
  const { options, error } = useNames(character.edition, kind);
  const offer = useOffer(kind, name);
  const pick = offer.answer?.pick;
  const adept = hasPowers(character.magic_tradition);
  const barred = offer.answer?.item.data.adeptsOnly === true && !adept;
  const add = () => {
    if (!offer.answer) return;
    addItem({ ...offer.answer.item, choice }, 0);
    setName("");
    setChoice("");
  };
  return (
    <>
      <Finder what={what} kinds={kind} options={options.map((o) => ({ ...o, shown: shown(kind, o.name) }))} value={name} onChange={(n) => { setName(n); setChoice(""); }}>
        <Button label={label} onClick={add} disabled={busy || barred || !offer.answer || undecided(pick, choice)}>
          {verb}
        </Button>
      </Finder>
      {pick && (
        <div className="mb-3 text-xs font-mono text-cyber-text-dim">
          <ChoiceField pick={pick} value={choice} onChange={setChoice} />
        </div>
      )}
      <Problem text={error || offer.error || (barred ? t("Only adepts can learn this.") : "")} />
    </>
  );
}

/** Only what isn't in play yet can be taken back. */
function TakeBack({ item }: { item: OwnedItem }) {
  const { karma, busy, removeItem } = useMagicOwner();
  return karma === null ? <Remove name={shown(item.kind, item.name)} disabled={busy} onClick={() => removeItem(item)} /> : null;
}

function Tradition({ sr6 }: { sr6: Sr6Magic }) {
  const { character } = useMagicOwner();
  const mine = character.items.find((i) => i.kind === TRADITION);
  const needless = character.magic_tradition === "Adept";
  if (!mine) {
    return (
      <Block title={t("Tradition")} note={needless ? t("adepts can do without") : undefined}>
        <ChooseItem kind={TRADITION} what={t("tradition")} verb={t("Follow")} label={t("Follow tradition")} />
      </Block>
    );
  }
  return (
    <Block title={t("Tradition")}>
      <Line
        about={{ kinds: TRADITION, id: mine.catalog_id, name: mine.name }}
        name={shown(TRADITION, mine.name)}
        details={sr6.drain === null ? "" : `${t("{drain} dice against drain", { drain: sr6.drain })} · ${t("Attack Rating {rating}", { rating: sr6.attack_rating ?? 0 })}`}
      >
        <TakeBack item={mine} />
      </Line>
    </Block>
  );
}

function Mentor({ sr6 }: { sr6: Sr6Magic }) {
  const { character } = useMagicOwner();
  const mine = character.items.find((i) => i.kind === MENTOR);
  const follows = character.qualities.some((q) => (q.data?.magic as { hasMentor?: boolean } | undefined)?.hasMentor);
  if (!mine) {
    if (!follows) return null;
    return <Block title={t("Mentor Spirit")}><ChooseItem kind={MENTOR} what={t("mentor spirit")} verb={t("Follow")} label={t("Follow mentor spirit")} /></Block>;
  }
  return (
    <Block title={t("Mentor Spirit")}>
      <Line about={{ kinds: MENTOR, id: mine.catalog_id, name: mine.name }} name={shown(MENTOR, mine.name)} details={mine.choice}><TakeBack item={mine} /></Line>
      {sr6.mentor?.advantages.map((a) => <p key={a.english} className="text-xs text-cyber-text-dim">{said(a)}</p>)}
      {sr6.mentor && (
        <p className="text-xs text-cyber-yellow">
          {sr6.mentor.drawback}{sr6.mentor.resist !== null && ` (${t("{dice} dice", { dice: sr6.mentor.resist })})`}
        </p>
      )}
    </Block>
  );
}

function Spells({ sr6 }: { sr6: Sr6Magic }) {
  const { character, karma, busy, addSpell, removeSpell } = useMagicOwner();
  const { edition } = character;
  const [category, setCategory] = useState("");
  const [name, setName] = useState("");
  const all = useAnswer<{ name: string; category: string }[]>("list_items", { edition, kind: "spells/spells" });
  const found = useAnswer<{ learned: DraftSpell }>("new_spell", name ? { edition, name } : null);
  const enchants = character.magic_tradition === "AspectedEnchanting";
  const learnable = (all.answer ?? []).filter((s) => !(enchants && s.category === "Rituals"));
  const categories = [...new Set(learnable.map((s) => s.category))];
  const options = learnable
    .filter((s) => (!category || s.category === category) && !character.spells.some((own) => own.name === s.name))
    .map((s) => ({ name: s.name, shown: shown(SPELL, s.name), details: spellKindShown(s.category) }));
  const start = sr6.start?.spells;
  const free = sr6.start?.free ?? 0;
  const full = karma === null && !!start && start.used >= start.available;
  const add = () => {
    if (!found.answer) return;
    addSpell(found.answer.learned, LEARN);
    setName("");
  };
  const forget = (id: string, spell: string) =>
    removeSpell && <Remove name={shown(SPELL, spell)} disabled={busy} onClick={() => removeSpell(id)} />;
  return (
    <Block
      title={t("Spells and Rituals")}
      note={start && (
        <span className={start.used > start.available ? "text-cyber-red" : ""}>
          {free < start.available
            ? t("{used} of {available} to start with, {free} without karma", { used: start.used, available: start.available, free })
            : t("{used} of {available} to start with", { used: start.used, available: start.available })}
        </span>
      )}
    >
      {full
        ? <p className="text-xs text-cyber-text-dim mb-2">{t("More can be learned in play, for {karma} karma each.", { karma: LEARN })}</p>
        : (
          <Finder what={t("spells")} kinds={SPELL} options={options} value={name} onChange={setName}>
            <select aria-label={t("Kind of spell")} value={category} onChange={(e) => { setCategory(e.target.value); setName(""); }} className={FIELD}>
              <option value="">{t("All kinds")}</option>
              {categories.map((c) => <option key={c} value={c}>{spellKindShown(c)}</option>)}
            </select>
            <Button label={t("Learn spell")} onClick={add} disabled={busy || !found.answer || !canPay(karma, LEARN)}>
              {t("Learn")}{forKarma(karma, LEARN)}
            </Button>
          </Finder>
        )}
      <Problem text={all.error || found.error} />
      {sr6.spells.map((s) => <Line key={s.id} about={{ kinds: SPELL, name: s.name }} name={shown(SPELL, s.name)} details={spellDetails(s)}>{forget(s.id, s.name)}</Line>)}
      {sr6.rituals.map((r) => <Line key={r.id} about={{ kinds: SPELL, name: r.name }} name={shown(SPELL, r.name)} details={ritualDetails(r)}>{forget(r.id, r.name)}</Line>)}
    </Block>
  );
}

function Powers({ sr6 }: { sr6: Sr6Magic }) {
  const { character, karma, busy, setPower, removePower, setPowerPoints } = useMagicOwner();
  const { edition } = character;
  const [name, setName] = useState("");
  const [choice, setChoice] = useState("");
  const { options, error } = useNames(edition, "powers/powers");
  const found = useAnswer<{ learned: DraftAdeptPower; pick: Pick | null }>("new_power", name ? { edition, name } : null);
  const have = sr6.power_points ?? { used: 0, available: 0 };
  const pick = found.answer?.pick;
  const add = () => {
    if (!found.answer) return;
    setPower({ ...found.answer.learned, choice, rating: 1 });
    setName("");
    setChoice("");
  };
  const own = character.adept_powers;
  const label = (p: DraftAdeptPower) => (p.choice ? `${p.name} (${p.choice})` : p.name);
  // Something else gives these.
  const given = sr6.powers.filter((p) => !own.some((o) => label(o) === p.name));
  return (
    <Block
      title={t("Adept Powers")}
      note={<span className={have.used > have.available ? "text-cyber-red" : ""}>{t("{used} of {available} power points", { used: points(have.used), available: points(have.available) })}</span>}
    >
      {sr6.start && sr6.start.most_for_powers > 0 && (
        <div className="flex items-center gap-4 mb-3 text-xs font-mono text-cyber-text-dim">
          <span>{character.magic_tradition === "AlternateMystic" ? t("Magic for powers") : t("Power points")}</span>
          <Stepper
            name={t("power points")} value={character.purchases.power_points ?? 0} min={0} max={sr6.start.most_for_powers}
            onChange={(n) => setPowerPoints(n, 0)}
          />
          {character.magic_tradition === "AlternateMystic" && (
            <span>{t("The points of Magic set aside for powers. Each gives half a power point, and so does each point of Magic gained later.")}</span>
          )}
          {isMystic(character.magic_tradition) && (
            <span>
              {lifePath(character.build)
                ? t("Each other point of Magic gives a spell without karma.")
                : t("The rest of your Magic allows two spells a point.")}
            </span>
          )}
        </div>
      )}
      <Finder what={t("powers")} kinds="powers/powers" options={options.map((o) => ({ ...o, shown: powerShown(o.name) }))} value={name} onChange={(n) => { setName(n); setChoice(""); }}>
        <Button label={t("Add power")} onClick={add} disabled={busy || !found.answer || undecided(pick, choice)}>{t("Add")}</Button>
      </Finder>
      {pick && (
        <div className="mb-3 text-xs font-mono text-cyber-text-dim">
          <ChoiceField pick={pick} value={choice} onChange={setChoice} />
        </div>
      )}
      <Problem text={error || found.error} />
      {own.map((p) => {
        const now = sr6.powers.find((o) => o.name === label(p));
        return (
          <Line key={p.id} about={{ kinds: "powers/powers", name: p.name }} name={powerShown(label(p))} details={now && powerDetails(now)}>
            {p.levels && (
              <Stepper name={powerShown(label(p))} value={p.rating} min={1} max={20} disabled={busy} onChange={(rating) => setPower({ ...p, rating })} />
            )}
            {now && <Value>{t("{cost} PP", { cost: points(now.cost) })}</Value>}
            <Remove name={powerShown(label(p))} disabled={busy} onClick={() => removePower(p)} />
          </Line>
        );
      })}
      {given.map((p) => <Line key={p.name} name={powerShown(p.name)} details={powerDetails(p)}><Value>{t("from a focus or mentor")}</Value></Line>)}
      {karma !== null && <p className="text-xs text-cyber-text-dim">{t("Power points come with Magic, or with initiation.")}</p>}
    </Block>
  );
}

function Foci({ sr6 }: { sr6: Sr6Magic }) {
  const { karma, busy, changeItem } = useMagicOwner();
  const bonded = sr6.foci.filter((f) => f.bonded);
  const force = bonded.reduce((sum, f) => sum + f.force, 0);
  return (
    <Block title={t("Foci")} note={t("{bonded} of {magic} bonded, Force {force} of {most}", { bonded: bonded.length, magic: sr6.magic, force, most: sr6.magic * 5 })}>
      {sr6.foci.length === 0 && <p className="text-xs text-cyber-text-dim">{t("None yet. Buy them with the gear, then bond them here.")}</p>}
      {sr6.foci.map((f) => (
        <Line key={f.id} name={shown("gear/gears", f.name)}>
          <Value>{t("{n} karma", { n: f.karma })}</Value>
          {f.bonded && (
            <Check checked={f.active} disabled={busy} onChange={(active) => changeItem(f, { active }, 0)}>{t("On")}</Check>
          )}
          <Button
            label={(f.bonded ? t("Unbond {name}", { name: shown("gear/gears", f.name) }) : t("Bond {name}", { name: shown("gear/gears", f.name) }))}
            disabled={busy || (!f.bonded && !canPay(karma, f.karma))}
            onClick={() => changeItem(f, f.bonded ? { bonded: false } : { bonded: true, active: true }, f.bonded ? 0 : f.karma)}
          >
            {f.bonded ? t("Unbond") : t("Bond")}
          </Button>
        </Line>
      ))}
    </Block>
  );
}

function Initiation({ sr6 }: { sr6: Sr6Magic }) {
  const { character, karma, busy, initiate } = useMagicOwner();
  const next = sr6.next_grade;
  const learned = character.items.filter((i) => i.kind === METAMAGIC);
  const free = next.grade - 1 - learned.length;
  return (
    <Block title={t("Initiation")} note={t("Grade {grade}", { grade: next.grade - 1 })}>
      <div className="flex items-center gap-3 mb-3">
        <Button
          disabled={busy || next.blocked.english !== "" || !canPay(karma, next.karma)}
          onClick={() => initiate({ group: false, ordeal: false, schooling: false }, null, next.karma, 0)}
        >
          {t("Initiate to grade {grade} ({karma} karma)", { grade: next.grade, karma: next.karma })}
        </Button>
        {next.blocked.english && <span className="text-xs text-cyber-yellow">{said(next.blocked)}</span>}
      </div>
      {free > 0 && (
        <>
          <p className="text-xs text-cyber-yellow mb-2">{tn(free, "{n} metamagic to learn from the grades.", "{n} metamagics to learn from the grades.")}</p>
          <ChooseItem kind={METAMAGIC} what={t("metamagic")} verb={t("Learn")} label={t("Learn metamagic")} />
        </>
      )}
      {learned.map((i) => <Line key={i.id} about={{ kinds: i.kind, id: i.catalog_id, name: i.name }} name={shown(METAMAGIC, i.name)} />)}
    </Block>
  );
}
