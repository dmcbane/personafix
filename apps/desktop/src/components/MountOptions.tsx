import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { CharacterDraft, OwnedItem } from "../store/types";
import { fmtErr } from "../utils";

interface MountOption {
  part: string;
  names: string[];
}

/** The parts of a weapon mount besides its size. */
export default function MountOptions({
  draft,
  size,
  holder,
  mount,
  onChange,
}: {
  draft: CharacterDraft;
  size: string;
  holder: string;
  mount: OwnedItem;
  onChange: (choice: string) => void;
}) {
  const [options, setOptions] = useState<MountOption[]>([]);
  const [error, setError] = useState("");
  useEffect(() => {
    let current = true;
    setError("");
    invoke<MountOption[]>("mount_options", { draft, size, holder })
      .then((o) => current && setOptions(o))
      .catch((err) => current && setError(fmtErr(err)));
    return () => {
      current = false;
    };
  }, [draft, size, holder]);

  const chosen = mount.children.map((c) => c.name);
  const change = (at: number, name: string) =>
    onChange(options.map((_, i) => (i === at ? name : chosen[i])).join(", "));
  if (error) return <span className="text-cyber-red">{error}</span>;
  return (
    <>
      {options.map((o, at) =>
        o.names.length > 1 ? (
          <label key={o.part} className="flex items-center gap-2">
            {o.part}
            <select
              value={chosen[at] ?? ""}
              onChange={(e) => change(at, e.target.value)}
              className="bg-cyber-card border border-cyber-border rounded px-2 py-1 text-sm text-cyber-text"
            >
              {o.names.map((n) => (
                <option key={n}>{n}</option>
              ))}
            </select>
          </label>
        ) : null,
      )}
    </>
  );
}
