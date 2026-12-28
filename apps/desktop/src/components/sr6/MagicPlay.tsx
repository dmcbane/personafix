import Why from "../place/Why";
import { useState, type ReactNode } from "react";
import type { ComputedCharacter, Condition, LedgerEvent, OwnedItem, Sr6Magic, Sr6Ritual, Sr6Spell, Sustained } from "../../store/types";
import type { RollResult } from "../DiceRoller";
import { newItem, PREPARATION, SPIRIT } from "../magic/owner";
import { Button, Check, Count, FIELD, Line, Problem, Stepper, Text, useAnswer, useNames } from "../magic/parts";
import { lacking, spendReagents } from "./drams";
import { hurt } from "./damage";
import { gainEdge, noMoreEdge } from "./edgeRules";
import BreakDown from "./BreakDown";
import Enchant from "./Enchant";
import { canSustain, FOCUS, powerDetails, powerShown, ritualDetails, SPELL, spellDetails, sustainPenalty, triggerShown } from "./magicText";
import ObjectPicker from "./ObjectPicker";
import Reagents from "./Reagents";
import { Reminders } from "./Traits";
import { initiativeText } from "./ui";
import { anything, codes, name as shown, said, t, tIn, tn } from "../../lang";
import { useScene } from "../../store/scene";

/** What sets a preparation off, with the drain it adds (p. 150). */
const TRIGGERS: Record<string, number> = { Command: 2, Contact: 1, Time: 2 };
const CRITTER_POWER = "critterpowers/powers";
/** Drams of reagents that lower the drain of a preparation. */
const MOST_REAGENTS = 2;

interface Props {
  saved: ComputedCharacter;
  magic: Sr6Magic;
  wounds: number;
  /** Dice that states leave to resisting, though they take them from actions. */
  resisting: number;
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
  const around = useScene().extra("magic");
  const [drain, setDrain] = useState<Drain | null>(null);
  const sustained = saved.condition.sustained ?? [];
  const penalty = sustainPenalty(magic, sustained);
  /** Rolls an action, which wounds and sustained spells hinder. */
  const act = (pool: number, label: string) => roll(Math.max(0, pool + wounds + penalty + around), label);
  const resist = (what: string, value: number, dice = magic.drain ?? 0, physical: boolean | null = null) =>
    setDrain((last) => ({ what, value, dice, physical, key: (last?.key ?? 0) + 1 }));
  const focusShown = (id: string) => {
    const focus = magic.foci.find((f) => f.id === id);
    return focus ? shown(FOCUS, focus.name) : t("a focus that is gone");
  };
  const own = { ...props, act, resist, sustained };
  const drainOfPower = magic.powers.filter((p) => p.roll !== null || p.drain > 0);
  return (
    <div className="mt-4 bg-cyber-card border border-cyber-border rounded-lg p-4 space-y-3">
      <div className="flex flex-wrap items-baseline gap-4">
        <h2 className="text-sm font-semibold text-cyber-heading font-mono">// {t("Magic")}</h2>
        <Text>{magic.grade > 0 ? t("Magic {magic}, grade {grade}", { magic: magic.magic, grade: magic.grade }) : t("Magic {magic}", { magic: magic.magic })}</Text>
        {magic.drain !== null && <Button onClick={() => resist(t("something else"), 0, undefined, false)}>{t("Resist other drain")}</Button>}
        {penalty < 0 && <span className="text-xs font-mono text-cyber-red">{t("{penalty} dice for sustained spells", { penalty })}</span>}
      </div>
      {magic.problems.map((p) => <Problem key={p.english} text={said(p)} />)}
      {drain && <Resist {...props} key={drain.key} drain={drain} done={() => setDrain(null)} />}
      {magic.spells.some((s) => s.pool !== null) && <Cast {...own} />}
      {sustained.length > 0 && (
        <Part title={t("Sustained spells")}>
          {sustained.map((s, i) => (
            <Line key={i} about={{ kinds: SPELL, name: s.name }} name={shown(SPELL, s.name)} details={s.focus ? t("by {focus}", { focus: focusShown(s.focus) }) : ""}>
              <Button label={t("Drop {name}", { name: shown(SPELL, s.name) })} onClick={() => change({ sustained: sustained.filter((_, n) => n !== i) })}>{t("Drop")}</Button>
            </Line>
          ))}
        </Part>
      )}
      {magic.rituals.some((r) => r.pool !== null) && (
        <Part title={t("Rituals")}>
          {magic.rituals.map((r) => <Ritual key={r.id} ritual={r} {...own} />)}
        </Part>
      )}
      {magic.rolls.length > 0 && (
        <Part title={t("Tests")}>
          {magic.rolls.map((r) => (
            <Line key={r.name} name={anything(r.name)} details={r.notes.map((n) => said(n)).join(" · ")}>
              <Button onClick={() => act(r.pool, anything(r.name))}>{t("Roll {n}", { n: r.pool })}</Button>
              {r.name === "Banish" && magic.reagents.length > 0 && <Banishing {...own} />}
              {r.name === "Banish" && <Button label={t("Drain of banishing")} onClick={() => resist(t("banishing"), 0)}>{t("Drain")}</Button>}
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
        <Part title={t("Adept powers")}>
          {drainOfPower.map((p) => (
            <Line key={p.name} about={{ kinds: "powers/powers", name: p.name }} name={powerShown(p.name)} details={powerDetails(p)}>
              {p.roll !== null && <Button label={t("Use {name}", { name: powerShown(p.name) })} onClick={() => act(p.roll!, powerShown(p.name))}>{t("Roll {n}", { n: p.roll })}</Button>}
              {p.drain > 0 && (
                <Button label={t("Drain of {name}", { name: powerShown(p.name) })} onClick={() => resist(powerShown(p.name), p.drain, magic.power_drain ?? 0)}>{t("Drain")}</Button>
              )}
            </Line>
          ))}
        </Part>
      )}
      {magic.foci.some((f) => f.bonded) && (
        <Part title={t("Foci")}>
          {magic.foci.filter((f) => f.bonded).map((f) => (
            <Line key={f.id} about={{ kinds: FOCUS, name: f.name }} name={shown(FOCUS, f.name)}>
              <Check
                checked={f.active}
                disabled={busy}
                onChange={(active) => apply([{ ItemChanged: { item_id: f.id, item_name: f.name, change: { active }, nuyen: 0, karma: 0 } }])}
              >
                {t("On")}
              </Check>
            </Line>
          ))}
        </Part>
      )}
      {magic.astral && <Astral {...own} />}
      <Why test="magic" />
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
  const name = shown(SPELL, r.name);
  const lead = () => {
    setHits(act(r.pool!, name).hits);
    apply(spendReagents(magic, drams));
  };
  // The hits that sealed it decide between Stun and Physical (p. 144).
  const drain = () =>
    resist(name, Math.max(2, roll(r.drain_dice, t("Drain of {name}", { name })).hits - more), undefined, hits > magic.magic);
  const short = lacking(magic, drams);
  return (
    <Line about={{ kinds: SPELL, name: r.name }} name={name} details={ritualDetails(r)}>
      {r.pool !== null && <Count label={t("More reagents for {name}", { name })} value={more} max={20} onChange={setMore} />}
      {r.pool !== null && <Button label={t("Lead {name}", { name })} disabled={busy} onClick={lead}>{t("Lead")}</Button>}
      <Button label={t("Drain of {name}", { name })} onClick={drain}>{t("Drain")}</Button>
      {r.pool !== null && short && <span className="w-full text-xs text-cyber-yellow">{short}</span>}
      <Told of={r} />
    </Line>
  );
}

/** What a spell or ritual does, in short. */
function Told({ of }: { of: Pick<Sr6Spell, "against" | "effect"> }) {
  if (!of.against.english && !of.effect.english) return null;
  return (
    <p className="mt-1 w-full text-xs text-cyber-text-dim" data-told>
      {of.against.english && <>{t("Against it: {test}", { test: said(of.against) })}{of.effect.english && " · "}</>}
      {of.effect.english && said(of.effect)}
    </p>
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
    <Button label={t("Reagents for {what}", { what })} disabled={busy || none !== ""} onClick={spend}>{tn(force, "{n} dram for 1 Edge", "{n} drams for 1 Edge")}</Button>
  );
}

/** Rolls against drain, and fills the boxes that are left. */
function Resist({ saved, magic, wounds, resisting, busy, apply, change, roll, drain, done }: Props & { drain: Drain; done: () => void }) {
  const [value, setValue] = useState(drain.value);
  const [centered, setCentered] = useState(false);
  const [left, setLeft] = useState<number | null>(null);
  const [chosen, setChosen] = useState(drain.physical);
  const [soaking, setSoaking] = useState(false);
  // By an optional rule, for spells and spirits (Companion p. 148).
  const soaks = magic.dram_soaks && drain.physical === null;
  // What is left of most drain does Physical damage if it is above Magic (p. 132, 147, 150).
  const physical = chosen ?? (left !== null && left > magic.magic);
  const take = () => {
    if (left === null) return;
    change(hurt(saved, left, physical));
    done();
  };
  const resist = () => {
    const dram = soaking ? 1 : 0;
    if (dram > 0) apply(spendReagents(magic, dram));
    setLeft(Math.max(0, value - dram - roll(Math.max(0, dice), t("Drain of {name}", { name: drain.what })).hits));
    setSoaking(false);
  };
  const around = useScene().extra("drain");
  const dice = drain.dice + around + wounds + resisting + (centered ? magic.grade_drain : 0);
  return (
    <div className="border border-cyber-yellow/50 rounded p-3 flex flex-wrap items-center gap-3" aria-label={t("Drain")}>
      <span className="text-sm text-cyber-yellow">{t("Drain of {name}", { name: drain.what })}</span>
      <Count label={t("Drain")} value={value} max={99} onChange={(n) => { setValue(n); setLeft(null); }} />
      {magic.grade_drain > 0 && <Check checked={centered} onChange={setCentered}>{t("With the metamagic, a Minor Action (+{n})", { n: magic.grade_drain })}</Check>}
      {chosen !== null && <Check checked={chosen} onChange={setChosen}>{t("Physical")}</Check>}
      {soaks && (
        <Check checked={soaking} disabled={busy || lacking(magic, 1) !== ""} onChange={setSoaking}>{t("A dram of reagents for a hit")}</Check>
      )}
      <Button onClick={resist}>
        {t("Resist with {dice} dice", { dice: Math.max(0, dice) })}
      </Button>
      {left !== null && left > 0 && <Button onClick={take}>{t("Take {left} {type}", { left, type: physical ? t("Physical") : t("Stun") })}</Button>}
      {left === 0 && <Text>{t("No damage")}</Text>}
      <Button label={t("Close drain")} onClick={done}>{t("Close")}</Button>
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
      {spell.amp_up && <Count label={t("Amp up")} value={amp} max={amp + left} onChange={setAmp} />}
      {spell.area && <Count label={t("Increase area")} value={area} max={area + left} onChange={setArea} />}
      {spell.drain_per_hit > 0 && <Count label={t("More net hits used")} value={hits} max={20} onChange={setHits} />}
    </>
  );
  const drain = spell ? spell.drain + 2 * amp + area + hits * spell.drain_per_hit : 0;
  return { spell, amp, area, drain, fields, choose };
}

function SpellSelect({ label, magic, value, onChange }: { label: string; magic: Sr6Magic; value: string; onChange: (id: string) => void }) {
  return (
    <select aria-label={label} value={value} onChange={(e) => onChange(e.target.value)} className={FIELD}>
      <option value="">{t("Choose a spell…")}</option>
      {magic.spells.map((s) => <option key={s.id} value={s.id}>{shown(SPELL, s.name)}</option>)}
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
    const name = shown(SPELL, spell.name);
    const mine = act(spell.pool, name).hits;
    setNet(resists > 0 ? mine - roll(resists, t("Object Resistance against {name}", { name })).hits : null);
    resist(name, drain);
  };
  return (
    <Part title={t("Cast a spell")}>
      <div className="flex flex-wrap items-center gap-3">
        <SpellSelect label={t("Spell to cast")} magic={magic} value={spell?.id ?? ""} onChange={pick} />
        {fields}
        {spell && spell.on_objects !== "never" && (
          <ObjectPicker label={t("Target of the spell")} value={object} orAlive={spell.on_objects === "sometimes"} onChange={(n) => { setObject(n); setNet(null); }} />
        )}
        {spell && (
          <Button label={t("Cast")} onClick={cast} disabled={spell.pool === null || (spell.on_objects === "always" && object === 0)}>{t("Cast ({pool} dice, drain {drain})", { pool: spell.pool ?? 0, drain })}</Button>
        )}
        {lasts && foci.length > 0 && (
          <select aria-label={t("Who sustains it")} value={by} onChange={(e) => setFocus(e.target.value)} className={FIELD}>
            <option value="">{t("Sustained by the caster")}</option>
            {foci.map((f) => <option key={f.id} value={f.id}>{shown(FOCUS, f.name)}</option>)}
          </select>
        )}
        {spell && lasts && (
          <Button
            label={t("Sustain")}
            onClick={() => change({ sustained: [...sustained, { name: spell.name, category: spell.category, drain, focus: by }] })}
          >
            {t("Sustain")}
          </Button>
        )}
      </div>
      {spell && (
        <p className="mt-2 text-xs font-mono text-cyber-text-dim">
          {spellDetails(spell)}
          {amp > 0 && ` · ${t("+{n} damage", { n: amp })}`}
          {radius > 0 && ` · ${t("{n} m around the target", { n: radius })}`}
          {spell.shift && ` · ${t("the area can be moved with a Minor Action")}`}
        </p>
      )}
      {spell && <Told of={spell} />}
      {net !== null && <p className="mt-2 text-sm text-cyber-green" role="status">{net > 0 ? t("{net} net hits", { net }) : t("The object resists it")}</p>}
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
    const mine = act(pool, t("Summon {name}", { name: shown(SPIRIT, name) })).hits;
    const against = roll(force * 2, t("{name}, Force {force}", { name: shown(SPIRIT, name), force })).hits;
    setServices(Math.max(0, mine - against));
    resist(t("summoning {name}", { name: shown(SPIRIT, name) }), against);
  };
  const arrive = () => {
    if (!item) return;
    apply([{ ItemAcquired: { item: { ...item, quantity: services, choice: powers.join("; ") }, parent_id: null, nuyen: 0, karma: 0 } }]);
    reset("");
  };
  return (
    <Part title={t("Summon a spirit (Force {used} of {available} here)", { used: total.used, available: total.available })}>
      <div className="flex flex-wrap items-center gap-3">
        <select aria-label={t("Spirit")} value={name} onChange={(e) => reset(e.target.value)} className={FIELD}>
          <option value="">{t("Choose a spirit…")}</option>
          {options.map((o) => <option key={o.name} value={o.name}>{shown(SPIRIT, o.name)}</option>)}
        </select>
        <label className="flex items-center gap-1 text-xs font-mono text-cyber-text-dim">
          {t("Force")}
          <Stepper name={t("Force")} value={force} min={1} max={12} onChange={(n) => { setForce(n); setPowers([]); }} />
        </label>
        {magic.reagents.length > 0 && <Drams {...props} force={force} what={t("summoning")} />}
        <Button label={t("Roll to summon")} disabled={!name || pool === undefined} onClick={summon}>{t("Summon ({pool} dice)", { pool: pool ?? 0 })}</Button>
        <Count label={t("Services")} value={services} max={99} onChange={setServices} />
        <Button disabled={busy || !item || services < 1} onClick={arrive}>{t("It arrives")}</Button>
      </div>
      {pool === undefined && <p className="text-xs text-cyber-text-dim mt-2">{t("This takes the Conjuring skill.")}</p>}
      {name && most > 0 && (
        <div className="flex flex-wrap gap-3 mt-2">
          <Text>{tn(most, "{n} more power:", "{n} more powers:")}</Text>
          {optional.map((p) => (
            <Check
              key={p}
              checked={powers.includes(p)}
              disabled={!powers.includes(p) && powers.length >= most}
              onChange={(on) => setPowers(on ? [...powers, p] : powers.filter((x) => x !== p))}
            >
              {shown(CRITTER_POWER, p)}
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
      <Count label={t("Force of the spirit")} value={force} min={1} max={12} onChange={setForce} />
      <Drams {...props} force={force} what={t("banishing")} />
    </>
  );
}

function Spirits({ saved, magic, busy, apply, change, roll }: Own) {
  const damage = saved.condition.spirits ?? {};
  const powersShown = (all: string[]) => all.map((p) => shown(CRITTER_POWER, p)).join(", ");
  return (
    <Part title={t("Spirits")}>
      {magic.spirits.map((s) => {
        const name = shown(SPIRIT, s.name);
        const services = (quantity: number) =>
          apply([{ ItemChanged: { item_id: s.id, item_name: s.name, change: { quantity }, nuyen: 0, karma: 0 } }]);
        return (
          <div key={s.id} className="bg-cyber-surface border border-cyber-border rounded px-3 py-2 mb-2 space-y-1">
            <div className="flex flex-wrap items-center gap-3 text-sm">
              <span className="flex-1 text-cyber-text">{t("{name}, Force {force}", { name, force: s.force })}</span>
              <label className="flex items-center gap-1 text-xs font-mono text-cyber-text-dim">
                {t("Services")}
                <Stepper name={t("services of {name}", { name })} value={s.services} min={0} max={99} disabled={busy} onChange={services} />
              </label>
              <Button
                label={t("Send {name} away", { name })}
                disabled={busy}
                onClick={() => apply([{ ItemRemoved: { item_id: s.id, item_name: s.name, nuyen: 0, reason: "Left" } }])}
              >
                {t("Send away")}
              </Button>
            </div>
            <p className="text-xs font-mono text-cyber-text-dim">
              {s.attributes.map(([attribute, value]) => `${anything(attribute)} ${value}`).join(" · ")}
            </p>
            <p className="text-xs font-mono text-cyber-text-dim">
              {[
                t("Initiative {initiative}", { initiative: initiativeText(s.initiative, s.initiative_dice) }),
                t("astral {initiative}", { initiative: initiativeText(s.astral_initiative, s.astral_initiative_dice) }),
                t("Defense Rating {rating}", { rating: s.defense_rating }),
                t("{n} boxes", { n: s.monitor }),
              ].join(" · ")}
            </p>
            <div className="flex flex-wrap items-center gap-1">
              {Array.from({ length: s.monitor }).map((_, i) => {
                const filled = i < (damage[s.id] ?? 0);
                return (
                  <button
                    key={i}
                    aria-label={t("{name} damage {n}", { name, n: i + 1 })}
                    onClick={() => change({ spirits: { ...damage, [s.id]: filled ? i : i + 1 } })}
                    className={`w-5 h-5 rounded border ${filled ? "bg-cyber-red/40 border-cyber-red" : "border-cyber-border"}`}
                  />
                );
              })}
              {(damage[s.id] ?? 0) >= s.monitor && <span className="text-xs text-cyber-yellow">{t("Disrupted: it goes back to where it came from.")}</span>}
            </div>
            {s.attacks.map((a) => (
              <p key={a.name} className="text-xs font-mono text-cyber-text-dim">
                {anything(a.name)}: {codes("damage", a.damage)}, {tIn("attack rating", "AR")} {a.attack_ratings.map((r) => r ?? "—").join("/")}
              </p>
            ))}
            <p className="text-xs text-cyber-text-dim">{powersShown(s.powers)}</p>
            {s.weaknesses.length > 0 && <p className="text-xs text-cyber-yellow">{powersShown(s.weaknesses)}</p>}
            <div className="flex flex-wrap gap-2">
              {s.skills.map(([skill, dice]) => (
                <Button key={skill} onClick={() => roll(dice, `${name}: ${shown("skills/skills", skill)}`)}>{shown("skills/skills", skill)} {dice}</Button>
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
  /** By an optional rule several are made at once, and each has its own drain (Companion p. 148). */
  const [many, setMany] = useState(1);
  const [undrained, setUndrained] = useState(0);
  const pool = magic.rolls.find((r) => r.name === "Make a preparation")?.pool ?? 0;
  // Only its maker can trigger a Health spell (p. 150).
  const triggers = Object.keys(TRIGGERS).filter((o) => spell?.category !== "Health" || o === "Command");
  const by = triggers.includes(trigger) ? trigger : "Command";
  const hours = drain + TRIGGERS[by];
  const value = Math.max(0, hours - reagents);
  const make = () => {
    if (!spell) return;
    if (reagents > 0) apply(spendReagents(magic, reagents * many));
    setPotency(Math.max(0, act(pool, t("Prepare {name}", { name: shown(SPELL, spell.name) })).hits - roll(value, t("Against the preparation")).hits));
    drained(many);
  };
  const drained = (of: number) => {
    if (!spell) return;
    resist(t("preparing {name}", { name: shown(SPELL, spell.name) }), value);
    setUndrained(of - 1);
  };
  const keep = () => {
    const data = saved.base.spells.find((s) => s.id === spell?.id)?.data;
    if (!spell || !data) return;
    const adjusted = { ...data, magic: { ...(data.magic as object | undefined), ampUp: amp, moreArea: area } };
    const made = () => newItem({ kind: PREPARATION, name: spell.name, rating: potency, choice: by, data: adjusted });
    apply(Array.from({ length: many }, () => ({ ItemAcquired: { item: made(), parent_id: null, nuyen: 0, karma: 0 } })));
    choose("");
    setUndrained(0);
    setPotency(0);
  };
  return (
    <Part title={t("Preparations")}>
      <div className="flex flex-wrap items-center gap-3 mb-2">
        <SpellSelect label={t("Spell to prepare")} magic={magic} value={spell?.id ?? ""} onChange={(id) => { choose(id); setPotency(0); }} />
        <select aria-label={t("Trigger")} value={by} onChange={(e) => setTrigger(e.target.value)} className={FIELD}>
          {triggers.map((o) => <option key={o} value={o}>{triggerShown(o)}</option>)}
        </select>
        {fields}
        <Count label={magic.batch > 1 ? t("Reagents for each") : t("Reagents")} value={reagents} max={MOST_REAGENTS} onChange={setReagents} />
        {magic.batch > 1 && <Count label={t("Preparations at once")} value={many} min={1} max={magic.batch} onChange={(n) => { setMany(n); setPotency(0); setUndrained(0); }} />}
        {spell && <Button label={t("Prepare")} onClick={make}>{t("Prepare ({pool} dice, drain {value}, {hours} hours)", { pool, value, hours })}</Button>}
        <Count label={t("Potency")} value={potency} max={99} onChange={setPotency} />
        {undrained > 0 && <Button onClick={() => drained(undrained)}>{t("Drain of the next, {n} left", { n: undrained })}</Button>}
        <Button label={t("Keep the preparation")} disabled={busy || !spell || potency < 1} onClick={keep}>{t("Keep it")}</Button>
      </div>
      {reagents > 0 && <Problem text={lacking(magic, reagents * many)} />}
      {magic.preparations.map((p) => (
        <Line
          key={p.id}
          name={shown(SPELL, p.name)}
          details={[
            triggerShown(p.trigger), t("Potency {n}", { n: p.potency }), t("{hours} hours at full power", { hours: p.hours }), t("{n} m", { n: p.range }),
            p.damage && t("{damage} + net hits", { damage: codes("damage", p.damage) }), p.radius > 0 && t("{n} m around it", { n: p.radius }),
          ].filter(Boolean).join(" · ")}
        >
          {p.potency > 1 && (
            <Button
              label={t("Weaken {name}", { name: shown(SPELL, p.name) })}
              disabled={busy}
              onClick={() => apply([{ ItemChanged: { item_id: p.id, item_name: p.name, change: { rating: p.potency - 1 }, nuyen: 0, karma: 0 } }])}
            >
              {t("−1 Potency")}
            </Button>
          )}
          <Button
            label={t("Trigger {name}", { name: shown(SPELL, p.name) })}
            disabled={busy}
            onClick={() => {
              roll(p.pool, t("{name}, prepared", { name: shown(SPELL, p.name) }));
              apply([{ ItemRemoved: { item_id: p.id, item_name: p.name, nuyen: 0, reason: "Used" } }]);
            }}
          >
            {t("Trigger ({pool} dice)", { pool: p.pool })}
          </Button>
        </Line>
      ))}
    </Part>
  );
}

function Astral({ magic, act, roll }: Own) {
  const a = magic.astral!;
  const tests: [string, number | null][] = [
    [t("Read an aura"), a.assensing],
    [t("Attack without a weapon"), a.unarmed],
    [t("Attack with a weapon focus"), a.weapon],
    [t("Defend"), a.defense],
  ];
  return (
    <Part title={t("Astral plane")}>
      <p className="text-xs font-mono text-cyber-text-dim mb-2">
        {[
          magic.attack_rating !== null && t("Attack Rating {rating}", { rating: magic.attack_rating }),
          t("Defense Rating {rating}", { rating: a.defense_rating }),
          a.unarmed_damage !== null && t("{damage} damage without a weapon", { damage: a.unarmed_damage }),
          a.projection
            ? `${t("Initiative {initiative}", { initiative: initiativeText(a.projection.initiative, a.projection.initiative_dice) })} · ${t("{hours} hours away from the body", { hours: a.projection.hours })}`
            : t("can't leave the body"),
        ].filter(Boolean).join(" · ")}
      </p>
      <div className="flex flex-wrap gap-2">
        {tests.map(([name, dice]) => dice !== null && <Button key={name} onClick={() => act(dice, name)}>{name} ({dice})</Button>)}
        <Button onClick={() => roll(a.resist, t("Resist astral damage"))}>{t("Resist damage ({dice})", { dice: a.resist })}</Button>
      </div>
    </Part>
  );
}
