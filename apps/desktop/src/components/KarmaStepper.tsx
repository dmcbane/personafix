import { t } from "../lang";

/** Levels bought with karma on top of points. Not shown in karma builds, where all levels are. */
export default function KarmaStepper({
  name,
  value,
  canRaise,
  onChange,
}: {
  name: string;
  value: number;
  canRaise: boolean;
  onChange: (change: number) => void;
}) {
  const button =
    "w-5 h-5 rounded bg-cyber-surface border border-cyber-border hover:border-cyber-purple disabled:opacity-30 text-xs text-cyber-text transition-colors";
  return (
    <span className="flex items-center gap-1 text-xs font-mono text-cyber-purple ml-auto">
      <button
        aria-label={t("Take back karma from {name}", { name })}
        disabled={value <= 0}
        onClick={() => onChange(-1)}
        className={button}
      >
        -
      </button>
      {t("{n} karma", { n: value })}
      <button
        aria-label={t("Raise {name} with karma", { name })}
        disabled={!canRaise}
        onClick={() => onChange(1)}
        className={button}
      >
        +
      </button>
    </span>
  );
}
