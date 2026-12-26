import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useCharacterStore, type CharacterSummary } from "../store/characterStore";
import type { ComputedCharacter, OwnedItem } from "../store/types";
import { fmtErr } from "../utils";
import { Block, Button, FIELD, Problem, Text } from "./magic/parts";
import { t } from "../lang";

const inside = (items: OwnedItem[], name: string): boolean => items.some((i) => i.name === name);

/** What a character can turn into: a cyberzombie, or a spirit in someone else's body. */
export default function Changed({ saved }: { saved: ComputedCharacter }) {
  const loadCharacter = useCharacterStore((s) => s.loadCharacter);
  const [others, setOthers] = useState<CharacterSummary[]>([]);
  const [vessel, setVessel] = useState("");
  const [error, setError] = useState("");
  const { base } = saved;
  const possesses = base.edition !== "SR6" && base.items.some((i) => i.kind === "critterpowers/powers" && ["Possession", "Inhabitation"].includes(i.name));
  const dying = base.edition === "SR4" && saved.computed_attributes.essence < 0
    && inside(base.items, "Invoked Memory Stimulator") && base.racial_limits?.category !== "Cyberzombie";

  useEffect(() => {
    if (!possesses) return;
    invoke<CharacterSummary[]>("list_characters", { campaignId: base.campaign_id })
      .then((all) => setOthers(all.filter((c) => c.id !== base.id)))
      .catch((err) => setError(fmtErr(err)));
  }, [possesses, base.campaign_id, base.id]);

  if (!possesses && !dying) return null;
  const run = async (action: () => Promise<string>) => {
    setError("");
    try {
      await loadCharacter(await action());
    } catch (err) {
      setError(fmtErr(err));
    }
  };
  return (
    <Block title={t("Changes")}>
      <Problem text={error} />
      {dying && (
        <div className="flex flex-wrap items-center gap-3 mb-2">
          <Button onClick={() => run(async () => { await invoke("make_cyberzombie", { characterId: base.id }); return base.id; })}>
            {t("Become a cyberzombie")}
          </Button>
          <Text>{t("Magic becomes 1, Resonance is gone, and attributes can be raised further.")}</Text>
        </div>
      )}
      {possesses && others.length > 0 && (
        <div className="flex flex-wrap items-center gap-3">
          <select aria-label={t("Body to possess")} value={vessel} onChange={(e) => setVessel(e.target.value)} className={FIELD}>
            <option value="">{t("Whose body?")}</option>
            {others.map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}
          </select>
          <Button disabled={!vessel} onClick={() => run(() => invoke<string>("possess", { spiritId: base.id, vesselId: vessel }))}>
            {t("Possess")}
          </Button>
          <Text>
            {t("Makes a new character of both, with the belongings of the vessel.")}
            {base.edition === "SR5" && ` ${t("Its physical attributes stay those of the spirit.")}`}
          </Text>
        </div>
      )}
    </Block>
  );
}
