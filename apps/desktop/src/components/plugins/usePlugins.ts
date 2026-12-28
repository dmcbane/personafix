import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { saveCondition, useCharacterStore } from "../../store/characterStore";
import type { PluginPanel, Proposal } from "../../store/plugins";
import type { CharacterDraft, ComputedCharacter } from "../../store/types";
import { fmtErr } from "../../utils";
import { said, t, type Said } from "../../lang";

/** Boxes clicked one after another are one change. */
const PAUSE = 1000;

export type Plugins = ReturnType<typeof usePanels>;

/** Where the panels come from, and what a click does. */
interface Source {
  show: () => Promise<PluginPanel[]>;
  /** Data that plugins have kept, by their ids and names. */
  kept: () => Promise<[string, string][]>;
  press: (id: string, button: string, fields: Record<string, string>) => Promise<PluginPanel>;
  /** What went wrong although the changes are made. */
  accept: (proposal: Proposal) => Promise<Said | null>;
  forget: (id: string) => Promise<void>;
}

/** The panels of the campaign's plugins, anew whenever the character changes. */
export function usePlugins(saved: ComputedCharacter): Plugins {
  const characterId = saved.base.id;
  const source = useMemo<Source>(() => ({
    show: async () => {
      await saveCondition();
      return invoke("show_plugins", { characterId });
    },
    kept: () => invoke("list_plugin_data", { characterId }),
    press: async (id, button, fields) => {
      await saveCondition();
      return invoke("press_plugin", { characterId, id, button, fields });
    },
    accept: (proposal) => useCharacterStore.getState().acceptPluginChanges(proposal.token),
    forget: async (id) => {
      await saveCondition();
      await invoke("delete_plugin_data", { characterId, id });
    },
  }), [characterId]);
  return usePanels(source, saved);
}

/** Those that also run while a character is made. Nothing can be kept about it yet. */
export function useDraftPlugins(draft: CharacterDraft | null): Plugins {
  /** What the last press was about: a proposal only fits that. */
  const asked = useRef("");
  const source = useMemo<Source>(() => {
    const now = () => useCharacterStore.getState().draft;
    return {
      show: async () => (now() ? invoke("show_draft_plugins", { draft: now() }) : []),
      kept: async () => [],
      press: (id, button, fields) => {
        asked.current = JSON.stringify(now());
        return invoke("press_draft_plugin", { draft: now(), id, button, fields });
      },
      accept: async ({ draft }) => {
        if (!draft || JSON.stringify(now()) !== asked.current) {
          throw new Error(t("That was proposed before something else changed. Try again"));
        }
        useCharacterStore.getState().takeKit(draft.draft);
        return null;
      },
      forget: async () => {},
    };
  }, []);
  return usePanels(source, draft);
}

function usePanels(source: Source, character: unknown) {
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
      const shown = await source.show();
      const kept = await source.kept();
      if (mine !== latest.current) return;
      // What the player is asked about stays until there is an answer.
      setPanels((old) => shown.map((p) => old.find((o) => o.id === p.id && o.proposal) ?? p));
      setKept(kept);
      setLoadError(null);
    } catch (e) {
      if (mine === latest.current) setLoadError(fmtErr(e));
    }
  }, [source]);

  useEffect(() => {
    const timer = setTimeout(() => void load(), first.current ? 0 : PAUSE);
    first.current = false;
    return () => clearTimeout(timer);
  }, [load, character]);
  useEffect(() => () => void latest.current++, []);

  const act = async (action: () => Promise<void>) => {
    setBusy(true);
    // What is being loaded is older than what this brings.
    latest.current++;
    try {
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
        const panel = await source.press(id, button, fields);
        done = !panel.proposal && panel.message === null && panel.stopped === null;
        // What it shows after the click is only true once that has happened.
        setPanels((all) => all.map((p) => (p.id === id ? (done ? panel : { ...panel, panel: panel.stopped === null ? p.panel : [] }) : p)));
      });
      return done;
    },
    accept: (proposal: Proposal) =>
      act(async () => {
        let problem: Said | null = null;
        try {
          problem = await source.accept(proposal);
        } finally {
          setPanels((all) => all.map((p) => ({ ...p, proposal: null })));
          await load();
        }
        if (problem) throw new Error(said(problem));
      }),
    decline: (panel: PluginPanel) => put({ ...panel, proposal: null }),
    forget: (id: string) =>
      act(async () => {
        await source.forget(id);
        await load();
      }),
  };
}
