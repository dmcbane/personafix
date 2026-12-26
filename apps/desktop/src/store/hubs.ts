import { invoke } from "@tauri-apps/api/core";
import { create } from "zustand";
import { fmtErr } from "../utils";
import type { Said } from "../lang";
import type { Edition } from "./types";

/** What the player adds to the sheet when sending a character. */
export interface Share {
  notes: boolean;
  description: boolean;
  portrait: boolean;
}

export interface Hub {
  id: string;
  name: string;
  address: string;
  me: { id: string; name: string; game_master: boolean };
  /** Copies there that are still to be deleted. */
  pending: number;
  copies: number;
  /** Hubs that this one may be at a new address. */
  may_replace: string[];
}

export interface Member {
  id: string;
  name: string;
  game_master: boolean;
  characters: number;
  /** One for each computer. Times are seconds since 1970. */
  keys: { id: string; created: number; used: number }[];
}

export interface Group {
  members: Member[];
  /** The key of this computer, by its id. */
  this_computer: string;
}

export interface OpenInvitation {
  id: string;
  /** null: for somebody new. */
  member: string | null;
  created: number;
  expires: number;
}

/** A character's copy on a hub, as far as this computer knows. */
export interface CopyState {
  hub: string;
  hub_name: string;
  id: string;
  shared: boolean;
  /** null: nobody knows whether it got there. */
  uploaded: number | null;
  out_of_date: boolean;
}

/** A copy that was sent from another campaign file, where a character has the same id. */
export interface Sent {
  hub: string;
  hub_name: string;
  id: string;
  name: string;
  file: string;
}

export interface Copies {
  /** What was chosen the last time. */
  share: Share;
  copies: CopyState[];
  elsewhere: Sent[];
}

export interface Listed {
  id: string;
  owner_name: string;
  mine: boolean;
  name: string;
  edition: Edition;
  shared: boolean;
  updated: number;
}

export interface ListedCharacter extends Listed {
  /** The app's own id, if it was sent from this computer. */
  character: string | null;
  /** This app can't open it. */
  newer: boolean;
}

/** A copy that should be gone. */
export interface StillThere {
  hub: string;
  hub_name: string;
  id: string;
  name: string;
  why: Said | null;
}

interface HubStore {
  /** null: not read yet. */
  hubs: Hub[] | null;
  error: string;
  /** Reads what this computer knows. No hub is asked. */
  load: () => Promise<void>;
}

export const useHubStore = create<HubStore>()((set) => ({
  hubs: null,
  error: "",
  load: async () => {
    try {
      set({ hubs: await invoke<Hub[]>("hub_list"), error: "" });
    } catch (err) {
      set({ error: fmtErr(err) });
    }
  },
}));
