import { said, tn, type Said } from "../lang";

/** Bonuses the character has that personafix can't work out yet. */
export default function Unapplied({ unapplied }: { unapplied: Said[] }) {
  if (unapplied.length === 0) return null;
  return (
    <details className="mt-4 text-xs text-cyber-text-dim">
      <summary className="cursor-pointer text-cyber-yellow">
        {tn(unapplied.length, "{n} bonus isn't applied yet", "{n} bonuses aren't applied yet")}
      </summary>
      <ul className="mt-2 space-y-1 font-mono">
        {unapplied.map((u, i) => (
          <li key={i}>{said(u)}</li>
        ))}
      </ul>
    </details>
  );
}
