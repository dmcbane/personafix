import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useHubStore, type StillThere } from "../../store/hubs";
import { button } from "../sr6/ui";
import { said, t } from "../../lang";
import { Ask, box, line, Status, useRun } from "./parts";

/** Copies that should be gone from their hubs and may still be there. `all`: of the last try. */
export function LeftList({ all, onGiveUp }: { all: StillThere[]; onGiveUp?: (one: StillThere) => void }) {
  return (
    <ul className="space-y-2">
      {all.map((one) => (
        <li key={one.hub + one.id} className={line}>
          <div className="flex flex-wrap items-center gap-2">
            <span className="flex-1 basis-40 min-w-0 break-words">{t("{name} on {hub}", { name: one.name, hub: one.hub_name })}</span>
            {onGiveUp && <button className={button} onClick={() => onGiveUp(one)}>{t("Give up…")}</button>}
          </div>
          {one.why && <p className="text-xs text-cyber-yellow break-words">{said(one.why)}</p>}
        </li>
      ))}
    </ul>
  );
}

/** The list of them, for all hubs. `tries`: changes when something else may have changed it. */
export default function Pending({ tries }: { tries: number }) {
  const load = useHubStore((s) => s.load);
  const [all, setAll] = useState<StillThere[]>([]);
  const [leaving, setLeaving] = useState<StillThere | null>(null);
  const { doing, trouble, run } = useRun();
  const read = async () => setAll(await invoke<StillThere[]>("hub_pending"));
  useEffect(() => {
    void run("", read);
  }, [run, tries]);

  if (all.length === 0) return <Status doing={doing} trouble={trouble} />;
  return (
    <section className={box}>
      <h2 className="text-sm font-mono text-cyber-yellow">// {t("Still to be deleted")}</h2>
      <p className="text-sm">{t("These copies should be gone, but their hubs haven't said so. They may still be there, and others may be able to read them.")}</p>
      <LeftList all={all} onGiveUp={setLeaving} />
      <Status doing={doing} trouble={trouble} />
      <button
        className={button}
        disabled={!!doing}
        onClick={() =>
          run(t("Deleting the copies…"), async () => {
            setAll(await invoke<StillThere[]>("hub_retry"));
            await load();
          })
        }
      >
        {t("Try again")}
      </button>
      {leaving && (
        <Ask
          title={t("Give up on {name}?", { name: leaving.name })}
          yes={t("Leave the copy there")}
          doing={t("Giving up…")}
          loses
          onYes={async () => {
            await invoke("hub_give_up", { hub: leaving.hub, id: leaving.id });
            await read();
            await load();
          }}
          onClose={() => setLeaving(null)}
        >
          <p>{t("If the copy is still on {hub}, it stays there. While you are a member, you can still delete it from the list of its characters.", { hub: leaving.hub_name })}</p>
        </Ask>
      )}
    </section>
  );
}
