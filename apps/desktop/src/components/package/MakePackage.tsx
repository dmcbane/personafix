import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { save } from "@tauri-apps/plugin-dialog";
import { fmtErr } from "../../utils";
import { Ask } from "../hub/parts";
import { t } from "../../lang";
import { KIND, megabytes, Summary, type Contents } from "./parts";

/** Makes one file with what players need to begin in this campaign. */
export default function MakePackage({ method, unsaved, onMade, onClose }: {
  /** The build method if none was saved for the campaign. */
  method: string | null;
  /** The screen shows other rules than the campaign has kept. */
  unsaved: boolean;
  onMade: (path: string) => void;
  onClose: () => void;
}) {
  const [contents, setContents] = useState<Contents | null>(null);
  const [gameData, setGameData] = useState(false);
  const [error, setError] = useState("");
  useEffect(() => {
    let current = true;
    invoke<Contents>("describe_player_package", { method })
      .then((c) => current && setContents(c))
      .catch((err) => current && setError(fmtErr(err)));
    return () => {
      current = false;
    };
  }, [method]);

  const make = async () => {
    const path = await save({
      title: t("Save the player package"),
      filters: [{ name: t("Player package"), extensions: [KIND] }],
      defaultPath: `${contents!.name.replace(/[\s/\\:*?"<>|]+/g, "_")}.${KIND}`,
    });
    if (!path) return;
    await invoke("make_player_package", { method, gameData, path });
    onMade(path);
  };

  return (
    <Ask title={t("Make a player package")} yes={t("Save it…")} doing={t("Making the package…")} ready={contents !== null} stays onYes={make} onClose={onClose}>
      <p>{t("One file that you send to your players. They open it on their home screen and have a campaign of their own that begins like yours.")}</p>
      {error && <p role="alert" className="text-sm text-cyber-red break-words">{error}</p>}
      {contents && (
        <>
          <Summary of={contents} />
          {unsaved && (
            <p className="text-sm text-cyber-yellow">
              {t("You have chosen other rules or another build method since. The package has what the campaign has kept: click “Use for this campaign” first to send those.")}
            </p>
          )}
          {contents.game_data !== null && (
            <div>
              <label className="flex items-center gap-2 text-sm">
                <input type="checkbox" checked={gameData} onChange={(e) => setGameData(e.target.checked)} />
                {t("Game data too (about {size} before packing)", { size: megabytes(contents.game_data) })}
              </label>
              <p className="text-xs text-cyber-text-dim mt-1">
                {t("Players then need none of their own. It holds rules data from your books, so only give it to your own group. The opponents in it and the texts read from your PDFs stay with you.")}
              </p>
            </div>
          )}
          <p className="text-xs text-cyber-text-dim">{t("Your characters, opponents, fights and notes are never in it.")}</p>
        </>
      )}
    </Ask>
  );
}
