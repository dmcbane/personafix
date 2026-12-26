import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Hub, Listed } from "../../store/hubs";
import { button, field } from "../sr6/ui";
import { t, tn } from "../../lang";
import HubCharacters from "./HubCharacters";
import HubSheet from "./HubSheet";
import Members from "./Members";
import { Ask, box, Status, useRun, type Trouble } from "./parts";

/** One hub: its characters, the group for the game master, and the way out. */
export default function HubPage({ hub, onChanged, onBack }: { hub: Hub; onChanged: () => Promise<void>; onBack: () => void }) {
  const [reading, setReading] = useState<Listed | null>(null);
  const [trouble, setTrouble] = useState<Trouble | null>(null);
  const [asked, setAsked] = useState<"leave" | "forget" | null>(null);
  const [name, setName] = useState(hub.name);
  /** Goes up when somebody's characters are gone. */
  const [tries, setTries] = useState(0);
  const renaming = useRun();
  const clearing = useRun();
  if (reading) return <HubSheet hub={hub} one={reading} onBack={() => setReading(null)} />;

  const removed = trouble?.kind === "hub_no_member";
  const leave = async () => {
    try {
      await invoke("hub_leave", { hub: hub.id });
    } finally {
      // If the hub is away, the copies there are still to be deleted.
      await onChanged();
    }
  };
  const known = hub.copies + hub.pending;
  return (
    <div className="min-h-screen p-8">
      <div className="max-w-2xl mx-auto space-y-4">
        <div className="flex items-start justify-between gap-2">
          <div className="min-w-0">
            <h1 className="text-2xl font-bold text-cyber-heading break-words">{hub.name}</h1>
            <p className="text-xs font-mono text-cyber-text-dim break-all">{hub.address}</p>
          </div>
          <button className={`${button} shrink-0`} onClick={onBack}>← {t("Back")}</button>
        </div>
        <HubCharacters key={tries} hub={hub} onOpen={setReading} onTrouble={setTrouble} />
        {removed && (
          <section className={box}>
            <p className="text-sm">{t("Your characters there are deleted, too. Those in the app are still here.")}</p>
            <Status {...clearing} />
            <button className={button} disabled={!!clearing.doing} onClick={() => clearing.run(t("Taking the hub off the list…"), leave)}>{t("Take this hub off the list")}</button>
          </section>
        )}
        {trouble?.kind === "hub_no_key" && (
          <section className={box}>
            <p className="text-sm">{t("Your characters are still there. Ask the game master to invite you again, and join with that invitation: then they are yours again.")}</p>
            <button className={button} onClick={onBack}>{t("Join with an invitation")}</button>
          </section>
        )}
        {hub.me.game_master && !trouble && <Members hub={hub} onChanged={() => setTries((n) => n + 1)} />}

        <section className={box}>
          <h2 className="text-sm font-mono text-cyber-text-dim">// {t("This hub")}</h2>
          <div className="flex flex-wrap items-end gap-2">
            <label className="flex-1 basis-48 text-xs text-cyber-text-dim">
              {t("What you call the hub")}
              <input className={`${field} w-full mt-1`} placeholder={t("Name of the group")} value={name} onChange={(e) => setName(e.target.value)} />
            </label>
            <button
              className={button}
              disabled={!!renaming.doing || !name.trim() || name.trim() === hub.name}
              onClick={() =>
                renaming.run(t("Changing the name…"), async () => {
                  await invoke("hub_rename", { hub: hub.id, name });
                  await onChanged();
                })
              }
            >
              {t("Rename")}
            </button>
          </div>
          <Status {...renaming} />
          {!removed && (
            <div className="flex flex-wrap gap-2">
              <button className={button} onClick={() => setAsked("leave")}>{t("Leave the hub…")}</button>
              <button className={button} onClick={() => setAsked("forget")}>{t("Forget it here…")}</button>
            </div>
          )}
        </section>
      </div>
      {asked === "leave" && (
        <Ask title={t("Leave {hub}?", { hub: hub.name })} yes={t("Leave and delete")} doing={t("Leaving the hub…")} loses onYes={leave} onClose={() => setAsked(null)}>
          <p>{t("This deletes all your characters there, also those from other computers of yours. The characters in the app stay as they are.")}</p>
          {hub.me.game_master && <p className="text-cyber-yellow">{t("You are the game master. Without you nobody can invite or remove players, until whoever runs the server invites a new game master.")}</p>}
        </Ask>
      )}
      {asked === "forget" && (
        <Ask
          title={t("Forget {hub} here?", { hub: hub.name })}
          yes={t("Forget it")}
          doing={t("Forgetting the hub…")}
          loses
          onYes={async () => {
            await invoke("hub_forget", { hub: hub.id });
            await onChanged();
          }}
          onClose={() => setAsked(null)}
        >
          <p>{t("Only for a hub that is gone, or that you can't get into any more. Nothing is deleted there: what you have sent stays, and the app no longer knows of it. To delete it, leave the hub instead.")}</p>
          {known > 0 && <p className="text-cyber-yellow">{tn(known, "The app knows of {n} copy there.", "The app knows of {n} copies there.")}</p>}
        </Ask>
      )}
    </div>
  );
}
