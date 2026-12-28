import { useState } from "react";
import { isDown, scoreOf, type Now } from "../../fight";
import { initiativeShown } from "../../store/helpers";
import { ASTRAL, placesOf } from "../../store/initiative";
import type { ComputedCharacter, Edition, Fighter } from "../../store/types";
import { Check } from "../magic/parts";
import { button, field, RemoveButton } from "../sr6/ui";
import { t, within } from "../../lang";
import { Monitor, small } from "./parts";

/** Someone in the fight. `saved`: a character of the campaign. */
export default function Row({ edition, fighter, now, saved, pass, next, tied, onChange, onDamage, onScore, onActed, onRead, onRemove }: {
  edition: Edition;
  fighter: Fighter;
  now: Now;
  saved: ComputedCharacter | undefined;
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
}) {
  const [text, setText] = useState<string | null>(null);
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
        {state && <span className="text-xs font-mono text-cyber-yellow">{state}</span>}
        <span className="flex-1" />
        {next && <button className={button} onClick={onActed}>{t("Has acted")}</button>}
        {fighter.hub && <button className={button} aria-label={t("Read {name}", { name: fighter.name })} onClick={onRead}>{t("Read")}</button>}
        <button className={button} aria-label={fighter.out ? t("{name} comes back", { name: fighter.name }) : t("{name} leaves the fight", { name: fighter.name })} onClick={() => onChange({ out: !fighter.out })}>
          {fighter.out ? t("Back in") : t("Out")}
        </button>
        <RemoveButton name={fighter.name} onClick={onRemove} />
      </div>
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
      {saved && <Check checked={fighter.against} onChange={(against) => onChange({ against })}>{t("On the other side")}</Check>}
      {!fighter.character && (
        <input aria-label={t("Notes on {name}", { name: fighter.name })} value={fighter.notes} placeholder={t("Notes")} onChange={(e) => onChange({ notes: e.target.value })} className={`${field} w-full text-xs`} />
      )}
    </div>
  );
}
