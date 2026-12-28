import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { thrown } from "../../dice";
import { attributesOdd, cut, HIGHEST, hostOf, launch, RESTART, unable, withHost, withoutHost, withRating } from "../../host";
import { CONVERGENCE, marked, MOST_MARKS } from "../../matrix5";
import { conditionWith } from "../../store/initiative";
import type { ComputedCharacter, Condition, Edition, Fight, Host, HouseRules, Ic, IcKind } from "../../store/types";
import { fmtErr } from "../../utils";
import { Check } from "../magic/parts";
import { button, field, pageShown, RemoveButton, testShown } from "../sr6/ui";
import { name, t } from "../../lang";
import { card, Count, small } from "./parts";

type Known = IcKind & { name: string };

const OWN: Ic = { kind: "", defense: "INT Firewall", limit: "", effect: "", source: "", page: "", rating: 3, program: "", program_rating: 3 };
/** What a target can defend with, SR5 p. 247-249 and SR6 p. 186-187. */
const DEFENSES = ["WIL", "INT", "LOG"].flatMap((own) => ["Firewall", "Data Processing", "Sleaze", "Attack"].map((icon) => `${own} ${icon}`));
const LONG: Record<string, string> = { WIL: "Willpower", INT: "Intuition", LOG: "Logic", CHA: "Charisma" };
export const defenseShown = (defense: string) => testShown(defense.replace(/^(\w+) /, (_, own: string) => `${LONG[own] ?? own} + `));

const REASONS = {
  there: () => t("One of this kind is running: a host has one of each."),
  full: () => t("It runs as many as its rating allows."),
  launched: () => t("It has launched one in this turn."),
  late: () => t("IC is launched at the beginning of a turn."),
};

/** One more marks and one less, for a character in the host. */
function Marks({ saved, host, onDamage }: { saved: ComputedCharacter; host: string; onDamage: (condition: Condition) => void }) {
  const state = saved.condition.sr5_matrix;
  const { name } = saved.base;
  const theirs = state.marks.find((m) => m.name === host)?.theirs ?? 0;
  const mark = (n: number) => {
    const all = state.marks.some((m) => m.name === host) ? state.marks : [...state.marks, { name: host, own: 0, theirs: 1 }];
    onDamage(conditionWith(saved, { sr5_matrix: { ...state, marks: marked(all, host, { theirs: n }) } }));
  };
  return (
    <span className={`${small} flex flex-wrap items-center gap-1`} data-marks={name}>
      {t("Marks on {name}", { name })} <span className="text-cyber-text font-bold">{theirs}/{MOST_MARKS}</span>
      <button className={button} disabled={!host || theirs < 1} aria-label={t("One mark less on {name}", { name })} onClick={() => mark(theirs - 1)}>−</button>
      <button className={button} disabled={!host || theirs >= MOST_MARKS} aria-label={t("One mark more on {name}", { name })} onClick={() => mark(theirs + 1)}>+</button>
      {t("Overwatch Score")} {state.overwatch}/{CONVERGENCE}
      {state.overwatch >= CONVERGENCE && theirs < MOST_MARKS && (
        <button className={button} disabled={!host} onClick={() => mark(MOST_MARKS)}>{t("Convergence: the host gets three marks")}</button>
      )}
    </span>
  );
}

/** A host with its IC, or a node in SR4. */
export default function HostCard({ edition, house, fight, group, onChange, onDamage }: {
  edition: Edition;
  house: HouseRules;
  fight: Fight;
  group: ComputedCharacter[];
  onChange: (fight: Fight) => void;
  onDamage: (id: string, condition: Condition) => void;
}) {
  const { host } = fight;
  const sr4 = edition === "SR4";
  const [known, setKnown] = useState<Known[]>([]);
  const [error, setError] = useState("");
  const [picked, setPicked] = useState("");
  const [own, setOwn] = useState(OWN);
  const [text, setText] = useState<string | null>(null);
  useEffect(() => {
    if (sr4) return;
    invoke<Known[]>("list_ic", { edition, house }).then(setKnown, (err) => setError(fmtErr(err)));
  }, [edition]);

  if (!host) {
    return <button className={button} onClick={() => onChange({ ...fight, host: hostOf(edition, "") })}>{sr4 ? t("A node with IC…") : t("A host with IC…")}</button>;
  }
  const set = (part: Partial<Host>) => onChange(withHost(edition, fight, { ...host, ...part }));
  const count = (label: string, key: "attack" | "sleaze" | "data_processing" | "firewall" | "response" | "system") =>
    <Count label={label} value={host[key]} most={20} onChange={(value) => set({ [key]: value })} />;
  const found = known.find((k) => k.name === picked);
  const ic: Ic = found
    ? { ...OWN, kind: found.name, defense: found.defense, limit: found.limit, effect: found.effect, source: found.source, page: found.page }
    : { ...own, kind: own.kind.trim(), defense: sr4 ? "" : own.defense, limit: edition === "SR5" ? "Attack" : "" };
  const reason = unable(edition, fight, ic.kind);
  const inside = group.filter((c) => host.inside.includes(c.base.id));
  /** Its name is what marks are kept under, so they come along. */
  const rename = () => {
    const name = (text ?? host.name).trim();
    setText(null);
    if (name === host.name) return;
    set({ name });
    for (const c of inside) {
      const state = c.condition.sr5_matrix;
      if (!host.name || !state.marks.some((m) => m.name === host.name)) continue;
      const marks = state.marks.map((m) => (m.name === host.name ? { ...m, name } : m)).filter((m) => m.name);
      onDamage(c.base.id, conditionWith(c, { sr5_matrix: { ...state, marks } }));
    }
  };
  const further = (key: "cutting" | "restarting", dice: number) => set({ [key]: host[key] + thrown(dice).filter((d) => d >= 5).length });
  return (
    <div className={`${card} space-y-3`} data-host>
      <div className="flex flex-wrap items-end gap-3">
        <label className={`${small} flex flex-col gap-1`}>
          {t("Name")}
          <input aria-label={sr4 ? t("Name of the node") : t("Name of the host")} value={text ?? host.name} onChange={(e) => setText(e.target.value)} onBlur={rename} onKeyDown={(e) => e.key === "Enter" && rename()} className={`${field} w-40`} />
        </label>
        {sr4 ? <>
          {count(t("Response"), "response")}
          {count(t("System"), "system")}
        </> : <>
          <Count label={t("Host rating")} value={host.rating} least={1} most={HIGHEST} onChange={(rating) => onChange(withHost(edition, fight, withRating(host, rating)))} />
          {count(t("Attack"), "attack")}
          {count(t("Sleaze"), "sleaze")}
          {count(t("Data Processing"), "data_processing")}
        </>}
        {count(t("Firewall"), "firewall")}
        <span className="flex-1" />
        <RemoveButton name={host.name || (sr4 ? t("the node") : t("the host"))} onClick={() => onChange(withoutHost(fight))} />
      </div>
      {!sr4 && attributesOdd(host) && (
        <p className={small}>{t("Usually they are the rating and 1, 2 and 3 more, in any order.")} {pageShown(edition === "SR5" ? 247 : 185)}</p>
      )}

      {group.length > 0 && (
        <div className="flex flex-wrap items-center gap-x-4 gap-y-1">
          <span className={small}>{t("Inside")}</span>
          {group.map(({ base: { id, name } }) => (
            <Check key={id} label={t("{name} is inside", { name })} checked={host.inside.includes(id)}
              onChange={(on) => set({ inside: on ? [...host.inside, id] : host.inside.filter((i) => i !== id) })}>{name}</Check>
          ))}
        </div>
      )}
      {edition === "SR5" && inside.map((c) => <Marks key={c.base.id} saved={c} host={host.name} onDamage={(condition) => onDamage(c.base.id, condition)} />)}
      {edition === "SR5" && inside.length > 0 && !host.name && <p className={small}>{t("Marks need a name to be kept under.")}</p>}

      {sr4 && (
        <div className="flex flex-wrap items-end gap-3">
          <label className={`${small} flex flex-col gap-1`}>
            {t("Alert")}
            <select aria-label={t("Alert")} value={host.alert} onChange={(e) => set({ alert: e.target.value, cutting: 0, restarting: 0 })} className={field}>
              <option value="">{t("none")}</option>
              <option value="general">{t("general")}</option>
              <option value="restricted">{t("restricted: Firewall +4 against the intruder")}</option>
            </select>
          </label>
          {host.alert !== "" && <>
            <button className={button} onClick={() => further("cutting", cut(fight))}>{t("Cut the connection ({dice})", { dice: cut(fight) })}</button>
            <span className={small} data-cutting>{t("{n} hits, more than the intruder's Exploit cut it (+2 with a security account, +4 as admin)", { n: host.cutting })}</span>
            <button className={button} onClick={() => further("restarting", host.system + host.response)}>{t("Restart ({dice})", { dice: host.system + host.response })}</button>
            <span className={host.restarting >= RESTART ? "text-xs font-mono text-cyber-red" : small} data-restarting>
              {host.restarting >= RESTART ? t("It restarts: everybody in it is logged off.") : t("{n} of {of} hits", { n: host.restarting, of: RESTART })}
            </span>
            <span className={small}>{t("One roll each Combat Turn.")} {pageShown(238)}</span>
          </>}
        </div>
      )}

      <div className="flex flex-wrap items-end gap-3">
        {known.length > 0 && (
          <label className={`${small} flex flex-col gap-1`}>
            {t("Kind of IC")}
            <select aria-label={t("Kind of IC")} value={picked} onChange={(e) => setPicked(e.target.value)} className={field}>
              <option value="">{t("one of your own")}</option>
              {known.map((k) => <option key={k.name} value={k.name}>{name("hosts/ic", k.name)}</option>)}
            </select>
          </label>
        )}
        {!found && <>
          <label className={`${small} flex flex-col gap-1`}>
            {t("Name")}
            <input aria-label={t("Name of the IC")} value={own.kind} onChange={(e) => setOwn({ ...own, kind: e.target.value })} className={`${field} w-32`} />
          </label>
          {sr4 ? <>
            <Count label={t("Rating of the IC")} value={own.rating} least={1} most={12} onChange={(rating) => setOwn({ ...own, rating })} />
            <label className={`${small} flex flex-col gap-1`}>
              {t("Attacks with")}
              <input aria-label={t("Attacks with")} value={own.program} onChange={(e) => setOwn({ ...own, program: e.target.value })} className={`${field} w-32`} />
            </label>
            <Count label={t("Rating of the program")} value={own.program_rating} most={12} onChange={(program_rating) => setOwn({ ...own, program_rating })} />
          </> : <>
            <label className={`${small} flex flex-col gap-1`}>
              {t("The target defends with")}
              <select aria-label={t("The target defends with")} value={own.defense} onChange={(e) => setOwn({ ...own, defense: e.target.value })} className={field}>
                <option value="">{t("nothing: it doesn't attack")}</option>
                {DEFENSES.map((d) => <option key={d} value={d}>{defenseShown(d)}</option>)}
              </select>
            </label>
            <label className={`${small} flex flex-col gap-1`}>
              {t("What a hit does")}
              <input aria-label={t("What a hit does")} value={own.effect} onChange={(e) => setOwn({ ...own, effect: e.target.value })} className={`${field} w-56`} />
            </label>
          </>}
        </>}
        <button className={button} disabled={!ic.kind || reason !== ""} onClick={() => onChange(launch(edition, fight, ic, () => crypto.randomUUID()))}>{t("Launch the IC")}</button>
        {ic.kind && reason !== "" && <span className={small} data-reason>{REASONS[reason]()}</span>}
      </div>
      {edition === "SR6" && known.length === 0 && !error && (
        <p className={small}>{t("The game data has no IC for this edition. docs/game-master.md says how to enter that of your own book.")}</p>
      )}
      {error && <p role="alert" className="text-sm text-cyber-red break-words">{error}</p>}
    </div>
  );
}
