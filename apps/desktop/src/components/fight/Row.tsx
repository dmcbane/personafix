import { useState } from "react";
import { isDown, numbersOf, scoreOf, type Now } from "../../fight";
import { wounded } from "../../host";
import { initiativeShown } from "../../store/helpers";
import { noteShown, testsShown } from "../place/PlaceCard";
import { ASTRAL, placesOf } from "../../store/initiative";
import type { ComputedCharacter, Edition, Fighter, Host, Opponent, OtherModifier } from "../../store/types";
import { Check } from "../magic/parts";
import { button, field, RemoveButton } from "../sr6/ui";
import { name, t, within } from "../../lang";
import { BlockEditor, BlockShown } from "./Block";
import IcLine from "./IcLine";
import { Monitor, small } from "./parts";

/** Someone in the fight. `saved`: a character of the campaign. */
export default function Row({ edition, fighter, now, saved, host, inside, affected, pass, next, tied, onChange, onDamage, onScore, onActed, onRead, onRemove, onAnother, onKeep, onCharacter }: {
  edition: Edition;
  fighter: Fighter;
  now: Now;
  saved: ComputedCharacter | undefined;
  host: Host | null;
  /** Those in the host. */
  inside: ComputedCharacter[];
  /** What a maneuver does to this one. */
  affected: OtherModifier[];
  pass: number;
  /** It is this one's turn. */
  next: boolean;
  tied: boolean;
  onChange: (part: Partial<Fighter>) => void;
  onDamage: (damage: { physical?: number; stun?: number }) => void;
  onScore: (score: number) => void;
  onActed: () => void;
  onRead: () => void;
  onRemove: () => void;
  onAnother: () => void;
  onKeep: (block: Opponent) => void;
  /** To make a character of it. */
  onCharacter: (block: Opponent) => void;
}) {
  const [text, setText] = useState<string | null>(null);
  const [editing, setEditing] = useState(false);
  const { block } = fighter;
  // SR6 core p. 203.
  const lost = fighter.character ? 0 : wounded(edition, fighter);
  const gone = fighter.character !== null && !saved;
  const score = scoreOf(edition, fighter, now, pass);
  const places = saved && edition !== "SR6" ? placesOf(saved) : [];
  const say = () => {
    const wanted = Number(text);
    if (text?.trim() && Number.isInteger(wanted)) onScore(wanted);
    setText(null);
  };
  const state = gone ? t("not in this campaign any more") : fighter.out ? t("out of the fight") : isDown(now) ? t("down")
    : score === null ? t("not rolled yet") : fighter.acted ? t("has acted") : next ? t("acts now") : tied ? t("tied") : "";
  return (
    <div
      data-fighter={fighter.name}
      data-next={next || undefined}
      className={`border rounded px-3 py-2 space-y-1 ${next ? "border-cyber-green bg-cyber-green/10" : "border-cyber-border bg-cyber-surface"} ${
        fighter.out || gone || isDown(now) || fighter.acted ? "opacity-60" : ""
      }`}
    >
      <div className="flex flex-wrap items-center gap-2">
        <input
          aria-label={t("Score of {name}", { name: fighter.name })}
          value={text ?? (score === null ? "" : String(score))}
          placeholder="—"
          disabled={gone}
          onChange={(e) => setText(e.target.value)}
          onBlur={say}
          onKeyDown={(e) => e.key === "Enter" && say()}
          className={`${field} w-14 text-center font-mono font-bold text-cyber-green`}
        />
        <span className={`font-medium break-words min-w-0 ${fighter.against ? "text-cyber-red" : "text-cyber-text"}`}>{fighter.name}</span>
        <span className={small}>{initiativeShown(edition, now.initiative, now.dice)}</span>
        {fighter.lieutenant && <span className={small}>{t("Lieutenant")}</span>}
        {lost > 0 && <span className="text-xs font-mono text-cyber-red">−{lost} {t("wound modifier")}</span>}
        {state && <span className="text-xs font-mono text-cyber-yellow">{state}</span>}
        <span className="flex-1" />
        {next && <button className={button} onClick={onActed}>{t("Has acted")}</button>}
        {fighter.hub && <button className={button} aria-label={t("Read {name}", { name: fighter.name })} onClick={onRead}>{t("Read")}</button>}
        <button className={button} aria-label={fighter.out ? t("{name} comes back", { name: fighter.name }) : t("{name} leaves the fight", { name: fighter.name })} onClick={() => onChange({ out: !fighter.out })}>
          {fighter.out ? t("Back in") : t("Out")}
        </button>
        <RemoveButton name={fighter.name} onClick={onRemove} />
      </div>
      {affected.length > 0 && (
        <p className="text-xs font-mono text-cyber-yellow" data-affected={fighter.name}>
          {affected.map((o) => `${name("tactics/maneuvers", o.what)}: ${o.dice === 0 ? noteShown(o.note) : `${testsShown(o.tests)} ${o.dice > 0 ? "+" : ""}${o.dice}`}`).join(" · ")}
        </p>
      )}
      {places.length > 0 && (
        <select aria-label={t("Where {name} acts", { name: fighter.name })} value={fighter.place} onChange={(e) => onChange({ place: e.target.value, rolled: null })} className={`${field} text-xs`}>
          <option value="">{t("Physical world")}</option>
          {places.map((i) => <option key={i.name} value={i.name}>{i.name === ASTRAL ? t(ASTRAL) : t("Matrix, {mode}", { mode: within(t(i.name)) })}</option>)}
        </select>
      )}
      {!gone && (
        <div className="space-y-0.5">
          <Monitor of={fighter.name} label={now.stun_boxes === 0 ? t("Damage") : t("Physical")} filled={now.physical} boxes={now.physical_boxes} onChange={(physical) => onDamage({ physical })} />
          <Monitor of={fighter.name} label={t("Stun")} filled={now.stun} boxes={now.stun_boxes} onChange={(stun) => onDamage({ stun })} />
        </div>
      )}
      {!gone && <Check label={t("{name} is on the other side in this fight", { name: fighter.name })} checked={fighter.against} onChange={(against) => onChange({ against })}>{t("On the other side")}</Check>}
      {fighter.ic && host && <IcLine edition={edition} host={host} ic={fighter.ic} lost={lost} targets={inside} />}
      {block && (
        <details className="text-xs">
          <summary className="cursor-pointer text-cyber-text-dim">{t("Stat block of {name}", { name: fighter.name })}</summary>
          <div className="space-y-2 pt-1">
            {editing
              ? <BlockEditor edition={edition} block={block} fighting onChange={(changed) => onChange(numbersOf(changed))} />
              : <BlockShown edition={edition} block={block} />}
            <div className="flex flex-wrap gap-2">
              <button className={button} aria-label={editing ? t("Finish changing {name}", { name: fighter.name }) : t("Change {name}", { name: fighter.name })} onClick={() => setEditing(!editing)}>{editing ? t("Done") : t("Change")}</button>
              <button className={button} aria-label={t("One more like {name}", { name: fighter.name })} onClick={onAnother}>{t("One more")}</button>
              <button className={button} aria-label={t("Save {name} for later", { name: fighter.name })} onClick={() => onKeep(block)}>{t("Save for later")}</button>
              <button className={button} aria-label={t("Make a character of {name}", { name: fighter.name })} onClick={() => onCharacter({ ...block, name: fighter.name })}>{t("Make a character of them…")}</button>
            </div>
          </div>
        </details>
      )}
      {!fighter.character && (
        <input aria-label={t("Notes on {name}", { name: fighter.name })} value={fighter.notes} placeholder={t("Notes")} onChange={(e) => onChange({ notes: e.target.value })} className={`${field} w-full text-xs`} />
      )}
    </div>
  );
}
