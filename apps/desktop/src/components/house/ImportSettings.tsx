import { useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { fmtErr } from "../../utils";
import { button } from "../sr6/ui";

/** What a Chummer file says about the settings it was made with. */
export interface NamedSettings {
  name: string;
  known: boolean;
  near: string | null;
}

/** Asks for the settings of a character that is imported, as its file only has their name. */
export default function ImportSettings({ named, onImport, onCancel }: {
  named: NamedSettings;
  /** null: without them. */
  onImport: (settings: string | null) => Promise<void>;
  onCancel: () => void;
}) {
  const [path, setPath] = useState(named.near ?? "");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  const choose = async (directory: boolean) => {
    try {
      const chosen = await open({
        title: directory ? `Folder with ${named.name}` : "Settings file",
        filters: directory ? undefined : [{ name: "Chummer settings", extensions: ["xml"] }],
        multiple: false,
        directory,
      });
      if (chosen) setPath(chosen);
    } catch (err) {
      setError(fmtErr(err));
    }
  };
  const run = async (settings: string | null) => {
    setBusy(true);
    try {
      await onImport(settings);
    } catch (err) {
      setError(fmtErr(err));
    }
    setBusy(false);
  };

  return (
    <div className="border border-cyber-border-bright rounded p-3 space-y-2 text-sm">
      <p>
        This character was made with the settings <b>{named.name}</b>. The file only has their name.
        {named.near ? " This seems to be the file:" : " Where are they?"}
      </p>
      <input
        aria-label="Settings file or folder"
        value={path}
        onChange={(e) => setPath(e.target.value)}
        placeholder={`Path of ${named.name}, or of its folder`}
        className="w-full bg-cyber-card border border-cyber-border rounded px-3 py-1.5 text-sm font-mono"
      />
      {error && <p role="alert" className="text-cyber-red text-xs">{error}</p>}
      <div className="flex flex-wrap gap-2">
        <button className={button} onClick={() => void choose(false)}>Choose a file…</button>
        <button className={button} onClick={() => void choose(true)}>Choose a folder…</button>
        <button className={button} disabled={busy || !path.trim()} onClick={() => void run(path)}>
          Import with these settings
        </button>
        <button className={button} disabled={busy} onClick={() => void run(null)}>
          Import with the rulebook's rules
        </button>
        <button className={button} onClick={onCancel}>Cancel</button>
      </div>
    </div>
  );
}
