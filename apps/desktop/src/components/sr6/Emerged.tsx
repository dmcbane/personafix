import { useState } from "react";
import type { Condition, LedgerEvent, OwnedItem, Sr6Form, Sr6MatrixState, Sr6Resonance, Sr6Sprite } from "../../store/types";
import type { Props } from "./Matrix";
import { useResonanceList } from "./Resonance";
import { button, field, pageShown, Stepper, testShown } from "./ui";
import { k, name as shown, said, t, tn } from "../../lang";

const small = "text-xs font-mono text-cyber-text-dim";
const heading = "text-xs font-mono text-cyber-heading";
const POWER = "critterpowers/powers";
const FORM = "complexforms/complexforms";
const SPRITE = "streams/spirits";
/** More hits, boxes or levels than this are a slip of the finger. */
const MOST = 99;

interface Parts extends Props {
  resonance: Sr6Resonance;
  /** Saves it, and works out what follows. */
  set: (part: Partial<Sr6MatrixState>) => void;
  /** Only writes it down. */
  later: (part: Partial<Sr6MatrixState>) => void;
}

function Count({ name, value, least = 0, onChange }: { name: string; value: number; least?: number; onChange: (n: number) => void }) {
  return (
    <label className="flex items-center gap-1">
      {name}
      <input
        type="number"
        aria-label={name}
        min={least}
        max={MOST}
        value={value}
        onChange={(e) => onChange(Math.min(MOST, Math.max(least, Math.round(Number(e.target.value)))))}
        className={`${field} w-14`}
      />
    </label>
  );
}

interface Fade { what: string; value: number; pool: number }

/** Resists fading, and marks what is left. */
function Fading({ fade, resonance, saved, change, onRoll, done }: {
  fade: Fade;
  resonance: number;
  saved: Props["saved"];
  change: (part: Partial<Condition>) => void;
  onRoll: Props["onRoll"];
  done: () => void;
}) {
  const [hits, setHits] = useState(0);
  const left = Math.max(0, fade.value - hits);
  // p. 189
  const physical = left > resonance;
  const [filled, boxes] = physical
    ? [saved.condition.physical, saved.physical_condition_monitor]
    : [saved.condition.stun, saved.stun_condition_monitor];
  const over = filled + left - boxes;
  const take = () => {
    if (left > 0) change({ [physical ? "physical" : "stun"]: Math.min(boxes, filled + left) });
    done();
  };
  return (
    <div className="flex flex-wrap items-center gap-3 border border-cyber-yellow/40 rounded px-3 py-2 text-xs font-mono text-cyber-text">
      <span>{t("Fading {value} from {what}", { value: fade.value, what: fade.what })}</span>
      <button onClick={() => onRoll(fade.pool, t("Resist fading ({pool})", { pool: fade.pool }))} className={button}>{t("Resist: {pool} dice", { pool: fade.pool })}</button>
      <Count name={t("Hits against fading")} value={hits} onChange={setHits} />
      <button onClick={take} aria-label={t("Take fading")} className={button}>
        {left > 0 ? t("Take {left} {type}", { left, type: physical ? t("Physical") : t("Stun") }) : t("None left")}
      </button>
      {over > 0 && <span className="text-cyber-red">{t("{over} more than the monitor holds.", { over })}</span>}
    </div>
  );
}

const DURATIONS: Record<string, string> = { I: k("at once"), S: k("sustained"), P: k("permanent") };

function Form({ form: f, wounds = 0, saved, busy, set, onRoll, onFade }: Parts & { form: Sr6Form; onFade?: () => void }) {
  const [picked, setPicked] = useState<string[]>([]);
  const [hits, setHits] = useState(0);
  const { sustained } = saved.condition.sr6_matrix;
  const name = shown(FORM, f.name);
  const lasting = sustained.find((s) => s.form === f.id);
  const others = sustained.filter((s) => s.form !== f.id);
  const extra = f.specializations.filter((s) => picked.includes(s.name)).reduce((sum, s) => sum + s.bonus, 0);
  const pool = f.pool === null ? null : Math.max(0, f.pool + extra + wounds);
  return (
    <div className="border-t border-cyber-border py-1.5" data-form={f.id}>
      <div className={`flex flex-wrap items-center gap-x-3 gap-y-1 ${small}`}>
        <span className="flex-1 text-sm text-cyber-text">{name}</span>
        <span>{t(DURATIONS[f.duration] ?? f.duration)}</span>
        {f.test && (pool === null
          ? <span className="text-cyber-yellow">{t("no dice")}</span>
          : <button disabled={pool === 0} aria-label={t("Roll {name}", { name })} onClick={() => onRoll(pool, `${name} (${pool})`)} className={button}>{t("{dice} dice", { dice: pool })}</button>)}
        {f.fade === null
          ? <span>{t("no fading given")}</span>
          : onFade
            ? <button aria-label={t("Fading of {name}", { name })} onClick={onFade} className={button}>{t("Fading {value}", { value: f.fade })}</button>
            : <span>{t("Fading {value}", { value: f.fade })}</span>}
      </div>
      <div className={`flex flex-wrap items-center gap-x-3 gap-y-1 ${small}`}>
        {f.test && <span>{testShown(f.test)}{f.threshold !== null && ` (${f.threshold})`}{f.against && ` ${t("against {what}", { what: testShown(f.against) })}`}</span>}
        <span>{said(f.summary)}</span>
        <span>{pageShown(f.page)}</span>
        {f.pool !== null && f.specializations.map((s) => (
          <label key={s.name} className="flex items-center gap-1 text-cyber-blue">
            <input
              type="checkbox"
              checked={picked.includes(s.name)}
              onChange={() => setPicked((p) => (p.includes(s.name) ? p.filter((n) => n !== s.name) : [...p, s.name]))}
            />
            {shown("skills/specs", s.name)} +{s.bonus}
          </label>
        ))}
        {f.duration === "S" && onFade && (lasting ? (
          <>
            <span className="text-cyber-green">{f.counts_hits ? t("lasts, {hits} hits", { hits: lasting.hits }) : t("lasts")}</span>
            <label className="flex items-center gap-1">
              <input
                type="checkbox"
                checked={lasting.by_sprite}
                disabled={busy}
                onChange={(e) => set({ sustained: [...others, { ...lasting, by_sprite: e.target.checked }] })}
              />
              {t("a sprite sustains it")}
            </label>
            <button disabled={busy} aria-label={t("End {name}", { name })} onClick={() => set({ sustained: others })} className={button}>{t("End")}</button>
          </>
        ) : (
          <>
            {f.counts_hits && <Count name={f.threshold !== null ? t("Net hits") : t("Hits")} value={hits} onChange={setHits} />}
            <button
              disabled={busy}
              aria-label={t("Sustain {name}", { name })}
              onClick={() => set({ sustained: [...sustained, { form: f.id, hits, by_sprite: false }] })}
              className={button}
            >
              {t("Sustain")}
            </button>
          </>
        ))}
      </div>
    </div>
  );
}

/** The hits of a test of Tasking and of the sprite. `what`: in the player's language. */
function Hits({ what, net, own, setNet, setOwn, children }: {
  what: string; net: number; own: number; setNet: (n: number) => void; setOwn: (n: number) => void; children: React.ReactNode;
}) {
  return (
    <>
      <Count name={t("Net hits of {what}", { what })} value={net} onChange={setNet} />
      <Count name={t("Hits of the sprite against {what}", { what })} value={own} onChange={setOwn} />
      {children}
    </>
  );
}

const changed = (s: Sr6Sprite, change: object): LedgerEvent => ({
  ItemChanged: { item_id: s.id, item_name: s.name, change, nuyen: 0, karma: 0 },
});

/** Dice for Tasking + Resonance, and a list to choose a specialization from. */
function useTasking(resonance: Sr6Resonance, wounds: number) {
  const [special, setSpecial] = useState("");
  const bonus = resonance.specializations.find((s) => s.name === special)?.bonus ?? 0;
  const tasking = resonance.tasking === null ? null : Math.max(0, resonance.tasking + bonus + wounds);
  const list = resonance.specializations.length > 0 && (
    <select aria-label={t("Specialization of Tasking")} value={special} onChange={(e) => setSpecial(e.target.value)} className={field}>
      <option value="">{t("no specialization")}</option>
      {resonance.specializations.map((s) => <option key={s.name} value={s.name}>{shown("skills/specs", s.name)}</option>)}
    </select>
  );
  return { tasking, list };
}

function Sprite({ sprite: s, wounds = 0, saved, busy, apply, change, later, onRoll, resonance, onFade }: Parts & {
  sprite: Sr6Sprite;
  onFade: (value: number) => void;
}) {
  const name = shown(SPRITE, s.name);
  const [registering, setRegistering] = useState(false);
  const { tasking, list } = useTasking(resonance, wounds);
  const [net, setNet] = useState(0);
  const [own, setOwn] = useState(0);
  const state = saved.condition.sr6_matrix;
  const damage = saved.condition.matrix[s.id] ?? 0;
  // A box in three takes a die, as from everything with a Matrix monitor (p. 174).
  const dice = Math.max(0, s.pool - Math.floor(damage / 3));
  const score = state.sprites[s.id] ?? 0;
  const watched = (value: number) => later({ sprites: { ...state.sprites, [s.id]: Math.max(0, value) } });
  const full = resonance.sprites.filter((o) => o.registered).length >= resonance.resonance;
  const finish = () => {
    if (net > 0) {
      const now = { ...saved.condition, sr6_matrix: { ...state, sprites: { ...state.sprites, [s.id]: 0 } } };
      apply([changed(s, { bonded: true, quantity: s.tasks + net }), { ConditionChanged: { now } }]);
    }
    // p. 191: 2 for each hit, and never less than 2
    onFade(Math.max(2, 2 * own));
    setRegistering(false);
  };
  const leave = () =>
    apply([{ ItemRemoved: { item_id: s.id, item_name: s.name, nuyen: 0, reason: "Back in the Resonance" } }]);
  return (
    <div className="bg-cyber-surface border border-cyber-border rounded px-3 py-2 space-y-1" data-sprite={s.id}>
      <div className={`flex flex-wrap items-center gap-x-4 gap-y-1 ${small}`}>
        <span className="flex-1 text-sm text-cyber-text">{t("{name}, level {level}", { name, level: s.level })}</span>
        <span>{s.registered ? t("registered") : t("gone after {hours} hours", { hours: 2 * s.level })}</span>
        <Stepper name={t("tasks of {name}", { name })} unit={t("tasks")} value={s.tasks} canRaise={!busy} onChange={(by) => apply([changed(s, { quantity: s.tasks + by })])} />
        <button disabled={busy} onClick={leave} aria-label={t("Release {name}", { name })} className="text-cyber-red hover:underline">{t("Release")}</button>
      </div>
      <div className={`flex flex-wrap items-center gap-x-4 gap-y-1 ${small}`}>
        <span>{t("A/S/D/F")} {s.attributes.join("/")}</span>
        <span>{t("Initiative {score} + {dice}d6", { score: s.initiative, dice: s.initiative_dice })}</span>
        <span className="flex items-center gap-1">
          {Array.from({ length: s.condition_monitor }).map((_, i) => (
            <button
              key={i}
              aria-label={t("{name}: Matrix damage box {n}", { name, n: i + 1 })}
              onClick={() => change?.({ matrix: { ...saved.condition.matrix, [s.id]: damage === i + 1 ? i : i + 1 } })}
              className={`w-4 h-4 rounded border ${i < damage ? "bg-cyber-red/40 border-cyber-red" : "border-cyber-border"}`}
            />
          ))}
        </span>
        <span className="flex items-center gap-1">
          {t("Overwatch {score}", { score })}
          {[-1, 1].map((by) => (
            <button key={by} aria-label={t("Overwatch Score of {name} {by}", { name, by: `${by > 0 ? "+" : ""}${by}` })} onClick={() => watched(score + by)} className="border border-cyber-border rounded px-1.5">
              {by > 0 && "+"}{by}
            </button>
          ))}
        </span>
      </div>
      <div className={`flex flex-wrap items-center gap-x-4 gap-y-1 ${small}`}>
        {s.skills.map((skill) => (
          <button key={skill} onClick={() => onRoll(dice, `${name}: ${shown("skills/skills", skill)} (${dice})`)} className="hover:text-cyber-green">
            {shown("skills/skills", skill)} <span className="text-cyber-blue font-bold">{dice}</span>
          </button>
        ))}
        {s.powers.map((p) => (
          <span key={p.name}>
            {p.test
              ? <button onClick={() => onRoll(dice, `${name}: ${shown(POWER, p.name)} (${dice})`)} className="text-cyber-text hover:text-cyber-green">{shown(POWER, p.name)} <span className="text-cyber-blue font-bold">{dice}</span></button>
              : <span className="text-cyber-text">{shown(POWER, p.name)}</span>}
            {p.against && ` ${t("against {what}", { what: testShown(p.against) })}`}: {said(p.summary)}
          </span>
        ))}
        <span>{pageShown(`${s.page}-194`)}</span>
      </div>
      {!s.registered && (
        <div className={`flex flex-wrap items-center gap-3 ${small}`}>
          {registering ? (
            <Hits what={t("registering")} net={net} own={own} setNet={setNet} setOwn={setOwn}>
              <button disabled={busy || (full && net > 0)} onClick={finish} className={button}>{net > 0 ? t("Registered") : t("Failed")}</button>
            </Hits>
          ) : (
            <button aria-label={t("Register {name}", { name })} disabled={full} onClick={() => setRegistering(true)} className={button}>
              {t("Register ({hours} hours)", { hours: s.level })}
            </button>
          )}
          {full && <span className="text-cyber-yellow">{t("No more sprites than Resonance can be registered.")}</span>}
          {registering && list}
          {registering && <Opposed sprite={s.level} tasking={tasking} what={t("Register")} onRoll={onRoll} />}
        </div>
      )}
      {s.tasks === 0 && <p className="text-xs text-cyber-yellow">{t("It owes no more tasks and goes back to the Resonance.")}</p>}
    </div>
  );
}

function Opposed({ sprite, tasking, what, onRoll }: { sprite: number; tasking: number | null; what: string; onRoll: Props["onRoll"] }) {
  if (tasking === null) return <span className="text-cyber-yellow">{t("Needs a rank in Tasking.")}</span>;
  return (
    <>
      <button disabled={tasking <= 0} aria-label={t("{what}: roll Tasking", { what })} onClick={() => onRoll(tasking, `${what} (${tasking})`)} className={button}>{t("Tasking + Resonance: {tasking} dice", { tasking })}</button>
      <button onClick={() => onRoll(2 * sprite, t("The sprite ({dice})", { dice: 2 * sprite }))} className={button}>{t("Sprite: {dice} dice", { dice: 2 * sprite })}</button>
    </>
  );
}

function Compile({ busy, apply, resonance, onRoll, onFade, wounds = 0 }: Parts & { onFade: (value: number) => void }) {
  const { list, error } = useResonanceList();
  const [name, setName] = useState("");
  const [level, setLevel] = useState(1);
  const [net, setNet] = useState(0);
  const [own, setOwn] = useState(0);
  const { tasking, list: specializations } = useTasking(resonance, wounds);
  const loose = resonance.sprites.some((s) => !s.registered);
  const entry = list?.sprites.find((s) => s.name === name);
  const finish = () => {
    if (!entry) return;
    const item: OwnedItem = { ...entry, id: crypto.randomUUID(), rating: level, quantity: net, bonded: false };
    if (net > 0) apply([{ ItemAcquired: { item, parent_id: null, nuyen: 0, karma: 0 } }]);
    if (own > 0) onFade(own);
    setNet(0);
    setOwn(0);
  };
  return (
    <div className={`flex flex-wrap items-center gap-3 ${small}`}>
      {error && <span className="text-cyber-red">{error}</span>}
      <select aria-label={t("Kind of sprite")} value={name} onChange={(e) => setName(e.target.value)} className={field}>
        <option value="">{t("Compile a sprite…")}</option>
        {list?.sprites.map((s) => <option key={s.name} value={s.name}>{shown(SPRITE, s.name)}</option>)}
      </select>
      {name && (
        <>
          <Count name={t("Level")} value={level} least={1} onChange={setLevel} />
          {specializations}
          <Opposed sprite={level} tasking={tasking} what={t("Compile")} onRoll={onRoll} />
          <Hits what={t("compiling")} net={net} own={own} setNet={setNet} setOwn={setOwn}>
            <button aria-label={t("Finish compiling")} disabled={busy || (loose && net > 0) || tasking === null} onClick={finish} className={button}>
              {net > 0 ? tn(net, "Compiled: {n} task", "Compiled: {n} tasks") : t("Failed")}
            </button>
          </Hits>
          {loose && <span className="text-cyber-yellow">{t("Only one sprite can be there without being registered.")}</span>}
        </>
      )}
    </div>
  );
}

/** The living persona, complex forms, fading and sprites. */
export default function Emerged(props: Parts) {
  const { resonance: r, saved, busy, apply, change, set, onRoll } = props;
  const [fade, setFade] = useState<Fade | null>(null);
  const spent = r.attributes.reduce((sum, a) => sum + a.bonus, 0);
  const bonus = r.attributes.map((a) => a.bonus);
  const back = () =>
    apply(saved.sr6!.matrix.devices.map((d) => ({
      ItemChanged: { item_id: d.id, item_name: d.name, change: { active: false }, nuyen: 0, karma: 0 },
    })));
  const of = (what: string, pool: number) => (value: number) => setFade({ what, value, pool });
  return (
    <div className="space-y-3">
      {r.in_use ? (
        <div className={`flex flex-wrap items-center gap-x-5 gap-y-1 ${small}`}>
          <span>{t("Resonance points {spent}/{points}", { spent, points: r.points })}</span>
          {change && r.attributes.map((a, i) => (
            <Stepper
              key={a.name}
              name={t(a.name)}
              unit={t("on {name}", { name: t(a.name) })}
              value={a.bonus}
              canRaise={!busy && a.bonus < a.most && spent < r.points}
              onChange={(by) => set({ bonus: bonus.map((b, j) => (j === i ? b + by : b)) })}
            />
          ))}
          <span>{t("Matrix damage goes to the Stun monitor.")}</span>
        </div>
      ) : (
        <button disabled={busy} onClick={back} className={button}>{t("Use the living persona")}</button>
      )}
      {fade && change && (
        <Fading
          key={`${fade.what} ${fade.value}`}
          fade={fade}
          resonance={r.resonance}
          saved={saved}
          change={change}
          onRoll={onRoll}
          done={() => setFade(null)}
        />
      )}
      {r.sustaining > 0 && <p className="text-xs text-cyber-yellow">{t("Sustained forms take {sustaining} dice from every other test.", { sustaining: r.sustaining })}</p>}
      <div>
        <p className={heading}>{t("Complex forms · Attack Rating {attack_rating}", { attack_rating: r.attack_rating })}</p>
        {r.forms.map((f) => (
          <Form key={f.id} {...props} form={f} onFade={change && (() => of(shown(FORM, f.name), r.form_fading)(f.fade ?? 0))} />
        ))}
      </div>
      <div className="space-y-2">
        <p className={heading}>{t("Sprites")}</p>
        {change && <Compile {...props} onFade={of(t("compiling"), r.sprite_fading)} />}
        {r.sprites.map((s) => <Sprite key={s.id} {...props} sprite={s} onFade={of(t("registering"), r.sprite_fading)} />)}
      </div>
    </div>
  );
}
