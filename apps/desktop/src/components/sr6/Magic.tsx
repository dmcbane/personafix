import { useState } from "react";
import { lifePath } from "../../store/sr6Draft";
import type { DraftAdeptPower, DraftSpell, OwnedItem, Sr6Magic } from "../../store/types";
import ChoiceField, { undecided, type Pick } from "../ChoiceField";
import { MENTOR, METAMAGIC, TRADITION, useMagicOwner } from "../magic/owner";
import { Block, Button, canPay, Check, FIELD, Finder, forKarma, Line, Problem, Remove, Stepper, useAnswer, useNames, Value } from "../magic/parts";
import { useOffer } from "../magic/Tradition";
import { powerDetails, ritualDetails, spellDetails } from "./magicText";

const points = (hundredths: number) => (hundredths / 100).toFixed(2);
/** Karma for a spell or ritual in play (p. 68). */
const LEARN = 5;

/** What an SR6 character has of magic: chosen before play, learned and bonded in play. */
export default function Magic() {
  const { character, sr6, karma } = useMagicOwner();
  if (!sr6) return null;
  const talent = character.magic_tradition;
  const conjures = talent === "AspectedConjuring";
  const adept = talent === "Adept" || talent === "MysticAdept";
  return (
    <>
      {karma !== null && sr6.problems.map((p) => <Problem key={p} text={p} />)}
      {sr6.lost > 0 && (
        <p className="text-xs font-mono text-cyber-yellow mb-3">Essence loss takes {sr6.lost} of Magic: {sr6.magic} is left.</p>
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

/** Asks for something that is learned rather than bought. */
function ChooseItem({ kind, what, verb }: { kind: string; what: string; verb: string }) {
  const { character, busy, addItem } = useMagicOwner();
  const [name, setName] = useState("");
  const [choice, setChoice] = useState("");
  const { options, error } = useNames(character.edition, kind);
  const offer = useOffer(kind, name);
  const pick = offer.answer?.pick;
  const adept = ["Adept", "MysticAdept"].includes(character.magic_tradition ?? "");
  const barred = offer.answer?.item.data.adeptsOnly === true && !adept;
  const add = () => {
    if (!offer.answer) return;
    addItem({ ...offer.answer.item, choice }, 0);
    setName("");
    setChoice("");
  };
  return (
    <>
      <Finder what={what} options={options} value={name} onChange={(n) => { setName(n); setChoice(""); }}>
        <Button label={`${verb} ${what}`} onClick={add} disabled={busy || barred || !offer.answer || undecided(pick, choice)}>
          {verb}
        </Button>
      </Finder>
      {pick && (
        <div className="mb-3 text-xs font-mono text-cyber-text-dim">
          <ChoiceField pick={pick} value={choice} onChange={setChoice} />
        </div>
      )}
      <Problem text={error || offer.error || (barred ? "Only adepts can learn this." : "")} />
    </>
  );
}

/** Only what isn't in play yet can be taken back. */
function TakeBack({ item }: { item: OwnedItem }) {
  const { karma, busy, removeItem } = useMagicOwner();
  return karma === null ? <Remove name={item.name} disabled={busy} onClick={() => removeItem(item)} /> : null;
}

function Tradition({ sr6 }: { sr6: Sr6Magic }) {
  const { character } = useMagicOwner();
  const mine = character.items.find((i) => i.kind === TRADITION);
  const needless = character.magic_tradition === "Adept";
  if (!mine) {
    return (
      <Block title="Tradition" note={needless ? "adepts can do without" : undefined}>
        <ChooseItem kind={TRADITION} what="tradition" verb="Follow" />
      </Block>
    );
  }
  return (
    <Block title="Tradition">
      <Line name={mine.name} details={sr6.drain === null ? "" : `${sr6.drain} dice against drain · Attack Rating ${sr6.attack_rating}`}>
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
    return <Block title="Mentor Spirit"><ChooseItem kind={MENTOR} what="mentor spirit" verb="Follow" /></Block>;
  }
  return (
    <Block title="Mentor Spirit">
      <Line name={mine.name} details={mine.choice}><TakeBack item={mine} /></Line>
      {sr6.mentor?.advantages.map((a) => <p key={a} className="text-xs text-cyber-text-dim">{a}</p>)}
      {sr6.mentor && (
        <p className="text-xs text-cyber-yellow">
          {sr6.mentor.drawback}{sr6.mentor.resist !== null && ` (${sr6.mentor.resist} dice)`}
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
    .map((s) => ({ name: s.name, details: s.category }));
  const start = sr6.start?.spells;
  const free = sr6.start?.free ?? 0;
  const full = karma === null && !!start && start.used >= start.available;
  const add = () => {
    if (!found.answer) return;
    addSpell(found.answer.learned, LEARN);
    setName("");
  };
  const forget = (id: string, spell: string) =>
    removeSpell && <Remove name={spell} disabled={busy} onClick={() => removeSpell(id)} />;
  return (
    <Block
      title="Spells and Rituals"
      note={start && (
        <span className={start.used > start.available ? "text-cyber-red" : ""}>
          {start.used} of {start.available} to start with{free < start.available && `, ${free} without karma`}
        </span>
      )}
    >
      {full
        ? <p className="text-xs text-cyber-text-dim mb-2">More can be learned in play, for {LEARN} karma each.</p>
        : (
          <Finder what="spells" options={options} value={name} onChange={setName}>
            <select aria-label="Kind of spell" value={category} onChange={(e) => { setCategory(e.target.value); setName(""); }} className={FIELD}>
              <option value="">All kinds</option>
              {categories.map((c) => <option key={c}>{c}</option>)}
            </select>
            <Button label="Learn spell" onClick={add} disabled={busy || !found.answer || !canPay(karma, LEARN)}>
              Learn{forKarma(karma, LEARN)}
            </Button>
          </Finder>
        )}
      <Problem text={all.error || found.error} />
      {sr6.spells.map((s) => <Line key={s.id} name={s.name} details={spellDetails(s)}>{forget(s.id, s.name)}</Line>)}
      {sr6.rituals.map((r) => <Line key={r.id} name={r.name} details={ritualDetails(r)}>{forget(r.id, r.name)}</Line>)}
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
      title="Adept Powers"
      note={<span className={have.used > have.available ? "text-cyber-red" : ""}>{points(have.used)} of {points(have.available)} power points</span>}
    >
      {sr6.start && sr6.start.most_for_powers > 0 && (
        <div className="flex items-center gap-4 mb-3 text-xs font-mono text-cyber-text-dim">
          <span>Power points</span>
          <Stepper
            name="power points" value={character.purchases.power_points ?? 0} min={0} max={sr6.start.most_for_powers}
            onChange={(n) => setPowerPoints(n, 0)}
          />
          {character.magic_tradition === "MysticAdept" && (
            <span>
              {lifePath(character.build)
                ? "Each other point of Magic gives a spell without karma."
                : "The rest of your Magic allows two spells a point."}
            </span>
          )}
        </div>
      )}
      <Finder what="powers" options={options} value={name} onChange={(n) => { setName(n); setChoice(""); }}>
        <Button label="Add power" onClick={add} disabled={busy || !found.answer || undecided(pick, choice)}>Add</Button>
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
          <Line key={p.id} name={label(p)} details={now && powerDetails(now)}>
            {p.levels && (
              <Stepper name={label(p)} value={p.rating} min={1} max={20} disabled={busy} onChange={(rating) => setPower({ ...p, rating })} />
            )}
            {now && <Value>{points(now.cost)} PP</Value>}
            <Remove name={label(p)} disabled={busy} onClick={() => removePower(p)} />
          </Line>
        );
      })}
      {given.map((p) => <Line key={p.name} name={p.name} details={powerDetails(p)}><Value>from a focus or mentor</Value></Line>)}
      {karma !== null && <p className="text-xs text-cyber-text-dim">Power points come with Magic, or with initiation.</p>}
    </Block>
  );
}

function Foci({ sr6 }: { sr6: Sr6Magic }) {
  const { karma, busy, changeItem } = useMagicOwner();
  const bonded = sr6.foci.filter((f) => f.bonded);
  const force = bonded.reduce((sum, f) => sum + f.force, 0);
  return (
    <Block title="Foci" note={`${bonded.length} of ${sr6.magic} bonded, Force ${force} of ${sr6.magic * 5}`}>
      {sr6.foci.length === 0 && <p className="text-xs text-cyber-text-dim">None yet. Buy them with the gear, then bond them here.</p>}
      {sr6.foci.map((f) => (
        <Line key={f.id} name={f.name}>
          <Value>{f.karma} karma</Value>
          {f.bonded && (
            <Check checked={f.active} disabled={busy} onChange={(active) => changeItem(f, { active }, 0)}>On</Check>
          )}
          <Button
            label={`${f.bonded ? "Unbond" : "Bond"} ${f.name}`}
            disabled={busy || (!f.bonded && !canPay(karma, f.karma))}
            onClick={() => changeItem(f, f.bonded ? { bonded: false } : { bonded: true, active: true }, f.bonded ? 0 : f.karma)}
          >
            {f.bonded ? "Unbond" : "Bond"}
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
    <Block title="Initiation" note={`Grade ${next.grade - 1}`}>
      <div className="flex items-center gap-3 mb-3">
        <Button
          disabled={busy || next.blocked !== "" || !canPay(karma, next.karma)}
          onClick={() => initiate({ group: false, ordeal: false, schooling: false }, null, next.karma, 0)}
        >
          Initiate to grade {next.grade} ({next.karma} karma)
        </Button>
        {next.blocked && <span className="text-xs text-cyber-yellow">{next.blocked}</span>}
      </div>
      {free > 0 && (
        <>
          <p className="text-xs text-cyber-yellow mb-2">{free} metamagic{free > 1 ? "s" : ""} to learn from the grades.</p>
          <ChooseItem kind={METAMAGIC} what="metamagic" verb="Learn" />
        </>
      )}
      {learned.map((i) => <Line key={i.id} name={i.name} />)}
    </Block>
  );
}
