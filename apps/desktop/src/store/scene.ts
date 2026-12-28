// What the place where everybody is does to somebody's dice, for every pool on the screen.
import { createContext, useContext, useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { aidsIn, diceOf, isNothing, modifiers, noiseFor, NOWHERE, PLAIN, type Kind, type Modifier } from "../surroundings";
import { forWhom } from "../tactics";
import type { ComputedCharacter, Edition, HouseRules, Opponent, OwnedItem, Senses, SightRow, Surroundings } from "./types";

export interface Scene {
  all: (test: Kind) => Modifier[];
  /** All dice of it. */
  dice: (test: Kind) => number;
  /** Dice besides those that every test loses, which are counted with the wounds. */
  extra: (test: Kind) => number;
  noise: number;
}

const NONE: Scene = { all: () => [], dice: () => 0, extra: () => 0, noise: 0 };
/** Without one, such as on the sheet, nothing is changed. */
export const SceneContext = createContext<Scene>(NONE);
export const useScene = () => useContext(SceneContext);

export function sceneOf(edition: Edition, now: Surroundings, sight: SightRow[], senses: Senses, range = 0): Scene {
  const all = (test: Kind) => modifiers(edition, now, sight, senses, test, { range });
  const dice = (test: Kind) => diceOf(all(test));
  return { all, dice, extra: (test) => dice(test) - dice("other"), noise: noiseFor(edition, now, senses) };
}

/** Their own choice, or what they have says it. */
export const sensesOf = (now: Surroundings, id: string, suggested: string[]): Senses => {
  const said = now.people[id] ?? PLAIN;
  return { ...said, aids: said.aids ?? suggested };
};

/** What is carried and switched on. */
const names = (items: OwnedItem[]): string[] =>
  items.filter((i) => i.equipped && !i.stored).flatMap((i) => [i.name, ...names(i.children)]);

export const aidsOf = ({ base, critter }: ComputedCharacter) => aidsIn([...critter.powers.map((p) => p.name), ...base.qualities.map((q) => q.name), ...names(base.items)]);

/** The parts of a stat block's lines, which are lists with commas. */
export const aidsOfBlock = (block: Opponent) =>
  aidsIn(block.lines.flatMap((l) => l.texts).flatMap((text) => text.split(/,(?![^([]*[)\]])/)));

export interface Place {
  now: Surroundings;
  sight: SightRow[];
}

/** One after the other, or an older one could be the last. Whoever reads waits for them. */
let saving: Promise<unknown> = Promise.resolve();
export function savePlace(campaignId: string, now: Surroundings): Promise<void> {
  const mine = saving.then(() => invoke<void>("save_surroundings", { campaignId, now: isNothing(now) ? null : now }));
  saving = mine.catch(() => {}); // Whoever saves is told by `mine`.
  return mine;
}

/** The surroundings of a campaign. null: not read yet. */
export function usePlace(campaign: string | undefined, edition: Edition, house: HouseRules, fail: (err: unknown) => void) {
  const [place, setPlace] = useState<Place | null>(null);
  useEffect(() => {
    if (!campaign) return;
    let open = true;
    saving.then(() => invoke<{ now: Surroundings | null; sight: SightRow[] }>("get_surroundings", { campaignId: campaign, edition, house })).then(
      ({ now, sight }) => open && setPlace({ now: now ?? NOWHERE, sight }),
      (err) => open && fail(err),
    );
    return () => {
      open = false;
    };
  }, [campaign, edition]);
  const change = (now: Surroundings) => setPlace((p) => p && { ...p, now });
  return { place, change };
}

export const useSceneOf = (edition: Edition, place: Place | null, id: string, suggested: string[], range = 0): Scene =>
  useMemo(() => (place ? sceneOf(edition, forWhom(place.now, id), place.sight, sensesOf(place.now, id, suggested), range) : NONE), [edition, place, id, suggested.join(), range]);
