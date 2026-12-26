import type { Sr6ObjectKind } from "../../store/types";
import { Count, FIELD, Problem, useAnswer } from "../magic/parts";

interface Props {
  /** What it is asked for, for those who can't see it. */
  label: string;
  /** Dice against the magic. 0: not chosen, or something alive. */
  value: number;
  onChange: (dice: number) => void;
  /** It can be cast on the living too. */
  orAlive?: boolean;
}

/** Chooses what kind of lifeless thing the magic is for (p. 129). */
export default function ObjectPicker({ label, value, onChange, orAlive = false }: Props) {
  const { answer, error } = useAnswer<Sr6ObjectKind[]>("list_sr6_objects", {});
  if (error) return <Problem text={error} />;
  if (!answer) return null;
  // Without the table in the game data, the number is typed in.
  if (answer.length === 0) return <Count label="Object Resistance (p. 129)" value={value} max={60} onChange={onChange} />;
  // The last one that the dice are enough for.
  const chosen = [...answer].reverse().find((k) => value >= k.rating);
  return (
    <>
      <select
        aria-label={label}
        title={chosen?.suchAs}
        value={chosen?.name ?? ""}
        onChange={(e) => onChange(answer.find((k) => k.name === e.target.value)?.rating ?? 0)}
        className={FIELD}
      >
        <option value="">{orAlive ? "Someone alive" : "Made of…"}</option>
        {answer.map((k) => <option key={k.name} value={k.name}>{k.name} ({k.rating}{k.orMore && "+"} dice)</option>)}
      </select>
      {chosen?.orMore && <Count label="Its dice" value={value} min={chosen.rating} max={60} onChange={onChange} />}
    </>
  );
}
