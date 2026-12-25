import { useState } from "react";
import type { Condition, LedgerEvent, OwnedItem, Sr6Form, Sr6MatrixState, Sr6Resonance, Sr6Sprite } from "../../store/types";
import type { Props } from "./Matrix";
import { useResonanceList } from "./Resonance";
import { button, field, Stepper } from "./ui";

const small = "text-xs font-mono text-cyber-text-dim";
const heading = "text-xs font-mono text-cyber-heading";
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
      <span>Fading {fade.value} from {fade.what}</span>
      <button onClick={() => onRoll(fade.pool, `Resist fading (${fade.pool})`)} className={button}>Resist: {fade.pool} dice</button>
      <Count name="Hits against fading" value={hits} onChange={setHits} />
      <button onClick={take} aria-label="Take fading" className={button}>
        {left > 0 ? `Take ${left} ${physical ? "Physical" : "Stun"}` : "None left"}
      </button>
      {over > 0 && <span className="text-cyber-red">{over} more than the monitor holds.</span>}
    </div>
  );
}

const DURATIONS: Record<string, string> = { I: "at once", S: "sustained", P: "permanent" };

function Form({ form: f, wounds = 0, saved, busy, set, onRoll, onFade }: Parts & { form: Sr6Form; onFade?: () => void }) {
  const [picked, setPicked] = useState<string[]>([]);
  const [hits, setHits] = useState(0);
  const { sustained } = saved.condition.sr6_matrix;
  const lasting = sustained.find((s) => s.form === f.id);
  const others = sustained.filter((s) => s.form !== f.id);
  const extra = f.specializations.filter((s) => picked.includes(s.name)).reduce((sum, s) => sum + s.bonus, 0);
  const pool = f.pool === null ? null : Math.max(0, f.pool + extra + wounds);
  return (
    <div className="border-t border-cyber-border py-1.5" data-form={f.id}>
      <div className={`flex flex-wrap items-center gap-x-3 gap-y-1 ${small}`}>
        <span className="flex-1 text-sm text-cyber-text">{f.name}</span>
        <span>{DURATIONS[f.duration] ?? f.duration}</span>
        {f.test && (pool === null
          ? <span className="text-cyber-yellow">no dice</span>
          : <button disabled={pool === 0} aria-label={`Roll ${f.name}`} onClick={() => onRoll(pool, `${f.name} (${pool})`)} className={button}>{pool} dice</button>)}
        {f.fade === null
          ? <span>no fading given</span>
          : onFade
            ? <button aria-label={`Fading of ${f.name}`} onClick={onFade} className={button}>Fading {f.fade}</button>
            : <span>Fading {f.fade}</span>}
      </div>
      <div className={`flex flex-wrap items-center gap-x-3 gap-y-1 ${small}`}>
        {f.test && <span>{f.test}{f.threshold !== null && ` (${f.threshold})`}{f.against && ` against ${f.against}`}</span>}
        <span>{f.summary}</span>
        <span>p. {f.page}</span>
        {f.pool !== null && f.specializations.map((s) => (
          <label key={s.name} className="flex items-center gap-1 text-cyber-blue">
            <input
              type="checkbox"
              checked={picked.includes(s.name)}
              onChange={() => setPicked((p) => (p.includes(s.name) ? p.filter((n) => n !== s.name) : [...p, s.name]))}
            />
            {s.name} +{s.bonus}
          </label>
        ))}
        {f.duration === "S" && onFade && (lasting ? (
          <>
            <span className="text-cyber-green">lasts{f.counts_hits && `, ${lasting.hits} hits`}</span>
            <label className="flex items-center gap-1">
              <input
                type="checkbox"
                checked={lasting.by_sprite}
                disabled={busy}
                onChange={(e) => set({ sustained: [...others, { ...lasting, by_sprite: e.target.checked }] })}
              />
              a sprite sustains it
            </label>
            <button disabled={busy} aria-label={`End ${f.name}`} onClick={() => set({ sustained: others })} className={button}>End</button>
          </>
        ) : (
          <>
            {f.counts_hits && <Count name={f.threshold !== null ? "Net hits" : "Hits"} value={hits} onChange={setHits} />}
            <button
              disabled={busy}
              aria-label={`Sustain ${f.name}`}
              onClick={() => set({ sustained: [...sustained, { form: f.id, hits, by_sprite: false }] })}
              className={button}
            >
              Sustain
            </button>
          </>
        ))}
      </div>
    </div>
  );
}

/** The hits of a test of Tasking and of the sprite. */
function Hits({ what, net, own, setNet, setOwn, children }: {
  what: string; net: number; own: number; setNet: (n: number) => void; setOwn: (n: number) => void; children: React.ReactNode;
}) {
  return (
    <>
      <Count name={`Net hits of ${what}`} value={net} onChange={setNet} />
      <Count name={`Hits of the sprite against ${what}`} value={own} onChange={setOwn} />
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
    <select aria-label="Specialization of Tasking" value={special} onChange={(e) => setSpecial(e.target.value)} className={field}>
      <option value="">no specialization</option>
      {resonance.specializations.map((s) => <option key={s.name}>{s.name}</option>)}
    </select>
  );
  return { tasking, list };
}

function Sprite({ sprite: s, wounds = 0, saved, busy, apply, change, later, onRoll, resonance, onFade }: Parts & {
  sprite: Sr6Sprite;
  onFade: (value: number) => void;
}) {
  const [registering, setRegistering] = useState(false);
  const { tasking, list } = useTasking(resonance, wounds);
  const [net, setNet] = useState(0);
  const [own, setOwn] = useState(0);
  const state = saved.condition.sr6_matrix;
  const damage = saved.condition.matrix[s.id] ?? 0;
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
        <span className="flex-1 text-sm text-cyber-text">{s.name}, level {s.level}</span>
        <span>{s.registered ? "registered" : `gone after ${2 * s.level} hours`}</span>
        <Stepper name={`tasks of ${s.name}`} unit="tasks" value={s.tasks} canRaise={!busy} onChange={(by) => apply([changed(s, { quantity: s.tasks + by })])} />
        <button disabled={busy} onClick={leave} aria-label={`Release ${s.name}`} className="text-cyber-red hover:underline">Release</button>
      </div>
      <div className={`flex flex-wrap items-center gap-x-4 gap-y-1 ${small}`}>
        <span>A/S/D/F {s.attributes.join("/")}</span>
        <span>Initiative {s.initiative} + {s.initiative_dice}d6</span>
        <span className="flex items-center gap-1">
          {Array.from({ length: s.condition_monitor }).map((_, i) => (
            <button
              key={i}
              aria-label={`${s.name}: Matrix damage box ${i + 1}`}
              onClick={() => change?.({ matrix: { ...saved.condition.matrix, [s.id]: damage === i + 1 ? i : i + 1 } })}
              className={`w-4 h-4 rounded border ${i < damage ? "bg-cyber-red/40 border-cyber-red" : "border-cyber-border"}`}
            />
          ))}
        </span>
        <span className="flex items-center gap-1">
          Overwatch {score}
          {[-1, 1].map((by) => (
            <button key={by} aria-label={`Overwatch Score of ${s.name} ${by > 0 ? "+" : ""}${by}`} onClick={() => watched(score + by)} className="border border-cyber-border rounded px-1.5">
              {by > 0 && "+"}{by}
            </button>
          ))}
        </span>
      </div>
      <div className={`flex flex-wrap items-center gap-x-4 gap-y-1 ${small}`}>
        {s.skills.map((skill) => (
          <button key={skill} onClick={() => onRoll(s.pool, `${s.name}: ${skill} (${s.pool})`)} className="hover:text-cyber-green">
            {skill} <span className="text-cyber-blue font-bold">{s.pool}</span>
          </button>
        ))}
        {s.powers.map((p) => (
          <span key={p.name}>
            {p.test
              ? <button onClick={() => onRoll(s.pool, `${s.name}: ${p.name} (${s.pool})`)} className="text-cyber-text hover:text-cyber-green">{p.name} <span className="text-cyber-blue font-bold">{s.pool}</span></button>
              : <span className="text-cyber-text">{p.name}</span>}
            {p.against && ` against ${p.against}`}: {p.summary}
          </span>
        ))}
        <span>p. {s.page}-194</span>
      </div>
      {!s.registered && (
        <div className={`flex flex-wrap items-center gap-3 ${small}`}>
          {registering ? (
            <Hits what="registering" net={net} own={own} setNet={setNet} setOwn={setOwn}>
              <button disabled={busy || (full && net > 0)} onClick={finish} className={button}>{net > 0 ? "Registered" : "Failed"}</button>
            </Hits>
          ) : (
            <button aria-label={`Register ${s.name}`} disabled={full} onClick={() => setRegistering(true)} className={button}>
              Register ({s.level} hours)
            </button>
          )}
          {full && <span className="text-cyber-yellow">No more sprites than Resonance can be registered.</span>}
          {registering && list}
          {registering && <Opposed sprite={s.level} tasking={tasking} what="Register" onRoll={onRoll} />}
        </div>
      )}
      {s.tasks === 0 && <p className="text-xs text-cyber-yellow">It owes no more tasks and goes back to the Resonance.</p>}
    </div>
  );
}

function Opposed({ sprite, tasking, what, onRoll }: { sprite: number; tasking: number | null; what: string; onRoll: Props["onRoll"] }) {
  if (tasking === null) return <span className="text-cyber-yellow">Needs a rank in Tasking.</span>;
  return (
    <>
      <button disabled={tasking <= 0} aria-label={`${what}: roll Tasking`} onClick={() => onRoll(tasking, `${what} (${tasking})`)} className={button}>Tasking + Resonance: {tasking} dice</button>
      <button onClick={() => onRoll(2 * sprite, `The sprite (${2 * sprite})`)} className={button}>Sprite: {2 * sprite} dice</button>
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
      <select aria-label="Kind of sprite" value={name} onChange={(e) => setName(e.target.value)} className={field}>
        <option value="">Compile a sprite…</option>
        {list?.sprites.map((s) => <option key={s.name}>{s.name}</option>)}
      </select>
      {name && (
        <>
          <Count name="Level" value={level} least={1} onChange={setLevel} />
          {specializations}
          <Opposed sprite={level} tasking={tasking} what="Compile" onRoll={onRoll} />
          <Hits what="compiling" net={net} own={own} setNet={setNet} setOwn={setOwn}>
            <button aria-label="Finish compiling" disabled={busy || (loose && net > 0) || tasking === null} onClick={finish} className={button}>
              {net > 0 ? `Compiled: ${net} task${net === 1 ? "" : "s"}` : "Failed"}
            </button>
          </Hits>
          {loose && <span className="text-cyber-yellow">Only one sprite can be there without being registered.</span>}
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
          <span>Resonance points {spent}/{r.points}</span>
          {change && r.attributes.map((a, i) => (
            <Stepper
              key={a.name}
              name={a.name}
              unit={`on ${a.name}`}
              value={a.bonus}
              canRaise={!busy && a.bonus < a.most && spent < r.points}
              onChange={(by) => set({ bonus: bonus.map((b, j) => (j === i ? b + by : b)) })}
            />
          ))}
          <span>Matrix damage goes to the Stun monitor.</span>
        </div>
      ) : (
        <button disabled={busy} onClick={back} className={button}>Use the living persona</button>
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
      {r.sustaining > 0 && <p className="text-xs text-cyber-yellow">Sustained forms take {r.sustaining} dice from every other test.</p>}
      <div>
        <p className={heading}>Complex forms · Attack Rating {r.attack_rating}</p>
        {r.forms.map((f) => (
          <Form key={f.id} {...props} form={f} onFade={change && (() => of(f.name, r.form_fading)(f.fade ?? 0))} />
        ))}
      </div>
      <div className="space-y-2">
        <p className={heading}>Sprites</p>
        {change && <Compile {...props} onFade={of("compiling", r.sprite_fading)} />}
        {r.sprites.map((s) => <Sprite key={s.id} {...props} sprite={s} onFade={of("registering", r.sprite_fading)} />)}
      </div>
    </div>
  );
}
