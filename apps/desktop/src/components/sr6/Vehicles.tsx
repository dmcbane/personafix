import { AboutOwned } from "../BookText";
import type { ComputedCharacter, Sr6Driver, Sr6Vehicle } from "../../store/types";
import { categoryShown } from "../itemKinds";
import { hindrance, Programs } from "./Matrix";
import { field } from "./ui";
import Weapons, { type Props } from "./Weapons";
import { anything, codes, k, name, said, t, tIn } from "../../lang";
import { useScene } from "../../store/scene";

interface Damage {
  saved: ComputedCharacter;
  /** Boxes filled, by the vehicle's id. */
  damage?: Record<string, number>;
  onDamage?: (id: string, boxes: number) => void;
}

/** What its roll is called. */
const named = (test: string, d: Sr6Driver) => (d.vr ? `${test}, ${t(d.vr)}` : test);

const shown = (v: Sr6Vehicle) => name("vehicles/vehicles", v.name);

/** A number of a vehicle, which shares some words with people. */
const stat = (english: string) => (english === "Body" ? tIn("vehicle", "Body") : anything(english));

/** What a living persona is called among the things to be slaved to. */
const LIVING = "living persona";

const WAYS: Record<string, string> = { "": k("You drive"), remote: k("By remote, in VR"), "jumped in": k("Jumped in") };

/** What it is slaved to: a drone then uses the console's autosofts. */
function Slaving({ vehicle: v, saved, busy, apply }: Pick<Props, "busy" | "apply"> & { saved: ComputedCharacter; vehicle: Sr6Vehicle }) {
  const consoles = saved.sr6!.matrix.devices.filter((d) => d.console);
  const emerged = saved.sr6!.matrix.resonance !== null;
  if (consoles.length === 0 && !emerged) return null;
  const state = saved.condition.sr6_matrix;
  const slave = (id: string) => {
    const { [v.id]: _, ...slaved } = state.slaved;
    if (id) slaved[v.id] = id;
    apply([{ ConditionChanged: { now: { ...saved.condition, sr6_matrix: { ...state, slaved } } } }]);
  };
  return (
    <label className="flex items-center gap-2 text-xs font-mono text-cyber-text-dim">
      {t("Slaved to")}
      <select aria-label={t("Console of {name}", { name: shown(v) })} value={v.console} disabled={busy} onChange={(e) => slave(e.target.value)} className={field}>
        <option value="">{t("nothing")}</option>
        {emerged && <option value={LIVING}>{t("your living persona")}</option>}
        {consoles.map((c) => <option key={c.id} value={c.id}>{anything(c.name)}</option>)}
      </select>
    </label>
  );
}

function Vehicle({ vehicle: v, saved, damage = {}, onDamage, ...props }: Props & Damage & { vehicle: Sr6Vehicle }) {
  const filled = damage[v.id] ?? 0;
  const worse = Math.floor(filled / 3);
  const { wounds = 0, onRoll } = props;
  const { noise } = useScene();
  // Only in VR is it all done through the Matrix.
  const left = (d: Sr6Driver) => wounds - (d.vr ? hindrance(saved, noise) : 0);
  const roll = (what: string, dice: number | null) => {
    if (dice === null) return null;
    const now = Math.max(0, dice);
    return (
      <button
        disabled={now === 0}
        onClick={() => onRoll(now, `${shown(v)}: ${what} (${now})`)}
        aria-label={t("Roll {what} for {name}", { what, name: shown(v) })}
        className="text-cyber-green hover:underline disabled:opacity-30"
      >
        {t("{what} {now} dice", { what, now })}
      </button>
    );
  };
  return (
    <div className="bg-cyber-surface border border-cyber-border rounded px-3 py-2 text-sm space-y-2">
      <div className="flex items-baseline gap-2">
        <span className="flex-1 text-cyber-text font-medium">{shown(v)}<AboutOwned id={v.id} /></span>
        <span className="text-xs font-mono text-cyber-text-dim">{categoryShown("vehicles/vehicles", v.category)}</span>
      </div>
      {v.parts.length > 0 && <p className="text-xs text-cyber-text-dim">{t("With {names}", { names: v.parts.map(anything).join(", ") })}</p>}
      <div className="flex flex-wrap gap-x-4 gap-y-1 text-xs font-mono text-cyber-text-dim">
        {[...v.stats, { name: k("Damage boxes"), value: `${v.condition_monitor}` }, { name: k("Ramming"), value: codes("damage", v.ram) }].map((s) => (
          <span key={s.name}>
            {stat(s.name)} <span className="text-cyber-blue font-bold">{s.value}</span>
          </span>
        ))}
      </div>
      {v.drivers.map((d) => (
        <div key={`${d.itself} ${d.vr}`} className="flex flex-wrap gap-x-4 text-xs font-mono text-cyber-text-dim">
          <span className="text-cyber-text">{d.itself ? t("By itself") : t(WAYS[d.vr])}</span>
          <span>{t("Attack Rating {rating}", { rating: d.attack_rating })}</span>
          <span>{t("Defense Rating {rating}", { rating: d.defense_rating })}</span>
          {d.initiative !== null && <span>{t("Initiative {score} + {dice}d6", { score: d.initiative, dice: d.initiative_dice })}</span>}
          {d.itself ? (
            <>
              {d.tests.map((test) => <span key={test.name.english}>{roll(said(test.name), test.dice)}</span>)}
            </>
          ) : (
            roll(named(t("Handling"), d), d.handling === null ? null : d.handling + left(d)) ?? <span>{t("No dice to drive it.")}</span>
          )}
          {d.vr && v.weapons.length > 0 && roll(named(t("Shoot"), d), d.shooting === null ? null : d.shooting + left(d))}
          {d.easier > 0 && <span>{t("thresholds -{easier}, 1 Edge", { easier: d.easier })}</span>}
          {d.needs.length > 0 && <span className="text-cyber-yellow">{t("needs {what}", { what: d.needs.map(anything).join(", ") })}</span>}
        </div>
      ))}
      {v.matrix && (
        <p className="text-xs font-mono text-cyber-text-dim">
          {[
            t("In the Matrix, by itself"), t("Device Rating {rating}", { rating: v.matrix.device_rating }),
            t("Defense Rating {rating}", { rating: v.matrix.defense_rating }), t("{n} boxes", { n: v.matrix.condition_monitor }),
            v.matrix.noise_reduction > 0 && t("noise reduction {n}", { n: v.matrix.noise_reduction }),
            v.matrix.more_damage > 0 && t("{n} more damage from each hit", { n: v.matrix.more_damage }),
          ].filter(Boolean).join(" · ")}
          {" · "}{roll(t("Matrix defense"), v.matrix.defense)}
        </p>
      )}
      {(v.programs.length > 0 || v.console) && (
        v.console
          ? <p className="text-xs font-mono text-cyber-text-dim">{v.console === LIVING ? t("It uses what runs on your living persona.") : t("It uses what runs on the console.")}</p>
          : <Programs programs={v.programs} slots={v.slots ?? 0} busy={props.busy} apply={props.apply} />
      )}
      <Slaving vehicle={v} saved={saved} busy={props.busy} apply={props.apply} />
      {onDamage && (
        <div className="flex flex-wrap items-center gap-1">
          {Array.from({ length: v.condition_monitor }).map((_, i) => (
            <button
              key={i}
              aria-label={t("{name} damage {n}", { name: shown(v), n: i + 1 })}
              onClick={() => onDamage(v.id, i < filled ? i : i + 1)}
              className={`w-6 h-6 rounded border ${i < filled ? "bg-cyber-red/40 border-cyber-red" : "border-cyber-border"}`}
            />
          ))}
          <span className="text-xs font-mono text-cyber-text-dim">
            {filled}/{v.condition_monitor}
            {worse > 0 && ` · ${t("Handling is {n} harder", { n: worse })}`}
            {filled >= v.condition_monitor && ` · ${t("broken down")}`}
          </span>
        </div>
      )}
      {v.weapons.length > 0 && <Weapons {...props} weapons={v.weapons} />}
    </div>
  );
}

/** The character's vehicles and drones. */
export default function Vehicles(props: Props & Damage) {
  const vehicles = props.saved.sr6?.vehicles ?? [];
  return (
    <div className="space-y-2">
      {vehicles.length > 0 && (
        <p className="text-xs text-cyber-text-dim">
          {t("Each speed interval you pass takes 1 die from handling and shooting. Every 3 boxes of damage add 1 to Handling.")}
        </p>
      )}
      {vehicles.map((v) => <Vehicle key={v.id} vehicle={v} {...props} />)}
    </div>
  );
}
