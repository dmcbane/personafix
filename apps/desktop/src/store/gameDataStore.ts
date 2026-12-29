import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import { fmtErr } from "../utils";
import { keyOf } from "./houseRules";
import type { HouseRules } from "./types";
import { k, t, type Said } from "../lang";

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

interface Loaded {
  told: Said;
  file: string;
  /** The campaign's own file, if another one had to be used. */
  missing: string | null;
  /** Why the app won't find the file by itself the next time. */
  not_remembered: { message: string } | null;
}

interface GameDataState {
  loaded: boolean;
  loading: boolean;
  error: string | null;
  /** Where the data in use is from. */
  file: string | null;
  /** The file of the campaign in view, if another one had to be used. */
  missing: string | null;
  loadMessage: Said | null;
  skills: GameSkill[];
  qualities: GameQuality[];
  spells: GameSpell[];
  adeptPowers: GameAdeptPower[];
  complexForms: GameComplexForm[];

  /** `chosen`: a file to use from now on, which the app remembers. null: the one it remembers, or the one in the
   *  source folder. `campaign`: the id of the one in view, which keeps a file of its own. False if that failed: what was loaded before stays. */
  loadGameData: (chosen: string | null, campaign: string | null, edition: string, house: HouseRules) => Promise<boolean>;
  /** Offers what these house rules leave from here on. */
  follow: (edition: string, house: HouseRules) => Promise<void>;
}

/** Edition and rules that the lists are for. */
let following = "";
/** Changes of what is followed, one after the other: the backend only knows the last one it got. */
let changing: Promise<unknown> = Promise.resolve();
function next<T>(change: () => Promise<T>): Promise<T> {
  const done = changing.catch(() => {}).then(change);
  changing = done;
  return done;
}

/** Custom data was edited: the lists have to be read again, though the rules are the same. */
export const dataChanged = () => {
  following = "";
};

/** Kept with its parts, as the language can change while it is shown. */
function loadedText(loaded: Said, all: Awaited<ReturnType<typeof lists>>, edition: string): Said {
  const { skills, qualities, spells, adeptPowers, complexForms } = all;
  const counts = { skills: skills.length, qualities: qualities.length, spells: spells.length, powers: adeptPowers.length, forms: complexForms.length };
  return {
    english: `${loaded.english} | ${counts.skills} skills, ${counts.qualities} qualities, ${counts.spells} spells, ${counts.powers} powers, ${counts.forms} complex forms, for ${edition}`,
    template: k("{loaded} | {skills} skills, {qualities} qualities, {spells} spells, {powers} powers, {forms} complex forms, for {edition}"),
    args: { loaded, ...counts, edition },
  };
}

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
  file: null,
  missing: null,
  loadMessage: null,
  skills: [],
  qualities: [],
  spells: [],
  adeptPowers: [],
  complexForms: [],

  loadGameData: (chosen, campaign, edition, house) => {
    const before = following;
    set({ loading: true, error: null });
    return next(async () => {
      try {
        const { told, file, missing, not_remembered } = await invoke<Loaded>("load_game_data", { path: chosen, campaign });
        await invoke("use_house_rules", { edition, house });
        const all = await lists(edition);
        // Unless other rules were chosen meanwhile.
        if (following === before) following = nameOf(edition, house);

        set({
          loaded: true,
          loading: false,
          file,
          missing,
          error: not_remembered && fmtErr(not_remembered),
          loadMessage: loadedText(told, all, edition),
          ...all,
        });
        return true;
      } catch (err: unknown) {
        set({
          loading: false,
          error: fmtErr(err),
        });
        return false;
      }
    });
  },

  follow: async (edition, house) => {
    const key = nameOf(edition, house);
    if (!get().loaded) return;
    if (following === key) {
      await changing;
      return;
    }
    following = key;
    return next(async () => {
      if (following !== key) return;
      try {
        await invoke("use_house_rules", { edition, house });
        const all = await lists(edition);
        if (following === key) set(all);
      } catch (err) {
        if (following === key) following = "";
        throw new Error(t("The house rules can't be used: {error}", { error: fmtErr(err) }));
      }
    });
  },
}));
