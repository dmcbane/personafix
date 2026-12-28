import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { thrown } from "../../dice";
import { done, goOn, NEW_FIGHTER, order, roll, start, takeBack, typed, wounds, type Now } from "../../fight";
import { saveCondition } from "../../store/characterStore";
import type { Hub, Listed } from "../../store/hubs";
import { useHubStore } from "../../store/hubs";
import { conditionWith, initiativeAt, monitors, placeAt, slowedBy } from "../../store/initiative";
import { saver } from "../../store/saver";
import type { CharacterSummary, ComputedCharacter, Condition, Edition, Fight, Fighter } from "../../store/types";
import { fmtErr } from "../../utils";
import HubSheet from "../hub/HubSheet";
import { button, Title } from "../sr6/ui";
import { t } from "../../lang";
import FromHub from "./FromHub";
import Member from "./Group";
import NewOpponent from "./NewOpponent";
import { card, small } from "./parts";
import Row from "./Row";

const NONE: Fight = { round: 0, pass: 1, fighters: [] };

/** Someone made up, or typed from a copy. Before SR6, wounds count for the Initiative. */
const ownNumbers = (edition: Edition, f: Fighter): Now =>
  ({ ...f, initiative: Math.max(0, f.initiative - (edition === "SR6" ? 0 : wounds(f))) });

function sheetNumbers(saved: ComputedCharacter, fighter: Fighter): Now {
  const place = placeAt(saved, saved.base.edition === "SR6" ? saved.condition.sr6_matrix.mode : fighter.place);
  const { edge, reaction, intuition } = saved.computed_attributes;
  const boxes = monitors(saved);
  const { physical, stun } = saved.condition;
  return {
    initiative: initiativeAt(saved, place) + slowedBy(saved), dice: place.dice, edge, reaction, intuition,
    physical, stun, physical_boxes: boxes.physical, stun_boxes: boxes.stun,
  };
}

/** The game master's screen: the group side by side, and a fight. */
export default function FightView({ campaign, people, onOpen, onBack }: {
  campaign: { id: string; name: string; edition: Edition };
  people: CharacterSummary[];
  onOpen: (id: string) => void;
  onBack: () => void;
}) {
  const { edition } = campaign;
  const [group, setGroup] = useState<Record<string, ComputedCharacter>>({});
  const [fight, setFight] = useState<Fight | null>(null);
  const [before, setBefore] = useState<Fight | null>(null);
  const [problems, setProblems] = useState<string[]>([]);
  const [unsaved, setUnsaved] = useState("");
  const [adding, setAdding] = useState<"" | "opponent" | "hub">("");
  const [leaving, setLeaving] = useState<(() => void) | null>(null);
  const [ending, setEnding] = useState(false);
  const [reading, setReading] = useState<{ hub: Hub; one: Listed } | null>(null);
  const hubs = useHubStore((s) => s.hubs);
  const loadHubs = useHubStore((s) => s.load);

  const saves = useMemo(() => saver(600, (err) => setUnsaved(err === null ? "" : t("The last change couldn't be saved: {error}", { error: fmtErr(err) }))), []);
  useEffect(() => {
    const leave = () => void saves.now();
    window.addEventListener("pagehide", leave);
    return () => {
      window.removeEventListener("pagehide", leave);
      leave();
    };
  }, [saves]);

  // Opened once: what happens here is the only thing that changes them.
  const wanted = useRef(people);
  useEffect(() => {
    let open = true;
    const read = async () => {
      await saveCondition();
      const kept = await invoke<Fight | null>("get_fight", { campaignId: campaign.id }).catch((err) => {
        // Nothing is written over it until the game master begins another one.
        if (open) setProblems((all) => [...all, fmtErr(err)]);
        return null;
      });
      if (open) setFight(kept ?? NONE);
      for (const { id, name } of wanted.current) {
        try {
          const saved = await invoke<ComputedCharacter>("get_character", { id });
          if (!open) return;
          setGroup((all) => ({ ...all, [id]: saved }));
        } catch (err) {
          if (open) setProblems((all) => [...all, `${name}: ${fmtErr(err)}`]);
        }
      }
    };
    void read();
    return () => {
      open = false;
    };
  }, [campaign.id]);

  const update = useCallback((next: Fight) => {
    setFight(next);
    saves.later("fight", () => invoke("save_fight", { campaignId: campaign.id, fight: next.fighters.length > 0 ? next : null }));
  }, [saves, campaign.id]);
  const damage = (id: string, condition: Condition) => {
    setGroup((all) => ({ ...all, [id]: { ...all[id], condition } }));
    saves.later(id, () => invoke("record_condition", { characterId: id, condition }));
  };
  /** Stays if something can't be saved, until the game master says that it may be lost. */
  const leave = async (then: () => void) => {
    if (await saves.now()) then();
    else setLeaving(() => then);
  };

  if (reading) return <HubSheet hub={reading.hub} one={reading.one} onBack={() => setReading(null)} />;
  if (!fight) return <p className="p-8 text-sm text-cyber-text-dim">{t("Loading…")}</p>;

  const gone: Now = { ...NEW_FIGHTER, physical_boxes: 0 };
  const nowOf = (f: Fighter): Now => {
    if (f.character === null) return ownNumbers(edition, f);
    const saved = group[f.character];
    return saved ? sheetNumbers(saved, f) : gone;
  };
  const placed = order(edition, fight, nowOf);
  const next = fight.round > 0 ? placed.find((o) => !o.fighter.acted)?.fighter.id : undefined;
  const others = fight.fighters.filter((f) => !placed.some((o) => o.fighter.id === f.id));
  const toRoll = fight.fighters.filter((f) => f.rolled === null && !f.out && !(f.character && !group[f.character]));
  const change = (id: string, part: Partial<Fighter>) =>
    update({ ...fight, fighters: fight.fighters.map((f) => (f.id === id ? { ...f, ...part } : f)) });
  const add = (fighters: Fighter[]) => {
    update({ ...fight, fighters: [...fight.fighters, ...fighters] });
    setAdding("");
  };
  const absent = people.filter((p) => group[p.id] && !fight.fighters.some((f) => f.character === p.id));
  const join = (some: CharacterSummary[]) =>
    add(some.map((p) => ({ ...NEW_FIGHTER, id: crypto.randomUUID(), name: p.name, against: false, character: p.id })));
  const read = async ({ hub, name }: Fighter) => {
    if (!hub) return;
    if (!hubs) await loadHubs();
    const from = useHubStore.getState().hubs?.find((h) => h.id === hub.hub);
    if (!from) return setProblems((all) => [...all, t("You don't belong to the hub of {name} any more.", { name })]);
    setReading({ hub: from, one: { id: hub.id, name, owner_name: "", mine: false, edition, shared: false, updated: 0 } });
  };
  const row = (fighter: Fighter, tied = false) => (
    <Row
      key={fighter.id}
      edition={edition}
      fighter={fighter}
      now={nowOf(fighter)}
      saved={fighter.character ? group[fighter.character] : undefined}
      pass={fight.pass}
      next={fighter.id === next}
      tied={tied}
      onChange={(part) => change(fighter.id, part)}
      onDamage={(part) => {
        const saved = fighter.character ? group[fighter.character] : undefined;
        if (saved) damage(saved.base.id, conditionWith(saved, part));
        else change(fighter.id, part);
      }}
      onScore={(score) => update(typed(edition, fight, fighter.id, score, nowOf))}
      onActed={() => { setBefore(fight); update(done(edition, fight, fighter.id, nowOf)); }}
      onRead={() => void read(fighter)}
      onRemove={() => update({ ...fight, fighters: fight.fighters.filter((f) => f.id !== fighter.id) })}
    />
  );
  const where = fight.round === 0 ? t("Not begun") : edition === "SR6" ? t("Combat round {n}", { n: fight.round }) : t("Combat Turn {n}, pass {pass}", { n: fight.round, pass: fight.pass });

  return (
    <div className="min-h-screen p-6 max-w-6xl mx-auto space-y-4">
      <div className="flex items-center justify-between gap-2">
        <div>
          <h1 className="text-2xl font-bold text-cyber-heading">{t("Game master")}</h1>
          <p className={small}>{campaign.name}</p>
        </div>
        <button className={button} onClick={() => void leave(onBack)}>← {t("Back")}</button>
      </div>
      {unsaved && (
        <div role="alert" className="flex flex-wrap items-center gap-2 text-sm text-cyber-red">
          <span className="break-words min-w-0">{unsaved}</span>
          <button className={button} onClick={() => void saves.now()}>{t("Try again")}</button>
          {leaving && <button className={button} onClick={leaving}>{t("Leave without saving it")}</button>}
        </div>
      )}
      {problems.map((p, i) => <p key={i} role="alert" className="text-sm text-cyber-red break-words">{p}</p>)}

      <div className="grid grid-cols-1 lg:grid-cols-2 gap-4 items-start">
        <section>
          <Title>{t("The group")}</Title>
          {people.length === 0 && <p className="text-sm text-cyber-text-dim">{t("This campaign has no characters.")}</p>}
          <div className="grid grid-cols-1 xl:grid-cols-2 gap-3">
            {people.map((p) => group[p.id] && (
              <Member key={p.id} saved={group[p.id]} onDamage={(condition) => damage(p.id, condition)} onOpen={() => void leave(() => onOpen(p.id))} />
            ))}
          </div>
        </section>

        <section className="space-y-3">
          <Title>{t("The fight")}</Title>
          <div className={`${card} space-y-3`}>
            <div className="flex flex-wrap items-center gap-2">
              <span className="font-mono text-sm text-cyber-green" data-round>{where}</span>
              <span className="flex-1" />
              {fight.fighters.length > 0 && (
                <button className={button} onClick={() => { setBefore(null); update(roll(edition, start(fight), nowOf, thrown)); }}>
                  {fight.round === 0 ? t("Begin, and roll for everybody") : t("Begin anew")}
                </button>
              )}
              {fight.round > 0 && toRoll.length > 0 && (
                <button className={button} onClick={() => update(roll(edition, fight, nowOf, thrown))}>{t("Roll for those without a score")}</button>
              )}
              {fight.round > 0 && !next && toRoll.length === 0 && fight.fighters.length > 0 && (
                <button className={button} onClick={() => { setBefore(fight); update(goOn(edition, fight, nowOf)); }}>{t("Go on")}</button>
              )}
              {before && <button className={button} onClick={() => { update(takeBack(before, fight)); setBefore(null); }}>{t("Take back the last turn")}</button>}
            </div>
            <div className="space-y-2">
              {placed.map((o) => row(o.fighter, o.tied))}
              {others.map((f) => row(f))}
            </div>
            {fight.fighters.length === 0 && <p className={small}>{t("Nobody is in it yet.")}</p>}
            <div className="flex flex-wrap gap-2">
              {absent.length > 1 && <button className={button} onClick={() => join(absent)}>{t("The whole group joins")}</button>}
              {absent.map((p) => <button key={p.id} className={button} onClick={() => join([p])}>{t("{name} joins", { name: p.name })}</button>)}
              <button className={button} onClick={() => setAdding(adding === "opponent" ? "" : "opponent")}>{t("New opponent…")}</button>
              <button className={button} onClick={() => setAdding(adding === "hub" ? "" : "hub")}>{t("From a hub…")}</button>
              {fight.fighters.length > 0 && !ending && <button className={button} onClick={() => setEnding(true)}>{t("End the fight…")}</button>}
            </div>
            {ending && (
              <div className="flex flex-wrap items-center gap-2 text-sm">
                <span>{t("Its opponents go. Damage of your campaign's characters stays.")}</span>
                <button className={button} onClick={() => { setEnding(false); setBefore(null); update(NONE); }}>{t("End it")}</button>
                <button className={button} onClick={() => setEnding(false)}>{t("Cancel")}</button>
              </div>
            )}
            {adding === "opponent" && <NewOpponent edition={edition} there={fight.fighters} onAdd={add} />}
            {adding === "hub" && <FromHub edition={edition} there={fight.fighters} onAdd={add} onRead={(hub, one) => setReading({ hub, one })} />}
          </div>
        </section>
      </div>
    </div>
  );
}
