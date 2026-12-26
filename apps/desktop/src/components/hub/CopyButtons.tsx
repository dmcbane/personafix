import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useHubStore, type StillThere } from "../../store/hubs";
import { button } from "../sr6/ui";
import { t } from "../../lang";
import { Ask, Dialog } from "./parts";
import { LeftList } from "./Pending";

/** What the player can do with an own character that is on a hub. */
export default function CopyButtons({ hub, copy, disabled, onChanged }: {
  hub: { id: string; name: string };
  copy: { id: string; name: string; shared: boolean };
  disabled?: boolean;
  onChanged: () => Promise<void>;
}) {
  const load = useHubStore((s) => s.load);
  const [asked, setAsked] = useState<"share" | "stop" | "delete" | null>(null);
  const [left, setLeft] = useState<StillThere[]>([]);
  const close = () => setAsked(null);
  const share = async (shared: boolean) => {
    try {
      await invoke("hub_share", { hub: hub.id, id: copy.id, shared });
    } finally {
      // The group may see it even if the answer was lost.
      await onChanged();
    }
  };
  const { name } = copy;
  return (
    <>
      {copy.shared ? (
        <button className={button} disabled={disabled} aria-label={t("Stop sharing {name}", { name })} onClick={() => setAsked("stop")}>{t("Stop sharing…")}</button>
      ) : (
        <button className={button} disabled={disabled} aria-label={t("Share {name} with the group", { name })} onClick={() => setAsked("share")}>{t("Share with the group…")}</button>
      )}
      <button className={button} disabled={disabled} aria-label={t("Delete {name} there", { name })} onClick={() => setAsked("delete")}>{t("Delete there…")}</button>
      {asked === "share" && (
        <Ask title={t("Share {name} with the group?", { name })} yes={t("Share")} doing={t("Sharing…")} onYes={() => share(true)} onClose={close}>
          <p>{t("Everybody on {hub} can then read all that you have sent of this character. You can stop that later, but they keep what they have seen.", { hub: hub.name })}</p>
        </Ask>
      )}
      {asked === "stop" && (
        <Ask title={t("Stop sharing {name}?", { name })} yes={t("Stop sharing")} doing={t("Stopping…")} onYes={() => share(false)} onClose={close}>
          <p>{t("The group can't read it any more. They keep what they have seen.")}</p>
        </Ask>
      )}
      {asked === "delete" && (
        <Ask
          title={t("Delete {name} on {hub}?", { name, hub: hub.name })}
          yes={t("Delete there")}
          doing={t("Deleting the copy…")}
          loses
          onYes={async () => {
            setLeft(await invoke<StillThere[]>("hub_delete", { hub: hub.id, id: copy.id, name }));
            await load();
            await onChanged();
          }}
          onClose={close}
        >
          <p>{t("Nobody can read it there any more. Your character in the app stays as it is.")}</p>
        </Ask>
      )}
      {left.length > 0 && (
        <Dialog title={t("The copy is still there")} onClose={() => setLeft([])}>
          <LeftList all={left} />
          <p>{t("The app remembers that it should go. Try again later under Online hubs.")}</p>
          <div className="flex justify-end">
            <button autoFocus className={button} onClick={() => setLeft([])}>{t("Close")}</button>
          </div>
        </Dialog>
      )}
    </>
  );
}
