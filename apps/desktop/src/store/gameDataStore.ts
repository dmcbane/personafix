import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import { fmtErr } from "../utils";
import { keyOf } from "./houseRules";
import type { HouseRules } from "./types";

export interface GameSkill {
  id: string;
  name: string;
  linked_attribute: string;
  skill_group: string | null;
  category: string;
  source: string;
  page: string;
}

export interface GameQuality {
  id: string;
  name: string;
  quality_type: "Positive" | "Negative";
  cost: number;
  source: string;
  page: string;
  incompatible_with: string[];
  outside_limit: boolean;
  metagenic: boolean;
  spell_points: boolean;
  /** How many times it can be taken; null for any number. */
  most: number | null;
  /** Costs double after creation. */
  double_career: boolean;
}

export interface GameSpell {
  id: string;
  name: string;
  category: string;
  spell_type: string;
  range: string;
  damage: string;
  duration: string;
  drain: string;
  source: string;
  page: string;
}

export interface GameAdeptPower {
  id: string;
  name: string;
  /** Decimal string like "0.25" or "1.00" */
  cost: string;
  levels: boolean;
  source: string;
  page: string;
  extra_cost: string;
}

export interface GameComplexForm {
  id: string;
  name: string;
  target: string;
  duration: string;
  /** Fading value, e.g. "L-2" */
  fading: string;
  source: string;
  page: string;
  category: string;
  /** SR4: highest rating, if it has its own limit. */
  max_rating: number | null;
}

interface GameDataState {
  loaded: boolean;
  loading: boolean;
  error: string | null;
  debugInfo: string | null;
  loadMessage: string | null;
  skills: GameSkill[];
  qualities: GameQuality[];
  spells: GameSpell[];
  adeptPowers: GameAdeptPower[];
  complexForms: GameComplexForm[];

  loadGameData: (dbPath: string, edition: string, house: HouseRules) => Promise<void>;
  /** Offers what these house rules leave from here on. */
  follow: (edition: string, house: HouseRules) => Promise<void>;
  checkFile: (path: string) => Promise<void>;
}

/** Edition and rules that the lists are for. */
let following = "";
/** Custom data was edited: the lists have to be read again, though the rules are the same. */
export const dataChanged = () => {
  following = "";
};
const nameOf = (edition: string, house: HouseRules) => edition + keyOf(house);

async function lists(edition: string) {
  const [skills, qualities, spells, adeptPowers, complexForms] = await Promise.all([
    invoke<GameSkill[]>("get_skills", { edition }),
    invoke<GameQuality[]>("get_qualities", { edition }),
    invoke<GameSpell[]>("get_spells", { edition }),
    invoke<GameAdeptPower[]>("get_adept_powers", { edition }),
    invoke<GameComplexForm[]>("get_complex_forms", { edition }),
  ]);
  return { skills, qualities, spells, adeptPowers, complexForms };
}

export const useGameDataStore = create<GameDataState>((set, get) => ({
  loaded: false,
  loading: false,
  error: null,
  debugInfo: null,
  loadMessage: null,
  skills: [],
  qualities: [],
  spells: [],
  adeptPowers: [],
  complexForms: [],

  loadGameData: async (dbPath, edition, house) => {
    set({ loading: true, error: null, debugInfo: null, loadMessage: null });
    try {
      // load_game_data now returns a status message
      const msg = await invoke<string>("load_game_data", { path: dbPath });

      await invoke("use_house_rules", { edition, house });
      const all = await lists(edition);
      const { skills, qualities, spells, adeptPowers, complexForms } = all;
      following = nameOf(edition, house);

      set({
        loaded: true,
        loading: false,
        loadMessage: `${msg} | ${skills.length} skills, ${qualities.length} qualities, ${spells.length} spells, ${adeptPowers.length} powers, ${complexForms.length} complex forms, for ${edition}`,
        ...all,
      });
    } catch (err: unknown) {
      // Extract the error message — Tauri wraps errors in objects
      const errMsg =
        typeof err === "object" && err !== null && "message" in err
          ? (err as { message: string }).message
          : String(err);
      set({
        loading: false,
        error: errMsg,
      });
    }
  },

  follow: async (edition, house) => {
    const key = nameOf(edition, house);
    if (!get().loaded || following === key) return;
    following = key;
    try {
      await invoke("use_house_rules", { edition, house });
      const all = await lists(edition);
      if (following === key) set(all);
    } catch (err) {
      if (following === key) following = "";
      throw new Error(`The house rules can't be used: ${fmtErr(err)}`);
    }
  },

  checkFile: async (path) => {
    try {
      const info = await invoke<string>("debug_check_file", { path });
      set({ debugInfo: info });
    } catch (err) {
      set({ debugInfo: `Debug check failed: ${err}` });
    }
  },
}));
