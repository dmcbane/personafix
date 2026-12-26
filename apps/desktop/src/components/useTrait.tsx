import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { fmtErr } from "../utils";
import ChoiceField, { undecided, type Pick } from "./ChoiceField";

interface Trait {
  data: Record<string, unknown>;
  pick: Pick | null;
}

/** The chosen quality or power's game data, and what the player picks for it. */
export function useTrait(edition: string, kind: string, name: string, source = "") {
  const [trait, setTrait] = useState<Trait | null>(null);
  const [choice, setChoice] = useState("");
  const [error, setError] = useState("");

  useEffect(() => {
    setTrait(null);
    setChoice("");
    setError("");
    if (!edition || !name) return;
    let current = true;
    invoke<Trait>("describe_trait", { edition, kind, name, source })
      .then((found) => current && setTrait(found))
      .catch((err) => current && setError(fmtErr(err)));
    return () => {
      current = false;
    };
  }, [edition, kind, name, source]);

  const ready = !!trait && !undecided(trait.pick, choice);
  return { trait, choice, setChoice, error, ready };
}

/** The choice for a quality that came with something. */
export function GrantedChoice({ edition, name, choice, onChange }: { edition: string; name: string; choice: string; onChange: (choice: string) => void }) {
  const { trait, error } = useTrait(edition, "qualities/qualities", name);
  if (error) return <span className="text-cyber-red text-xs font-mono">{error}</span>;
  return trait?.pick ? <ChoiceField pick={trait.pick} value={choice} onChange={onChange} /> : null;
}

export function TraitChoice({ picked }: { picked: ReturnType<typeof useTrait> }) {
  const { trait, choice, setChoice, error } = picked;
  if (error) return <p className="text-cyber-red text-xs font-mono mb-3">{error}</p>;
  if (!trait?.pick) return null;
  return (
    <div className="mb-3 text-xs font-mono text-cyber-text-dim">
      <ChoiceField pick={trait.pick} value={choice} onChange={setChoice} />
    </div>
  );
}
