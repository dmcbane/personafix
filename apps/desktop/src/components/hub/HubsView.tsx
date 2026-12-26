import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useHubStore, type Hub } from "../../store/hubs";
import { button } from "../sr6/ui";
import { t, tn } from "../../lang";
import HubPage from "./HubPage";
import JoinHub from "./JoinHub";
import { Ask, box, line } from "./parts";
import Pending from "./Pending";

/** The hubs that the player belongs to. No hub is asked before one is opened. */
export default function HubsView({ onBack }: { onBack: () => void }) {
  const { hubs, error, load } = useHubStore();
  const [open, setOpen] = useState<string | null>(null);
  const [joined, setJoined] = useState<Hub | null>(null);
  /** The old and the new one. */
  const [replacing, setReplacing] = useState<[Hub, Hub] | null>(null);
  const [tries, setTries] = useState(0);
  useEffect(() => {
    void load();
  }, [load]);
  const changed = async () => {
    await load();
    setTries((n) => n + 1);
  };

  const shown = hubs?.find((h) => h.id === open);
  if (shown) {
    return (
      <HubPage
        key={shown.id}
        hub={shown}
        onChanged={changed}
        onBack={() => {
          setOpen(null);
          setTries((n) => n + 1);
        }}
      />
    );
  }

  // Each of the two may be the new one. The app adds new ones at the end.
  const all = hubs ?? [];
  const offers = all.flatMap((hub, at) => all.slice(0, at).filter((old) => hub.may_replace.includes(old.id)).map((old): [Hub, Hub] => [old, hub]));
  return (
    <div className="min-h-screen p-8">
      <div className="max-w-2xl mx-auto space-y-4">
        <div className="flex items-center justify-between gap-2">
          <h1 className="text-2xl font-bold text-cyber-heading">{t("Online hubs")}</h1>
          <button className={button} onClick={onBack}>← {t("Back")}</button>
        </div>
        <p className="text-sm text-cyber-text-dim">
          {t("A hub is a small server that a group runs for itself. There you can let the game master or the whole group read a character. You don't need one, and without one the app never uses the network.")}
        </p>
        {error && <p role="alert" className="text-sm text-cyber-red break-words">{error}</p>}
        {joined && <p role="status" className="text-sm text-cyber-green break-words">{t("You have joined {hub} as {name}.", { hub: joined.name, name: joined.me.name })}</p>}
        <Pending tries={tries} />

        {all.length > 0 && (
          <section className={box}>
            <h2 className="text-sm font-mono text-cyber-text-dim">// {t("Your hubs")}</h2>
            {all.map((hub) => (
              <div key={hub.id} className={line}>
                <div className="flex flex-wrap items-center gap-3">
                  <div className="flex-1 basis-60 min-w-0">
                    <p className="font-medium text-cyber-text break-words">{hub.name}</p>
                    <p className="text-xs font-mono text-cyber-text-dim break-all">{hub.address}</p>
                    <p className="text-xs text-cyber-text-dim break-words">
                      {hub.me.game_master ? t("You are {name}, the game master", { name: hub.me.name }) : t("You are {name}", { name: hub.me.name })}
                      {hub.copies > 0 && ` · ${tn(hub.copies, "{n} character sent from here", "{n} characters sent from here")}`}
                    </p>
                  </div>
                  <button className={button} aria-label={t("Open {name}", { name: hub.name })} onClick={() => setOpen(hub.id)}>{t("Open")}</button>
                </div>
              </div>
            ))}
            {offers.map(([old, hub]) => (
              <div key={old.id + hub.id} className="border border-cyber-yellow/60 rounded p-3 space-y-2 text-sm">
                <p className="break-words">{t("{hub} says that you are the same member there as on {old}. If the group's server has moved, it can take the old one's place.", { hub: hub.name, old: old.name })}</p>
                <Places old={old} hub={hub} />
                <button className={button} onClick={() => setReplacing([old, hub])}>{t("It has moved…")}</button>
              </div>
            ))}
          </section>
        )}
        <JoinHub
          onJoined={async (hub) => {
            setJoined(hub);
            await changed();
          }}
        />
      </div>
      {replacing && (
        <Ask
          title={t("Has the hub moved?")}
          yes={t("Yes, it has moved")}
          doing={t("Changing the hub…")}
          loses
          onYes={async () => {
            await invoke("hub_replace", { old: replacing[0].id, new: replacing[1].id });
            await changed();
          }}
          onClose={() => setReplacing(null)}
        >
          <Places old={replacing[0]} hub={replacing[1]} />
          <p>{t("The app then forgets the old address, and looks for your characters at the new one.")}</p>
          <p className="text-cyber-yellow">{t("Any server can claim this. Ask the game master first, by another way than the one the invitation came.")}</p>
        </Ask>
      )}
    </div>
  );
}

function Places({ old, hub }: { old: Hub; hub: Hub }) {
  return (
    <dl className="grid grid-cols-[auto_1fr] gap-x-3 gap-y-1 text-xs">
      <dt className="text-cyber-text-dim">{t("Old address")}</dt>
      <dd className="font-mono break-all">{old.address} ({old.name})</dd>
      <dt className="text-cyber-text-dim">{t("New address")}</dt>
      <dd className="font-mono break-all">{hub.address} ({hub.name})</dd>
    </dl>
  );
}
