import type { Book } from "../../store/houseRules";
import { button } from "../sr6/ui";

/** Which books count. `value` null: all of them. */
export default function BookList({ books, value, onChange }: {
  books: Book[];
  value: string[] | null;
  onChange: (value: string[] | null) => void;
}) {
  const chosen = (b: Book) => b.core || value === null || value.includes(b.code);
  const toggle = (b: Book) => {
    const now = books.filter((o) => !o.core && (o === b ? !chosen(o) : chosen(o))).map((o) => o.code);
    onChange(now.length === books.filter((o) => !o.core).length ? null : now);
  };
  return (
    <section>
      <div className="flex items-center gap-2 mb-2">
        <h3 className="text-sm font-mono text-cyber-text flex-1">
          Books ({books.filter(chosen).length} of {books.length})
        </h3>
        <button className={button} onClick={() => onChange(null)}>All books</button>
        <button className={button} onClick={() => onChange([])}>Core book only</button>
      </div>
      <div className="grid grid-cols-2 gap-x-4 gap-y-1 max-h-56 overflow-y-auto text-xs">
        {books.map((b) => (
          <label key={b.code} className="flex items-center gap-2">
            <input type="checkbox" checked={chosen(b)} disabled={b.core} onChange={() => toggle(b)} />
            <span className="truncate" title={b.name}>{b.name}</span>
          </label>
        ))}
      </div>
    </section>
  );
}
