import { said } from "../../lang";
import { useEffect, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Accounts, ComputedCharacter, Contact, Entry, LedgerEvent, Score, Standing, Week } from "../../store/types";
import { fmtErr } from "../../utils";
import ContactForm from "../people/ContactForm";
import { describe, details, nameOf, newContact } from "../people/contact";
import { hasRule } from "../../store/houseRules";
import { Button, Check, Count, FIELD, Line, Problem, Remove, Text, Value, useAnswer } from "../magic/parts";
import { Favours, StandingActions, effectsOf, type Band } from "../sr6/People";

interface Props {
  saved: ComputedCharacter;
  applying: boolean;
  apply: (...events: LedgerEvent[]) => Promise<void>;
}

export default function PeopleSection(props: Props) {
  return (
    <>
      <Card title="Contacts"><Contacts {...props} /></Card>
      <Card title="Reputation"><Reputation {...props} /></Card>
      <Card title="Calendar"><Calendar {...props} /></Card>
      <Card title="Accounts"><AccountList {...props} /></Card>
    </>
  );
}

function Card({ title, children }: { title: string; children: ReactNode }) {
  const [open, setOpen] = useState(false);
  return (
    <div className="bg-cyber-card border border-cyber-border rounded-lg p-4 mb-4">
      <button
        onClick={() => setOpen(!open)}
        className="text-lg font-semibold text-cyber-heading font-mono flex items-center gap-2 w-full text-left"
      >
        // {title}
        <span className="text-xs text-cyber-text-dim ml-auto">{open ? "▲ collapse" : "▼ expand"}</span>
      </button>
      {open && <div className="mt-4">{children}</div>}
    </div>
  );
}

function Contacts({ saved, applying, apply }: Props) {
  const { base, people } = saved;
  const [contact, setContact] = useState<Contact | null>(null);
  const [shown, setShown] = useState("");
  const [losing, setLosing] = useState<Contact | null>(null);
  const [why, setWhy] = useState("");
  const old = base.contacts.find((c) => c.id === contact?.id);

  const raised = contact
    ? Math.max(0, contact.connection - (old?.connection ?? 0)) +
      Math.max(0, contact.loyalty - (old?.loyalty ?? 0)) +
      Math.max(0, contact.group_rating - (old?.group_rating ?? 0))
    : 0;
  const price = contact?.enemy ? 0 : raised * (people.contact_karma ?? 0);
  const left = saved.total_karma_earned - saved.total_karma_spent;
  const save = async (karma: number) => {
    if (!contact) return;
    const reason = !old ? "New contact" : raised > 0 ? "Better contact" : "Contact changed";
    await apply({ ContactSaved: { contact, karma, nuyen: 0, reason } });
    setContact(null);
  };
  return (
    <>
      {base.contacts.map((c) => (
        <div key={c.id}>
          <Line name={nameOf(c)} details={describe(c)}>
            <Value>Connection {c.connection}</Value>
            <Value>Loyalty {c.loyalty}</Value>
            {details(c).length > 0 && (
              <Button label={`About ${nameOf(c)}`} onClick={() => setShown(shown === c.id ? "" : c.id)}>About</Button>
            )}
            {base.edition === "SR6" && <Favours contact={c} saved={saved} applying={applying} apply={apply} />}
            <Button label={`Change ${nameOf(c)}`} onClick={() => setContact(c)}>Change</Button>
            {!c.brought_by && <Remove name={nameOf(c)} disabled={applying} onClick={() => setLosing(c)} />}
          </Line>
          {shown === c.id && (
            <dl className="text-xs text-cyber-text-dim px-3 pb-2">
              {details(c).map(([label, text]) => (
                <div key={label} className="whitespace-pre-wrap">{label}: {text}</div>
              ))}
            </dl>
          )}
        </div>
      ))}
      {losing && (
        <div className="flex gap-2 items-center flex-wrap my-3 text-sm">
          Lose {nameOf(losing)}?
          <input type="text" value={why} onChange={(e) => setWhy(e.target.value)} placeholder="What happened" className={FIELD} />
          <Button
            disabled={applying}
            onClick={async () => {
              await apply({ ContactLost: { contact_id: losing.id, reason: why } });
              setLosing(null);
            }}
          >
            Lose contact
          </Button>
          <Button onClick={() => setLosing(null)}>Keep</Button>
        </div>
      )}
      {contact ? (
        <div className="border border-cyber-border rounded p-3 mt-3">
          <ContactForm
            edition={base.edition}
            contact={contact}
            onChange={setContact}
            enemies={base.edition === "SR4" || hasRule(base.build, "enemies")}
          >
            <Button disabled={applying || (!contact.name.trim() && !contact.archetype.trim())} onClick={() => save(0)}>
              {raised > 0 ? "Save as a reward" : "Save contact"}
            </Button>
            {price > 0 && (
              <Button disabled={applying || price > left} onClick={() => save(price)}>
                Save for {price} karma
              </Button>
            )}
            <Button onClick={() => setContact(null)}>Cancel</Button>
          </ContactForm>
        </div>
      ) : (
        <div className="mt-3">
          <Button onClick={() => setContact(newContact(1, 1))}>New contact</Button>
        </div>
      )}
    </>
  );
}

const STANDINGS: Record<Standing, string> = {
  StreetCred: "Street cred",
  Notoriety: "Notoriety",
  PublicAwareness: "Public awareness",
  Astral: "Astral reputation",
  Wild: "Wild reputation",
  Reputation: "Reputation",
  Heat: "Heat",
};

const signed = (n: number) => (n > 0 ? `+${n}` : `${n}`);

function ScoreLine({ score, effects }: { score: Score; effects: string[] }) {
  const parts = score.parts.map((p) => `${p.label} ${signed(p.value)}`).join(", ");
  const name = STANDINGS[score.what] + (score.faction && `: ${score.faction}`);
  return (
    <>
      <Line name={`${name}: ${score.total}`} details={parts} />
      {effects.map((e) => <p key={e} className="text-xs text-cyber-text-dim px-3 pb-1">{e}</p>)}
    </>
  );
}

function Reputation({ saved, applying, apply }: Props) {
  const { scores, can_burn, career_karma } = saved.people;
  const sixth = saved.base.edition === "SR6";
  const { answer, error } = useAnswer<Band[]>("list_bands", { edition: saved.base.edition });
  const kinds = [...new Set(scores.map((s) => s.what))];
  const all: Standing[] = saved.base.edition === "SR5" ? [...kinds.filter((k) => k !== "Wild"), "Wild"] : kinds;
  const [what, setWhat] = useState<Standing>(all[0]);
  const [by, setBy] = useState(1);
  const [faction, setFaction] = useState("");
  const [reason, setReason] = useState("");
  return (
    <>
      {!sixth && <Text>{career_karma} karma earned in play</Text>}
      <Problem text={error} />
      {scores.map((s) => <ScoreLine key={s.what + s.faction} score={s} effects={effectsOf(answer ?? [], s)} />)}
      {sixth && <StandingActions saved={saved} applying={applying} apply={apply} />}
      {can_burn && (
        <Button disabled={applying} onClick={() => apply({ StreetCredBurned: { points: 2 } })}>
          Burn 2 street cred to lose 1 notoriety
        </Button>
      )}
      <div className="flex gap-2 flex-wrap items-center mt-3">
        <select aria-label="What changes" value={what} onChange={(e) => setWhat(e.target.value as Standing)} className={FIELD}>
          {all.map((k) => <option key={k} value={k}>{STANDINGS[k]}</option>)}
        </select>
        <input type="number" aria-label="By how much" value={by} onChange={(e) => setBy(Math.round(Number(e.target.value)))} className={`${FIELD} w-20`} />
        {sixth && (
          <input type="text" value={faction} onChange={(e) => setFaction(e.target.value)} placeholder="With whom (empty: everyone)" className={FIELD} />
        )}
        <input type="text" value={reason} onChange={(e) => setReason(e.target.value)} placeholder="What for" className={`${FIELD} flex-1 min-w-32`} />
        <Button disabled={applying || by === 0} onClick={() => apply({ ReputationChanged: { what, by, faction: faction.trim(), reason } })}>
          Change reputation
        </Button>
      </div>
    </>
  );
}

const FIRST_YEAR = { SR4: 2072, SR5: 2075, SR6: 2080 };

/** The week after the last one written down. */
function nextWeek(weeks: Week[], first: number): Week {
  const last = weeks[weeks.length - 1];
  if (!last) return { year: first, week: 1, notes: "" };
  return last.week < 52 ? { year: last.year, week: last.week + 1, notes: "" } : { year: last.year + 1, week: 1, notes: "" };
}

function Calendar({ saved, applying, apply }: Props) {
  const { calendar } = saved.people;
  const [week, setWeek] = useState<Week>(() => nextWeek(calendar, FIRST_YEAR[saved.base.edition]));
  const save = async () => {
    await apply({ WeekSaved: { week } });
    setWeek(nextWeek([...calendar, week].sort((a, b) => a.year - b.year || a.week - b.week), week.year));
  };
  const known = calendar.some((w) => w.year === week.year && w.week === week.week);
  return (
    <>
      <div className="max-h-80 overflow-y-auto">
        {[...calendar].reverse().map((w) => (
          <Line key={`${w.year}/${w.week}`} name={`Week ${w.week} of ${w.year}`} details={w.notes}>
            <Button label={`Change week ${w.week} of ${w.year}`} onClick={() => setWeek(w)}>Change</Button>
            <Remove name={`week ${w.week} of ${w.year}`} disabled={applying} onClick={() => apply({ WeekRemoved: { year: w.year, week: w.week } })} />
          </Line>
        ))}
      </div>
      <div className="flex gap-2 flex-wrap items-center mt-3">
        <label className="flex items-center gap-1 text-xs text-cyber-text-dim">
          Year
          <input type="number" value={week.year} onChange={(e) => setWeek({ ...week, year: Math.round(Number(e.target.value)) })} className={`${FIELD} w-24`} />
        </label>
        <label className="flex items-center gap-1 text-xs text-cyber-text-dim">
          Week
          <input
            type="number"
            min={1}
            max={52}
            value={week.week}
            onChange={(e) => setWeek({ ...week, week: Math.min(52, Math.max(1, Math.round(Number(e.target.value)))) })}
            className={`${FIELD} w-16`}
          />
        </label>
        <textarea
          value={week.notes}
          onChange={(e) => setWeek({ ...week, notes: e.target.value })}
          placeholder="What happened that week"
          rows={2}
          className={`${FIELD} w-full`}
        />
        <Button disabled={applying} onClick={save}>{known ? "Save week" : "Add week"}</Button>
      </div>
    </>
  );
}

/** Working for the Man turns karma into nuyen, and working for the people the other way. */
function Exchange({ prices, saved, applying, apply }: Props & { prices: [number, number] }) {
  const [karma, setKarma] = useState(1);
  const [given, asked] = prices.map((each) => each * karma);
  const left = saved.total_karma_earned - saved.total_karma_spent;
  const record = (reason: string, karma: number, nuyen: number) =>
    apply({ EntryRecorded: { entry: { ...NO_ENTRY, reason, karma, nuyen } } });
  return (
    <div className="flex gap-2 flex-wrap items-center mt-3">
      <Count label="Karma" value={karma} min={1} max={99} onChange={setKarma} />
      <Button disabled={applying || karma > left} onClick={() => record("Working for the Man", -karma, given)}>
        Work for the Man for {given.toLocaleString()}¥
      </Button>
      <Button disabled={applying || asked > saved.nuyen} onClick={() => record("Working for the people", karma, -asked)}>
        Work for the people for {asked.toLocaleString()}¥
      </Button>
    </div>
  );
}

const NO_ENTRY: Entry = { date: "", reason: "", karma: 0, nuyen: 0, refund: false, earned: false };

function AccountList({ saved, applying, apply }: Props) {
  const [accounts, setAccounts] = useState<Accounts | null>(null);
  const [error, setError] = useState("");
  const [entry, setEntry] = useState(NO_ENTRY);
  useEffect(() => {
    let current = true;
    invoke<Accounts>("get_accounts", { characterId: saved.base.id })
      .then((a) => current && setAccounts(a))
      .catch((err) => current && setError(fmtErr(err)));
    return () => {
      current = false;
    };
    // Every change replaces `saved`.
  }, [saved]);
  const last = accounts?.last;
  const number = (key: "karma" | "nuyen", label: string) => (
    <label className="flex items-center gap-1 text-xs text-cyber-text-dim">
      {label}
      <input
        type="number"
        value={entry[key]}
        onChange={(e) => setEntry({ ...entry, [key]: Math.round(Number(e.target.value)) })}
        className={`${FIELD} w-24`}
      />
    </label>
  );
  return (
    <>
      <Problem text={error} />
      <div className="max-h-96 overflow-y-auto">
        <table className="w-full text-xs font-mono">
          <thead className="text-cyber-text-dim text-left">
            <tr><th>Day</th><th>What</th><th className="text-right">Karma</th><th className="text-right">left</th><th className="text-right">Nuyen</th><th className="text-right">left</th></tr>
          </thead>
          <tbody>
            {[...(accounts?.lines ?? [])].reverse().map((l) => (
              <tr key={l.position} className="border-t border-cyber-border text-cyber-text">
                <td className="pr-2 whitespace-nowrap">{l.date.slice(0, 10)}</td>
                <td className="pr-2">{said(l.reason)}{l.refund && " (not earned)"}</td>
                <td className="text-right">{l.karma ? signed(l.karma) : ""}</td>
                <td className="text-right text-cyber-text-dim">{l.karma ? l.karma_left : ""}</td>
                <td className="text-right">{l.nuyen ? signed(l.nuyen) : ""}</td>
                <td className="text-right text-cyber-text-dim">{l.nuyen ? l.nuyen_left.toLocaleString() : ""}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      {last && (
        <div className="my-3 flex gap-3 items-center flex-wrap">
          <Button
            disabled={applying || last.blocked.english !== ""}
            onClick={() => apply({ Undone: { position: last.position, what: last.what.english } })}
          >
            Take back: {said(last.what)}
          </Button>
          {last.blocked.english && <Text>{said(last.blocked)}</Text>}
        </div>
      )}
      <div className="flex gap-2 flex-wrap items-center mt-3">
        <input type="date" aria-label="Day" value={entry.date} onChange={(e) => setEntry({ ...entry, date: e.target.value })} className={FIELD} />
        <input type="text" value={entry.reason} onChange={(e) => setEntry({ ...entry, reason: e.target.value })} placeholder="What it was for" className={`${FIELD} flex-1 min-w-32`} />
        {number("karma", "Karma ±")}
        {number("nuyen", "Nuyen ±")}
        <Check checked={entry.refund} onChange={(refund) => setEntry({ ...entry, refund })}>Given back, not earned</Check>
        <Button
          disabled={applying || (!entry.karma && !entry.nuyen)}
          onClick={async () => {
            await apply({ EntryRecorded: { entry } });
            setEntry({ ...NO_ENTRY, date: entry.date });
          }}
        >
          Add entry
        </Button>
      </div>
      {saved.people.exchange && (
        <Exchange prices={saved.people.exchange} saved={saved} applying={applying} apply={apply} />
      )}
    </>
  );
}
