import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { metatypeLabel, useCharacterStore, type CharacterSummary } from "../store/characterStore";
import type { ComputedCharacter, OwnedItem } from "../store/types";
import { BOOK_RULES } from "../store/houseRules";
import { fmtErr } from "../utils";
import { Block, Button, Line, Problem } from "./magic/parts";
import { SPIRIT, SPRITE } from "./magic/owner";
import { startCritter } from "./NewCritter";
import { name, t } from "../lang";

const boundName = (i: OwnedItem) => name([i.kind, "critters/metatypes"], i.name);

/** The critters that belong to a character, and whom a critter belongs to. */
export default function Companions({ saved }: { saved: ComputedCharacter }) {
  const loadCharacter = useCharacterStore((s) => s.loadCharacter);
  const [all, setAll] = useState<CharacterSummary[] | null>(null);
  const [error, setError] = useState("");
  const { base } = saved;
  useEffect(() => {
    invoke<CharacterSummary[]>("list_characters", { campaignId: base.campaign_id }).then(setAll).catch((err) => setError(fmtErr(err)));
  }, [base.campaign_id, base.id]);

  const owner = base.racial_limits?.critter?.owner;
  const master = all?.find((c) => c.id === owner?.character_id);
  const mine = all?.filter((c) => c.owner?.character_id === base.id) ?? [];
  // SR6 sprites are shown with their owner only.
  const kinds = base.edition === "SR6" ? [SPIRIT] : [SPIRIT, SPRITE];
  const bound = base.items.filter((i) => kinds.includes(i.kind) && !mine.some((c) => c.owner?.item_id === i.id));
  if (!error && !owner && mine.length === 0 && bound.length === 0) return null;

  const run = (action: Promise<void>) => { setError(""); action.catch((err) => setError(fmtErr(err))); };
  const open = (id: string) => <Button onClick={() => run(loadCharacter(id))}>{t("Open")}</Button>;
  return (
    <Block title={t("Companions")}>
      <Problem text={error} />
      {owner && all && (master
        ? <Line name={t("Belongs to {name}", { name: master.name })}>{open(master.id)}</Line>
        : <Line name={t("Its owner isn't in this campaign")} />)}
      {mine.map((c) => <Line key={c.id} name={c.name} details={metatypeLabel(c.metatype)}>{open(c.id)}</Line>)}
      {all && bound.map((i) => (
        <Line key={i.id} name={boundName(i)} details={i.rating <= 0 ? "" : i.kind === SPRITE ? t("level {n}", { n: i.rating }) : t("Force {n}", { n: i.rating })}>
          <Button
            label={t("Sheet for {name}", { name: boundName(i) })}
            onClick={() => run(startCritter(base.edition, { name: i.name, force: i.rating, owner: { character_id: base.id, item_id: i.id } }, base.build?.house ?? BOOK_RULES))}
          >
            {t("Make its sheet")}
          </Button>
        </Line>
      ))}
    </Block>
  );
}
