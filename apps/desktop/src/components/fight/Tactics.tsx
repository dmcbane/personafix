import { About } from "../BookText";
import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { thrown } from "../../dice";
import { isDown } from "../../fight";
import { perform } from "../../tactics";
import type { ComputedCharacter, Edition, Fight, Fighter, HouseRules, Maneuver, OtherModifier } from "../../store/types";
import { fmtErr } from "../../utils";
import { Check } from "../magic/parts";
import { noteShown, testsShown } from "../place/PlaceCard";
import { button, field } from "../sr6/ui";
import { name, t } from "../../lang";
import { Count, small } from "./parts";

const CHANGES = ["", "attack", "defense", "sight"];
const RATINGS = ["ar", "dr"];
const BLANK = { name: "", hits: 2, ours: { on: "attack", by: 0 }, theirs: { on: "attack", by: 0 } };

/** The dice of a leader as far as the sheet knows them: Run & Gun p. 98, Firing Squad p. 86. */
function leading(saved: ComputedCharacter | undefined): number {
  if (!saved) return 0;
  const { skills } = saved.pools;
  if (saved.base.edition === "SR5") return skills.find((s) => s.name === "Small Unit Tactics")?.pool ?? 0;
  const influence = skills.find((s) => s.name === "Influence");
  return influence ? influence.rating + influence.bonus + saved.computed_attributes.logic : 0;
}

/** A team does something together, and it counts for as long as the rules say. */
export default function Tactics({ edition, house, fight, group, onPerform }: {
  edition: Edition;
  house: HouseRules;
  fight: Fight;
  group: Record<string, ComputedCharacter>;
  onPerform: (added: OtherModifier[]) => void;
}) {
  const [known, setKnown] = useState<Maneuver[]>([]);
  const [error, setError] = useState("");
  const [open, setOpen] = useState(false);
  const [picked, setPicked] = useState("");
  const [own, setOwn] = useState(BLANK);
  const [part, setPart] = useState<Record<string, "in" | "glitch">>({});
  const [dice, setDice] = useState<number | null>(null);
  const [hits, setHits] = useState(0);
  const [critical, setCritical] = useState(false);
  const [told, setTold] = useState("");
  useEffect(() => {
    if (!open || edition === "SR4") return;
    invoke<Maneuver[]>("list_maneuvers", { edition, house }).then(setKnown, (err) => setError(fmtErr(err)));
  }, [open, edition]);

  if (!open) return <button className={button} onClick={() => setOpen(true)}>{t("A maneuver…")}</button>;
  const there = fight.fighters.filter((f) => !f.out && !isDown(f));
  // In the order in which they were ticked.
  const team = Object.keys(part).flatMap((id) => there.find((f) => f.id === id) ?? []);
  const leader: Fighter | undefined = team[0];
  const idOf = (f: Fighter) => f.character ?? f.id;
  const pool = dice ?? leading(leader?.character ? group[leader.character] : undefined);
  const shift = ({ on, by }: { on: string; by: number }) => (by === 0 ? [] : [{ on: on || "all", by, per: 0 }]);
  const maneuver: Maneuver = known.find((m) => m.name === picked)
    ?? { name: own.name.trim(), hits: own.hits, team: shift(own.ours), enemy: shift(own.theirs), note: "", source: "", page: "" };
  const go = () => {
    const enemies = there.filter((f) => !part[f.id] && f.against !== leader.against).map(idOf);
    const { works, edge, modifiers } = perform(edition, maneuver, {
      hits, critical, team: team.map((f) => ({ id: idOf(f), glitch: part[f.id] === "glitch" })), enemies, round: fight.round, pass: fight.pass,
    });
    onPerform(modifiers);
    const called = maneuver.name;
    setTold([
      works ? t("{name} works.", { name: name("tactics/maneuvers", called) }) : t("{name} fails.", { name: name("tactics/maneuvers", called) }),
      !works && modifiers.length > 0 && t("The team is out of position."),
      edge && t("The leader says who gains a point of Edge."),
    ].filter(Boolean).join(" "));
    setCritical(false);
    setHits(0);
    setPart(Object.fromEntries(team.map((f) => [f.id, "in" as const])));
  };
  const change = (whom: "ours" | "theirs", label: string) => (
    <span className="flex items-end gap-1">
      <label className={`${small} flex flex-col gap-1`}>
        {label}
        <select aria-label={label} value={own[whom].on} onChange={(e) => setOwn({ ...own, [whom]: { ...own[whom], on: e.target.value } })} className={field}>
          {CHANGES.map((c) => <option key={c} value={c}>{testsShown(c)}</option>)}
          {edition === "SR6" && RATINGS.map((r) => <option key={r} value={r}>{r === "ar" ? t("Attack Rating") : t("Defense Rating")}</option>)}
        </select>
      </label>
      <Count label={whom === "ours" ? t("Team, + or −") : t("Others, + or −")} value={own[whom].by} least={-20} most={20} onChange={(by) => setOwn({ ...own, [whom]: { ...own[whom], by } })} />
    </span>
  );
  const say = (all: Maneuver["team"]) => all.map(({ on, by, per }) => {
    const text = ["ar", "dr", "dv", "initiative"].includes(on) ? noteShown(`${on} ${by}`) : `${testsShown(on === "all" ? "" : on)} ${by > 0 ? "+" : ""}${by}`;
    return per > 0 ? t("{what} for each {n} hits", { what: text, n: per }) : text;
  }).join(", ");
  return (
    <div className="border border-cyber-border rounded px-3 py-2 space-y-2" data-tactics>
      <div className="flex flex-wrap items-end gap-3">
        {known.length > 0 && (
          <label className={`${small} flex flex-col gap-1`}>
            {t("Maneuver")}
            <select aria-label={t("Maneuver")} value={picked} onChange={(e) => setPicked(e.target.value)} className={field}>
              <option value="">{t("one of your own")}</option>
              {known.map((m) => <option key={m.name} value={m.name}>{name("tactics/maneuvers", m.name)}</option>)}
            </select>
          </label>
        )}
        {!picked && <>
          <label className={`${small} flex flex-col gap-1`}>
            {t("Name")}
            <input aria-label={t("Name of the maneuver")} value={own.name} onChange={(e) => setOwn({ ...own, name: e.target.value })} className={`${field} w-40`} />
          </label>
          <Count label={t("Hits needed")} value={own.hits} least={1} most={20} onChange={(n) => setOwn({ ...own, hits: n })} />
          {change("ours", t("For the team"))}
          {change("theirs", t("For the others"))}
        </>}
      </div>
      {picked && (
        <p className={small} data-maneuver>
          {maneuver.hits > 0 ? t("Needs {n} hits.", { n: maneuver.hits }) : t("The hits say how much it does.")}
          {maneuver.team.length > 0 && ` ${t("The team: {what}.", { what: say(maneuver.team) })}`}
          {maneuver.enemy.length > 0 && ` ${t("The others: {what}.", { what: say(maneuver.enemy) })}`}
          {maneuver.note && ` ${name("tactics/maneuvers", maneuver.note)}.`} {t("{book}, p. {page}", { book: name("books/books", maneuver.source), page: maneuver.page })}
          <About of={{ edition, kinds: "tactics/maneuvers", name: maneuver.name, source: maneuver.source }} />
        </p>
      )}
      <div className="flex flex-wrap items-center gap-x-4 gap-y-1">
        <span className={small}>{t("Who takes part; the first one leads")}</span>
        {there.map((f) => (
          <span key={f.id} className="flex items-center gap-2">
            <Check label={t("{name} takes part", { name: f.name })} checked={!!part[f.id]} onChange={(on) => {
              const { [f.id]: _, ...rest } = part;
              setPart(on ? { ...rest, [f.id]: "in" } : rest);
            }}>{f.name}</Check>
            {edition === "SR5" && part[f.id] && (
              <Check label={t("{name} glitched", { name: f.name })} checked={part[f.id] === "glitch"} onChange={(on) => setPart({ ...part, [f.id]: on ? "glitch" : "in" })}>{t("glitch")}</Check>
            )}
          </span>
        ))}
      </div>
      <div className="flex flex-wrap items-end gap-3">
        <Count label={t("Dice of the leader, with help")} value={pool} onChange={setDice} />
        <button className={button} disabled={pool === 0} onClick={() => setHits(thrown(pool).filter((d) => d >= 5).length)}>{t("Roll")}</button>
        <Count label={t("Hits of the team")} value={hits} onChange={setHits} />
        <Check checked={critical} onChange={setCritical}>{t("Critical glitch")}</Check>
        <button className={button} disabled={!leader || !maneuver.name} onClick={go}>{t("Carry it out")}</button>
        <button className={button} onClick={() => setOpen(false)}>{t("Close")}</button>
      </div>
      {edition !== "SR4" && <p className={small}>
        {edition === "SR5"
          ? t("Small Unit Tactics + Intuition of the leader. It counts for this Combat Turn. If it fails, the team loses as many dice for defense in this pass.")
          : t("Influence + Logic of the leader, a Major Action of everybody, or a Minor Action if all have Small Unit Tactics. It counts for this round.")}
        {" "}{t("{book}, p. {page}", { book: name("books/books", edition === "SR5" ? "RG" : "FS"), page: edition === "SR5" ? "98" : "86" })}
      </p>}
      {edition === "SR4" && <p className={small}>{t("The books of this edition have no rules for it. What you enter counts for this Combat Turn.")}</p>}
      {told && <p role="status" className="text-sm text-cyber-green break-words">{told}</p>}
      {error && <p role="alert" className="text-sm text-cyber-red break-words">{error}</p>}
    </div>
  );
}
