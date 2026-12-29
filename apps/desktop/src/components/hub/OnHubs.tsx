import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useHubStore, type Copies, type CopyState, type Hub, type Sent } from "../../store/hubs";
import { saveCondition } from "../../store/characterStore";
import type { ComputedCharacter } from "../../store/types";
import { button } from "../sr6/ui";
import { t } from "../../lang";
import CopyButtons from "./CopyButtons";
import { readers } from "./HubCharacters";
import { Ask, day, line, Status, useRun } from "./parts";

/** What is to be sent, and where to. */
export interface Sending {
  hub: Hub;
  /** The copy that is replaced. null: it is a new one. */
  copy: CopyState | null;
  share: Copies["share"];
}

/** Where a character has copies. Asks no hub by itself, and isn't there for those who use none. */
export default function OnHubs({ saved, hidden, sent, onSend }: {
  saved: ComputedCharacter;
  /** The players don't know of it. */
  hidden: boolean;
  /** The name of the hub that it was just sent to. */
  sent: string;
  onSend: (sending: Sending) => void;
}) {
  const { hubs, load } = useHubStore();
  const [shown, setShown] = useState(!!sent);
  const [copies, setCopies] = useState<Copies | null>(null);
  const [taking, setTaking] = useState<Sent | null>(null);
  const { doing, trouble, run } = useRun();
  const { id: characterId, name } = saved.base;
  const read = useCallback(async () => {
    await saveCondition();
    setCopies(await invoke<Copies>("hub_copies", { characterId }));
  }, [characterId]);
  useEffect(() => {
    void load();
  }, [load]);
  // Every change makes a new `saved`, and a copy may then be out of date.
  useEffect(() => {
    if (shown) void run(t("Comparing…"), read);
  }, [shown, saved, run, read]);
  if (!hubs?.length) return null;

  return (
    <div className="bg-cyber-card border border-cyber-border rounded-lg p-4 mb-4">
      <button onClick={() => setShown(!shown)} className="text-lg font-semibold text-cyber-heading font-mono flex items-center gap-2 w-full text-left">
        // {t("Online hubs")}
        <span className="text-xs text-cyber-text-dim ml-auto">{shown ? t("▲ collapse") : t("▼ expand")}</span>
      </button>
      {shown && (
        <div className="mt-3 space-y-3">
          {sent && <p role="status" className="text-sm text-cyber-green break-words">{t("{name} is on {hub} now.", { name, hub: sent })}</p>}
          <Status doing={doing} trouble={trouble} />
          {hidden && (
            <p role="status" className="text-sm text-cyber-yellow">
              {t("This character is for the game master only, so it isn't sent to a hub. A copy that is there already stays until you delete it.")}
            </p>
          )}
          {copies && hubs.map((hub) => {
            const here = copies.copies.filter((c) => c.hub === hub.id);
            const others = copies.elsewhere.filter((c) => c.hub === hub.id);
            const send = (copy: CopyState | null) => onSend({ hub, copy, share: copies.share });
            return (
              <div key={hub.id} className={line}>
                <p className="font-medium text-cyber-text break-words">{hub.name}</p>
                {here.map((copy) => (
                  <div key={copy.id} className="space-y-2">
                    <p className={`text-xs ${copy.out_of_date ? "text-cyber-yellow" : "text-cyber-text-dim"}`}>{stateOf(copy)}</p>
                    <p className="text-xs text-cyber-text-dim">{readers(copy.shared, hub.me.game_master)}</p>
                    <div className="flex flex-wrap gap-2">
                      <button className={button} disabled={!!doing || hidden} aria-label={t("Update {name} on {hub}", { name, hub: hub.name })} onClick={() => send(copy)}>{t("Look and update…")}</button>
                      <CopyButtons hub={hub} copy={{ id: copy.id, name, shared: copy.shared }} disabled={!!doing} onChanged={read} />
                    </div>
                  </div>
                ))}
                {others.map((copy) => (
                  <div key={copy.id} className="border border-cyber-yellow/60 rounded p-3 space-y-2">
                    <p className="text-xs">{t("There is a copy that was sent from another campaign file. Is it this character?")}</p>
                    <p className="text-xs font-mono text-cyber-text-dim break-all">{copy.name} · {copy.file}</p>
                    <button className={button} disabled={!!doing} onClick={() => setTaking(copy)}>{t("Yes, it is this one…")}</button>
                  </div>
                ))}
                {here.length === 0 && (
                  <>
                    {others.length === 0 && <p className="text-xs text-cyber-text-dim">{t("It isn't there.")}</p>}
                    <button className={button} disabled={!!doing || hidden} aria-label={t("Send {name} to {hub}", { name, hub: hub.name })} onClick={() => send(null)}>
                      {others.length > 0 ? t("No, look and send as a new one…") : t("Look and send…")}
                    </button>
                  </>
                )}
              </div>
            );
          })}
        </div>
      )}
      {taking && (
        <Ask
          title={t("Is this the same character?")}
          yes={t("Yes, the same one")}
          doing={t("Changing the copy…")}
          onYes={async () => {
            await invoke("hub_adopt", { characterId, hub: taking.hub, id: taking.id });
            await read();
          }}
          onClose={() => setTaking(null)}
        >
          <p>{t("From then on the copy on {hub} belongs to the character that is open here: updating replaces it, and deleting the character deletes it.", { hub: taking.hub_name })}</p>
          <p className="text-cyber-yellow">{t("Only say yes if you have moved the campaign's file or go on with a copy of it, and not for a file that somebody sent you.")}</p>
          <p className="text-xs font-mono break-all">{taking.file}</p>
        </Ask>
      )}
    </div>
  );
}

function stateOf(copy: CopyState) {
  if (copy.uploaded === null) return t("It was sent, but the hub hasn't said that it has it. Send it again.");
  const date = day(copy.uploaded);
  return copy.out_of_date ? t("Sent on {date}, and changed since.", { date }) : t("Sent on {date}, and up to date.", { date });
}
