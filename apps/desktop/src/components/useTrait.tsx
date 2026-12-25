import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { fmtErr } from "../utils";

interface Trait {
  data: Record<string, unknown>;
  needs_choice: boolean;
}

/** The chosen quality or power's game data, and what the player picks for it. */
export function useTrait(edition: string, kind: string, name: string) {
  const [trait, setTrait] = useState<Trait | null>(null);
  const [choice, setChoice] = useState("");
  const [error, setError] = useState("");

  useEffect(() => {
    setTrait(null);
    setChoice("");
    setError("");
    if (!edition || !name) return;
    let current = true;
    invoke<Trait>("describe_trait", { edition, kind, name })
      .then((t) => current && setTrait(t))
      .catch((err) => current && setError(fmtErr(err)));
    return () => {
      current = false;
    };
  }, [edition, kind, name]);

  return { trait, choice, setChoice, error };
}

export function TraitChoice({ picked }: { picked: ReturnType<typeof useTrait> }) {
  const { trait, choice, setChoice, error } = picked;
  if (error) return <p className="text-cyber-red text-xs font-mono mb-3">{error}</p>;
  if (!trait?.needs_choice) return null;
  return (
    <label className="flex items-center gap-2 mb-3 text-xs font-mono text-cyber-text-dim">
      For which one?
      <input
        type="text"
        value={choice}
        onChange={(e) => setChoice(e.target.value)}
        placeholder="AGI, Pistols…"
        className="bg-cyber-card border border-cyber-border rounded px-2 py-1 text-sm text-cyber-text w-40"
      />
    </label>
  );
}
