import type { Barrier, Edition, OtherModifier, Senses, Surroundings } from "../../store/types";
import type { Place } from "../../store/scene";
import { behind, cleared, isQuiet } from "../../surroundings";
import { name, t, tn } from "../../lang";
import { Check } from "../magic/parts";
import { button, field, pageShown, RemoveButton } from "../sr6/ui";
import { card, Count, Monitor, small } from "../fight/parts";
import Eyes from "./Eyes";

export interface Somebody {
  id: string;
  name: string;
  suggested: string[];
}

const SR4_LIGHT: Record<string, () => string> = {
  dark: () => t("Darkness"), partial: () => t("Partial light"), glare: () => t("Glare"),
  mist: () => t("Light mist, rain or smoke"), thick: () => t("Thick mist, rain or smoke"), thermal: () => t("Thermal smoke"),
};
const SR5_LIGHT: [string, () => string][] = [
  ["partial", () => t("Partial light")], ["dim", () => t("Dim light")], ["dark", () => t("Darkness")],
  ["weak", () => t("Weak glare")], ["glare", () => t("Glare")], ["blinding", () => t("Blinding glare")],
];
const TESTS: [string, () => string][] = [
  ["", () => t("every test")], ["ranged", () => t("shots and throws")], ["melee", () => t("close combat")], ["attack", () => t("shots, throws and close combat")], ["defense", () => t("Defense")],
  ["sight", () => t("noticing something")], ["magic", () => t("magic")], ["matrix", () => t("the Matrix")],
];

export const testsShown = (tests: string) => TESTS.find(([id]) => id === tests)?.[1]() ?? tests;

function Choice({ label, value, options, onChange }: { label: string; value: string; options: [string, string][]; onChange: (value: string) => void }) {
  return (
    <label className={`${small} flex flex-col gap-1`}>
      {label}
      <select aria-label={label} value={value} onChange={(e) => onChange(e.target.value)} className={field}>
        {options.map(([id, text]) => <option key={id} value={id}>{text}</option>)}
      </select>
    </label>
  );
}

/** "Attack Rating +2", or what somebody wrote. */
export function noteShown(note: string): string {
  const [, on, by] = /^(ar|dr|dv|initiative) (-?\d+)$/.exec(note) ?? [];
  if (!on) return name("tactics/maneuvers", note);
  const signed = Number(by) > 0 ? `+${by}` : by;
  return `${on === "ar" ? t("Attack Rating") : on === "dr" ? t("Defense Rating") : on === "dv" ? t("Damage") : t("Initiative")} ${signed}`;
}

/** For whom a modifier is, and how long. */
export function limitsShown({ who, until, note }: OtherModifier, people: Somebody[]): string {
  const called = who.flatMap((id) => people.find((p) => p.id === id)?.name ?? []);
  const end = until && (until.pass > 0 ? t("until pass {pass} of turn {round} is over", until) : t("until turn {round} is over", { round: until.round }));
  return [note && noteShown(note), who.length > 0 && t("only for {names}", { names: called.join(", ") || "—" }), end].filter(Boolean).join(" · ");
}

const steps = (first: string, ...rest: string[]): [string, string][] => [first, ...rest].map((text, i) => [String(i), text]);

/** What the game master says about the place, and how everybody perceives it. */
export default function PlaceCard({ edition, place, people, onChange }: {
  edition: Edition;
  place: Place;
  people: Somebody[];
  onChange: (now: Surroundings) => void;
}) {
  const { now, sight } = place;
  const set = (part: Partial<Surroundings>) => onChange({ ...now, ...part });
  const other = (at: number, part: Partial<Surroundings["others"][number]>) => set({ others: now.others.map((o, i) => (i === at ? { ...o, ...part } : o)) });
  const barrier = (id: string, part: Partial<Barrier>) => set({ barriers: now.barriers.map((b) => (b.id === id ? { ...b, ...part } : b)) });
  const senses = (id: string, of: Senses) => set({ people: { ...now.people, [id]: of } });
  const lights: [string, string][] = edition === "SR4"
    ? sight.map((r) => [r.id, SR4_LIGHT[r.id]?.() ?? r.name])
    : SR5_LIGHT.map(([id, label]) => [id, label()]);
  return (
    <div className={`${card} space-y-3`} data-place>
      <div className="flex flex-wrap items-end gap-3">
        {edition !== "SR6" && sight.length > 0 && (
          <Choice label={t("Light")} value={now.light} options={[["", t("nothing special")], ...lights]} onChange={(light) => set({ light })} />
        )}
        {edition === "SR5" && sight.length > 0 && <>
          <Choice label={t("Rain, fog or smoke")} value={String(now.air)} options={steps(t("none"), t("light"), t("moderate"), t("heavy"))} onChange={(air) => set({ air: Number(air) })} />
          <Choice label={t("Wind")} value={String(now.wind)} options={steps(t("none"), t("light"), t("moderate"), t("strong"))} onChange={(wind) => set({ wind: Number(wind) })} />
          <Check checked={now.thermal} onChange={(thermal) => set({ thermal })}>{t("Thermal smoke")}</Check>
        </>}
        {edition !== "SR4" && <Count label={t("Noise")} value={now.noise} onChange={(noise) => set({ noise })} />}
        {edition !== "SR6" && <Count label={t("Background count")} value={now.background} least={-24} most={24} onChange={(background) => set({ background })} />}
        {!isQuiet(now) && <button className={button} onClick={() => onChange(cleared(now))}>{t("Nothing special any more")}</button>}
      </div>
      {edition !== "SR6" && sight.length === 0 && (
        <p className={small}>{t("The game data has no table for light and weather. docs/game-master.md says how to enter that of your own book; until then, use another modifier.")}</p>
      )}
      {edition === "SR6" && <p className={small}>{t("Light and weather take no dice: whoever clearly sees better or stands better gains a point of Edge.")} {pageShown(118)}</p>}
      {edition === "SR4" && now.background !== 0 && (
        <p className={small}>{t("Magic is {n} lower for Force and powers, too: at 0 there is no magic at all. Drain is resisted as if the Force was {n} higher. Foci, sustained spells and spirits lose as much Force.", { n: Math.abs(now.background) })} {t("{book}, p. {page}", { book: name("books/books", "SM"), page: "118" })}</p>
      )}
      {edition === "SR5" && now.background !== 0 && (
        <p className={small}>{tn(Math.abs(now.background), "Active foci, sustained spells, rituals and preparations lose {n} point of Force or Potency.", "Active foci, sustained spells, rituals and preparations lose {n} points of Force or Potency.")} {t("{book}, p. {page}", { book: name("books/books", "SG"), page: "32" })}</p>
      )}

      <div className="space-y-2">
        {now.others.map((o, i) => (
          <div key={i} className="flex flex-wrap items-end gap-2">
            <input aria-label={t("What modifier {n} is", { n: i + 1 })} placeholder={t("What it is")} value={o.what} onChange={(e) => other(i, { what: e.target.value })} className={`${field} flex-1 min-w-32`} />
            <Count label={t("Dice, + or −")} value={o.dice} least={-20} most={20} onChange={(dice) => other(i, { dice })} />
            <Choice label={t("For")} value={o.tests} options={TESTS.map(([id, label]) => [id, label()])} onChange={(tests) => other(i, { tests })} />
            {limitsShown(o, people) && <span className={`${small} basis-full`} data-limits>{limitsShown(o, people)}</span>}
            <RemoveButton name={o.what || t("the modifier")} onClick={() => set({ others: now.others.filter((_, j) => j !== i) })} />
          </div>
        ))}
        {now.barriers.map((b) => <BarrierRow key={b.id} edition={edition} barrier={b} onChange={(part) => barrier(b.id, part)} onRemove={() => set({ barriers: now.barriers.filter((x) => x.id !== b.id) })} />)}
        <div className="flex flex-wrap gap-2">
          <button className={button} onClick={() => set({ others: [...now.others, { what: "", dice: -1, tests: "", who: [], until: null, note: "" }] })}>{t("Another modifier")}</button>
          <button className={button} onClick={() => set({ barriers: [...now.barriers, { id: crypto.randomUUID(), name: "", structure: 1, armor: 0, damage: 0, transparent: false }] })}>{t("A barrier")}</button>
        </div>
      </div>

      {people.length > 0 && (
        <details>
          <summary className="cursor-pointer text-xs text-cyber-text-dim">{t("How everybody sees, and whom it doesn't affect")}</summary>
          <div className="space-y-3 pt-2">
            {people.map((p) => (
              <div key={p.id} data-eyes={p.name}>
                <p className="text-sm text-cyber-text">{p.name}</p>
                <Eyes edition={edition} name={p.name} senses={now.people[p.id]} suggested={p.suggested} onChange={(of) => senses(p.id, of)} />
              </div>
            ))}
          </div>
        </details>
      )}
    </div>
  );
}

function BarrierRow({ edition, barrier: b, onChange, onRemove }: { edition: Edition; barrier: Barrier; onChange: (part: Partial<Barrier>) => void; onRemove: () => void }) {
  const called = b.name || t("Barrier");
  const { armor, dice, holds, less, boxes } = behind(edition, b);
  const page = pageShown(edition === "SR4" ? 166 : edition === "SR5" ? 197 : 111);
  return (
    <div className="border border-cyber-border rounded px-3 py-2 space-y-1" data-barrier={called}>
      <div className="flex flex-wrap items-end gap-2">
        <input aria-label={t("Name of the barrier")} placeholder={t("Barrier")} value={b.name} onChange={(e) => onChange({ name: e.target.value })} className={`${field} flex-1 min-w-32`} />
        <Count label={t("Structure")} value={b.structure} least={1} onChange={(structure) => onChange({ structure, damage: Math.min(b.damage, structure) })} />
        {edition !== "SR6" && <Count label={t("Armor")} value={b.armor} onChange={(armor) => onChange({ armor })} />}
        {edition !== "SR6" && <Check checked={b.transparent} onChange={(transparent) => onChange({ transparent })}>{t("Transparent")}</Check>}
        <RemoveButton name={called} onClick={onRemove} />
      </div>
      <Monitor of={called} label={t("Damage")} filled={b.damage} boxes={boxes} onChange={(damage) => onChange({ damage })} />
      <p className={small}>
        {edition === "SR6"
          ? t("Whoever is completely behind it takes {less} less damage, before net hits are added.", { less })
          : [
              t("Damage up to {holds}, after AP, doesn't come through.", { holds }),
              edition === "SR4" ? t("What does meets {armor} more armor.", { armor }) : t("It resists with {dice} dice; a target behind it takes what is above the Structure.", { dice: b.structure + b.armor }),
              dice < 0 && t("Shooting blind through it costs {n} dice.", { n: -dice }),
            ].filter(Boolean).join(" ")}{" "}
        {page}
      </p>
    </div>
  );
}
