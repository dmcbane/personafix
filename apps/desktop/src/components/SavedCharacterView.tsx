import type { ComputedCharacter } from "../store/types";
import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { save } from "@tauri-apps/plugin-dialog";
import { useCharacterStore, type LedgerEvent } from "../store/characterStore";
import { type RollResult, rollPool } from "./DiceRoller";
import { fmtErr } from "../utils";
import Header from "./SavedCharacterView/Header";
import AttributesSection from "./SavedCharacterView/AttributesSection";
import DerivedStatsSection from "./SavedCharacterView/DerivedStatsSection";
import CareerSection from "./SavedCharacterView/CareerSection";
import DiceRollerSection from "./SavedCharacterView/DiceRollerSection";
import BelongingsSection from "./SavedCharacterView/BelongingsSection";
import QualitiesSection from "./SavedCharacterView/QualitiesSection";
import MagicSection from "./SavedCharacterView/MagicSection";
import CharacterSheetSection from "./SavedCharacterView/CharacterSheetSection";
import NotesSection from "./SavedCharacterView/NotesSection";
import TimelineSection from "./SavedCharacterView/TimelineSection";
import ImprovementsSection from "./SavedCharacterView/ImprovementsSection";
import PrintSheet from "./SavedCharacterView/PrintSheet";

interface Props {
  onPlayMode?: () => void;
}

export default function SavedCharacterView({ onPlayMode }: Props) {
  const saved = useCharacterStore((s) => s.savedCharacter);
  if (!saved) return null;
  return <CharacterView key={saved.base.id} saved={saved} onPlayMode={onPlayMode} />;
}

function CharacterView({ saved, onPlayMode }: Props & { saved: ComputedCharacter }) {
  const reset = useCharacterStore((s) => s.reset);
  const applyEvent = useCharacterStore((s) => s.applyEvent);
  const submerge = useCharacterStore((s) => s.submerge);
  const updateNotes = useCharacterStore((s) => s.updateNotes);

  const [karmaAmount, setKarmaAmount] = useState(5);
  const [karmaReason, setKarmaReason] = useState("Run reward");
  const [nuyenReceiveAmount, setNuyenReceiveAmount] = useState(5000);
  const [nuyenReceiveReason, setNuyenReceiveReason] = useState("Run reward");
  const [nuyenSpendAmount, setNuyenSpendAmount] = useState(1000);
  const [nuyenSpendReason, setNuyenSpendReason] = useState("Gear");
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

  const characterId = saved.base.id;
  const base = saved.base;

  const loadLedger = useCallback(async () => {
    setLedgerLoading(true);
    try {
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
        title: "Export Character JSON",
        filters: [{ name: "JSON", extensions: ["json"] }],
        defaultPath: `${base.name.replace(/\s+/g, "_")}.json`,
      });
      if (!outPath) return;
      await invoke("export_character_json", { characterId: base.id, outPath });
    } catch (err) {
      setExportError(fmtErr(err));
    }
  };

  const handleExportChummer = async () => {
    setExportError(null);
    try {
      const outPath = await save({
        title: "Export to Chummer",
        filters: [{ name: "Chummer5 File", extensions: ["chum5"] }],
        defaultPath: `${base.name.replace(/\s+/g, "_")}.chum5`,
      });
      if (!outPath) return;
      await invoke("export_chummer_character", { characterId: base.id, outPath });
    } catch (err) {
      setExportError(fmtErr(err));
    }
  };

  const applyWithReload = async (event: LedgerEvent) => {
    setApplying(true);
    setEventError(null);
    try {
      await applyEvent(characterId, event);
    } catch (err) {
      setEventError(fmtErr(err));
    } finally {
      setApplying(false);
    }
  };

  const handleKarmaReceived = () =>
    applyWithReload({ KarmaReceived: { amount: karmaAmount, reason: karmaReason, run_id: null } });

  const handleNuyenReceived = () =>
    applyWithReload({ NuyenReceived: { amount: nuyenReceiveAmount, reason: nuyenReceiveReason, run_id: null } });

  const handleNuyenSpent = () => {
    if (nuyenSpendAmount <= 0 || nuyenSpendAmount > saved.nuyen) {
      setEventError(`Cannot spend ¥${nuyenSpendAmount.toLocaleString()} (available: ¥${saved.nuyen.toLocaleString()})`);
      return;
    }
    applyWithReload({ NuyenSpent: { amount: nuyenSpendAmount, description: nuyenSpendReason } });
  };

  const handleContactImprove = async (
    contactId: string,
    contactName: string,
    currentConnection: number,
    currentLoyalty: number,
    field: "connection" | "loyalty",
  ) => {
    const newConnection = field === "connection" ? currentConnection + 1 : currentConnection;
    const newLoyalty = field === "loyalty" ? currentLoyalty + 1 : currentLoyalty;
    const karmaCost = field === "connection" ? newConnection : newLoyalty;
    const available = saved.total_karma_earned - saved.total_karma_spent;
    if (available < karmaCost) {
      setEventError(`Not enough karma (need ${karmaCost}, have ${available})`);
      return;
    }
    setApplying(true);
    setEventError(null);
    try {
      await applyEvent(characterId, {
        ContactChanged: {
          contact_id: contactId,
          new_connection: newConnection,
          new_loyalty: newLoyalty,
        },
      });
      await applyEvent(characterId, {
        KarmaSpent: {
          amount: karmaCost,
          description: `${contactName} ${field} ${field === "connection" ? currentConnection : currentLoyalty} → ${field === "connection" ? newConnection : newLoyalty}`,
        },
      });
    } catch (err) {
      setEventError(fmtErr(err));
    } finally {
      setApplying(false);
    }
  };

  const handleSkillImprove = async (skillName: string, from: number) => {
    const to = from + 1;
    const karmaCost = to * 2;
    const available = saved.total_karma_earned - saved.total_karma_spent;
    if (available < karmaCost) {
      setEventError(`Not enough karma (need ${karmaCost}, have ${available})`);
      return;
    }
    setApplying(true);
    setEventError(null);
    try {
      await applyEvent(characterId, { SkillImproved: { skill_name: skillName, from, to, karma_cost: karmaCost } });
    } catch (err) {
      setEventError(fmtErr(err));
    } finally {
      setApplying(false);
    }
  };

  const handleAttrImprove = async (attr: string, from: number) => {
    const to = from + 1;
    const karmaCost = to * 5;
    const available = saved.total_karma_earned - saved.total_karma_spent;
    if (available < karmaCost) {
      setEventError(`Not enough karma (need ${karmaCost}, have ${available})`);
      return;
    }
    setApplying(true);
    setEventError(null);
    try {
      await applyEvent(characterId, { AttributeImproved: { attribute: attr, from, to, karma_cost: karmaCost } });
    } catch (err) {
      setEventError(fmtErr(err));
    } finally {
      setApplying(false);
    }
  };

  const handleRoll = (pool: number, label: string) => {
    const result = rollPool(pool, label);
    setRollResults((prev) => [result, ...prev.slice(0, 9)]);
    setTimeout(() => diceScrollRef.current?.scrollIntoView({ behavior: "smooth" }), 50);
  };

  const attrs = saved.computed_attributes;
  const tradition = base.magic_tradition;

  const hasSpells = tradition === "Magician" || tradition === "MysticAdept" || base.edition === "SR4";
  const hasPowers = tradition === "Adept" || tradition === "MysticAdept";
  const hasForms = tradition === "Technomancer";

  return (
    <div className="min-h-screen p-8">
      <div className="max-w-2xl mx-auto">
        {/* Header */}
        <Header
          base={base}
          tradition={tradition}
          onPlayMode={onPlayMode}
          reset={reset}
          handleExportJson={handleExportJson}
          handleExportChummer={handleExportChummer}
        />

        {exportError && (
          <div className="bg-cyber-red-dim/30 border border-cyber-red/50 rounded p-3 text-cyber-red text-sm mb-4">
            {exportError}
          </div>
        )}

        {saved.validation_errors.length > 0 && (
          <ul className="border border-cyber-yellow/40 rounded p-3 text-cyber-yellow text-sm mb-4 space-y-1">
            {saved.validation_errors.map((e, i) => (
              <li key={i}>{e.message}</li>
            ))}
          </ul>
        )}

        {/* Attributes */}
        <AttributesSection attrs={attrs} />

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
          handleNuyenSpent={handleNuyenSpent}
        />

        {/* Dice Roller */}
        <DiceRollerSection
          attrs={attrs}
          showDice={showDice}
          setShowDice={setShowDice}
          dicePool={dicePool}
          setDicePool={setDicePool}
          rollResults={rollResults}
          diceScrollRef={diceScrollRef}
          handleRoll={handleRoll}
          pools={saved.pools}
        />

        {/* Full Character Sheet (collapsible) */}
        <BelongingsSection saved={saved} applying={applying} apply={applyWithReload} />
        <QualitiesSection saved={saved} applying={applying} apply={applyWithReload} />
        <MagicSection saved={saved} />

        <CharacterSheetSection
          saved={saved}
          showSheet={showSheet}
          setShowSheet={setShowSheet}
          hasSpells={hasSpells}
          hasPowers={hasPowers}
          hasForms={hasForms}
          applying={applying}
          onRoll={(pool, label) => {
            setShowDice(true);
            handleRoll(pool, label);
          }}
          onLoad={(weapon, loaded) =>
            void applyWithReload({
              ItemChanged: { item_id: weapon.id, item_name: weapon.name, change: { loaded }, nuyen: 0, karma: 0 },
            })
          }
        />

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

        {/* Career Timeline */}
        <TimelineSection
          showLedger={showLedger}
          setShowLedger={setShowLedger}
          ledgerLoading={ledgerLoading}
          ledgerEvents={ledgerEvents}
        />

        {/* Karma Improvements */}
        <ImprovementsSection
          base={base}
          saved={saved}
          applying={applying}
          setApplying={setApplying}
          showImprove={showImprove}
          setShowImprove={setShowImprove}
          handleAttrImprove={handleAttrImprove}
          handleSkillImprove={handleSkillImprove}
          handleContactImprove={handleContactImprove}
          submerge={submerge}
        />
      </div>

      {/* Print-only sheet — hidden on screen, shown via @media print */}
      <PrintSheet
        base={base}
        saved={saved}
        attrs={attrs}
        tradition={tradition}
        hasSpells={hasSpells}
        hasPowers={hasPowers}
        hasForms={hasForms}
      />
    </div>
  );
}
