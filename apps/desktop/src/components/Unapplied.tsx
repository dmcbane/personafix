import { useCharacterStore } from "../store/characterStore";

/** Bonuses the character has that personafix can't work out yet. */
export default function Unapplied() {
  const unapplied = useCharacterStore((s) => s.unapplied);
  if (unapplied.length === 0) return null;
  return (
    <details className="mt-4 text-xs text-cyber-text-dim">
      <summary className="cursor-pointer text-cyber-yellow">
        {unapplied.length} {unapplied.length === 1 ? "bonus isn't" : "bonuses aren't"} applied yet
      </summary>
      <ul className="mt-2 space-y-1 font-mono">
        {unapplied.map((u, i) => (
          <li key={i}>{u}</li>
        ))}
      </ul>
    </details>
  );
}
