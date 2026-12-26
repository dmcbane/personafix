import { useEffect, useState } from "react";
import { field } from "../sr6/ui";
import { t } from "../../lang";

/** Any value as JSON. Only what can be read is handed on. */
export default function RawValue({ label, value, rows = 4, onChange }: {
  label: string;
  value: unknown;
  rows?: number;
  onChange: (value: unknown) => void;
}) {
  const shown = JSON.stringify(value, null, 2);
  const [text, setText] = useState(shown);
  const [error, setError] = useState("");
  // Changed in another part of the form.
  useEffect(() => {
    setText((text) => {
      try {
        if (JSON.stringify(JSON.parse(text)) === JSON.stringify(value)) return text;
      } catch {
        // It is replaced by what counts.
      }
      return shown;
    });
    setError("");
  }, [shown]);

  const change = (text: string) => {
    setText(text);
    try {
      onChange(JSON.parse(text));
      setError("");
    } catch (err) {
      setError(t("Not used yet: {why}", { why: err instanceof Error ? err.message : `${err}` }));
    }
  };
  return (
    <div className="w-full">
      <textarea aria-label={label} className={`${field} w-full font-mono text-xs`} rows={rows} value={text} onChange={(e) => change(e.target.value)} />
      {error && <p className="text-xs text-cyber-yellow">{error}</p>}
    </div>
  );
}
