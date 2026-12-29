import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { metatypeLabel, useCharacterStore } from "../../store/characterStore";
import type { Edition, HouseRules, MetatypeOption, Opponent } from "../../store/types";
import { fmtErr } from "../../utils";
import { said, t, type Said } from "../../lang";
import { Ask, Dialog } from "../hub/parts";
import { Check } from "../magic/parts";
import { button, field } from "../sr6/ui";
import { small } from "./parts";

/** Turns an opponent into a character of the campaign, who can come back and get better. */
export default function MakeCharacter({ campaign, edition, house, block, onMade, onOpen, onClose }: {
  campaign: string;
  edition: Edition;
  house: HouseRules;
  block: Opponent;
  onMade: (id: string) => void;
  onOpen: (id: string) => void;
  onClose: () => void;
}) {
  const list = useCharacterStore((s) => s.listCharacters);
  const [name, setName] = useState(block.name);
  const [options, setOptions] = useState<MetatypeOption[]>([]);
  const [at, setAt] = useState(0);
  const [hidden, setHidden] = useState(true);
  const [error, setError] = useState("");
  const [made, setMade] = useState<{ id: string; notes: Said[] } | null>(null);
  useEffect(() => {
    let current = true;
    invoke<MetatypeOption[]>("list_metatypes", { edition }).then(
      (all) => {
        if (!current) return;
        // Only some blocks say it, in their notes.
        const words = [block.name, block.category, ...block.lines.filter((l) => l.label === "Notes").flatMap((l) => l.texts)].join(" ").toLowerCase().split(/[^\p{L}]+/u);
        const plain = (word: string) => all.findIndex((o) => !o.limits.metavariant && o.limits.metatype.toLowerCase() === word);
        const said = words.map(plain).find((i) => i >= 0);
        setOptions(all);
        setAt(said ?? Math.max(0, plain("human")));
      },
      (err) => current && setError(fmtErr(err)),
    );
    return () => {
      current = false;
    };
  }, [edition, block]);

  const make = async () => {
    const done = await invoke<{ id: string; notes: Said[] }>("make_character_of_opponent", {
      campaignId: campaign, house, opponent: block, name: name.trim(), limits: options[at].limits, gmOnly: hidden,
    });
    setMade(done);
    onMade(done.id);
    await list(campaign);
  };

  if (made) {
    return (
      <Dialog title={t("{name} is a character of this campaign now", { name: name.trim() })} onClose={onClose}>
        <p>{t("The whole stat block is in the character's notes.")}</p>
        {made.notes.length > 0 && (
          <>
            <p>{t("Have a look at this:")}</p>
            <ul className="list-disc pl-5 space-y-1 text-cyber-yellow max-h-64 overflow-y-auto">
              {made.notes.map((note, i) => <li key={i} className="break-words">{said(note)}</li>)}
            </ul>
          </>
        )}
        <div className="flex flex-wrap justify-end gap-2">
          <button className={button} onClick={() => onOpen(made.id)}>{t("Open the character")}</button>
          <button autoFocus className={button} onClick={onClose}>{t("Close")}</button>
        </div>
      </Dialog>
    );
  }
  return (
    <Ask title={t("Make a character of {name}?", { name: block.name })} yes={t("Make the character")} doing={t("Making the character…")} ready={name.trim() !== "" && options.length > 0} stays onYes={make} onClose={onClose}>
      <p>{t("For somebody who comes back. The character has the attributes, skills and belongings of the stat block, and can get karma, nuyen and damage of its own. The opponent stays as it is.")}</p>
      {error && <p role="alert" className="text-cyber-red break-words">{error}</p>}
      <label className={`${small} flex flex-col gap-1`}>
        {t("Name of the character")}
        <input value={name} onChange={(e) => setName(e.target.value)} className={`${field} w-full`} />
      </label>
      <label className={`${small} flex flex-col gap-1`}>
        {t("Metatype")}
        <select aria-label={t("Metatype")} value={at} onChange={(e) => setAt(Number(e.target.value))} className={`${field} w-full`}>
          {options.map((o, i) => <option key={i} value={i}>{metatypeLabel(o.limits.metatype, o.limits.metavariant)}</option>)}
        </select>
      </label>
      <p className={small}>{t("Stat blocks often don't say the metatype. Their numbers count as they are, whatever you choose.")}</p>
      <Check checked={hidden} onChange={setHidden}>{t("Game master only")}</Check>
    </Ask>
  );
}
