// Saves things after a moment without changes, so that a row of clicks is one change.

type Save = () => Promise<void>;

export interface Saver {
  /** Instead of what waits for the same key. */
  later: (key: string, save: Save) => void;
  /** Saves all that waits, and tries again what couldn't be saved. Whether everything is saved. */
  now: () => Promise<boolean>;
}

/** `tell` hears after every attempt why something isn't saved, or null if everything is. */
export function saver(ms: number, tell: (problem: unknown) => void): Saver {
  const waiting = new Map<string, { save: Save; timer: ReturnType<typeof setTimeout> }>();
  /** The last one of each key: an older one that fails doesn't matter any more. */
  const latest = new Map<string, Save>();
  const failed = new Map<string, { save: Save; problem: unknown }>();
  let last: Promise<void> = Promise.resolve();

  const run = (key: string, save: Save) => {
    latest.set(key, save);
    failed.delete(key);
    last = last
      .then(save)
      .catch((problem: unknown) => {
        if (latest.get(key) === save) failed.set(key, { save, problem });
      })
      .then(() => tell([...failed.values()][0]?.problem ?? null));
  };
  const start = (key: string) => {
    const one = waiting.get(key);
    if (!one) return;
    clearTimeout(one.timer);
    waiting.delete(key);
    run(key, one.save);
  };
  return {
    later: (key, save) => {
      clearTimeout(waiting.get(key)?.timer);
      waiting.set(key, { save, timer: setTimeout(() => start(key), ms) });
    },
    now: () => {
      [...waiting.keys()].forEach(start);
      [...failed].forEach(([key, { save }]) => run(key, save));
      return last.then(() => failed.size === 0);
    },
  };
}
