import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useHubStore, type Hub, type ListedCharacter } from "../../store/hubs";
import type { Edition, Fighter } from "../../store/types";
import { button } from "../sr6/ui";
import { t } from "../../lang";
import { Status, useRun } from "../hub/parts";
import NewOpponent from "./NewOpponent";
import { small } from "./parts";

/** Takes a copy from a hub into the fight. It is a page to read, so the game master types what counts. */
export default function FromHub({ edition, there, onAdd, onRead }: {
  edition: Edition;
  there: Fighter[];
  onAdd: (fighters: Fighter[]) => void;
  onRead: (hub: Hub, one: ListedCharacter) => void;
}) {
  const { hubs, error, load } = useHubStore();
  const [all, setAll] = useState<{ hub: Hub; characters: ListedCharacter[] } | null>(null);
  const [chosen, setChosen] = useState<ListedCharacter | null>(null);
  const { doing, trouble, run } = useRun();
  useEffect(() => void load(), [load]);
  const ask = (hub: Hub) => {
    setAll(null);
    setChosen(null);
    void run(t("Asking the hub…"), async () => setAll({ hub, characters: await invoke<ListedCharacter[]>("hub_characters", { hub: hub.id }) }));
  };
  const fits = all?.characters.filter((c) => c.edition === edition) ?? [];
  return (
    <div className="space-y-2">
      {error && <p role="alert" className="text-sm text-cyber-red">{error}</p>}
      {hubs?.length === 0 && <p className={small}>{t("You belong to no hub.")}</p>}
      <div className="flex flex-wrap gap-2">
        {hubs?.map((hub) => <button key={hub.id} className={button} disabled={!!doing} onClick={() => ask(hub)}>{t("Ask {hub}", { hub: hub.name })}</button>)}
      </div>
      <Status doing={doing} trouble={trouble} />
      {all && fits.length === 0 && <p className={small}>{t("There is no character of this edition that you may read.")}</p>}
      {all && fits.map((one) => (
        <div key={one.id} className="flex flex-wrap items-center gap-2 text-sm">
          <span className="text-cyber-text">{one.name}</span>
          <span className={small}>{one.owner_name}</span>
          <button className={button} disabled={one.newer} aria-label={t("Read {name}", { name: one.name })} onClick={() => onRead(all.hub, one)}>{t("Read")}</button>
          <button className={button} aria-label={t("Take {name} into the fight", { name: one.name })} onClick={() => setChosen(one)}>{t("Into the fight…")}</button>
        </div>
      ))}
      {all && chosen && (
        <>
          <p className={small}>{t("A copy can only be read. Type its numbers from the sheet; damage is only kept in this fight.")}</p>
          <NewOpponent
            key={chosen.id}
            edition={edition}
            there={there}
            first={{ name: chosen.name, against: false, hub: { hub: all.hub.id, id: chosen.id } }}
            onAdd={(added) => { onAdd(added); setChosen(null); }}
            onCancel={() => setChosen(null)}
          />
        </>
      )}
    </div>
  );
}
