import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Hub, ListedCharacter } from "../../store/hubs";
import { button } from "../sr6/ui";
import { t } from "../../lang";
import CopyButtons from "./CopyButtons";
import { box, day, line, Status, useRun, type Trouble } from "./parts";

/** The characters on a hub that the player may read. */
export default function HubCharacters({ hub, onOpen, onTrouble }: {
  hub: Hub;
  onOpen: (one: ListedCharacter) => void;
  onTrouble: (trouble: Trouble | null) => void;
}) {
  const [all, setAll] = useState<ListedCharacter[] | null>(null);
  const { doing, trouble, run } = useRun();
  const load = async () => {
    await run(t("Asking the hub…"), async () => setAll(await invoke<ListedCharacter[]>("hub_characters", { hub: hub.id })));
  };
  useEffect(() => {
    void load();
  }, [hub.id]);
  useEffect(() => onTrouble(trouble), [trouble, onTrouble]);

  const groups: [string, string, ListedCharacter[]][] = [
    [t("Yours"), t("None yet. Open a character of a campaign, and send it from there."), all?.filter((c) => c.mine) ?? []],
    [t("Shared with the group"), t("None by the others."), all?.filter((c) => !c.mine && c.shared) ?? []],
  ];
  if (hub.me.game_master) {
    groups.push([t("Private: only for their player and you"), t("None."), all?.filter((c) => !c.mine && !c.shared) ?? []]);
  }
  return (
    <section className={box}>
      <div className="flex items-center justify-between gap-2">
        <h2 className="text-sm font-mono text-cyber-text-dim">// {t("Characters")}</h2>
        <button className={button} disabled={!!doing} onClick={load}>{t("Ask the hub again")}</button>
      </div>
      <Status doing={doing} trouble={trouble} />
      {all && groups.map(([title, none, some]) => (
        <div key={title} className="space-y-2">
          <h3 className="text-sm font-semibold text-cyber-heading">{title}</h3>
          {some.length === 0 && <p className="text-xs text-cyber-text-dim">{none}</p>}
          {some.map((one) => (
            <div key={one.id} className={line}>
              <div className="flex flex-wrap items-baseline gap-x-3">
                <span className="font-medium text-cyber-text break-words min-w-0">{one.name}</span>
                <span className="text-xs font-mono text-cyber-text-dim break-words min-w-0">
                  {[one.edition, one.mine ? "" : t("by {name}", { name: one.owner_name }), day(one.updated)].filter(Boolean).join(" · ")}
                </span>
              </div>
              {one.mine && (
                <p className="text-xs text-cyber-text-dim">
                  {readers(one.shared, hub.me.game_master)} {one.character === null && t("Not sent from this computer.")}
                </p>
              )}
              {one.newer && <p className="text-xs text-cyber-yellow">{t("It was sent by a newer version of the app. Update yours to read it.")}</p>}
              <div className="flex flex-wrap gap-2">
                <button className={button} disabled={one.newer || !!doing} aria-label={t("Read {name}", { name: one.name })} onClick={() => onOpen(one)}>{t("Read")}</button>
                {one.mine && <CopyButtons hub={hub} copy={one} disabled={!!doing} onChanged={load} />}
              </div>
            </div>
          ))}
        </div>
      ))}
    </section>
  );
}

/** Who can read one's own character. */
export function readers(shared: boolean, game_master: boolean) {
  if (shared) return t("The whole group can read it.");
  return game_master ? t("Only you can read it.") : t("Only you and the game master can read it.");
}
