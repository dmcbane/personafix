import type { ComputedCharacter, Movement } from "../store/types";
import { decimal, k, t, within } from "../lang";

/** "8 m walking, 16 m running, +2 m per hit sprinting" */
export function movementText({ way, walk, run, sprint }: Movement): string {
  const speeds = way === "Ground"
    ? [walk > 0 && t("{n} m walking", { n: decimal(walk) }), run > 0 && t("{n} m running", { n: decimal(run) })]
    : [walk > 0 && t("{n} m", { n: decimal(walk) }), run > 0 && t("{n} m at full speed", { n: decimal(run) })];
  return [...speeds, sprint > 0 && t("+{n} m per hit", { n: decimal(sprint) })].filter(Boolean).join(", ");
}

const WAYS: Record<Movement["way"], string> = { Ground: k("On foot"), Swim: k("Swimming"), Fly: k("Flying") };

export function movementLabel({ form, way }: Movement): string {
  return form ? `${t(WAYS[way])}, ${within(t(form))}` : t(WAYS[way]);
}

/** How fast the character is, in metres per combat turn. */
export default function MovementLines({ saved }: { saved: ComputedCharacter }) {
  if (saved.movement.length === 0) return null;
  return (
    <div className="text-xs font-mono text-cyber-text-dim">
      <p className="text-cyber-heading mb-1">{t("Movement per combat turn")}</p>
      <ul className="space-y-0.5">
        {saved.movement.map((m) => (
          <li key={m.form + m.way}>
            {movementLabel(m)}: <span className="text-cyber-text">{movementText(m)}</span>
          </li>
        ))}
      </ul>
    </div>
  );
}
