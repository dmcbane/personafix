import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useCharacterStore, type CharacterSummary } from "../store/characterStore";
import type { ComputedCharacter } from "../store/types";
import { BOOK_RULES } from "../store/houseRules";
import { fmtErr } from "../utils";
import { Block, Button, Line, Problem } from "./magic/parts";
import { SPIRIT, SPRITE } from "./magic/owner";
import { startCritter } from "./NewCritter";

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
  const open = (id: string) => <Button onClick={() => run(loadCharacter(id))}>Open</Button>;
  return (
    <Block title="Companions">
      <Problem text={error} />
      {owner && all && (master
        ? <Line name={`Belongs to ${master.name}`}>{open(master.id)}</Line>
        : <Line name="Its owner isn't in this campaign" />)}
      {mine.map((c) => <Line key={c.id} name={c.name} details={c.metatype}>{open(c.id)}</Line>)}
      {all && bound.map((i) => (
        <Line key={i.id} name={i.name} details={i.rating > 0 ? `${i.kind === SPRITE ? "level" : "Force"} ${i.rating}` : ""}>
          <Button
            label={`Sheet for ${i.name}`}
            onClick={() => run(startCritter(base.edition, { name: i.name, force: i.rating, owner: { character_id: base.id, item_id: i.id } }, base.build?.house ?? BOOK_RULES))}
          >
            Make its sheet
          </Button>
        </Line>
      ))}
    </Block>
  );
}
