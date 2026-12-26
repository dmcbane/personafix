import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useHubStore, type Sent, type StillThere } from "../../store/hubs";
import { saveCondition } from "../../store/characterStore";
import type { CharacterSummary } from "../../store/types";
import { button } from "../sr6/ui";
import { said, t, type Said } from "../../lang";
import { Ask, Dialog, Status, useRun } from "./parts";
import { LeftList } from "./Pending";

/** Asks, deletes a character from the campaign, and then its copies on hubs. */
export default function DeleteCharacter({ character, companions, onGone, onClose }: {
  character: CharacterSummary;
  /** The names of those that belong to it. */
  companions: string[];
  /** It isn't in the campaign any more. */
  onGone: () => Promise<void>;
  onClose: () => void;
}) {
  const load = useHubStore((s) => s.load);
  const [copies, setCopies] = useState<{ own: Sent[]; elsewhere: Sent[] } | null>(null);
  const [also, setAlso] = useState<Sent[]>([]);
  /** Once it is deleted. `left`: its copies that may still be there. */
  const [gone, setGone] = useState<{ note: Said | null; left: StillThere[] } | null>(null);
  const finding = useRun();
  const hubs = useRun();
  const { id: characterId, name } = character;
  useEffect(() => {
    void finding.run("", async () => setCopies(await invoke("hub_to_go", { characterId })));
  }, [characterId]);

  const deleteCopies = (copies: StillThere[]) =>
    hubs.run(t("Deleting the copies on hubs…"), async () => {
      const only = copies.map(({ hub, id }) => ({ hub, id }));
      const left = await invoke<StillThere[]>("hub_retry", { only });
      setGone((g) => g && { ...g, left });
      await load();
    });

  if (gone) {
    const { note, left } = gone;
    return (
      <Dialog title={t("{name} is deleted", { name })} onClose={onClose}>
        {note && <p className="text-cyber-yellow break-words">{said(note)}</p>}
        <Status {...hubs} />
        {!hubs.doing && !note && left.length === 0 && <p>{t("The copies on hubs are gone, too.")}</p>}
        {!hubs.doing && left.length > 0 && (
          <>
            <p>{t("These copies couldn't be deleted. They may still be there, and others may be able to read them:")}</p>
            <LeftList all={left} />
            <p>{t("The app remembers them. You can try again now, or later under Online hubs.")}</p>
          </>
        )}
        <div className="flex flex-wrap justify-end gap-2">
          {left.length > 0 && <button className={button} disabled={!!hubs.doing} onClick={() => deleteCopies(left)}>{t("Try again")}</button>}
          <button autoFocus className={button} onClick={onClose}>{t("Close")}</button>
        </div>
      </Dialog>
    );
  }
  return (
    <Ask
      title={t("Delete {name}?", { name })}
      yes={t("Delete for good")}
      doing={t("Deleting the character…")}
      loses
      ready={copies !== null}
      stays
      onYes={async () => {
        await saveCondition();
        const chosen = also.map(({ hub, id }) => ({ hub, id }));
        const done = await invoke<{ note: Said | null; copies: StillThere[] }>("delete_character", { characterId, also: chosen });
        if (done.copies.length > 0) void deleteCopies(done.copies);
        if (done.copies.length > 0 || done.note) setGone({ note: done.note, left: done.copies });
        else onClose();
        await onGone();
      }}
      onClose={onClose}
    >
      <p>{t("Everything about this character goes from the campaign: values, gear, history, notes and pictures. There is no way back.")}</p>
      {companions.length > 0 && <p className="break-words">{t("What belongs to it stays, but without an owner: {names}", { names: companions.join(", ") })}</p>}
      <Status {...finding} />
      {copies && copies.own.length > 0 && (
        <div>
          <p>{t("Its copies on these hubs are deleted, too:")}</p>
          <ul className="list-disc ml-5">
            {copies.own.map((c) => <li key={c.hub + c.id} className="break-words">{c.hub_name}</li>)}
          </ul>
        </div>
      )}
      {copies && copies.elsewhere.length > 0 && (
        <fieldset className="space-y-2">
          <legend className="mb-2">{t("These copies were sent from another campaign file. They only go if you choose them:")}</legend>
          {copies.elsewhere.map((c) => (
            <label key={c.hub + c.id} className="flex items-start gap-2">
              <input type="checkbox" className="mt-1" checked={also.includes(c)} onChange={(e) => setAlso(e.target.checked ? [...also, c] : also.filter((x) => x !== c))} />
              <span className="min-w-0">
                {t("{name} on {hub}", { name: c.name, hub: c.hub_name })}
                <span className="block text-xs font-mono text-cyber-text-dim break-all">{c.file}</span>
              </span>
            </label>
          ))}
        </fieldset>
      )}
    </Ask>
  );
}
