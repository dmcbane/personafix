import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { OwnedItem } from "../../store/types";
import { fmtErr } from "../../utils";
import Suggest from "../Suggest";
import { useItemOwner } from "../itemOwner";
import { Block, Button, Check, Count, FIELD, Finder, Line, Problem, Remove, Text, Value, useAnswer } from "../magic/parts";
import { anything, k, name, num, rich, said, t, tn, type Said } from "../../lang";

/** What rent is paid for. The texts are shown with `t(…)`. */
const PERIODS = {
  day: {
    price: k("{price} a day"),
    less: k("One day less for {name}"),
    more: k("One day more for {name}"),
    pay: k("Pay a day"),
    payFor: k("Pay a day for {name}"),
    passes: k("A day passes"),
    passesAt: k("A day passes at {name}"),
    paidFor: k("Paid for (days)"),
  },
  week: {
    price: k("{price} a week"),
    less: k("One week less for {name}"),
    more: k("One week more for {name}"),
    pay: k("Pay a week"),
    payFor: k("Pay a week for {name}"),
    passes: k("A week passes"),
    passesAt: k("A week passes at {name}"),
    paidFor: k("Paid for (weeks)"),
  },
  month: {
    price: k("{price} a month"),
    less: k("One month less for {name}"),
    more: k("One month more for {name}"),
    pay: k("Pay a month"),
    payFor: k("Pay a month for {name}"),
    passes: k("A month passes"),
    passesAt: k("A month passes at {name}"),
    paidFor: k("Paid for (months)"),
  },
};
type Period = keyof typeof PERIODS;

function paid(n: number, per: Period): string {
  if (per === "day") return tn(n, "paid for {n} day", "paid for {n} days");
  if (per === "week") return tn(n, "paid for {n} week", "paid for {n} weeks");
  return tn(n, "paid for {n} month", "paid for {n} months");
}

interface Rent {
  id: string;
  name: string;
  months: number;
  price: number;
  per: Period;
  planned: boolean;
  /** SR5: borough, district and city. */
  place: string;
  notes: string;
  /** Bought: no rent is due any more. */
  for_good: boolean;
  /** Nuyen for that; null if it can't be. */
  buying: number | null;
}

/** A place in a city. `security`: such as "AA"; empty if it isn't known. */
interface Area {
  name: string;
  security: string;
}

interface City {
  name: string;
  districts: (Area & { boroughs: Area[] })[];
}

interface Level {
  name: string;
  /** If it has no name of its own, as in "Level 2". */
  shown?: Said;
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
  city: string;
  district: string;
  borough: string;
  /** SR4: aspects bought for good, by name. */
  bought: string[];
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
  per: Period;
  cost: number;
  more: number;
  takes_bonus: boolean;
  problems: Said[];
  /** What the rules ask besides, for the players to judge. */
  notes: Said[];
  /** SR4: what the aspects bought for good cost. */
  once: number;
  item: OwnedItem;
  /** SR5: what the game data suggests. */
  cities: City[];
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
  city: "",
  district: "",
  borough: "",
  bought: [],
};

const yen = (n: number) => `${num((Math.ceil(n - 0.001) || 0))}¥`;
const lp = (n: number) => t("{n} LP", { n: `${n > 0 ? "+" : ""}${n}` });
const levelShown = (level: Level) => (level.shown ? said(level.shown) : anything(level.name));
const extraShown = (e: { name: string }) => name("lifestyles/qualities", e.name);
const categoryShown = (e: Extra) => name(["lifestyles/categories", ""], e.category);

/** Where a lifestyle is. Any name will do; the game data suggests some. */
function Place({ plan, cities, set }: { plan: Plan; cities: City[]; set: (part: Partial<Plan>) => void }) {
  const names = (all: { name: string }[] | undefined) => (all ?? []).map((a) => a.name);
  const city = cities.find((c) => c.name === plan.city);
  const district = city?.districts.find((d) => d.name === plan.district);
  const borough = district?.boroughs.find((b) => b.name === plan.borough);
  const security = borough?.security || district?.security;
  return (
    <div className="flex gap-2 flex-wrap items-center">
      <Suggest value={plan.city} onChange={(city) => set({ city })} options={names(cities)} placeholder={t("City")} />
      <Suggest value={plan.district} onChange={(district) => set({ district })} options={names(city?.districts)} placeholder={t("District")} />
      <Suggest value={plan.borough} onChange={(borough) => set({ borough })} options={names(district?.boroughs)} placeholder={t("Part of the district")} />
      {security && <Text>{t("Security rating {rating}", { rating: security })}</Text>}
    </div>
  );
}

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
  /** A hundred months at once are for good. */
  const buy = (rent: Rent) => {
    const home = item(rent.id);
    if (home) owner.pay(home, nuyen === null ? 100 : rent.months + 100, rent.buying ?? 0);
  };
  return (
    <div className="mt-6">
      <Block title={t("Where you live")}>
        <Problem text={error || problem} />
        {rents?.map((r) => ({ ...r, says: PERIODS[r.per], called: { name: anything(r.name) } })).map((r) => (
          <Line key={r.id} name={r.called.name} details={[r.place, r.notes].filter(Boolean).join(" · ")}>
            <Value>{t(r.says.price, { price: yen(r.price) })}</Value>
            <Text>{r.for_good ? t("bought for good") : paid(r.months, r.per)}</Text>
            {r.for_good ? (
              nuyen === null && r.months >= 100 && <Button label={t("Rent {name} again", r.called)} onClick={() => owner.pay(item(r.id)!, 1, 0)}>{t("Rent")}</Button>
            ) : nuyen === null ? (
              <>
                <Button label={t(r.says.less, r.called)} disabled={r.months <= 1} onClick={() => pay(r, -1)}>−</Button>
                <Button label={t(r.says.more, r.called)} onClick={() => pay(r, 1)}>+</Button>
              </>
            ) : (
              <>
                <Button label={t(r.says.payFor, r.called)} disabled={busy || r.price > nuyen} onClick={() => pay(r, 1)}>
                  {t(r.says.pay)}
                </Button>
                <Button label={t(r.says.passesAt, r.called)} disabled={busy || r.months === 0} onClick={() => pay(r, -1)}>
                  {t(r.says.passes)}
                </Button>
              </>
            )}
            {r.buying !== null && r.buying > 0 && (
              <Button label={t("Buy {name} for good", r.called)} disabled={busy || (nuyen !== null && r.buying > nuyen)} onClick={() => buy(r)}>
                {t("Buy for {price}", { price: yen(r.buying) })}
              </Button>
            )}
            {r.planned && (
              <Button label={t("Rebuild {name}", r.called)} disabled={busy} onClick={() => change(r.id)}>{t("Rebuild")}</Button>
            )}
          </Line>
        ))}
        {plan ? (
          <Planner plan={plan} setPlan={setPlan} />
        ) : (
          <div className="mt-2">
            <Button onClick={() => setPlan(NEW)}>{t("Build a lifestyle")}</Button>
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
  const points = (e: Extra) => (e.sizes.length > 1 ? t("{n} LP", { n: e.sizes.map((s) => s.points).join("/") }) : lp(e.sizes[0].points));
  const label = (e: Extra) => `${extraShown(e)} (${points(e)}${e.cost && e.cost !== "0" ? `, ${e.cost}¥` : ""})`;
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
          placeholder={t("Name of the place")}
          className={`${FIELD} flex-1 min-w-40`}
        />
        {home.bases.length > 0 && (
          <select aria-label={t("Lifestyle")} value={plan.base || home.plan.base} onChange={(e) => set({ base: e.target.value, levels: {} })} className={FIELD}>
            {home.bases.map((b) => <option key={b} value={b}>{edition === "SR4" ? t(b) : name("lifestyles/lifestyles", b)}</option>)}
          </select>
        )}
      </div>
      {edition === "SR5" && <Place plan={plan} cities={home.cities} set={set} />}
      <div className="flex gap-3 flex-wrap">
        {home.aspects.map((a) => (
          <span key={a.name} className="flex items-center gap-1 text-xs font-mono text-cyber-text-dim">
            {anything(a.name)}
            <select
              aria-label={anything(a.name)}
              value={levels[a.name] ?? 0}
              onChange={(e) => set({ levels: { ...levels, [a.name]: Number(e.target.value) } })}
              className={FIELD}
            >
              {a.levels.map((l, at) => (
                <option key={l.name} value={at}>
                  {levelShown(l)} ({lp(l.points)})
                </option>
              ))}
            </select>
            {edition === "SR4" && home.plan.base === "Advanced" && (home.aspects.find((one) => one.name === a.name)?.levels[levels[a.name] ?? 0]?.points ?? 0) > 0 && (
              <Check label={t("{name} bought for good", { name: anything(a.name) })} checked={plan.bought.includes(a.name)} onChange={(on) => set({ bought: on ? [...plan.bought, a.name] : plan.bought.filter((b) => b !== a.name) })}>
                {t("for good")}
              </Check>
            )}
          </span>
        ))}
      </div>
      <Finder
        what={t("lifestyle quality")}
        kinds="lifestyles/qualities"
        options={free.map((e) => ({ value: e.id, entry: { id: e.id, name: e.name }, name: e.name, shown: label(e), details: [categoryShown(e), e.page].join(", ") }))}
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
          {t("Add to the place")}
        </Button>
      </Finder>
      {qualities.map((q, at) => {
        const extra = of(q.id);
        if (!extra) return null;
        return (
          <Line key={`${q.id}${at}`} about={{ kinds: "lifestyles/qualities", id: q.id, name: extra.name }} name={extraShown(extra)} details={`${categoryShown(extra)}, ${extra.page}`}>
            {extra.sizes.length > 1 && (
              <select aria-label={t("Size of {name}", { name: extraShown(extra) })} value={q.size} onChange={(e) => setQualityAt(at, { size: Number(e.target.value) })} className={FIELD}>
                {extra.sizes.map((s, n) => <option key={s.name} value={n}>{levelShown(s)}</option>)}
              </select>
            )}
            {extra.open && (
              <input type="text" value={q.choice} onChange={(e) => setQualityAt(at, { choice: e.target.value })} placeholder={t("What for")} className={FIELD} />
            )}
            {extra.either && (
              <Check checked={q.nuyen} onChange={(nuyen) => setQualityAt(at, { nuyen })}>{t("Pay with nuyen")}</Check>
            )}
            <Value>{q.free ? t("free") : q.nuyen ? `${extra.cost}¥` : lp(extra.sizes[q.size]?.points ?? 0)}</Value>
            <Remove name={extraShown(extra)} disabled={false} onClick={() => set({ qualities: qualities.filter((_, i) => i !== at) })} />
          </Line>
        );
      })}
      <div className="flex gap-4 flex-wrap items-center">
        {edition !== "SR6" && (
          <>
            <Count label={t("Room-mates")} value={plan.roommates} max={10} onChange={(roommates) => set({ roommates })} />
            {edition === "SR5" && plan.roommates > 0 && (
              <Check checked={plan.split} onChange={(split) => set({ split })}>{t("They pay their share")}</Check>
            )}
            <label className="flex items-center gap-1 text-xs font-mono text-cyber-text-dim">
              {rich("You pay {percentage} %", {
                percentage: (
                  <input
                    type="number"
                    min={1}
                    max={900}
                    value={plan.percentage}
                    onChange={(e) => set({ percentage: Math.min(900, Math.max(1, Math.round(Number(e.target.value)))) })}
                    className={`${FIELD} w-16`}
                  />
                ),
              })}
            </label>
          </>
        )}
        {home.takes_bonus && <Count label={t("Extra points (1D6)")} value={plan.bonus} max={6} onChange={(bonus) => set({ bonus })} />}
        {!plan.id && <Count label={t(PERIODS[home.per].paidFor)} value={plan.months} min={1} max={1200} onChange={(months) => set({ months })} />}
      </div>
      <textarea value={plan.notes} onChange={(e) => setPlan({ ...plan, notes: e.target.value })} placeholder={t("Notes about the place")} rows={2} className={`${FIELD} w-full`} />
      {[...home.problems, ...home.notes].map((p) => <p key={p.english} className="text-xs text-cyber-yellow">{said(p)}</p>)}
      <div className="flex gap-3 items-center flex-wrap">
        <Value>{t("Points {points}", { points: home.most === null ? home.points : `${home.points}/${home.most}` })}</Value>
        <Value>{t(PERIODS[home.per].price, { price: yen(home.price) })}</Value>
        {home.once > 0 && <Value>{t("{price} once", { price: yen(home.once) })}</Value>}
        <Button disabled={busy || !answer || home.problems.length > 0 || (nuyen !== null && due > nuyen)} onClick={save}>
          {nuyen === null
            ? plan.id ? t("Save the lifestyle") : t("Move in")
            : t(plan.id ? "Save the lifestyle for {price}" : "Move in for {price}", { price: yen(due) })}
        </Button>
        <Button onClick={() => setPlan(null)}>{t("Cancel")}</Button>
      </div>
    </div>
  );
}
