import { useState } from "react";
import type { ComputedCharacter, LedgerEvent } from "../../store/types";
import { BOOK_RULES, plain } from "../../store/houseRules";
import { button } from "../sr6/ui";
import DataNotes from "./DataNotes";
import HouseRulesEditor from "./HouseRulesEditor";
import ChangedRules from "./ChangedRules";
import OtherBooks from "./OtherBooks";
import { t } from "../../lang";

/** The rules a saved character is played by. */
export default function HouseRulesSection({ saved, applying, apply }: {
  saved: ComputedCharacter;
  applying: boolean;
  apply: (...events: LedgerEvent[]) => Promise<void>;
}) {
  const [editing, setEditing] = useState(false);
  const house = saved.base.build?.house ?? BOOK_RULES;
  return (
    <div className="bg-cyber-card border border-cyber-border rounded-lg p-4 mb-4">
      <div className="flex items-center gap-3">
        <h2 className="text-lg font-semibold text-cyber-heading font-mono">// {t("House rules")}</h2>
        <span className="flex-1 text-sm text-cyber-text-dim">
          {plain(house) ? t("The rulebook's own rules") : house.name || t("Rules without a name")}
        </span>
        <button className={button} disabled={applying} onClick={() => setEditing(true)}>{t("Change rules…")}</button>
      </div>
      <ChangedRules edition={saved.base.edition} rules={{ ...saved.base.build?.rules, ...house.rules }} />
      <DataNotes edition={saved.base.edition} house={house} />
      <OtherBooks books={saved.other_books ?? []} />
      {editing && (
        <HouseRulesEditor
          edition={saved.base.edition}
          start={house}
          save={async (next) => {
            await apply({ HouseRulesChanged: { house: next } });
            setEditing(false);
          }}
          saveLabel={t("Change from now on")}
          note={t("Only this character changes. What it has and what it paid stay as they are.")}
          onClose={() => setEditing(false)}
        />
      )}
    </div>
  );
}
