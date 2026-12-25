import { useId } from "react";

/** A text field that offers what the game data lists; anything else can be written too. */
export default function Suggest({
  value,
  onChange,
  options,
  placeholder,
}: {
  value: string;
  onChange: (value: string) => void;
  options: string[];
  placeholder: string;
}) {
  const list = useId();
  return (
    <>
      <input
        type="text"
        list={list}
        value={value}
        onChange={(e) => onChange(e.target.value)}
        placeholder={placeholder}
        className="flex-1 min-w-[140px] text-sm bg-cyber-surface border border-cyber-border rounded px-2 py-1 text-cyber-text placeholder:text-cyber-text-dim/50 focus:border-cyber-green outline-none"
      />
      <datalist id={list}>
        {options.map((o) => (
          <option key={o} value={o} />
        ))}
      </datalist>
    </>
  );
}
