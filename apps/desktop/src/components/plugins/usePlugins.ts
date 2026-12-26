import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { saveCondition, useCharacterStore } from "../../store/characterStore";
import type { PluginPanel } from "../../store/plugins";
import type { ComputedCharacter } from "../../store/types";
import { fmtErr } from "../../utils";
import { said, type Said } from "../../lang";

/** Boxes clicked one after another are one change. */
const PAUSE = 1000;

/** The panels of the campaign's plugins, anew whenever the character changes. */
export function usePlugins(saved: ComputedCharacter) {
  const characterId = saved.base.id;
  const [panels, setPanels] = useState<PluginPanel[]>([]);
  const [kept, setKept] = useState<[string, string][]>([]);
  /** Kept apart, as loading anew says nothing about what a click has come to. */
  const [loadError, setLoadError] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const first = useRef(true);
  /** An answer to an older question no longer counts. */
  const latest = useRef(0);

  const load = useCallback(async () => {
    const mine = ++latest.current;
    try {
      await saveCondition();
      const shown = await invoke<PluginPanel[]>("show_plugins", { characterId });
      const kept = await invoke<[string, string][]>("list_plugin_data", { characterId });
      if (mine !== latest.current) return;
      // What the player is asked about stays until there is an answer.
      setPanels((old) => shown.map((p) => old.find((o) => o.id === p.id && o.proposal) ?? p));
      setKept(kept);
      setLoadError(null);
    } catch (e) {
      if (mine === latest.current) setLoadError(fmtErr(e));
    }
  }, [characterId]);

  useEffect(() => {
    const timer = setTimeout(() => void load(), first.current ? 0 : PAUSE);
    first.current = false;
    return () => clearTimeout(timer);
  }, [load, saved]);
  useEffect(() => () => void latest.current++, []);

  const act = async (action: () => Promise<void>) => {
    setBusy(true);
    // What is being loaded is older than what this brings.
    latest.current++;
    try {
      await saveCondition();
      await action();
      setError(null);
    } catch (e) {
      setError(fmtErr(e));
    } finally {
      setBusy(false);
    }
  };
  const put = (panel: PluginPanel) => setPanels((all) => all.map((p) => (p.id === panel.id ? panel : p)));

  return {
    panels,
    kept,
    error: error ?? loadError,
    busy,
    problems: panels.flatMap((p) => p.problems.map((text) => `${p.name}: ${text}`)),
    /** Whether it is done, without a question or a problem. */
    press: async (id: string, button: string, fields: Record<string, string>) => {
      let done = false;
      await act(async () => {
        const panel = await invoke<PluginPanel>("press_plugin", { characterId, id, button, fields });
        done = !panel.proposal && panel.message === null && panel.stopped === null;
        // What it shows after the click is only true once that has happened.
        setPanels((all) => all.map((p) => (p.id === id ? (done ? panel : { ...panel, panel: panel.stopped === null ? p.panel : [] }) : p)));
      });
      return done;
    },
    accept: (token: string) =>
      act(async () => {
        let problem: Said | null = null;
        try {
          problem = await useCharacterStore.getState().acceptPluginChanges(token);
        } finally {
          setPanels((all) => all.map((p) => ({ ...p, proposal: null })));
          await load();
        }
        if (problem) throw new Error(said(problem));
      }),
    decline: (panel: PluginPanel) => put({ ...panel, proposal: null }),
    forget: (id: string) =>
      act(async () => {
        await invoke("delete_plugin_data", { characterId, id });
        await load();
      }),
  };
}
