import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { OwnedItem } from "../../store/types";
import { fmtErr } from "../../utils";
import { useItemOwner } from "../itemOwner";
import { Block, Button, Check, Count, FIELD, Finder, Line, Problem, Remove, Text, Value, useAnswer } from "../magic/parts";

interface Rent {
  id: string;
  name: string;
  months: number;
  price: number;
  per: string;
  planned: boolean;
  notes: string;
}

interface Level {
  name: string;
  points: number;
}

interface Chosen {
  id: string;
  choice: string;
  size: number;
  nuyen: boolean;
  free: boolean;
}

interface Plan {
  id: string;
  name: string;
  base: string;
  levels: Record<string, number>;
  qualities: Chosen[];
  roommates: number;
  split: boolean;
  percentage: number;
  bonus: number;
  months: number;
  notes: string;
}

interface Extra {
  id: string;
  name: string;
  category: string;
  page: string;
  sizes: Level[];
  cost: string;
  several: boolean;
  open: boolean;
  either: boolean;
}

interface Home {
  plan: Plan;
  bases: string[];
  aspects: { name: string; levels: Level[] }[];
  extras: Extra[];
  points: number;
  most: number | null;
  price: number;
  per: string;
  cost: number;
  more: number;
  takes_bonus: boolean;
  problems: string[];
  item: OwnedItem;
}

const NEW: Plan = {
  id: "",
  name: "",
  base: "",
  levels: {},
  qualities: [],
  roommates: 0,
  split: false,
  percentage: 100,
  bonus: 0,
  months: 1,
  notes: "",
};

const yen = (n: number) => `${(Math.ceil(n - 0.001) || 0).toLocaleString()}¥`;
const lp = (n: number) => `${n > 0 ? "+" : ""}${n} LP`;

/** Lifestyles: what they cost to keep, and new ones made of parts. */
export default function Homes() {
  const owner = useItemOwner();
  const { character, busy, nuyen } = owner;
  const { edition } = character;
  const { answer: rents, error } = useAnswer<Rent[]>("list_rents", { draft: character });
  const [plan, setPlan] = useState<Plan | null>(null);
  const [problem, setProblem] = useState("");
  const item = (id: string) => character.items.find((i) => i.id === id);

  const change = async (id: string) => {
    setProblem("");
    try {
      setPlan(await invoke<Plan>("open_home", { edition, item: item(id) }));
    } catch (err) {
      setProblem(fmtErr(err));
    }
  };
  const pay = (rent: Rent, by: number) => {
    const home = item(rent.id);
    if (home) owner.pay(home, rent.months + by, by > 0 ? rent.price : 0);
  };
  return (
    <div className="mt-6">
      <Block title="Where you live">
        <Problem text={error || problem} />
        {rents?.map((r) => (
          <Line key={r.id} name={r.name} details={r.notes}>
            <Value>
              {yen(r.price)} a {r.per}
            </Value>
            <Text>
              paid for {r.months} {r.per}
              {r.months === 1 ? "" : "s"}
            </Text>
            {nuyen === null ? (
              <>
                <Button label={`One ${r.per} less for ${r.name}`} disabled={r.months <= 1} onClick={() => pay(r, -1)}>−</Button>
                <Button label={`One ${r.per} more for ${r.name}`} onClick={() => pay(r, 1)}>+</Button>
              </>
            ) : (
              <>
                <Button label={`Pay a ${r.per} for ${r.name}`} disabled={busy || r.price > nuyen} onClick={() => pay(r, 1)}>
                  Pay a {r.per}
                </Button>
                <Button label={`A ${r.per} passes at ${r.name}`} disabled={busy || r.months === 0} onClick={() => pay(r, -1)}>
                  A {r.per} passes
                </Button>
              </>
            )}
            {r.planned && (
              <Button label={`Rebuild ${r.name}`} disabled={busy} onClick={() => change(r.id)}>Rebuild</Button>
            )}
          </Line>
        ))}
        {plan ? (
          <Planner plan={plan} setPlan={setPlan} />
        ) : (
          <div className="mt-2">
            <Button onClick={() => setPlan(NEW)}>Build a lifestyle</Button>
          </div>
        )}
      </Block>
    </div>
  );
}

function Planner({ plan, setPlan }: { plan: Plan; setPlan: (plan: Plan | null) => void }) {
  const owner = useItemOwner();
  const { character, busy, nuyen } = owner;
  const { edition } = character;
  const { answer, error } = useAnswer<Home>("plan_home", { draft: character, plan });
  // The last answer stays while the next is worked out.
  const [last, setLast] = useState<Home | null>(null);
  if (answer && answer !== last) setLast(answer);
  const home = answer ?? last;
  const [quality, setQuality] = useState("");
  if (!home) return <Problem text={error} />;

  const set = (part: Partial<Plan>) => setPlan({ ...plan, ...part });
  const { qualities, levels } = plan;
  const setQualityAt = (at: number, part: Partial<Chosen>) =>
    set({ qualities: qualities.map((q, i) => (i === at ? { ...q, ...part } : q)) });
  const of = (id: string) => home.extras.find((e) => e.id === id);
  const points = (e: Extra) => (e.sizes.length > 1 ? e.sizes.map((s) => s.points).join("/") + " LP" : lp(e.sizes[0].points));
  const label = (e: Extra) => `${e.name} (${points(e)}${e.cost && e.cost !== "0" ? `, ${e.cost}¥` : ""})`;
  const free = home.extras.filter((e) => e.several || !qualities.some((q) => q.id === e.id));
  const save = () => {
    if (plan.id) owner.replace(home.item, home.more);
    else owner.add(home.item, null, home.cost, []);
    setPlan(null);
  };
  const due = Math.max(0, plan.id ? home.more : home.cost);
  return (
    <div className="border border-cyber-border rounded p-3 mt-2 space-y-3">
      <Problem text={error} />
      <div className="flex gap-2 flex-wrap">
        <input
          type="text"
          value={plan.name}
          onChange={(e) => setPlan({ ...plan, name: e.target.value })}
          placeholder="Name of the place"
          className={`${FIELD} flex-1 min-w-40`}
        />
        {home.bases.length > 0 && (
          <select aria-label="Lifestyle" value={plan.base || home.plan.base} onChange={(e) => set({ base: e.target.value, levels: {} })} className={FIELD}>
            {home.bases.map((b) => <option key={b}>{b}</option>)}
          </select>
        )}
      </div>
      <div className="flex gap-3 flex-wrap">
        {home.aspects.map((a) => (
          <label key={a.name} className="flex items-center gap-1 text-xs font-mono text-cyber-text-dim">
            {a.name}
            <select
              aria-label={a.name}
              value={levels[a.name] ?? 0}
              onChange={(e) => set({ levels: { ...levels, [a.name]: Number(e.target.value) } })}
              className={FIELD}
            >
              {a.levels.map((l, at) => (
                <option key={l.name} value={at}>
                  {l.name} ({lp(l.points)})
                </option>
              ))}
            </select>
          </label>
        ))}
      </div>
      <Finder
        what="lifestyle quality"
        options={free.map((e) => ({ value: e.id, name: label(e), details: [e.category, e.page].join(", ") }))}
        value={quality}
        onChange={setQuality}
      >
        <Button
          disabled={!quality}
          onClick={() => {
            set({ qualities: [...qualities, { id: quality, choice: "", size: 0, nuyen: false, free: false }] });
            setQuality("");
          }}
        >
          Add to the place
        </Button>
      </Finder>
      {qualities.map((q, at) => {
        const extra = of(q.id);
        if (!extra) return null;
        return (
          <Line key={`${q.id}${at}`} name={extra.name} details={`${extra.category}, ${extra.page}`}>
            {extra.sizes.length > 1 && (
              <select aria-label={`Size of ${extra.name}`} value={q.size} onChange={(e) => setQualityAt(at, { size: Number(e.target.value) })} className={FIELD}>
                {extra.sizes.map((s, n) => <option key={s.name} value={n}>{s.name}</option>)}
              </select>
            )}
            {extra.open && (
              <input type="text" value={q.choice} onChange={(e) => setQualityAt(at, { choice: e.target.value })} placeholder="What for" className={FIELD} />
            )}
            {extra.either && (
              <Check checked={q.nuyen} onChange={(nuyen) => setQualityAt(at, { nuyen })}>Pay with nuyen</Check>
            )}
            <Value>{q.free ? "free" : q.nuyen ? `${extra.cost}¥` : lp(extra.sizes[q.size]?.points ?? 0)}</Value>
            <Remove name={extra.name} disabled={false} onClick={() => set({ qualities: qualities.filter((_, i) => i !== at) })} />
          </Line>
        );
      })}
      <div className="flex gap-4 flex-wrap items-center">
        {edition !== "SR6" && (
          <>
            <Count label="Room-mates" value={plan.roommates} max={10} onChange={(roommates) => set({ roommates })} />
            {edition === "SR5" && plan.roommates > 0 && (
              <Check checked={plan.split} onChange={(split) => set({ split })}>They pay their share</Check>
            )}
            <label className="flex items-center gap-1 text-xs font-mono text-cyber-text-dim">
              You pay
              <input
                type="number"
                min={1}
                max={900}
                value={plan.percentage}
                onChange={(e) => set({ percentage: Math.min(900, Math.max(1, Math.round(Number(e.target.value)))) })}
                className={`${FIELD} w-16`}
              />
              %
            </label>
          </>
        )}
        {home.takes_bonus && <Count label="Extra points (1D6)" value={plan.bonus} max={6} onChange={(bonus) => set({ bonus })} />}
        {!plan.id && <Count label={`Paid for (${home.per}s)`} value={plan.months} min={1} max={1200} onChange={(months) => set({ months })} />}
      </div>
      <textarea value={plan.notes} onChange={(e) => setPlan({ ...plan, notes: e.target.value })} placeholder="Notes about the place" rows={2} className={`${FIELD} w-full`} />
      {home.problems.map((p) => <p key={p} className="text-xs text-cyber-yellow">{p}</p>)}
      <div className="flex gap-3 items-center flex-wrap">
        <Value>
          Points {home.points}
          {home.most !== null && `/${home.most}`}
        </Value>
        <Value>
          {yen(home.price)} a {home.per}
        </Value>
        <Button disabled={busy || !answer || home.problems.length > 0 || (nuyen !== null && due > nuyen)} onClick={save}>
          {plan.id ? "Save the lifestyle" : "Move in"}
          {nuyen !== null && ` for ${yen(due)}`}
        </Button>
        <Button onClick={() => setPlan(null)}>Cancel</Button>
      </div>
    </div>
  );
}
