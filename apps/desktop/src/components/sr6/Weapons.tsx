import { AboutOwned } from "../BookText";
import { useState } from "react";
import type { AttackRatings, ComputedCharacter, LedgerEvent, Sr6Weapon } from "../../store/types";
import { attackRating, stateDice } from "./states";
import { useAsked } from "./Statuses";
import { split } from "../../dice";
import { Check, Count } from "../magic/parts";
import { button } from "./ui";
import { weaponShown } from "../weaponNumbers";
import { anything, codes, name, rich, said, t, tIn } from "../../lang";
import { useScene } from "../../store/scene";
import Why from "../place/Why";

const ranges = () => [tIn("range", "Close"), t("Near"), t("Medium"), t("Far"), t("Extreme")];

const change = (id: string, name: string, change: object): LedgerEvent => ({
  ItemChanged: { item_id: id, item_name: name, change, nuyen: 0, karma: 0 },
});

function Ratings({ of }: { of: AttackRatings }) {
  return (
    <>
      {of.map((r, i) => (
        <td key={i} className="pr-4 text-cyber-text">{r ?? "—"}</td>
      ))}
    </>
  );
}

/** How an attack is shared between targets. */
interface Several {
  targets: number;
  kinds: boolean;
  twice: boolean;
}

const ONE: Several = { targets: 1, kinds: false, twice: false };

function Weapon({ weapon: w, saved, wounds, shift, busy, apply, onRoll, playing, several }: Props & { weapon: Sr6Weapon; several: Several }) {
  const names = ["AGI", w.skill, "Attacks", w.way];
  const asked = useAsked(saved, names);
  const scene = useScene();
  const test = w.way === "Melee" ? "melee" : "ranged";
  const around = scene.extra(test);
  const more = around + (wounds ?? 0) + (shift?.(w.skill) ?? 0) + (saved ? stateDice(saved, names) : 0) + asked.dice;
  const pool = w.pool === null ? null : asked.failed ? 0 : Math.max(0, w.pool + more);
  const twice = several.twice && w.way !== "Melee";
  const parts = pool === null ? [] : split(pool, several.targets, several.kinds, twice);
  const roll = () => {
    for (const [i, dice] of parts.entries()) {
      const label = parts.length > 1 ? t("{name}, target {n} ({dice})", { name: shown, n: i + 1, dice }) : `${shown} (${dice})`;
      if (dice > 0) onRoll(dice, label, w.wild);
    }
  };
  const rated = (all: AttackRatings) => (saved ? (all.map((r) => attackRating(saved, w.way, r)) as AttackRatings) : all);
  const inside = w.ammunition.find((a) => a.id === w.loaded);
  const modes = [{ name: "", rounds: 1, attack_ratings: w.attack_ratings, damage: w.damage }, ...w.modes];
  // Rounds count as used once they are fired, not when they are loaded.
  const fire = (rounds: number) =>
    inside &&
    apply([
      change(w.id, w.name, { rounds: w.rounds - rounds }),
      change(inside.id, inside.name, { quantity: inside.left - rounds }),
    ]);
  const load = (id: string) => {
    const left = w.ammunition.find((a) => a.id === id)?.left ?? 0;
    apply([change(w.id, w.name, { loaded: id, rounds: Math.min(w.magazine, left) })]);
  };
  const shown = w.id ? weaponShown(w.name) : t(w.name);
  const strongDice = w.strong && (asked.failed ? 0 : Math.max(0, w.strong.pool + around + (wounds ?? 0) + (saved ? stateDice(saved, ["STR", w.skill, "Attacks", w.way]) : 0) + asked.dice));
  return (
    <div className="bg-cyber-surface border border-cyber-border rounded px-3 py-2 text-sm">
      <div className="flex items-center gap-2">
        <span className="flex-1 text-cyber-text">
          {shown}
          <AboutOwned id={w.id} />
          {w.holder && <span className="text-xs text-cyber-text-dim"> {t("on {holder}", { holder: anything(w.holder) })}</span>}
        </span>
        <span className="text-xs font-mono text-cyber-text-dim">
          {[w.skill, w.specialization].filter(Boolean).map((s) => name(["skills/skills", ""], s)).join(": ")}
        </span>
        <Why test={test} />
        {pool === null ? (
          <span className="text-xs font-mono text-cyber-yellow">{t("no dice")}</span>
        ) : (
          <button
            disabled={parts[0] === 0}
            onClick={roll}
            aria-label={t("Roll {name}", { name: shown })}
            className={button}
          >
            {t("{dice} dice", { dice: parts.join(" + ") })}
          </button>
        )}
      </div>
      {asked.list}
      {playing && w.off_hand !== null && (
        <Check label={t("{name} in the off hand", { name: shown })} checked={w.off_hand} disabled={busy} onChange={(off_hand) => apply([change(w.id, w.name, { off_hand })])}>
          {t("In the off hand")}
        </Check>
      )}
      {w.strong && strongDice !== null && (
        <div className="flex items-center gap-2 mt-1 text-xs font-mono text-cyber-text-dim">
          <span className="flex-1">{t("With Strength instead of Agility, in both hands: Attack Rating {rating}", { rating: w.strong.attack_rating })}</span>
          <button
            disabled={strongDice === 0}
            onClick={() => onRoll(strongDice, `${shown} (${strongDice})`, w.wild)}
            aria-label={t("Roll {name} with Strength", { name: shown })}
            className={button}
          >
            {t("{dice} dice", { dice: strongDice })}
          </button>
        </div>
      )}
      <table className="mt-1 text-xs font-mono text-cyber-text-dim">
        <thead>
          <tr>
            <th className="text-left font-normal pr-4">{t("Attack Rating")}</th>
            {ranges().map((r) => (
              <th key={r} className="text-left font-normal pr-4">{r}</th>
            ))}
            <th className="text-left font-normal pr-4">{t("Damage")}</th>
          </tr>
        </thead>
        <tbody>
          {modes.map((m) => (
            <tr key={m.name}>
              <td className="pr-4">{codes("mode", m.name || (w.magazine > 1 ? "SS" : ""))}</td>
              <Ratings of={rated(m.attack_ratings)} />
              <td className="pr-4 text-cyber-blue">{codes("damage", m.damage)}</td>
              <td>
                {playing && w.magazine > 0 && (
                  <button
                    disabled={busy || !inside || w.rounds < m.rounds}
                    onClick={() => fire(m.rounds)}
                    aria-label={t("Fire {name} {mode}", { name: shown, mode: codes("mode", m.name || "SS") })}
                    className="text-cyber-green hover:underline disabled:opacity-30"
                  >
                    {t("fire {rounds}", { rounds: m.rounds })}
                  </button>
                )}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      {w.magazine > 0 && (
        <div className="flex flex-wrap items-center gap-3 mt-1 text-xs font-mono text-cyber-text-dim">
          <span>
            {rich("Loaded: {rounds}/{magazine}", {
              rounds: <span className="text-cyber-green">{w.rounds}</span>,
              magazine: w.magazines.join(t(" or ")) || w.magazine,
            })}
          </span>
          {w.ammunition.length === 0 && <span className="text-cyber-yellow">{t("No ammunition for it.")}</span>}
          {w.ammunition.length > 0 && w.id && (
            <select
              aria-label={t("Ammunition in {name}", { name: shown })}
              value={w.loaded}
              disabled={busy}
              onChange={(e) => load(e.target.value)}
              className="bg-cyber-card border border-cyber-border rounded px-2 py-0.5 text-cyber-text"
            >
              <option value="">{t("Empty")}</option>
              {w.ammunition.map((a) => (
                <option key={a.id} value={a.id}>{t("{name}: {left} left", { name: anything(a.name), left: a.left })}</option>
              ))}
            </select>
          )}
          {inside && (
            <button disabled={busy || w.rounds >= Math.min(w.magazine, inside.left)} onClick={() => load(w.loaded)} aria-label={t("Reload {name}", { name: shown })} className={button}>
              {t("Reload")}
            </button>
          )}
        </div>
      )}
      {w.thrown !== null && (
        <div className="flex items-center gap-3 mt-1 text-xs font-mono text-cyber-text-dim">
          <span>{rich("{n} left", { n: <span className="text-cyber-green">{w.thrown}</span> })}</span>
          {playing && (
            <button
              disabled={busy || w.thrown < 1}
              onClick={() => apply([change(w.id, w.name, { quantity: (w.thrown ?? 1) - 1 })])}
              aria-label={t("Throw {name}", { name: shown })}
              className={button}
            >
              {t("Throw one")}
            </button>
          )}
        </div>
      )}
      {w.settings.length > 0 && (
        <div className="flex flex-wrap items-center gap-3 mt-1 text-xs font-mono text-cyber-text-dim">
          {w.settings.map((s) => {
            const part = name(s.kind, s.name);
            return (
              <span key={s.id} className="flex items-center gap-2">
                {part}
                {s.options.length > 0 && (
                  <select
                    aria-label={t("Setting of {part} on {weapon}", { part, weapon: shown })}
                    value={s.now}
                    disabled={busy}
                    onChange={(e) => apply([change(s.id, s.name, { choice: e.target.value })])}
                    className="bg-cyber-card border border-cyber-border rounded px-2 py-0.5 text-cyber-text"
                  >
                    {s.options.map((o) => (
                      <option key={o} value={o}>{anything(o)}</option>
                    ))}
                  </select>
                )}
                {s.switch !== null && (
                  <label className="flex items-center gap-1">
                    <input
                      type="checkbox"
                      aria-label={t("{part} on {weapon}: on", { part, weapon: shown })}
                      checked={s.switch}
                      disabled={busy}
                      onChange={(e) => apply([change(s.id, s.name, { active: e.target.checked })])}
                    />
                    {t("On")}
                  </label>
                )}
              </span>
            );
          })}
        </div>
      )}
      {w.parts.length > 0 && <p className="mt-1 text-xs text-cyber-text-dim">{t("With {names}", { names: w.parts.map(anything).join(", ") })}</p>}
      {w.notes.map((n) => <p key={n.english} className="mt-1 text-xs text-cyber-yellow">{said(n)}</p>)}
    </div>
  );
}

export interface Props {
  /** Whose own weapons they are, if statuses count for them. */
  saved?: ComputedCharacter;
  wounds?: number;
  /** Dice more or fewer for the skill, by the limb that is used. */
  shift?: (skill: string) => number;
  busy: boolean;
  apply: (events: LedgerEvent[]) => void;
  onRoll: (pool: number, label: string, wild?: boolean) => void;
  /** Whether it can be fired. */
  playing?: boolean;
}

/** Everything the character can attack with. */
export default function Weapons({ weapons, ...props }: Props & { weapons: Sr6Weapon[] }) {
  const [several, setSeveral] = useState(ONE);
  return (
    <div className="space-y-2">
      {props.playing && weapons.length > 0 && (
        <div className="flex flex-wrap items-center gap-x-4 gap-y-1">
          <Count label={t("Targets at once (p. 111)")} value={several.targets} min={1} max={10} onChange={(targets) => setSeveral({ ...several, targets })} />
          <Check checked={several.kinds} onChange={(kinds) => setSeveral({ ...several, kinds })}>{t("with two kinds of attack")}</Check>
          <Check checked={several.twice} onChange={(twice) => setSeveral({ ...several, twice })}>{t("Anticipation, for 4 Edge: twice the dice at range")}</Check>
        </div>
      )}
      {weapons.map((w, i) => <Weapon key={w.id || i} weapon={w} several={several} {...props} />)}
    </div>
  );
}
