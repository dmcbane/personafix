import { useState, type ReactNode } from "react";
import type { ComputedCharacter, Condition, LedgerEvent, OwnedItem, Sr6Magic, Sr6Ritual, Sustained } from "../../store/types";
import type { RollResult } from "../DiceRoller";
import { newItem, PREPARATION, SPIRIT } from "../magic/owner";
import { Button, Check, Count, FIELD, Line, Problem, Stepper, Text, useAnswer, useNames } from "../magic/parts";
import { lacking, spendReagents } from "./drams";
import { hurt } from "./damage";
import { gainEdge, noMoreEdge } from "./edgeRules";
import BreakDown from "./BreakDown";
import Enchant from "./Enchant";
import { canSustain, powerDetails, ritualDetails, spellDetails, sustainPenalty } from "./magicText";
import ObjectPicker from "./ObjectPicker";
import Reagents from "./Reagents";
import { Reminders } from "./Traits";

/** What sets a preparation off, with the drain it adds (p. 150). */
const TRIGGERS: Record<string, number> = { Command: 2, Contact: 1, Time: 2 };
/** Drams of reagents that lower the drain of a preparation. */
const MOST_REAGENTS = 2;

interface Props {
  saved: ComputedCharacter;
  magic: Sr6Magic;
  wounds: number;
  busy: boolean;
  apply: (events: LedgerEvent[]) => void;
  change: (part: Partial<Condition>) => void;
  roll: (pool: number, label: string) => RollResult;
}

/** What is left to resist, and with how many dice. */
interface Drain {
  what: string;
  value: number;
  dice: number;
  /** null: what is left decides, as for spells. */
  physical: boolean | null;
  /** Tells one from the next. */
  key: number;
}

const Part = ({ title, children }: { title: string; children: ReactNode }) => (
  <div className="border-t border-cyber-border pt-3">
    <h3 className="text-cyber-blue font-mono text-xs font-semibold mb-2">{title}</h3>
    {children}
  </div>
);

export default function MagicPlay(props: Props) {
  const { saved, magic, wounds, busy, apply, change, roll } = props;
  const [drain, setDrain] = useState<Drain | null>(null);
  const sustained = saved.condition.sustained ?? [];
  const penalty = sustainPenalty(magic, sustained);
  /** Rolls an action, which wounds and sustained spells hinder. */
  const act = (pool: number, label: string) => roll(Math.max(0, pool + wounds + penalty), label);
  const resist = (what: string, value: number, dice = magic.drain ?? 0, physical: boolean | null = null) =>
    setDrain((last) => ({ what, value, dice, physical, key: (last?.key ?? 0) + 1 }));
  const own = { ...props, act, resist, sustained };
  const drainOfPower = magic.powers.filter((p) => p.roll !== null || p.drain > 0);
  return (
    <div className="mt-4 bg-cyber-card border border-cyber-border rounded-lg p-4 space-y-3">
      <div className="flex flex-wrap items-baseline gap-4">
        <h2 className="text-sm font-semibold text-cyber-heading font-mono">// Magic</h2>
        <Text>Magic {magic.magic}{magic.grade > 0 && `, grade ${magic.grade}`}</Text>
        {magic.drain !== null && <Button onClick={() => resist("something else", 0, undefined, false)}>Resist other drain</Button>}
        {penalty < 0 && <span className="text-xs font-mono text-cyber-red">{penalty} dice for sustained spells</span>}
      </div>
      {magic.problems.map((p) => <Problem key={p} text={p} />)}
      {drain && <Resist {...props} key={drain.key} drain={drain} done={() => setDrain(null)} />}
      {magic.spells.some((s) => s.pool !== null) && <Cast {...own} />}
      {sustained.length > 0 && (
        <Part title="Sustained spells">
          {sustained.map((s, i) => (
            <Line key={i} name={s.name} details={s.focus ? `by ${magic.foci.find((f) => f.id === s.focus)?.name ?? "a focus that is gone"}` : ""}>
              <Button label={`Drop ${s.name}`} onClick={() => change({ sustained: sustained.filter((_, n) => n !== i) })}>Drop</Button>
            </Line>
          ))}
        </Part>
      )}
      {magic.rituals.some((r) => r.pool !== null) && (
        <Part title="Rituals">
          {magic.rituals.map((r) => <Ritual key={r.id} ritual={r} {...own} />)}
        </Part>
      )}
      {magic.rolls.length > 0 && (
        <Part title="Tests">
          {magic.rolls.map((r) => (
            <Line key={r.name} name={r.name} details={r.notes.join(" · ")}>
              <Button onClick={() => act(r.pool, r.name)}>Roll {r.pool}</Button>
              {r.name === "Banish" && magic.reagents.length > 0 && <Banishing {...own} />}
              {r.name === "Banish" && <Button label="Drain of banishing" onClick={() => resist("banishing", 0)}>Drain</Button>}
            </Line>
          ))}
        </Part>
      )}
      {magic.spirit_force && <Summon {...own} />}
      {magic.spirits.length > 0 && <Spirits {...own} />}
      {magic.rolls.some((r) => r.name === "Make a preparation") && <Prepare {...own} />}
      {magic.rolls.some((r) => r.name === "Make a focus") && <Enchant {...own} />}
      <BreakDown {...own} />
      {magic.reagents.length > 0 && <Reagents magic={magic} busy={busy} apply={apply} />}
      {drainOfPower.length > 0 && (
        <Part title="Adept powers">
          {drainOfPower.map((p) => (
            <Line key={p.name} name={p.name} details={powerDetails(p)}>
              {p.roll !== null && <Button label={`Use ${p.name}`} onClick={() => act(p.roll!, p.name)}>Roll {p.roll}</Button>}
              {p.drain > 0 && (
                <Button label={`Drain of ${p.name}`} onClick={() => resist(p.name, p.drain, magic.power_drain ?? 0)}>Drain</Button>
              )}
            </Line>
          ))}
        </Part>
      )}
      {magic.foci.some((f) => f.bonded) && (
        <Part title="Foci">
          {magic.foci.filter((f) => f.bonded).map((f) => (
            <Line key={f.id} name={f.name}>
              <Check
                checked={f.active}
                disabled={busy}
                onChange={(active) => apply([{ ItemChanged: { item_id: f.id, item_name: f.name, change: { active }, nuyen: 0, karma: 0 } }])}
              >
                On
              </Check>
            </Line>
          ))}
        </Part>
      )}
      {magic.astral && <Astral {...own} />}
      <Reminders saved={saved} change={change} at={["Magic", "Astral"]} />
    </div>
  );
}

type Own = Props & {
  act: (pool: number, label: string) => RollResult;
  resist: (what: string, value: number, dice?: number, physical?: boolean | null) => void;
  sustained: Sustained[];
};

/** The leader's roll, the reagents it takes, and the drain they lower (p. 143). */
function Ritual({ ritual: r, magic, busy, apply, act, roll, resist }: Own & { ritual: Sr6Ritual }) {
  const [hits, setHits] = useState(0);
  const [more, setMore] = useState(0);
  const drams = r.reagents + more;
  const lead = () => {
    setHits(act(r.pool!, r.name).hits);
    apply(spendReagents(magic, drams));
  };
  // The hits that sealed it decide between Stun and Physical (p. 144).
  const drain = () =>
    resist(r.name, Math.max(2, roll(r.drain_dice, `Drain of ${r.name}`).hits - more), undefined, hits > magic.magic);
  const short = lacking(magic, drams);
  return (
    <Line name={r.name} details={ritualDetails(r)}>
      {r.pool !== null && <Count label={`More reagents for ${r.name}`} value={more} max={20} onChange={setMore} />}
      {r.pool !== null && <Button label={`Lead ${r.name}`} disabled={busy} onClick={lead}>Lead</Button>}
      <Button label={`Drain of ${r.name}`} onClick={drain}>Drain</Button>
      {r.pool !== null && short && <span className="w-full text-xs text-cyber-yellow">{short}</span>}
    </Line>
  );
}

/** A dram for each point of Force earns 1 Edge for calling or banishing a spirit (p. 147). */
function Drams({ saved, magic, force, busy, change, apply, what }: Own & { force: number; what: string }) {
  const spend = () => {
    change(gainEdge(saved));
    apply(spendReagents(magic, force));
  };
  const none = lacking(magic, force) || noMoreEdge(saved);
  return (
    <Button label={`Reagents for ${what}`} disabled={busy || none !== ""} onClick={spend}>{force} {force === 1 ? "dram" : "drams"} for 1 Edge</Button>
  );
}

/** Rolls against drain, and fills the boxes that are left. */
function Resist({ saved, magic, wounds, change, roll, drain, done }: Props & { drain: Drain; done: () => void }) {
  const [value, setValue] = useState(drain.value);
  const [centered, setCentered] = useState(false);
  const [left, setLeft] = useState<number | null>(null);
  const [chosen, setChosen] = useState(drain.physical);
  // What is left of most drain does Physical damage if it is above Magic (p. 132, 147, 150).
  const physical = chosen ?? (left !== null && left > magic.magic);
  const take = () => {
    if (left === null) return;
    change(hurt(saved, left, physical));
    done();
  };
  const dice = drain.dice + wounds + (centered ? magic.grade_drain : 0);
  return (
    <div className="border border-cyber-yellow/50 rounded p-3 flex flex-wrap items-center gap-3" aria-label="Drain">
      <span className="text-sm text-cyber-yellow">Drain of {drain.what}</span>
      <Count label="Drain" value={value} max={99} onChange={(n) => { setValue(n); setLeft(null); }} />
      {magic.grade_drain > 0 && <Check checked={centered} onChange={setCentered}>With the metamagic, a Minor Action (+{magic.grade_drain})</Check>}
      {chosen !== null && <Check checked={chosen} onChange={setChosen}>Physical</Check>}
      <Button onClick={() => setLeft(Math.max(0, value - roll(Math.max(0, dice), `Drain of ${drain.what}`).hits))}>
        Resist with {Math.max(0, dice)} dice
      </Button>
      {left !== null && left > 0 && <Button onClick={take}>Take {left} {physical ? "Physical" : "Stun"}</Button>}
      {left === 0 && <Text>No damage</Text>}
      <Button label="Close drain" onClick={done}>Close</Button>
    </div>
  );
}

/** Choosing one of the known spells, and its adjustments. */
function useAdjusted({ magic }: Props) {
  const [id, setId] = useState("");
  const [amp, setAmp] = useState(0);
  const [area, setArea] = useState(0);
  const [hits, setHits] = useState(0);
  const spell = magic.spells.find((s) => s.id === id);
  const left = magic.adjustments - amp - area;
  const choose = (to: string) => {
    setId(to);
    setAmp(0);
    setArea(0);
    setHits(0);
  };
  const fields = spell && (
    <>
      {spell.amp_up && <Count label="Amp up" value={amp} max={amp + left} onChange={setAmp} />}
      {spell.area && <Count label="Increase area" value={area} max={area + left} onChange={setArea} />}
      {spell.drain_per_hit > 0 && <Count label="More net hits used" value={hits} max={20} onChange={setHits} />}
    </>
  );
  const drain = spell ? spell.drain + 2 * amp + area + hits * spell.drain_per_hit : 0;
  return { spell, amp, area, drain, fields, choose };
}

function SpellSelect({ label, magic, value, onChange }: { label: string; magic: Sr6Magic; value: string; onChange: (id: string) => void }) {
  return (
    <select aria-label={label} value={value} onChange={(e) => onChange(e.target.value)} className={FIELD}>
      <option value="">Choose a spell…</option>
      {magic.spells.map((s) => <option key={s.id} value={s.id}>{s.name}</option>)}
    </select>
  );
}

function Cast(props: Own) {
  const { magic, act, roll, resist, sustained, change } = props;
  const { spell, amp, area, drain, fields, choose } = useAdjusted(props);
  const [focus, setFocus] = useState("");
  /** Dice of a lifeless target, and the hits left after those. */
  const [object, setObject] = useState(0);
  const [net, setNet] = useState<number | null>(null);
  const resists = spell && spell.on_objects !== "never" ? object : 0;
  const pick = (id: string) => {
    choose(id);
    setNet(null);
  };
  const radius = spell ? spell.radius + 2 * area : 0;
  const lasts = spell && ["S", "L"].includes(spell.duration);
  const foci = spell && lasts ? canSustain(magic, spell.category, drain) : [];
  const by = foci.some((f) => f.id === focus) ? focus : "";
  const cast = () => {
    if (!spell || spell.pool === null) return;
    const mine = act(spell.pool, spell.name).hits;
    setNet(resists > 0 ? mine - roll(resists, `Object Resistance against ${spell.name}`).hits : null);
    resist(spell.name, drain);
  };
  return (
    <Part title="Cast a spell">
      <div className="flex flex-wrap items-center gap-3">
        <SpellSelect label="Spell to cast" magic={magic} value={spell?.id ?? ""} onChange={pick} />
        {fields}
        {spell && spell.on_objects !== "never" && (
          <ObjectPicker label="Target of the spell" value={object} orAlive={spell.on_objects === "sometimes"} onChange={(n) => { setObject(n); setNet(null); }} />
        )}
        {spell && (
          <Button label="Cast" onClick={cast} disabled={spell.pool === null || (spell.on_objects === "always" && object === 0)}>Cast ({spell.pool ?? 0} dice, drain {drain})</Button>
        )}
        {lasts && foci.length > 0 && (
          <select aria-label="Who sustains it" value={by} onChange={(e) => setFocus(e.target.value)} className={FIELD}>
            <option value="">Sustained by the caster</option>
            {foci.map((f) => <option key={f.id} value={f.id}>{f.name}</option>)}
          </select>
        )}
        {spell && lasts && (
          <Button
            label="Sustain"
            onClick={() => change({ sustained: [...sustained, { name: spell.name, category: spell.category, drain, focus: by }] })}
          >
            Sustain
          </Button>
        )}
      </div>
      {spell && (
        <p className="mt-2 text-xs font-mono text-cyber-text-dim">
          {spellDetails(spell)}
          {amp > 0 && ` · +${amp} damage`}
          {radius > 0 && ` · ${radius} m around the target`}
          {spell.shift && " · the area can be moved with a Minor Action"}
        </p>
      )}
      {net !== null && <p className="mt-2 text-sm text-cyber-green" role="status">{net > 0 ? `${net} net hits` : "The object resists it"}</p>}
    </Part>
  );
}

function Summon(props: Own) {
  const { saved, magic, busy, apply, act, roll, resist } = props;
  const [name, setName] = useState("");
  const [force, setForce] = useState(1);
  const [powers, setPowers] = useState<string[]>([]);
  const [services, setServices] = useState(0);
  const { options, error } = useNames("SR6", SPIRIT);
  const order = { kind: SPIRIT, name, rating: force, quantity: Math.max(1, services), career: true };
  const draft = { ...saved.base, creation_points_spent: 0, nuyen_spent: 0 };
  const offer = useAnswer<{ item: OwnedItem }>("offer_item", name ? { draft, order, holder: null } : null);
  const test = magic.rolls.find((r) => r.name === "Summon");
  // The name ends with the kind.
  const focus = test?.by_kind.find(([kind]) => name.endsWith(kind))?.[1] ?? 0;
  const pool = test && test.pool + focus;
  const total = magic.spirit_force!;
  const item = offer.answer?.item;
  const optional = (item?.data.optionalPowerList ?? []) as string[];
  const most = Math.floor(force / 3);
  const reset = (to: string) => {
    setName(to);
    setPowers([]);
    setServices(0);
  };
  const summon = () => {
    if (pool === undefined) return;
    const mine = act(pool, `Summon ${name}`).hits;
    const against = roll(force * 2, `${name}, Force ${force}`).hits;
    setServices(Math.max(0, mine - against));
    resist(`summoning ${name}`, against);
  };
  const arrive = () => {
    if (!item) return;
    apply([{ ItemAcquired: { item: { ...item, quantity: services, choice: powers.join("; ") }, parent_id: null, nuyen: 0, karma: 0 } }]);
    reset("");
  };
  return (
    <Part title={`Summon a spirit (Force ${total.used} of ${total.available} here)`}>
      <div className="flex flex-wrap items-center gap-3">
        <select aria-label="Spirit" value={name} onChange={(e) => reset(e.target.value)} className={FIELD}>
          <option value="">Choose a spirit…</option>
          {options.map((o) => <option key={o.name}>{o.name}</option>)}
        </select>
        <label className="flex items-center gap-1 text-xs font-mono text-cyber-text-dim">
          Force
          <Stepper name="Force" value={force} min={1} max={12} onChange={(n) => { setForce(n); setPowers([]); }} />
        </label>
        {magic.reagents.length > 0 && <Drams {...props} force={force} what="summoning" />}
        <Button label="Roll to summon" disabled={!name || pool === undefined} onClick={summon}>Summon ({pool ?? 0} dice)</Button>
        <Count label="Services" value={services} max={99} onChange={setServices} />
        <Button disabled={busy || !item || services < 1} onClick={arrive}>It arrives</Button>
      </div>
      {pool === undefined && <p className="text-xs text-cyber-text-dim mt-2">This takes the Conjuring skill.</p>}
      {name && most > 0 && (
        <div className="flex flex-wrap gap-3 mt-2">
          <Text>{most} more power{most > 1 ? "s" : ""}:</Text>
          {optional.map((p) => (
            <Check
              key={p}
              checked={powers.includes(p)}
              disabled={!powers.includes(p) && powers.length >= most}
              onChange={(on) => setPowers(on ? [...powers, p] : powers.filter((x) => x !== p))}
            >
              {p}
            </Check>
          ))}
        </div>
      )}
      <Problem text={error || offer.error} />
    </Part>
  );
}

function Banishing(props: Own) {
  const [force, setForce] = useState(1);
  return (
    <>
      <Count label="Force of the spirit" value={force} min={1} max={12} onChange={setForce} />
      <Drams {...props} force={force} what="banishing" />
    </>
  );
}

function Spirits({ saved, magic, busy, apply, change, roll }: Own) {
  const damage = saved.condition.spirits ?? {};
  return (
    <Part title="Spirits">
      {magic.spirits.map((s) => {
        const services = (quantity: number) =>
          apply([{ ItemChanged: { item_id: s.id, item_name: s.name, change: { quantity }, nuyen: 0, karma: 0 } }]);
        return (
          <div key={s.id} className="bg-cyber-surface border border-cyber-border rounded px-3 py-2 mb-2 space-y-1">
            <div className="flex flex-wrap items-center gap-3 text-sm">
              <span className="flex-1 text-cyber-text">{s.name}, Force {s.force}</span>
              <label className="flex items-center gap-1 text-xs font-mono text-cyber-text-dim">
                Services
                <Stepper name={`services of ${s.name}`} value={s.services} min={0} max={99} disabled={busy} onChange={services} />
              </label>
              <Button
                label={`Send ${s.name} away`}
                disabled={busy}
                onClick={() => apply([{ ItemRemoved: { item_id: s.id, item_name: s.name, nuyen: 0, reason: "Left" } }])}
              >
                Send away
              </Button>
            </div>
            <p className="text-xs font-mono text-cyber-text-dim">
              {s.attributes.map(([name, value]) => `${name} ${value}`).join(" · ")}
            </p>
            <p className="text-xs font-mono text-cyber-text-dim">
              Initiative {s.initiative} + {s.initiative_dice}D6 · astral {s.astral_initiative} + {s.astral_initiative_dice}D6
              {" · "}Defense Rating {s.defense_rating} · {s.monitor} boxes
            </p>
            <div className="flex flex-wrap items-center gap-1">
              {Array.from({ length: s.monitor }).map((_, i) => {
                const filled = i < (damage[s.id] ?? 0);
                return (
                  <button
                    key={i}
                    aria-label={`${s.name} damage ${i + 1}`}
                    onClick={() => change({ spirits: { ...damage, [s.id]: filled ? i : i + 1 } })}
                    className={`w-5 h-5 rounded border ${filled ? "bg-cyber-red/40 border-cyber-red" : "border-cyber-border"}`}
                  />
                );
              })}
              {(damage[s.id] ?? 0) >= s.monitor && <span className="text-xs text-cyber-yellow">Disrupted: it goes back to where it came from.</span>}
            </div>
            {s.attacks.map((a) => (
              <p key={a.name} className="text-xs font-mono text-cyber-text-dim">
                {a.name}: {a.damage}, AR {a.attack_ratings.map((r) => r ?? "—").join("/")}
              </p>
            ))}
            <p className="text-xs text-cyber-text-dim">{s.powers.join(", ")}</p>
            {s.weaknesses.length > 0 && <p className="text-xs text-cyber-yellow">{s.weaknesses.join(", ")}</p>}
            <div className="flex flex-wrap gap-2">
              {s.skills.map(([name, dice]) => (
                <Button key={name} onClick={() => roll(dice, `${s.name}: ${name}`)}>{name} {dice}</Button>
              ))}
            </div>
          </div>
        );
      })}
    </Part>
  );
}

function Prepare(props: Own) {
  const { saved, magic, busy, apply, act, roll, resist } = props;
  const { spell, amp, area, drain, fields, choose } = useAdjusted(props);
  const [trigger, setTrigger] = useState("Command");
  const [reagents, setReagents] = useState(0);
  const [potency, setPotency] = useState(0);
  const pool = magic.rolls.find((r) => r.name === "Make a preparation")?.pool ?? 0;
  // Only its maker can trigger a Health spell (p. 150).
  const triggers = Object.keys(TRIGGERS).filter((t) => spell?.category !== "Health" || t === "Command");
  const by = triggers.includes(trigger) ? trigger : "Command";
  const hours = drain + TRIGGERS[by];
  const value = Math.max(0, hours - reagents);
  const make = () => {
    if (!spell) return;
    if (reagents > 0) apply(spendReagents(magic, reagents));
    setPotency(Math.max(0, act(pool, `Prepare ${spell.name}`).hits - roll(value, "Against the preparation").hits));
    resist(`preparing ${spell.name}`, value);
  };
  const keep = () => {
    const data = saved.base.spells.find((s) => s.id === spell?.id)?.data;
    if (!spell || !data) return;
    const adjusted = { ...data, magic: { ...(data.magic as object | undefined), ampUp: amp, moreArea: area } };
    const item = newItem({ kind: PREPARATION, name: spell.name, rating: potency, choice: by, data: adjusted });
    apply([{ ItemAcquired: { item, parent_id: null, nuyen: 0, karma: 0 } }]);
    choose("");
    setPotency(0);
  };
  return (
    <Part title="Preparations">
      <div className="flex flex-wrap items-center gap-3 mb-2">
        <SpellSelect label="Spell to prepare" magic={magic} value={spell?.id ?? ""} onChange={(id) => { choose(id); setPotency(0); }} />
        <select aria-label="Trigger" value={by} onChange={(e) => setTrigger(e.target.value)} className={FIELD}>
          {triggers.map((t) => <option key={t}>{t}</option>)}
        </select>
        {fields}
        <Count label="Reagents" value={reagents} max={MOST_REAGENTS} onChange={setReagents} />
        {spell && <Button label="Prepare" onClick={make}>Prepare ({pool} dice, drain {value}, {hours} hours)</Button>}
        <Count label="Potency" value={potency} max={99} onChange={setPotency} />
        <Button label="Keep the preparation" disabled={busy || !spell || potency < 1} onClick={keep}>Keep it</Button>
      </div>
      {reagents > 0 && <Problem text={lacking(magic, reagents)} />}
      {magic.preparations.map((p) => (
        <Line
          key={p.id}
          name={p.name}
          details={[
            p.trigger, `Potency ${p.potency}`, `${p.hours} hours at full power`, `${p.range} m`,
            p.damage && `${p.damage} + net hits`, p.radius > 0 && `${p.radius} m around it`,
          ].filter(Boolean).join(" · ")}
        >
          {p.potency > 1 && (
            <Button
              label={`Weaken ${p.name}`}
              disabled={busy}
              onClick={() => apply([{ ItemChanged: { item_id: p.id, item_name: p.name, change: { rating: p.potency - 1 }, nuyen: 0, karma: 0 } }])}
            >
              −1 Potency
            </Button>
          )}
          <Button
            label={`Trigger ${p.name}`}
            disabled={busy}
            onClick={() => {
              roll(p.pool, `${p.name}, prepared`);
              apply([{ ItemRemoved: { item_id: p.id, item_name: p.name, nuyen: 0, reason: "Used" } }]);
            }}
          >
            Trigger ({p.pool} dice)
          </Button>
        </Line>
      ))}
    </Part>
  );
}

function Astral({ magic, act, roll }: Own) {
  const a = magic.astral!;
  const tests: [string, number | null][] = [
    ["Read an aura", a.assensing],
    ["Attack without a weapon", a.unarmed],
    ["Attack with a weapon focus", a.weapon],
    ["Defend", a.defense],
  ];
  return (
    <Part title="Astral plane">
      <p className="text-xs font-mono text-cyber-text-dim mb-2">
        {[
          magic.attack_rating !== null && `Attack Rating ${magic.attack_rating}`,
          `Defense Rating ${a.defense_rating}`,
          a.unarmed_damage !== null && `${a.unarmed_damage} damage without a weapon`,
          a.projection
            ? `Initiative ${a.projection.initiative} + ${a.projection.initiative_dice}D6 · ${a.projection.hours} hours away from the body`
            : "can't leave the body",
        ].filter(Boolean).join(" · ")}
      </p>
      <div className="flex flex-wrap gap-2">
        {tests.map(([name, dice]) => dice !== null && <Button key={name} onClick={() => act(dice, name)}>{name} ({dice})</Button>)}
        <Button onClick={() => roll(a.resist, "Resist astral damage")}>Resist damage ({a.resist})</Button>
      </div>
    </Part>
  );
}
