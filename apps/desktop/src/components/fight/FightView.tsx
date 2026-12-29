import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { thrown } from "../../dice";
import { another, done, enlist, goOn, NEW_FIGHTER, NO_FIGHT, order, roll, start, takeBack, typed, without, type Now } from "../../fight";
import { wounded } from "../../host";
import { saveCondition } from "../../store/characterStore";
import type { Hub, Listed } from "../../store/hubs";
import { useHubStore } from "../../store/hubs";
import { conditionWith, inForm, initiativeAt, monitors, placeAt, slowedBy } from "../../store/initiative";
import { saver } from "../../store/saver";
import type { CharacterSummary, ComputedCharacter, Condition, Edition, Fight, Fighter, HouseRules, Opponent, OtherModifier, Surroundings } from "../../store/types";
import { fmtErr } from "../../utils";
import HubSheet from "../hub/HubSheet";
import { button, Title } from "../sr6/ui";
import { t } from "../../lang";
import FromHub from "./FromHub";
import Member from "./Group";
import { NO_CHASE } from "../../chase";
import ChaseCard from "./ChaseCard";
import HostCard from "./HostCard";
import MakeCharacter from "./MakeCharacter";
import Opponents from "./Opponents";
import { card, small } from "./parts";
import PlaceCard, { type Somebody } from "../place/PlaceCard";
import { aidsOf, aidsOfBlock, savePlace, SceneContext, sceneOf, sensesOf, usePlace, useScene, type Scene } from "../../store/scene";
import Row from "./Row";
import Squads from "./Squads";
import Tactics from "./Tactics";
import { expire, forWhom, restore } from "../../tactics";

/** Someone made up, or typed from a copy. Before SR6, wounds count for the Initiative. */
const ownNumbers = (edition: Edition, f: Fighter): Now =>
  ({ ...f, initiative: Math.max(0, f.initiative - (edition === "SR6" ? 0 : wounded(edition, f))) });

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

/** What somebody's dice are in this place. */
function Seen({ scene, children }: { scene: Scene | undefined; children: ReactNode }) {
  const none = useScene();
  return <SceneContext.Provider value={scene ?? none}>{children}</SceneContext.Provider>;
}

/** The game master's screen: the group side by side, and a fight. */
export default function FightView({ campaign, house, people, onOpen, onBack }: {
  campaign: { id: string; name: string; edition: Edition };
  house: HouseRules;
  people: CharacterSummary[];
  onOpen: (id: string) => void;
  onBack: () => void;
}) {
  const { edition } = campaign;
  const [sheets, setGroup] = useState<Record<string, ComputedCharacter>>({});
  /** Each in the form it is in. */
  const group = useMemo(() => Object.fromEntries(Object.entries(sheets).map(([id, saved]) => [id, inForm(saved)])), [sheets]);
  const [fight, setFight] = useState<Fight | null>(null);
  /** Before the last turn, and what ended with it. */
  const [before, setBefore] = useState<{ fight: Fight; gone: OtherModifier[] } | null>(null);
  const [told, setTold] = useState("");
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

  // Damage of the play screen that isn't saved yet. Whoever reads a character waits for it.
  const flushed = useRef<Promise<void> | null>(null);
  const flush = () => (flushed.current ??= saveCondition());

  useEffect(() => {
    let open = true;
    const read = async () => {
      await flush();
      const kept = await invoke<Fight | null>("get_fight", { campaignId: campaign.id }).catch((err) => {
        // Nothing is written over it until the game master begins another one.
        if (open) setProblems((all) => [...all, fmtErr(err)]);
        return null;
      });
      if (open) setFight(kept ?? NO_FIGHT);
    };
    void read();
    return () => {
      open = false;
    };
  }, [campaign.id]);

  // Each is read once: what happens here is the only thing that changes them. The list can come
  // after the screen was opened.
  const asked = useRef(new Set<string>());
  useEffect(() => {
    const added = people.filter((p) => !asked.current.has(p.id));
    for (const { id } of added) asked.current.add(id);
    const read = async () => {
      await flush();
      for (const { id, name } of added) {
        try {
          const saved = await invoke<ComputedCharacter>("get_character", { id });
          setGroup((all) => ({ ...all, [id]: saved }));
        } catch (err) {
          setProblems((all) => [...all, `${name}: ${fmtErr(err)}`]);
        }
      }
    };
    void read();
  }, [people]);

  const { place, change: setPlace } = usePlace(campaign.id, edition, house, (err) => setProblems((all) => [...all, fmtErr(err)]));
  const surround = (all: Surroundings) => {
    if (!fight) return;
    // Whoever left the fight isn't kept.
    const here = new Set([...people.map((p) => p.id), ...fight.fighters.map((f) => f.id)]);
    const now = { ...all, people: Object.fromEntries(Object.entries(all.people).filter(([id]) => here.has(id))) };
    setPlace(now);
    saves.later("place", () => savePlace(campaign.id, now));
  };

  const update = useCallback((next: Fight) => {
    setFight(next);
    saves.later("fight", () => invoke("save_fight", { campaignId: campaign.id, fight: next.fighters.length > 0 || next.foes.length > 0 || next.host || next.chase ? next : null }));
  }, [saves, campaign.id]);
  const damage = (id: string, condition: Condition) => {
    setGroup((all) => ({ ...all, [id]: { ...all[id], condition } }));
    saves.later(id, () => invoke("record_condition", { characterId: id, condition }));
  };
  /** Stays if something can't be saved, until the game master says that it may be lost. */
  /** Whom to make a character of. */
  const [becoming, setBecoming] = useState<Opponent | null>(null);
  const leave = async (then: () => void) => {
    if (await saves.now()) then();
    else setLeaving(() => then);
  };

  if (reading) return <HubSheet hub={reading.hub} one={reading.one} onBack={() => setReading(null)} />;
  if (!fight) return <p className="p-8 text-sm text-cyber-text-dim">{t("Loading…")}</p>;

  const gone: Now = { ...NEW_FIGHTER, physical_boxes: 0 };
  const nowOf = (f: Fighter): Now => {
    if (f.character === null) {
      // The rating of a group is its Edge.
      const rating = fight.squads.find((s) => s.id === f.squad)?.rating;
      return ownNumbers(edition, { ...f, edge: rating ?? f.edge });
    }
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
  // Those that the players don't know of only join when the game master says so.
  const friends = absent.filter((p) => !fight.foes.includes(p.id) && !p.gm_only);
  const id = () => crypto.randomUUID();
  const enter = (block: Opponent, count: number) => {
    update(enlist(fight, block, count, id));
    setAdding("");
  };
  const keep = (block: Opponent) => {
    setTold("");
    const opponent = { ...block, id: id(), source: "", page: "" };
    invoke("save_opponent", { campaignId: campaign.id, opponent }).then(
      () => setTold(t("{name} is saved.", { name: block.name })),
      (err) => setProblems((all) => [...all, fmtErr(err)]),
    );
  };
  const join = (some: CharacterSummary[]) =>
    add(some.map((p) => ({ ...NEW_FIGHTER, id: crypto.randomUUID(), name: p.name, against: fight.foes.includes(p.id), character: p.id })));
  const read = async ({ hub, name }: Fighter) => {
    if (!hub) return;
    if (!hubs) await loadHubs();
    const from = useHubStore.getState().hubs?.find((h) => h.id === hub.hub);
    if (!from) return setProblems((all) => [...all, t("You don't belong to the hub of {name} any more.", { name })]);
    setReading({ hub: from, one: { id: hub.id, name, owner_name: "", mine: false, edition, shared: false, updated: 0 } });
  };
  const sees = (id: string, suggested: string[]) => (place ? sceneOf(edition, forWhom(place.now, id), place.sight, sensesOf(place.now, id, suggested)) : undefined);
  const setOthers = (to: (all: OtherModifier[]) => OtherModifier[]) => place && surround({ ...place.now, others: to(place.now.others) });
  /** What ends at this moment of the fight. */
  const over = (then: Fight | null) => {
    const { left, gone } = expire(place?.now.others ?? [], then);
    if (gone.length > 0) setOthers(() => left);
    return gone;
  };
  const step = (then: Fight) => {
    setBefore({ fight, gone: over(then) });
    update(then);
  };
  const somebody: Somebody[] = [
    ...people.flatMap((p) => (group[p.id] ? [{ id: p.id, name: p.name, suggested: aidsOf(group[p.id]) }] : [])),
    ...fight.fighters.flatMap((f) => (f.block ? [{ id: f.id, name: f.name, suggested: aidsOfBlock(f.block) }] : [])),
  ];
  const row = (fighter: Fighter, tied = false) => (
    <Seen key={fighter.id} scene={fighter.block ? sees(fighter.id, aidsOfBlock(fighter.block)) : undefined}>
    <Row
      edition={edition}
      fighter={fighter}
      now={nowOf(fighter)}
      saved={fighter.character ? group[fighter.character] : undefined}
      host={fight.host}
      inside={people.flatMap((p) => (group[p.id] && fight.host?.inside.includes(p.id) ? [group[p.id]] : []))}
      affected={place?.now.others.filter((o) => o.who.includes(fighter.character ?? fighter.id)) ?? []}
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
      onActed={() => step(done(edition, fight, fighter.id, nowOf))}
      onRead={() => void read(fighter)}
      onRemove={() => update(without(fight, fighter.id))}
      onAnother={() => update(another(fight, fighter.id, id))}
      onKeep={keep}
      onCharacter={setBecoming}
    />
    </Seen>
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
              <Seen key={p.id} scene={sees(p.id, aidsOf(group[p.id]))}>
              <Member saved={group[p.id]} foe={fight.foes.includes(p.id)} hidden={p.gm_only}
                onFoe={(foe) => update({
                  ...fight,
                  foes: foe ? [...fight.foes, p.id] : fight.foes.filter((f) => f !== p.id),
                  fighters: fight.fighters.map((f) => (f.character === p.id ? { ...f, against: foe } : f)),
                })}
                onDamage={(condition) => damage(p.id, condition)} onOpen={() => void leave(() => onOpen(p.id))} />
              </Seen>
            ))}
          </div>
        </section>

        <section className="space-y-3">
          <Title>{t("The place")}</Title>
          {place && <PlaceCard edition={edition} place={place} people={somebody} onChange={surround} />}
          <Title>{t("The fight")}</Title>
          <div className={`${card} space-y-3`}>
            <div className="flex flex-wrap items-center gap-2">
              <span className="font-mono text-sm text-cyber-green" data-round>{where}</span>
              <span className="flex-1" />
              {fight.fighters.length > 0 && (
                <button className={button} onClick={() => { setBefore(null); if (fight.round > 0) over(null); update(roll(edition, start(fight), nowOf, thrown)); }}>
                  {fight.round === 0 ? t("Begin, and roll for everybody") : t("Begin anew")}
                </button>
              )}
              {fight.round > 0 && toRoll.length > 0 && (
                <button className={button} onClick={() => update(roll(edition, fight, nowOf, thrown))}>{t("Roll for those without a score")}</button>
              )}
              {fight.round > 0 && !next && toRoll.length === 0 && fight.fighters.length > 0 && (
                <button className={button} onClick={() => step(goOn(edition, fight, nowOf))}>{t("Go on")}</button>
              )}
              {before && <button className={button} onClick={() => { update(takeBack(before.fight, fight)); if (before.gone.length > 0) setOthers((all) => restore(all, before.gone)); setBefore(null); }}>{t("Take back the last turn")}</button>}
            </div>
            {told && <p role="status" className="text-sm text-cyber-green break-words">{told}</p>}
            <HostCard edition={edition} house={house} fight={fight} group={people.flatMap((p) => group[p.id] ?? [])} onChange={update} onDamage={damage} />
            {edition !== "SR6" && (fight.chase
              ? <ChaseCard edition={edition} chase={fight.chase} group={people.flatMap((p) => group[p.id] ?? [])} sees={(saved) => sees(saved.base.id, aidsOf(saved))} onChange={(chase) => update({ ...fight, chase })} />
              : <div><button className={button} onClick={() => update({ ...fight, chase: NO_CHASE })}>{t("A chase…")}</button></div>)}
            {place && fight.fighters.length > 0 && (
              <Tactics edition={edition} house={house} fight={fight} group={group} onPerform={(added) => setOthers((all) => [...all, ...added])} />
            )}
            <Squads edition={edition} fight={fight} onChange={(squad) => update({ ...fight, squads: fight.squads.map((s) => (s.id === squad.id ? squad : s)) })} />
            <div className="space-y-2">
              {placed.map((o) => row(o.fighter, o.tied))}
              {others.map((f) => row(f))}
            </div>
            {fight.fighters.length === 0 && <p className={small}>{t("Nobody is in it yet.")}</p>}
            <div className="flex flex-wrap gap-2">
              {friends.length > 1 && <button className={button} onClick={() => join(friends)}>{t("The whole group joins")}</button>}
              {absent.map((p) => <button key={p.id} className={button} onClick={() => join([p])}>{t("{name} joins", { name: p.name })}</button>)}
              <button className={button} onClick={() => setAdding(adding === "opponent" ? "" : "opponent")}>{t("New opponent…")}</button>
              <button className={button} onClick={() => setAdding(adding === "hub" ? "" : "hub")}>{t("From a hub…")}</button>
              {fight.fighters.length > 0 && !ending && <button className={button} onClick={() => setEnding(true)}>{t("End the fight…")}</button>}
            </div>
            {ending && (
              <div className="flex flex-wrap items-center gap-2 text-sm">
                <span>{t("Its opponents go. Damage of your campaign's characters stays.")}</span>
                {fight.host && <span>{edition === "SR4" ? t("The node goes, too.") : t("The host goes, too.")}</span>}
                {fight.chase && <span>{t("The chase ends, too.")}</span>}
                <button className={button} onClick={() => { setEnding(false); setBefore(null); over(null); update({ ...NO_FIGHT, foes: fight.foes }); }}>{t("End it")}</button>
                <button className={button} onClick={() => setEnding(false)}>{t("Cancel")}</button>
              </div>
            )}
            {adding === "opponent" && <Opponents campaign={campaign.id} edition={edition} house={house} onAdd={enter} onCharacter={setBecoming} />}
            {adding === "hub" && <FromHub edition={edition} there={fight.fighters} onAdd={add} onRead={(hub, one) => setReading({ hub, one })} />}
          </div>
        </section>
      </div>
      {becoming && (
        <MakeCharacter
          campaign={campaign.id}
          edition={edition}
          house={house}
          block={becoming}
          onMade={(id) => update({ ...fight, foes: [...fight.foes, id] })}
          onOpen={(id) => { setBecoming(null); void leave(() => onOpen(id)); }}
          onClose={() => setBecoming(null)}
        />
      )}
    </div>
  );
}
