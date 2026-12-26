import { useState } from "react";
import type { Edition } from "../../store/types";
import { EDITIONS } from "../../store/editor";
import { box, button } from "../sr6/ui";
import Browser from "./Browser";
import EntryForm, { type Place, type Task } from "./EntryForm";
import Folders from "./Folders";
import { t } from "../../lang";

/** Everything there is in the game data and in the player's own. */
export default function DataEditor({ edition: first, onBack }: { edition: Edition; onBack: () => void }) {
  const [edition, setEdition] = useState(first);
  const [tab, setTab] = useState<"look" | "folders">("look");
  const [task, setTask] = useState<Task | null>(null);
  const [saved, setSaved] = useState<Place | null>(null);
  const close = (done?: Place) => {
    setTask(null);
    if (done) setSaved(done);
  };
  return (
    <div className="h-screen flex flex-col p-4 gap-3">
      <header className="flex items-center gap-3">
        <button className={button} onClick={onBack}>{t("Back")}</button>
        <h1 className="text-xl font-semibold text-cyber-heading">// {t("Game data")}</h1>
        <nav className="flex-1 flex gap-2">
          <button disabled={!!task} className={box(tab === "look")} onClick={() => setTab("look")}>{t("Look up")}</button>
          <button disabled={!!task} className={box(tab === "folders")} onClick={() => setTab("folders")}>{t("My folders")}</button>
        </nav>
        {EDITIONS.map((e) => (
          <button key={e} disabled={!!task} className={box(e === edition)} aria-pressed={e === edition} onClick={() => setEdition(e)}>
            {e}
          </button>
        ))}
      </header>
      {task && <EntryForm edition={edition} task={task} onClose={close} />}
      <div className={task ? "hidden" : "contents"}>
        {tab === "look" ? (
          <Browser key={edition} edition={edition} saved={saved} onTask={setTask} />
        ) : (
          <Folders key={edition} edition={edition} saved={saved} onEdition={setEdition} onTask={setTask} />
        )}
      </div>
    </div>
  );
}
