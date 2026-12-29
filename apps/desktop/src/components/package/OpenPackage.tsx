import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Ask } from "../hub/parts";
import { t } from "../../lang";
import { megabytes, Summary, type Contents } from "./parts";

/** Shows what a game master has sent, and makes a campaign of it. */
export default function OpenPackage<T>({ path, contents, hasGameData, onOpened, onClose }: {
  path: string;
  contents: Contents;
  /** Whether this computer has game data already. */
  hasGameData: boolean;
  onOpened: (campaign: T) => Promise<void>;
  onClose: () => void;
}) {
  const [gameData, setGameData] = useState(true);
  const open = async () => onOpened(await invoke<T>("open_player_package", { path, gameData }));
  return (
    <Ask title={t("Open a player package")} yes={t("Make my campaign")} doing={t("Making your campaign…")} ready={hasGameData || contents.game_data !== null} stays onYes={open} onClose={onClose}>
      <p>{t("You get a campaign of your own that begins like your game master's. Nothing you do in it is sent to anybody.")}</p>
      <Summary of={contents} />
      {contents.game_data !== null && hasGameData && (
        <div>
          <label className="flex items-center gap-2 text-sm">
            <input type="checkbox" checked={gameData} onChange={(e) => setGameData(e.target.checked)} />
            {t("Use the game data of the package in this campaign ({size})", { size: megabytes(contents.game_data) })}
          </label>
          <p className="text-xs text-cyber-text-dim mt-1">{t("Your own file stays, and your other campaigns go on using it.")}</p>
        </div>
      )}
      {contents.game_data === null && (
        <p className={`text-sm ${hasGameData ? "text-cyber-text-dim" : "text-cyber-yellow"}`}>
          {hasGameData
            ? t("It brings no game data, so your own is used.")
            : t("There is no game data on this computer yet, and this package brings none. Ask your game master for one with game data, or make your own.")}
        </p>
      )}
      <p className="text-xs text-cyber-text-dim">{t("Only open packages from somebody you know.")}</p>
    </Ask>
  );
}
