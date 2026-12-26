import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Hub } from "../../store/hubs";
import { button, field } from "../sr6/ui";
import { t } from "../../lang";
import { box, Status, useRun } from "./parts";

/** Joins a hub with the line from the game master. */
export default function JoinHub({ onJoined }: { onJoined: (hub: Hub) => Promise<void> }) {
  const [invitation, setInvitation] = useState("");
  const [name, setName] = useState("");
  const [hubName, setHubName] = useState("");
  const { doing, trouble, run } = useRun();

  const join = () =>
    run(t("Joining…"), async () => {
      const hub = await invoke<Hub>("hub_join", { invitation, name, hubName });
      // It works only once, so it is of no more use.
      setInvitation("");
      setHubName("");
      await onJoined(hub);
    });
  const text = (label: string, placeholder: string, value: string, set: (value: string) => void) => (
    <label className="block text-xs text-cyber-text-dim">
      {label}
      <input className={`${field} w-full mt-1`} placeholder={placeholder} value={value} onChange={(e) => set(e.target.value)} />
    </label>
  );
  return (
    <section className={box}>
      <h2 className="text-sm font-mono text-cyber-text-dim">// {t("Join a hub")}</h2>
      {text(t("The invitation: the whole line that the game master sent you"), "personafix-hub:…", invitation, setInvitation)}
      {text(t("What the others call you"), t("Your name"), name, setName)}
      {text(t("What you call the hub, if you like"), t("Name of the group"), hubName, setHubName)}
      <p className="text-sm text-cyber-yellow">
        {t("Whoever runs the hub's server can read everything that you send there. Only join if you trust them with that.")}
      </p>
      <Status doing={doing} trouble={trouble} />
      <button className={button} disabled={!!doing || !invitation.trim() || !name.trim()} onClick={join}>{t("Join")}</button>
    </section>
  );
}
