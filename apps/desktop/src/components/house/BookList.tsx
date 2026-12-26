import { inOrder, type Book } from "../../store/houseRules";
import { button } from "../sr6/ui";
import { name, t } from "../../lang";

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
          {t("Books ({n} of {all})", { n: books.filter(chosen).length, all: books.length })}
        </h3>
        <button className={button} onClick={() => onChange(null)}>{t("All books")}</button>
        <button className={button} onClick={() => onChange([])}>{t("Core book only")}</button>
      </div>
      <div className="grid grid-cols-2 gap-x-4 gap-y-1 max-h-56 overflow-y-auto text-xs">
        {inOrder(books).map((b) => (
          <label key={b.code} className="flex items-center gap-2">
            <input type="checkbox" checked={chosen(b)} disabled={b.core} onChange={() => toggle(b)} />
            <span className="truncate" title={name("books/books", b.name)}>{name("books/books", b.name)}</span>
          </label>
        ))}
      </div>
    </section>
  );
}
