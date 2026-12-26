import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { useSettingsStore } from "../../store/settingsStore";
import type { Edition } from "../../store/types";
import { fmtErr } from "../../utils";
import { Button } from "../magic/parts";
import { t } from "../../lang";

interface OwnSheet {
  path: string;
  name: string;
  editions: Edition[];
  problems: string[];
}

/** The player's own sheets for an edition, from the folder chosen for them. */
export function useOwnSheets(edition: Edition | undefined) {
  const { sheetFolder: folder, setSheetFolder: setFolder } = useSettingsStore();
  const [all, setAll] = useState<OwnSheet[]>([]);
  /** Of the campaign's plugins. */
  const [brought, setBrought] = useState<OwnSheet[]>([]);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(async () => {
    try {
      setBrought(await invoke<OwnSheet[]>("list_plugin_sheets"));
      setAll(folder ? await invoke<OwnSheet[]>("list_own_sheets", { folder }) : []);
      setError(null);
    } catch (e) {
      setAll([]);
      setError(fmtErr(e));
    }
  }, [folder]);
  useEffect(() => {
    load();
  }, [load]);

  const act = async (action: () => Promise<unknown>) => {
    try {
      await action();
      await load();
    } catch (e) {
      setError(fmtErr(e));
    }
  };

  const fits = (s: OwnSheet) => s.editions.length === 0 || (edition && s.editions.includes(edition));
  const sheets = [...all, ...brought].filter((s) => s.problems.length === 0 && fits(s));
  return {
    folder,
    setFolder,
    sheets,
    names: Object.fromEntries(sheets.map((s) => [s.path, brought.includes(s) ? s.name : t("Own: {name}", { name: s.name })])),
    broken: [...all, ...brought].filter((s) => s.problems.length > 0),
    error,
    load,
    act,
  };
}

/** Choosing the folder, and what is wrong with the sheets in it. */
export default function OwnSheets({ own, onReload }: { own: ReturnType<typeof useOwnSheets>; onReload: () => void }) {
  const { folder, setFolder, broken, error, load, act } = own;
  const choose = () =>
    act(async () => {
      const chosen = await open({ title: t("Folder with your own sheets"), directory: true });
      if (chosen) setFolder(chosen);
    });
  return (
    <details className="text-sm text-cyber-text-dim">
      <summary className="cursor-pointer text-xs font-mono">// {t("Your own sheets")}</summary>
      <div className="mt-2 space-y-2">
        <p className="text-xs break-words">
          {folder ?? t("Sheets that you write yourself are text files in a folder. Choose one, then add the example to start from.")}
        </p>
        <div className="flex flex-wrap gap-2">
          <Button onClick={choose}>{t("Choose folder…")}</Button>
          {folder && (
            <>
              <Button onClick={() => act(() => invoke("write_example_sheet", { folder }))}>{t("Add the example")}</Button>
              <Button onClick={() => load().then(onReload)}>{t("Read again")}</Button>
              <Button onClick={() => setFolder(null)}>{t("Forget")}</Button>
            </>
          )}
        </div>
        {error && <p className="text-cyber-red">{error}</p>}
        {broken.map((s) => (
          <div key={s.path} className="text-xs text-cyber-yellow">
            {s.name}
            <ul className="ml-3 list-disc">
              {s.problems.map((p) => (
                <li key={p}>{p}</li>
              ))}
            </ul>
          </div>
        ))}
      </div>
    </details>
  );
}
