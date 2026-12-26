import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Edition } from "../../store/types";
import { fmtErr } from "../../utils";

/** The names of all entries of a kind, to choose from. "": none are needed. */
export function useNames(edition: Edition, kind: string): { names: string[]; error: string } {
  const [names, setNames] = useState<string[]>([]);
  const [error, setError] = useState("");
  useEffect(() => {
    let current = true;
    setNames([]);
    if (!kind) return;
    invoke<string[]>("entry_names", { edition, kind })
      .then((all) => current && setNames(all))
      .catch((err) => current && setError(fmtErr(err)));
    return () => {
      current = false;
    };
  }, [edition, kind]);
  return { names, error };
}
