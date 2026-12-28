import { useState } from "react";
import type { ComputedCharacter } from "../store/types";
import { name as named, t } from "../lang";
import { Button, Count, Text } from "./magic/parts";

/** SR5: dice for the social maneuvers of Cutting Aces p. 153-155, which say themselves what they bring. */
export default function Maneuvers({ saved, wounds, lucky, roll }: {
  saved: ComputedCharacter;
  /** Dice lost to wounds and so on, as a negative number. */
  wounds: number;
  lucky: boolean;
  roll: (dice: number, label: string) => void;
}) {
  const [open, setOpen] = useState(false);
  const [less, setLess] = useState(4);
  const social = saved.pools.skills.filter((s) => !s.knowledge && s.attribute === "CHA" && s.pool !== null);
  if (social.length === 0) return null;
  return (
    <div className="mt-4 bg-cyber-card border border-cyber-border rounded-lg p-4">
      <button onClick={() => setOpen(!open)} className="text-sm font-semibold text-cyber-heading font-mono flex items-center gap-2 w-full text-left">
        // {t("Social maneuvers")}
        <span className="text-xs text-cyber-text-dim ml-auto">{open ? t("▲ collapse") : t("▼ expand")}</span>
      </button>
      {open && (
        <div className="mt-3 space-y-2">
          <p><Text>{t("If the gamemaster allows them: a maneuver takes a Free Action besides its own, and most cost 4 dice. What each one brings is in Cutting Aces, p. 153-155.")}</Text></p>
          <Count label={t("Dice it costs")} value={less} min={0} max={6} onChange={setLess} />
          <div className="flex gap-2 flex-wrap">
            {social.map((s) => {
              const dice = Math.max(lucky ? -Infinity : 0, (s.pool ?? 0) + wounds - less);
              const label = `${named("skills/skills", s.name)} (${dice})`;
              return <Button key={s.name} label={t("Maneuver with {name}", { name: label })} disabled={dice < 1 && !lucky} onClick={() => roll(dice, `${t("Social maneuver")}: ${label}`)}>{label}</Button>;
            })}
          </div>
        </div>
      )}
    </div>
  );
}
