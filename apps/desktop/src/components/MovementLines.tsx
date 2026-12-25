import type { ComputedCharacter, Movement } from "../store/types";

/** "8 m walking, 16 m running, +2 m per hit sprinting" */
export function movementText({ way, walk, run, sprint }: Movement): string {
  const parts = way === "Ground"
    ? [[walk, "walking"], [run, "running"]] as const
    : [[walk, ""], [run, "at full speed"]] as const;
  const speeds = parts.filter(([metres]) => metres > 0).map(([metres, how]) => `${metres} m ${how}`.trim());
  return [...speeds, ...(sprint > 0 ? [`+${sprint} m per hit`] : [])].join(", ");
}

const WAYS: Record<Movement["way"], string> = { Ground: "On foot", Swim: "Swimming", Fly: "Flying" };

export function movementLabel({ form, way }: Movement): string {
  return form ? `${WAYS[way]}, ${form.toLowerCase()}` : WAYS[way];
}

/** How fast the character is, in metres per combat turn. */
export default function MovementLines({ saved }: { saved: ComputedCharacter }) {
  if (saved.movement.length === 0) return null;
  return (
    <div className="text-xs font-mono text-cyber-text-dim">
      <p className="text-cyber-heading mb-1">Movement per combat turn</p>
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
