import { useState } from "react";
import { thrown } from "../../dice";
import { able, act, answer, diceFor, driven, eased, FARTHEST, inReach, limitFor, NEW_CAR, nextTurn, over, shift, waysOf, winner, type Action, type Result, type Told } from "../../chase";
import { noiseLeft } from "../../matrix5";
import { burdenOf } from "../../store/initiative";
import type { Scene } from "../../store/scene";
import type { Car, Chase, ComputedCharacter, Edition, VehiclePool } from "../../store/types";
import { Check } from "../magic/parts";
import { button, field, RemoveButton } from "../sr6/ui";
import { anything, name, said, t, tn } from "../../lang";
import { card, Count, small } from "./parts";

const RANGES = [() => t("Short"), () => t("Medium"), () => t("Long"), () => t("Extreme")];
const ACTIONS: Record<Exclude<Action, "open">, () => string> = {
  control: () => t("Get it under control"), breakoff: () => t("Break off"), cutoff: () => t("Cut off"), maneuver: () => t("Maneuver"),
  ram: () => t("Ram"), closer: () => t("Catch up"), away: () => t("Break away"), stunt: () => t("Stunt"),
};
const FOR = Object.keys(ACTIONS) as Exclude<Action, "open">[];

function toldShown({ what, who, whom = "", n = 0, m = 0 }: Told): string {
  switch (what) {
    case "controlled": return t("{name} has the vehicle under control.", { name: who });
    case "uncontrolled": return t("{name} is out of control: −2 dice for everybody in it.", { name: who });
    case "caught": return t("{name} doesn't get away, and begins again.", { name: who });
    case "breaking": return t("{name} is getting away: {n} of 3 turns.", { name: who, n });
    case "escaped": return t("{name} has escaped.", { name: who });
    case "maneuvered": return t("{name} has {n} more dice for the next opening test.", { name: who, n });
    case "cut": return t("{name} must avoid a crash.", { name: who });
    case "rammed4": return t("{name} rams {other}. The Damage Value follows from Body {body} and the speed; {name} resists half of it, rounded down.", { name: who, other: whom, body: n });
    case "rammed5": return t("{name} rams {other}, who resists {n} damage; {name} resists {m}.", { name: who, other: whom, n, m });
    case "stunt": return t("{name} does the stunt. The pursuers have to follow.", { name: who });
    case "closer": return tn(n, "{who} catches up by {n} range.", "{who} catches up by {n} ranges.", { who });
    case "away": return tn(n, "{who} gets away by {n} range.", "{who} gets away by {n} ranges.", { who });
    case "behind": return t("{name} falls behind by one range.", { name: who });
    case "lost": return t("{name} has lost them.", { name: who });
    case "crashed": return t("{name} crashes.", { name: who });
    case "passed": return t("{name} makes it.", { name: who });
    default: return t("{name}: nothing changes.", { name: who });
  }
}

const hitsOf = (dice: number, limit: number | null) => Math.min(limit ?? Infinity, thrown(dice).filter((d) => d >= 5).length);

/** The same for one of a character's own vehicles, with what takes dice on the play screen. */
function drivenBy(edition: Edition, saved: ComputedCharacter, item: string, way: string, scene: Scene | undefined): Partial<Car> {
  const vehicle = saved.vehicles.find((v) => v.item_id === item);
  if (!vehicle) return {};
  const reduction = vehicle.noise_reduction ?? saved.matrix.noise_reduction.reduce((all, n) => all + n.value, 0);
  const noise = edition === "SR5" ? noiseLeft(saved.condition.sr5_matrix.noise + (scene?.noise ?? 0), reduction) : 0;
  return driven(edition, vehicle, way, burdenOf(saved) + (scene?.dice("other") ?? 0), noise);
}

const OWN = { ...NEW_CAR, dice: 8, handling: 4, speed: 4, accel: 1, body: 10 };

/** A chase, from the first turn until one side has nobody left. */
export default function ChaseCard({ edition, chase: kept, group, sees, onChange }: {
  edition: "SR4" | "SR5";
  chase: Chase;
  group: ComputedCharacter[];
  /** What the place takes from a character. */
  sees: (saved: ComputedCharacter) => Scene | undefined;
  onChange: (chase: Chase | null) => void;
}) {
  const sr4 = edition === "SR4";
  const [own, setOwn] = useState<Car>(sr4 ? { ...OWN, speed: 100 } : OWN);
  const [flees, setFlees] = useState(true);
  const [told, setTold] = useState<Told[]>([]);
  const [opening, setOpening] = useState<Record<string, number>>({});
  // Wounds and mods count at once.
  const chase: Chase = { ...kept, cars: kept.cars.map((c) => {
    const saved = group.find((g) => g.base.id === c.driver);
    return saved ? { ...c, ...drivenBy(edition, saved, c.vehicle, c.way, sees(saved)) } : c;
  }) };
  const say = ({ chase: next, told: news }: Result) => {
    setTold(news);
    onChange(next);
  };
  const join = (car: Car) => onChange({ ...chase, cars: [...chase.cars, { ...car, id: crypto.randomUUID(), flees, range: chase.range }] });
  const change = (id: string, part: Partial<Car>) => onChange({ ...chase, cars: chase.cars.map((c) => (c.id === id ? { ...c, ...part } : c)) });
  const there = chase.cars.filter((c) => c.gone === "");
  const free = group.flatMap((saved) => saved.vehicles.filter((v) => !chase.cars.some((c) => c.driver === saved.base.id && c.vehicle === v.item_id)).map((v) => ({ saved, v })));
  const waysFor = (c: Car) => {
    const vehicle = group.find((g) => g.base.id === c.driver)?.vehicles.find((v) => v.item_id === c.vehicle);
    return vehicle ? waysOf(vehicle) : [];
  };
  const first = winner(chase, opening);
  const opened = there.some((c) => opening[c.id] !== undefined);
  return (
    <div className={`${card} space-y-3`} data-chase>
      <div className="flex flex-wrap items-end gap-3">
        <span className="font-mono text-sm text-cyber-green" data-chase-turn>{t("Chase Turn {n}", { n: chase.turn })}</span>
        {sr4 ? (
          <label className={`${small} flex flex-col gap-1`}>
            {t("Range")}
            <select aria-label={t("Range of the chase")} value={chase.range} onChange={(e) => onChange(shift(chase, Number(e.target.value) - chase.range))} className={field}>
              {RANGES.map((r, i) => <option key={i} value={i}>{r()}</option>)}
            </select>
          </label>
        ) : (
          <label className={`${small} flex flex-col gap-1`}>
            {t("Environment")}
            <select aria-label={t("Environment")} value={chase.fast ? "speed" : "handling"} onChange={(e) => onChange({ ...chase, fast: e.target.value === "speed" })} className={field}>
              <option value="speed">{t("Speed: open and fast")}</option>
              <option value="handling">{t("Handling: narrow and winding")}</option>
            </select>
          </label>
        )}
        <Count label={t("Terrain, added to thresholds")} value={chase.terrain} most={10} onChange={(terrain) => onChange({ ...chase, terrain })} />
        <span className="flex-1" />
        <button className={button} onClick={() => { setTold([]); setOpening({}); onChange(nextTurn(edition, chase)); }}>{t("Next Chase Turn")}</button>
        <button className={button} onClick={() => onChange(null)}>{t("End the chase")}</button>
      </div>

      {sr4 && there.length > 1 && !over(chase) && (
        <div className="flex flex-wrap items-end gap-3" data-opening>
          <button className={button} onClick={() => setOpening(Object.fromEntries(there.map((c) => [c.id, hitsOf(diceFor(edition, chase, c.id, "open"), null)])))}>{t("Roll the opening test")}</button>
          {there.map((c) => (
            <Count key={c.id} label={`${c.name} (${diceFor(edition, chase, c.id, "open")})`} value={opening[c.id] ?? 0} onChange={(n) => setOpening({ ...opening, [c.id]: n })} />
          ))}
          {opened && <>
            <span className="text-xs font-mono text-cyber-yellow">
              {first === "tied" ? t("Tied: Edge, then Reaction, then Handling decide who may change the range.") : first === "quarry" ? t("The quarry may change the range.") : t("The pursuers may change the range.")}
            </span>
            <button className={button} disabled={chase.range === 0} onClick={() => { setOpening({}); onChange(shift(chase, -1)); }}>{t("Closer")}</button>
            <button className={button} disabled={chase.range === FARTHEST} onClick={() => { setOpening({}); onChange(shift(chase, 1)); }}>{t("Farther")}</button>
          </>}
        </div>
      )}

      {chase.cars.map((c) => (
        <CarRow key={`${c.id} ${chase.turn}`} edition={edition} chase={chase} car={c} ways={waysFor(c)} onChange={(part) => change(c.id, part)}
          onRemove={() => onChange({ ...chase, cars: chase.cars.filter((x) => x.id !== c.id), tests: chase.tests.filter((x) => x.car !== c.id) })}
          onAct={(action, hits, against, threshold, target) => say(act(edition, chase, { car: c.id, action, hits, against, threshold, target }))} />
      ))}

      {chase.tests.map((test, i) => {
        const car = chase.cars.find((c) => c.id === test.car);
        return car && <Follow key={`${test.car} ${test.kind} ${i} ${chase.tests.length}`} edition={edition} chase={chase} test={test} car={car} onDone={(hits) => say(answer(edition, chase, i, hits))} />;
      })}
      {told.map((x, i) => <p key={i} role="status" className="text-sm text-cyber-green break-words">{toldShown(x)}</p>)}
      {over(chase) && there.length > 0 && <p className="text-sm text-cyber-yellow">{t("Only one side is left: the chase is over, or nobody else has joined yet.")}</p>}

      <div className="flex flex-wrap items-end gap-3">
        <label className={`${small} flex flex-col gap-1`}>
          {t("Whoever joins")}
          <select aria-label={t("Whoever joins")} value={flees ? "quarry" : "hunters"} onChange={(e) => setFlees(e.target.value === "quarry")} className={field}>
            <option value="quarry">{t("flees")}</option>
            <option value="hunters">{t("pursues")}</option>
          </select>
        </label>
        {free.map(({ saved, v }) => (
          <button key={v.item_id} className={button} onClick={() => join({ ...NEW_CAR, name: saved.base.name, driver: saved.base.id, vehicle: v.item_id, ...drivenBy(edition, saved, v.item_id, "", sees(saved)) })}>
            {t("{name} drives {vehicle}", { name: saved.base.name, vehicle: anything(v.name) })}
          </button>
        ))}
      </div>
      <div className="flex flex-wrap items-end gap-3">
        <label className={`${small} flex flex-col gap-1`}>
          {t("Another vehicle")}
          <input aria-label={t("Name of the vehicle")} value={own.name} onChange={(e) => setOwn({ ...own, name: e.target.value })} className={`${field} w-36`} />
        </label>
        <Count label={sr4 ? t("Dice, with Handling") : t("Dice for driving")} value={own.dice} onChange={(dice) => setOwn({ ...own, dice })} />
        {!sr4 && <Count label={t("Handling")} value={own.handling} onChange={(handling) => setOwn({ ...own, handling })} />}
        <Count label={t("Speed")} value={own.speed} most={9999} onChange={(speed) => setOwn({ ...own, speed })} />
        {!sr4 && <Count label={t("Acceleration")} value={own.accel} onChange={(accel) => setOwn({ ...own, accel })} />}
        <Count label={t("Body")} value={own.body} onChange={(body) => setOwn({ ...own, body })} />
        <button className={button} disabled={!own.name.trim()} onClick={() => { join({ ...own, name: own.name.trim() }); setOwn({ ...own, name: "" }); }}>{t("Joins the chase")}</button>
      </div>
      <p className={small}>
        {sr4 ? t("A Chase Turn is a minute. Each driver has one action in it, or loses control.") : t("A Chase Turn is a Combat Turn. Each driver has one action in it, or loses control.")}
        {" "}{t("{book}, p. {page}", { book: name("books/books", edition), page: sr4 ? "169" : "203" })}
      </p>
    </div>
  );
}

function CarRow({ edition, chase, car, ways, onChange, onRemove, onAct }: {
  edition: Edition;
  chase: Chase;
  car: Car;
  ways: VehiclePool[];
  onChange: (part: Partial<Car>) => void;
  onRemove: () => void;
  onAct: (action: Action, hits: number, against: number, threshold: number, target: string) => void;
}) {
  const possible = FOR.filter((a) => able(edition, chase, car.id, a) && (a !== "control" || car.loose > 0));
  const [wanted, setWanted] = useState<Action>("control");
  const action = possible.find((a) => a === wanted) ?? possible[0];
  const [base, setBase] = useState(2);
  const [hits, setHits] = useState(0);
  const [against, setAgainst] = useState(0);
  const [aim, setAim] = useState("");
  const targets = inReach(edition, chase, car.id);
  const opposed = action === "ram" || action === "cutoff";
  const target = opposed ? targets.find((x) => x.id === aim) ?? targets[0] : undefined;
  // In SR4 the threshold is that of the loser of a cut off.
  const needs = !opposed || (edition === "SR4" && action === "cutoff");
  const dice = action ? diceFor(edition, chase, car.id, action) : 0;
  const limit = action ? limitFor(edition, chase, car.id, action) : null;
  // The loser of a cut off isn't always this one.
  const needed = opposed ? base + chase.terrain : eased(car, base + chase.terrain);
  const roll = () => {
    setHits(hitsOf(dice, limit));
    if (target && action) setAgainst(hitsOf(diceFor(edition, chase, target.id, action), limitFor(edition, chase, target.id, action)));
  };
  const state = car.gone === "crashed" ? t("crashed") : car.gone === "escaped" ? t("escaped") : car.gone === "lost" ? t("has lost them") : car.drove ? t("has driven") : "";
  const label = t("Action of {name}", { name: car.name });
  return (
    <div className={`border border-cyber-border rounded px-3 py-2 space-y-2 ${car.gone ? "opacity-60" : ""}`} data-car={car.name}>
      <div className="flex flex-wrap items-center gap-2">
        <span className="font-medium break-words min-w-0 text-cyber-text">{car.name}</span>
        <span className={small}>{car.flees ? t("flees") : t("pursues")}</span>
        {edition === "SR5" && !car.flees && !car.gone && (
          <select aria-label={t("Range of {name}", { name: car.name })} value={car.range} onChange={(e) => onChange({ range: Number(e.target.value) })} className={`${field} text-xs`}>
            {RANGES.map((r, i) => <option key={i} value={i}>{r()}</option>)}
          </select>
        )}
        {ways.length > 1 && !car.gone && (
          <select aria-label={t("How {name} drives", { name: car.name })} value={car.way} onChange={(e) => onChange({ way: e.target.value })} className={`${field} text-xs`}>
            {ways.map((w) => <option key={w.name.english} value={w.name.english}>{said(w.name)}</option>)}
          </select>
        )}
        {car.loose > 0 && !car.gone && <span className="text-xs font-mono text-cyber-red">{t("out of control, −2 dice")}</span>}
        {car.broke > 0 && !car.gone && <span className="text-xs font-mono text-cyber-yellow">{t("getting away: {n} of 3", { n: car.broke })}</span>}
        {car.bonus > 0 && !car.gone && <span className="text-xs font-mono text-cyber-yellow">{t("+{n} for the opening test", { n: car.bonus })}</span>}
        {state && <span className="text-xs font-mono text-cyber-yellow" data-state>{state}</span>}
        <span className="flex-1" />
        <button className={button} aria-label={car.gone ? t("{name} comes back", { name: car.name }) : t("{name} crashes", { name: car.name })} onClick={() => onChange(car.gone ? { gone: "", loose: 0 } : { gone: "crashed" })}>
          {car.gone ? t("Back in") : t("Crash")}
        </button>
        <RemoveButton name={car.name} onClick={onRemove} />
      </div>
      {action && (
        <div className="flex flex-wrap items-end gap-2">
          <select aria-label={label} value={action} onChange={(e) => setWanted(e.target.value as Action)} className={field}>
            {possible.map((a) => <option key={a} value={a}>{ACTIONS[a]()}</option>)}
          </select>
          {opposed && (
            <select aria-label={t("Target of {name}", { name: car.name })} value={target?.id ?? ""} onChange={(e) => setAim(e.target.value)} className={field}>
              {targets.map((x) => <option key={x.id} value={x.id}>{x.name}</option>)}
            </select>
          )}
          {needs && <Count label={t("Threshold")} value={base} least={1} most={12} onChange={setBase} />}
          {needs && needed !== base && <span className={small} data-needed>{t("{n} in all", { n: needed })}</span>}
          <button className={button} aria-label={t("Roll for {name}", { name: car.name })} onClick={roll}>{t("Roll")} ({dice}{limit !== null && ` [${limit}]`})</button>
          <Count label={t("Hits of {name}", { name: car.name })} value={hits} onChange={setHits} />
          {target && <Count label={t("Hits of {name}", { name: target.name })} value={against} onChange={setAgainst} />}
          <button className={button} aria-label={t("{name} does it", { name: car.name })} onClick={() => onAct(action, hits, against, base + chase.terrain, target?.id ?? "")}>{t("Do it")}</button>
        </div>
      )}
      {!car.gone && !car.drove && (
        <Check label={t("{name} only drives on", { name: car.name })} checked={false} onChange={() => onChange({ drove: true })}>{t("only drives on")}</Check>
      )}
    </div>
  );
}

/** A test that somebody has to make because of what another one did. */
function Follow({ edition, chase, test, car, onDone }: { edition: Edition; chase: Chase; test: Chase["tests"][number]; car: Car; onDone: (hits: number) => void }) {
  const [hits, setHits] = useState(0);
  const kind: Action = test.kind === "crash" ? "control" : "closer";
  const dice = Math.max(0, diceFor(edition, chase, car.id, "control") + test.dice);
  const n = eased(car, test.threshold);
  const what = test.kind === "crash" ? t("{name} must avoid a crash: threshold {n}", { name: car.name, n })
    : test.kind === "sight" ? t("{name} must keep them in sight: threshold {n}", { name: car.name, n })
      : t("{name} must follow the stunt: threshold {n}", { name: car.name, n });
  const limit = limitFor(edition, chase, car.id, kind);
  return (
    <div className="flex flex-wrap items-end gap-2 border border-cyber-yellow/50 rounded px-3 py-2" data-follow={car.name}>
      <span className="text-sm text-cyber-yellow">{what}</span>
      <button className={button} aria-label={t("Roll the test of {name}", { name: car.name })} onClick={() => setHits(hitsOf(dice, limit))}>{t("Roll")} ({dice}{limit !== null && ` [${limit}]`})</button>
      <Count label={t("Hits in the test of {name}", { name: car.name })} value={hits} onChange={setHits} />
      <button className={button} aria-label={t("Settle the test of {name}", { name: car.name })} onClick={() => onDone(hits)}>{t("Settle")}</button>
    </div>
  );
}
