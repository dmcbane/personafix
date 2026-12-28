import type { Said } from "../lang/words";
import type { CharacterDraft, Edition } from "./types";

export type Want = "read_character" | "propose_changes" | "keep_data" | "during_creation";

/** What a plugin says of itself and is made of. */
export interface PluginOffer {
  manifest: {
    id: string;
    name: string;
    version: string;
    author: string;
    description: string;
    /** Empty: all. */
    editions: Edition[];
    wants: Want[];
  };
  /** The same only for the same files. */
  print: string;
  has_module: boolean;
  sheets: number;
  custom_data: Edition[];
  notes: Said[];
  replaces: string | null;
}

export interface InstalledPlugin {
  id: string;
  plugin: PluginOffer | null;
  broken: Said | null;
  /** In the open campaign. */
  state: { is: "off" | "on" | "changed" } | { is: "stopped"; why: Said };
}

export type PanelPart =
  | { kind: "heading" | "text"; text: string }
  | { kind: "numbers"; numbers: { label: string; value: string }[] }
  | { kind: "table"; columns: string[]; rows: string[][] }
  | {
      kind: "field";
      id: string;
      label: string;
      input: "line" | "text" | "number" | "tick" | "choice";
      value: string;
      options: string[];
    }
  | { kind: "button"; id: string; label: string };

export interface Proposal {
  token: string;
  /** What happens, in our words, and what the plugin has written. */
  changes: { what: Said; quote: string }[];
  karma: [number, number];
  nuyen: [number, number];
  /** While a character is made: the new draft, instead of karma and nuyen. */
  draft: {
    draft: CharacterDraft;
    budget: { label: string; spent: [number, number]; available: number | null }[];
    /** What would be wrong then and isn't now. */
    problems: Said[];
  } | null;
}

export interface PluginPanel {
  id: string;
  name: string;
  panel: PanelPart[];
  problems: string[];
  stopped: Said | null;
  message: Said | null;
  proposal: Proposal | null;
}
