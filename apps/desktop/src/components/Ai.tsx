import { useState } from "react";
import { useCharacterStore } from "../store/characterStore";
import type { CharacterDraft, ComputedCharacter, LedgerEvent, OwnedItem, Quality } from "../store/types";
import KarmaStepper from "./KarmaStepper";
import { Block, Button, FIELD, Finder, Line, Problem, Remove, Value, useAnswer } from "./magic/parts";
import { STARTING_DEPTH } from "../store/rulesTables";
import { anything, name as named, said, t, type Said } from "../lang";

const PROGRAM = "programs/programs";

interface ProgramOffer {
  name: string;
  category: string;
  karma: number;
  blocked: Said[];
}

/** Depth, which A.I.s have instead of a body. */
export function DepthRow({ draft }: { draft: CharacterDraft }) {
  const setDepth = useCharacterStore((s) => s.setDepth);
  const changeKarma = useCharacterStore((s) => s.changeAttributeKarma);
  const validate = useCharacterStore((s) => s.validate);
  const { depth } = draft.attributes;
  const limits = draft.racial_limits?.depth;
  if (depth === null || !limits) return null;
  const least = draft.priority_selection ? STARTING_DEPTH[draft.priority_selection.magic_or_resonance] : limits[0];
  const set = (to: number) => { setDepth(to); validate(); };
  const step = "w-7 h-7 rounded bg-cyber-surface border border-cyber-border hover:border-cyber-green-dim disabled:opacity-30 text-sm text-cyber-text transition-colors";
  return (
    <div className="mt-4 flex items-center gap-3 bg-cyber-card border border-cyber-border rounded px-3 py-2">
      <span className="text-cyber-purple font-mono w-10 text-sm font-semibold">{t("DEP")}</span>
      <button aria-label={t("Less Depth")} onClick={() => set(depth - 1)} disabled={depth <= least} className={step}>-</button>
      <span className="font-mono text-lg w-6 text-center text-cyber-heading">{depth}</span>
      <button aria-label={t("More Depth")} onClick={() => set(depth + 1)} disabled={depth >= limits[1]} className={step}>+</button>
      <span className="text-cyber-text-dim text-xs font-mono">{least}-{limits[1]} · {t("the most Edge it can have")}</span>
      {draft.priority_selection && (
        <KarmaStepper name={t("DEP")} value={draft.purchases.attribute_karma?.depth ?? 0} canRaise={depth < limits[1]} onChange={(change) => changeKarma("depth", change)} />
      )}
    </div>
  );
}

/** Programs that qualities of an A.I. come with. */
export const inherent = (qualities: Quality[]) =>
  qualities.flatMap((q) => (q.data?.bonus && typeof q.data.bonus === "object" && "selectinherentaiprogram" in q.data.bonus && q.choice ? [q.choice] : []));

/** Programs an A.I. learns with karma. Those that run on a device are gear. */
export function AiPrograms({ character, known, karma, busy, add, remove }: {
  character: CharacterDraft;
  /** From qualities. */
  known: string[];
  /** Karma to spend; null for a draft. */
  karma: number | null;
  busy: boolean;
  add: (item: OwnedItem, karma: number) => void;
  remove: (item: OwnedItem) => void;
}) {
  const [name, setName] = useState("");
  const list = useAnswer<ProgramOffer[]>("list_ai_programs", { draft: character });
  const offer = useAnswer<{ item: OwnedItem }>(
    "offer_item",
    name ? { draft: character, order: { kind: PROGRAM, name, rating: 1 }, holder: null } : null,
  );
  const program = list.answer?.find((p) => p.name === name);
  const mine = character.items.filter((i) => i.kind === PROGRAM);
  const item = offer.answer?.item;
  const why = program?.blocked.map(said).join("; ") ?? "";
  return (
    <Block title={t("A.I. Programs")}>
      <Finder
        kinds={PROGRAM}
        what={t("programs")}
        options={(list.answer ?? []).map((p) => ({ name: p.name, shown: named(PROGRAM, p.name), details: `${named("programs/categories", p.category)}, ${t("{n} karma", { n: p.karma })}${p.blocked.length > 0 ? `; ${p.blocked.map(said).join("; ")}` : ""}` }))}
        value={name}
        onChange={setName}
      >
        <Button label={t("Learn program")} onClick={() => { if (item && program) { add(item, program.karma); setName(""); } }} disabled={busy || !item || !program || !!why || (karma !== null && program.karma > karma)}>
          {t("Learn")}{program ? ` (${t("{n} karma", { n: program.karma })})` : ""}
        </Button>
      </Finder>
      <Problem text={list.error || offer.error || why} />
      {known.map((p) => <Line key={p} about={{ kinds: PROGRAM, name: p }} name={named(PROGRAM, p)} details={t("from a quality")} />)}
      {mine.map((i) => (
        <Line key={i.id} about={{ kinds: i.kind, id: i.catalog_id, name: i.name }} name={named(PROGRAM, i.name)} details={named("programs/categories", String(i.data.category ?? ""))}>
          <Remove name={named(PROGRAM, i.name)} disabled={busy} onClick={() => remove(i)} />
        </Line>
      ))}
    </Block>
  );
}

/** Where a character that is a program lives, and what it is worth there. */
export function HomeNode({ saved, busy, apply }: { saved: ComputedCharacter; busy: boolean; apply: (events: LedgerEvent[]) => void }) {
  const { ai } = saved;
  if (!ai) return null;
  const choose = (id: string) =>
    apply(
      ai.homes
        .filter((h) => h.chosen || h.item_id === id)
        .map((h) => ({ ItemChanged: { item_id: h.item_id, item_name: h.name, change: { home: h.item_id === id }, nuyen: 0, karma: 0 } })),
    );
  return (
    <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-xs font-mono text-cyber-text-dim">
      <label className="flex items-center gap-2">
        {t("Home node")}
        <select aria-label={t("Home node")} value={ai.homes.find((h) => h.chosen)?.item_id ?? ""} disabled={busy} onChange={(e) => choose(e.target.value)} className={FIELD}>
          <option value="">{t("None")}</option>
          {ai.homes.map((h) => <option key={h.item_id} value={h.item_id}>{anything(h.name)}</option>)}
        </select>
      </label>
      {ai.attributes.map((a) => <span key={a.name}>{t(a.name)} <Value>{a.value}</Value></span>)}
    </div>
  );
}
