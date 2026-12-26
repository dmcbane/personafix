import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Copies, CopyState, Hub, Share } from "../../store/hubs";
import { saveCondition } from "../../store/characterStore";
import { useSettingsStore } from "../../store/settingsStore";
import type { ComputedCharacter } from "../../store/types";
import Pages, { pageCount, type Preview } from "../sheets/Pages";
import { button } from "../sr6/ui";
import { k, language, num, said, t } from "../../lang";
import { readers } from "./HubCharacters";
import { Status, useRun } from "./parts";

const CHOICES: [keyof Share, string, string][] = [
  ["notes", k("Notes"), k("What you wrote about the character, people and things, and the calendar")],
  ["description", k("Description and background"), k("Also the concept, looks, alias, group and the player's name")],
  ["portrait", k("Portrait"), k("The main picture")],
];

interface Look {
  /** Stands for exactly what was looked at. */
  print: string;
  name: string;
  edition: string;
  bytes: number;
  content: string;
  preview: Preview;
}

/** What would be sent to a hub, to be looked at first. */
export default function SendView({ base, hub, copy: known, share: before, onSent, onBack }: {
  base: ComputedCharacter["base"];
  hub: Hub;
  /** The copy that is replaced. null: it is a new one. */
  copy: CopyState | null;
  share: Share;
  onSent: () => void;
  onBack: () => void;
}) {
  const paper = useSettingsStore((s) => s.paper);
  const [share, setShare] = useState(before);
  const [copy, setCopy] = useState(known);
  /** With what it was made for. */
  const [seen, setSeen] = useState<{ look: Look; wanted: string } | null>(null);
  const [asText, setAsText] = useState(false);
  const [tries, setTries] = useState(0);
  const looking = useRun();
  const sending = useRun();
  const wanted = JSON.stringify({ characterId: base.id, share, language: language(), paper });
  const look = seen?.wanted === wanted ? seen.look : null;

  useEffect(() => {
    let current = true;
    void looking.run(t("Laying out the pages…"), async () => {
      await saveCondition();
      const look = await invoke<Look>("hub_look", JSON.parse(wanted));
      if (current) setSeen({ look, wanted });
    });
    return () => {
      current = false;
    };
  }, [wanted, tries]);

  const shared = copy?.shared ?? false;
  const send = (print: string) =>
    sending.run(t("Sending the character…"), async () => {
      try {
        const to = { hub: hub.id, id: copy?.id ?? null, shared };
        await invoke("hub_upload", { to, characterId: base.id, share, print });
      } catch (err) {
        // Perhaps the character, its copy or who reads that has changed, and what is shown is old.
        const { copies } = await invoke<Copies>("hub_copies", { characterId: base.id });
        setCopy(copies.find((c) => c.hub === hub.id && c.id === copy?.id) ?? null);
        setSeen(null);
        setTries((n) => n + 1);
        throw err;
      }
      onSent();
    });
  const busy = !!sending.doing;
  return (
    <div className="min-h-screen flex">
      <aside className="w-72 shrink-0 h-screen sticky top-0 overflow-y-auto p-4 space-y-4 border-r border-cyber-border bg-cyber-surface text-sm">
        <button className={button} disabled={busy} onClick={onBack}>← {t("Back")}</button>
        <h1 className="text-lg font-semibold text-cyber-heading break-words">{t("Send {name} to {hub}", { name: base.name, hub: hub.name })}</h1>
        <p>{t("The pages show what others will see. Nothing is sent before you click the button below.")}</p>
        <fieldset className="space-y-3" disabled={busy}>
          <legend className="mb-2">{t("Also send, if you like:")}</legend>
          {CHOICES.map(([id, label, what]) => (
            <label key={id} className="flex items-start gap-2">
              <input type="checkbox" className="mt-1" checked={share[id]} onChange={(e) => setShare({ ...share, [id]: e.target.checked })} />
              <span className="min-w-0">
                {t(label)}
                <span className="block text-xs text-cyber-text-dim">{t(what)}</span>
              </span>
            </label>
          ))}
        </fieldset>
        <p>{readers(shared, hub.me.game_master)} {t("Whoever runs the server can read it, too.")}</p>
        {look && (
          <p className="text-xs text-cyber-text-dim break-words">
            {t("In the hub's list it is: {name}, {edition}. {size} KB are sent.", { name: look.name, edition: look.edition, size: num(Math.ceil(look.bytes / 1024)) })}
          </p>
        )}
        <Status {...sending} />
        <button className={`${button} w-full border-cyber-green text-cyber-green`} disabled={busy || !look} onClick={() => look && send(look.print)}>
          {t("Send it as shown")}
        </button>
      </aside>
      <main className="flex-1 min-w-0 p-6 space-y-6 bg-cyber-bg" aria-busy={!!looking.doing}>
        {!look && <Status {...looking} />}
        {look && (
          <>
            <div className="flex flex-wrap items-center gap-3">
              <p className="text-xs font-mono text-cyber-text-dim">{pageCount(look.preview)}</p>
              <button className={button} onClick={() => setAsText(!asText)}>{asText ? t("Show the pages") : t("Show all that is sent as text")}</button>
            </div>
            {look.preview.problems.map((p) => <p key={p.english} className="text-sm text-cyber-yellow">{said(p)}</p>)}
            {asText ? (
              <textarea
                readOnly
                aria-label={t("All that is sent")}
                value={look.content}
                className="block w-full h-[75vh] font-mono text-xs p-3 bg-cyber-card border border-cyber-border rounded text-cyber-text"
              />
            ) : (
              <Pages preview={look.preview} />
            )}
          </>
        )}
      </main>
    </div>
  );
}
