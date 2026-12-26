import { useState } from "react";
import type { ComputedCharacter, Condition } from "../../store/types";
import type { RollResult } from "../DiceRoller";
import { Button, Text } from "../magic/parts";
import { hurt } from "./damage";

/** What there is to resist (p. 176). */
const DAMAGE = 3;

interface Props {
  saved: ComputedCharacter;
  change: (part: Partial<Condition>) => void;
  roll: (pool: number, label: string) => RollResult;
}

/** Leaving VR without switching to AR first: damage, and no Edge for some minutes. */
export default function Dumpshock({ saved, change, roll }: Props) {
  const { condition } = saved;
  const { mode } = condition.sr6_matrix;
  /** Whether it is Physical; null: nothing to resist. */
  const [physical, setPhysical] = useState<boolean | null>(null);
  const [left, setLeft] = useState<number | null>(null);
  // A filter against biofeedback helps.
  const test = saved.sr6!.matrix.defenses.find((d) => d.name === "Resist biofeedback");
  const dice = test?.value ?? saved.computed_attributes.willpower;
  const type = physical ? "Physical" : "Stun";
  const thrown = () => {
    setPhysical(mode.toLowerCase().includes("hot"));
    setLeft(null);
    change({ sr6_matrix: { ...condition.sr6_matrix, mode: "" }, states: { ...condition.states, dumpshock: 1 } });
  };
  if (physical === null) return mode === "" ? null : <Button onClick={thrown}>Thrown out of VR</Button>;
  return (
    <div className="border border-cyber-yellow/50 rounded p-3 flex flex-wrap items-center gap-3">
      <span className="text-sm text-cyber-yellow">Dumpshock: {DAMAGE} {type}</span>
      {left === null && (
        <Button onClick={() => setLeft(Math.max(0, DAMAGE - roll(dice, "Resist dumpshock").hits))}>
          Resist with {dice} dice
        </Button>
      )}
      {left !== null && left > 0 && (
        <Button onClick={() => { change(hurt(saved, left, physical)); setPhysical(null); }}>Take {left} {type}</Button>
      )}
      {left === 0 && <Text>No damage</Text>}
      <Button label="Close dumpshock" onClick={() => setPhysical(null)}>Close</Button>
    </div>
  );
}
