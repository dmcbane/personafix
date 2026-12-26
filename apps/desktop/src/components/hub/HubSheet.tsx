import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Hub, Listed } from "../../store/hubs";
import { useSettingsStore } from "../../store/settingsStore";
import Pages, { pageCount, type Preview } from "../sheets/Pages";
import { button } from "../sr6/ui";
import { language, said, t } from "../../lang";
import { day, Status, useRun } from "./parts";

/** A character of a hub, as pages to read. */
export default function HubSheet({ hub, one, onBack }: { hub: Hub; one: Listed; onBack: () => void }) {
  const paper = useSettingsStore((s) => s.paper);
  const [opened, setOpened] = useState<{ about: Listed; preview: Preview } | null>(null);
  const { doing, trouble, run } = useRun();
  const [tries, setTries] = useState(0);
  // It can take a while. Closing the page ends it, and what it says then is for nobody.
  useEffect(() => {
    const view = crypto.randomUUID();
    let open = true;
    void run(t("Fetching the character…"), async () => {
      try {
        const opened = await invoke<{ about: Listed; preview: Preview }>("hub_open", { hub: hub.id, id: one.id, language: language(), paper, view });
        if (open) setOpened(opened);
      } catch (err) {
        if (open) throw err;
      }
    });
    return () => {
      open = false;
      void invoke("hub_close", { view });
    };
  }, [run, hub.id, one.id, paper, tries]);

  const about = opened?.about ?? one;
  return (
    <div className="min-h-screen p-6 space-y-4">
      <div className="max-w-4xl mx-auto flex items-start justify-between gap-4">
        <div className="min-w-0">
          <h1 className="text-2xl font-bold text-cyber-heading break-words">{about.name}</h1>
          <p className="text-sm text-cyber-text-dim break-words">
            {about.mine
              ? t("Sent by you to {hub} on {date}. You can only read it here.", { hub: hub.name, date: day(about.updated) })
              : t("Sent by {name} to {hub} on {date}. You can only read it here.", { name: about.owner_name, hub: hub.name, date: day(about.updated) })}
          </p>
        </div>
        <button className={`${button} shrink-0`} onClick={onBack}>← {t("Back")}</button>
      </div>
      <div className="max-w-4xl mx-auto space-y-2">
        <Status doing={doing} trouble={trouble} />
        {trouble && <button className={button} onClick={() => setTries((n) => n + 1)}>{t("Try again")}</button>}
        {opened && <p className="text-xs font-mono text-cyber-text-dim">{pageCount(opened.preview)}</p>}
        {opened?.preview.problems.map((p) => <p key={p.english} className="text-sm text-cyber-yellow">{said(p)}</p>)}
      </div>
      <Pages preview={opened?.preview ?? null} />
    </div>
  );
}
