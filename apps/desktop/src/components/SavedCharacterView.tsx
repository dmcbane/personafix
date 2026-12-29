import { inForm } from "../store/initiative";
import type { ComputedCharacter } from "../store/types";
import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { save } from "@tauri-apps/plugin-dialog";
import { hasPowers, magicOf, saveCondition, useCharacterStore, type LedgerEvent } from "../store/characterStore";
import { PLAIN, pushBefore, rollPool, type RollResult } from "../dice";
import { fmtErr } from "../utils";
import Header from "./SavedCharacterView/Header";
import AttributesSection from "./SavedCharacterView/AttributesSection";
import DerivedStatsSection from "./SavedCharacterView/DerivedStatsSection";
import CareerSection, { EXPENSE, INCOME, REWARD } from "./SavedCharacterView/CareerSection";
import DiceRollerSection from "./SavedCharacterView/DiceRollerSection";
import BelongingsSection from "./SavedCharacterView/BelongingsSection";
import QualitiesSection from "./SavedCharacterView/QualitiesSection";
import MagicSection from "./SavedCharacterView/MagicSection";
import CharacterSheetSection from "./SavedCharacterView/CharacterSheetSection";
import DetailsSection from "./SavedCharacterView/DetailsSection";
import NotesSection from "./SavedCharacterView/NotesSection";
import ThingNotes from "./SavedCharacterView/ThingNotes";
import TimelineSection from "./SavedCharacterView/TimelineSection";
import ImprovementsSection from "./SavedCharacterView/ImprovementsSection";
import { Submersion as Sr6Submersion } from "./sr6/Resonance";
import Changes from "./sr6/Changes";
import { Qualities as Sr6Qualities } from "./sr6/Sheet";
import HouseRulesSection from "./house/HouseRulesSection";
import PeopleSection from "./SavedCharacterView/PeopleSection";
import Changed from "./Changed";
import Companions from "./Companions";
import SheetView from "./sheets/SheetView";
import OnHubs, { type Sending } from "./hub/OnHubs";
import SendView from "./hub/SendView";
import PluginSection from "./plugins/PluginSection";
import { usePlugins } from "./plugins/usePlugins";
import { num, said, t, type Said } from "../lang";

interface Props {
  onPlayMode?: () => void;
}

type Tabletop = "Sr4" | "Sr5" | "SixthWorld" | "SixthGerman" | "SixthFoundry";

/** The names of the sheets, which are the same in every language. */
const SIXTH_SHEETS: [Tabletop, string][] = [
  ["SixthWorld", "Roll20: Shadowrun Sixth World"],
  ["SixthGerman", "Roll20: Shadowrun6th-German"],
  ["SixthFoundry", "FoundryVTT: shadowrun6-eden"],
];

export default function SavedCharacterView({ onPlayMode }: Props) {
  const saved = useCharacterStore((s) => s.savedCharacter);
  if (!saved) return null;
  // Other house rules offer other things, so the lists are asked for again.
  const key = saved.base.id + JSON.stringify(saved.base.build?.house);
  return <CharacterView key={key} saved={saved} onPlayMode={onPlayMode} />;
}

function CharacterView({ saved, onPlayMode }: Props & { saved: ComputedCharacter }) {
  const reset = useCharacterStore((s) => s.reset);
  const applyEvent = useCharacterStore((s) => s.applyEvent);
  const applyEvents = useCharacterStore((s) => s.applyEvents);
  const updateNotes = useCharacterStore((s) => s.updateNotes);

  const [karmaAmount, setKarmaAmount] = useState(5);
  const [karmaReason, setKarmaReason] = useState<string | null>(null);
  const [nuyenReceiveAmount, setNuyenReceiveAmount] = useState(5000);
  const [nuyenReceiveReason, setNuyenReceiveReason] = useState<string | null>(null);
  const [nuyenSpendAmount, setNuyenSpendAmount] = useState(1000);
  const [nuyenSpendReason, setNuyenSpendReason] = useState<string | null>(null);
  const [applying, setApplying] = useState(false);
  const [eventError, setEventError] = useState<string | null>(null);
  const [showImprove, setShowImprove] = useState(false);
  const [showLedger, setShowLedger] = useState(false);
  const [showSheet, setShowSheet] = useState(false);
  const [showDice, setShowDice] = useState(false);
  const [dicePool, setDicePool] = useState(6);
  const [rollResults, setRollResults] = useState<RollResult[]>([]);
  const diceScrollRef = useRef<HTMLDivElement>(null);
  const [ledgerEvents, setLedgerEvents] = useState<LedgerEvent[]>([]);
  const [ledgerLoading, setLedgerLoading] = useState(false);
  const [showNotes, setShowNotes] = useState(false);
  const [notesText, setNotesText] = useState<string | null>(null);
  const [notesSaving, setNotesSaving] = useState(false);
  const [exportError, setExportError] = useState<string | null>(null);
  const [exportNotes, setExportNotes] = useState<string[]>([]);
  const [choosingTabletop, setChoosingTabletop] = useState(false);

  const [showPages, setShowPages] = useState(false);
  const hidden = useCharacterStore((s) => s.characters.some((c) => c.id === saved.base.id && c.gm_only));
  const [sending, setSending] = useState<Sending | null>(null);
  /** The name of the hub it was sent to. */
  const [sent, setSent] = useState("");
  const plugins = usePlugins(saved);

  const characterId = saved.base.id;
  const base = saved.base;

  const loadLedger = useCallback(async () => {
    setLedgerLoading(true);
    try {
      await saveCondition();
      const events = await invoke<LedgerEvent[]>("get_ledger", { characterId });
      setLedgerEvents(events);
    } catch (err) {
      setEventError(fmtErr(err));
    } finally {
      setLedgerLoading(false);
    }
  }, [characterId]);

  useEffect(() => {
    if (showLedger) loadLedger();
    // `saved` is replaced by every change, and every change is in the ledger.
  }, [showLedger, loadLedger, saved]);

  const handleExportJson = async () => {
    setExportError(null);
    try {
      const outPath = await save({
        title: t("Export Character JSON"),
        filters: [{ name: "JSON", extensions: ["json"] }],
        defaultPath: `${base.name.replace(/\s+/g, "_")}.json`,
      });
      if (!outPath) return;
      await saveCondition();
      await invoke("export_character_json", { characterId: base.id, outPath });
    } catch (err) {
      setExportError(fmtErr(err));
    }
  };

  const handleExportChummer = async () => {
    setExportError(null);
    setExportNotes([]);
    const extension = base.edition === "SR4" ? "chum" : "chum5";
    try {
      const outPath = await save({
        title: t("Export to Chummer"),
        filters: [{ name: t("Chummer File"), extensions: [extension] }],
        defaultPath: `${base.name.replace(/\s+/g, "_")}.${extension}`,
      });
      if (!outPath) return;
      await saveCondition();
      setExportNotes(await invoke<string[]>("export_chummer_character", { characterId: base.id, outPath }));
    } catch (err) {
      setExportError(fmtErr(err));
    }
  };

  const handleExportTabletop = async (target: Tabletop) => {
    const ending = target === "Sr4" ? "xml" : "json";
    setChoosingTabletop(false);
    setExportError(null);
    setExportNotes([]);
    try {
      const outPath = await save({
        title: t("Export for FoundryVTT and Roll20"),
        filters: [{ name: ending.toUpperCase(), extensions: [ending] }],
        defaultPath: `${base.name.replace(/\s+/g, "_")}_tabletop.${ending}`,
      });
      if (!outPath) return;
      await saveCondition();
      const notes = await invoke<Said[]>("export_tabletop", { characterId: base.id, outPath, target });
      setExportNotes(notes.map(said));
    } catch (err) {
      setExportError(fmtErr(err));
    }
  };

  const handleSheets = async () => {
    setExportError(null);
    try {
      await saveCondition();
      setShowPages(true);
    } catch (err) {
      setExportError(fmtErr(err));
    }
  };

  const applyWithReload = async (...events: LedgerEvent[]) => {
    setApplying(true);
    setEventError(null);
    try {
      if (events.length === 1) await applyEvent(characterId, events[0]);
      else await applyEvents(characterId, events);
    } catch (err) {
      setEventError(fmtErr(err));
    } finally {
      setApplying(false);
    }
  };

  const handleKarmaReceived = () =>
    applyWithReload({ KarmaReceived: { amount: karmaAmount, reason: karmaReason ?? REWARD, run_id: null } });

  const handleNuyenReceived = () =>
    applyWithReload({ NuyenReceived: { amount: nuyenReceiveAmount, reason: nuyenReceiveReason ?? REWARD, run_id: null } });

  const handleIncome = () =>
    applyWithReload({ NuyenReceived: { amount: saved.people.income, reason: INCOME, run_id: null } });

  const handleNuyenSpent = () => {
    if (nuyenSpendAmount <= 0 || nuyenSpendAmount > saved.nuyen) {
      setEventError(t("Cannot spend ¥{amount} (available: ¥{left})", { amount: num(nuyenSpendAmount), left: num(saved.nuyen) }));
      return;
    }
    applyWithReload({ NuyenSpent: { amount: nuyenSpendAmount, description: nuyenSpendReason ?? EXPENSE } });
  };

  const handleRoll = (pool: number, label: string, edge = 0) => {
    const { edition } = saved.base;
    const glitches = { ...PLAIN, half: edition === "SR4" };
    // SR6 has more ways to use Edge; here it is only dice.
    const result = edge > 0 && edition !== "SR6" ? pushBefore(pool, edge, label, glitches, edition === "SR4") : rollPool(pool + edge, label, glitches);
    setRollResults((prev) => [result, ...prev.slice(0, 9)]);
    setTimeout(() => diceScrollRef.current?.scrollIntoView({ behavior: "smooth" }), 50);
  };

  const attrs = saved.computed_attributes;
  const now = inForm(saved);
  const tradition = base.magic_tradition;

  const hasSpells = magicOf(tradition).learnsSpells || base.edition === "SR4";
  const adept = hasPowers(tradition);
  const hasForms = tradition === "Technomancer";

  if (showPages) {
    return <SheetView people={[base]} first={[base.id]} onBack={() => setShowPages(false)} />;
  }

  if (sending) {
    const back = () => setSending(null);
    const done = () => {
      setSent(sending.hub.name);
      back();
    };
    return <SendView base={base} {...sending} onSent={done} onBack={back} />;
  }

  return (
    <div className="min-h-screen p-8">
      <div className="max-w-2xl mx-auto">
        {/* Header */}
        <Header
          base={base}
          tradition={tradition}
          onPlayMode={onPlayMode}
          onSheets={handleSheets}
          reset={reset}
          handleExportJson={handleExportJson}
          handleExportChummer={handleExportChummer}
          handleExportTabletop={async () => {
            if (base.edition === "SR4") await handleExportTabletop("Sr4");
            else if (base.edition === "SR5") await handleExportTabletop("Sr5");
            else setChoosingTabletop(!choosingTabletop);
          }}
        />

        {choosingTabletop && (
          <div className="border border-cyber-border rounded p-3 mb-4 flex flex-wrap items-center gap-2 text-sm">
            <span className="text-cyber-text-dim">{t("Which sheet is the file for?")}</span>
            {SIXTH_SHEETS.map(([target, label]) => (
              <button
                key={target}
                onClick={() => handleExportTabletop(target)}
                className="px-3 py-1 bg-cyber-card border border-cyber-border hover:border-cyber-blue text-cyber-blue rounded transition-colors font-mono"
              >
                {label}
              </button>
            ))}
          </div>
        )}

        {exportError && (
          <div className="bg-cyber-red-dim/30 border border-cyber-red/50 rounded p-3 text-cyber-red text-sm mb-4">
            {exportError}
          </div>
        )}

        {exportNotes.length > 0 && (
          <ul className="border border-cyber-yellow/40 rounded p-3 text-cyber-yellow text-sm mb-4 space-y-1">
            {exportNotes.map((note) => (
              <li key={note}>{note}</li>
            ))}
          </ul>
        )}

        {saved.validation_errors.length + plugins.problems.length > 0 && (
          <ul className="border border-cyber-yellow/40 rounded p-3 text-cyber-yellow text-sm mb-4 space-y-1">
            {saved.validation_errors.map((e, i) => (
              <li key={i}>{said(e.said ?? e.message)}</li>
            ))}
            {plugins.problems.map((p, i) => (
              <li key={`plugin ${i}`}>{p}</li>
            ))}
          </ul>
        )}

        {/* Attributes */}
        <AttributesSection attrs={attrs} natural={saved.sr6 ? saved.base.attributes : undefined} animal={saved.animal} />

        {/* Derived Stats */}
        <DerivedStatsSection saved={saved} attrs={attrs} />

        {/* Career */}
        <CareerSection
          saved={saved}
          karmaAmount={karmaAmount}
          setKarmaAmount={setKarmaAmount}
          karmaReason={karmaReason}
          setKarmaReason={setKarmaReason}
          nuyenReceiveAmount={nuyenReceiveAmount}
          setNuyenReceiveAmount={setNuyenReceiveAmount}
          nuyenReceiveReason={nuyenReceiveReason}
          setNuyenReceiveReason={setNuyenReceiveReason}
          nuyenSpendAmount={nuyenSpendAmount}
          setNuyenSpendAmount={setNuyenSpendAmount}
          nuyenSpendReason={nuyenSpendReason}
          setNuyenSpendReason={setNuyenSpendReason}
          applying={applying}
          eventError={eventError}
          handleKarmaReceived={handleKarmaReceived}
          handleNuyenReceived={handleNuyenReceived}
          handleIncome={handleIncome}
          handleNuyenSpent={handleNuyenSpent}
        />

        <Companions saved={saved} />
        <Changed saved={saved} />

        {/* Dice Roller */}
        <DiceRollerSection
          attrs={now.computed_attributes}
          form={saved.as_animal ? (saved.condition.animal ? "Animal form" : "Metahuman form") : ""}
          showDice={showDice}
          setShowDice={setShowDice}
          dicePool={dicePool}
          setDicePool={setDicePool}
          rollResults={rollResults}
          diceScrollRef={diceScrollRef}
          handleRoll={handleRoll}
          pools={now.pools}
        />

        {/* Full Character Sheet (collapsible) */}
        {base.edition === "SR6" ? (
          <>
            <BelongingsSection saved={saved} applying={applying} apply={applyWithReload} />
            <Changes saved={saved} applying={applying} apply={applyWithReload} />
            <Sr6Qualities saved={saved} applying={applying} apply={applyWithReload} />
            <Sr6Submersion saved={saved} applying={applying} apply={applyWithReload} />
            {saved.sr6?.magic && <MagicSection saved={saved} />}
          </>
        ) : (
          <>
            <BelongingsSection saved={saved} applying={applying} apply={applyWithReload} />
            <QualitiesSection saved={saved} applying={applying} apply={applyWithReload} />
            <MagicSection saved={saved} />
          </>
        )}

        <PeopleSection saved={saved} applying={applying} apply={applyWithReload} />

        <CharacterSheetSection
          saved={saved}
          showSheet={showSheet}
          setShowSheet={setShowSheet}
          hasSpells={hasSpells}
          hasPowers={adept}
          hasForms={hasForms}
          applying={applying}
          apply={(events) => void applyWithReload(...events)}
          onRoll={(pool, label) => {
            setShowDice(true);
            handleRoll(pool, label);
          }}
          onHand={(weapon, off_hand) =>
            void applyWithReload({
              ItemChanged: { item_id: weapon.id, item_name: weapon.name, change: { off_hand }, nuyen: 0, karma: 0 },
            })
          }
          onLoad={(weapon, loaded) =>
            void applyWithReload({
              ItemChanged: { item_id: weapon.id, item_name: weapon.name, change: { loaded }, nuyen: 0, karma: 0 },
            })
          }
        />

        <ThingNotes key={base.id} base={base} />

        <DetailsSection base={base} />

        {/* Character Notes */}
        <NotesSection
          base={base}
          showNotes={showNotes}
          setShowNotes={setShowNotes}
          notesText={notesText}
          setNotesText={setNotesText}
          notesSaving={notesSaving}
          setNotesSaving={setNotesSaving}
          updateNotes={updateNotes}
          characterId={characterId}
        />

        <HouseRulesSection saved={saved} applying={applying} apply={applyWithReload} />

        <OnHubs
          saved={saved}
          hidden={hidden}
          sent={sent}
          onSend={(sending) => {
            setSent("");
            setSending(sending);
          }}
        />
        <PluginSection plugins={plugins} />

        {/* Career Timeline */}
        <TimelineSection
          showLedger={showLedger}
          setShowLedger={setShowLedger}
          ledgerLoading={ledgerLoading}
          ledgerEvents={ledgerEvents}
        />

        {/* Karma Improvements */}
        <ImprovementsSection
          saved={saved}
          applying={applying}
          showImprove={showImprove}
          setShowImprove={setShowImprove}
          apply={applyWithReload}
        />
      </div>
    </div>
  );
}
