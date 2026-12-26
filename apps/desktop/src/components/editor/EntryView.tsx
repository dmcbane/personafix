import type { ReactNode } from "react";
import type { Explained, Meaning } from "../../store/editor";
import { anything, name, said, t, type Said } from "../../lang";

/** What an entry is and does, in words. */
export default function EntryView({ shown, children }: { shown: Explained; children?: ReactNode }) {
  const { entry, kind, book, facts, needs, meaning, data } = shown;
  const called = book ? name("books/books", book) : entry.source;
  const place = !called ? t("No book is given")
    : entry.page ? t("{book}, p. {page}", { book: called, page: entry.page })
    : called;
  return (
    <article className="space-y-4 text-sm">
      <header>
        <h2 className="text-lg text-cyber-heading font-semibold">{name(entry.kind, entry.name)}</h2>
        <p className="text-cyber-text-dim">{[said(kind), entry.category && anything(entry.category)].filter(Boolean).join(" · ")}</p>
        <p className="text-cyber-text-dim">{place}</p>
        {entry.from && (
          <p className="text-cyber-yellow">
            {entry.removed ? t("\"{from}\" takes it out of the game", { from: entry.from })
              : entry.changed ? t("Changed by your custom data \"{from}\"", { from: entry.from })
              : t("Added by your custom data \"{from}\"", { from: entry.from })}
          </p>
        )}
      </header>
      {children}
      <Does meaning={meaning} />
      <List title={t("Who can have it")} all={needs} />
      <section>
        <h3 className="text-cyber-heading font-mono text-xs mb-1">{t("What is written about it")}</h3>
        <dl className="grid grid-cols-[minmax(8rem,1fr)_2fr] gap-x-3 gap-y-0.5">
          {facts.map((f) => (
            <div key={f.label.english} className="contents">
              <dt className="text-cyber-text-dim">{said(f.label)}</dt>
              <dd className="break-words">
                {said(f.value) || t("nothing")}
                {f.was !== null && <span className="text-cyber-yellow"> {t("(before: {was})", { was: said(f.was) || t("nothing") })}</span>}
              </dd>
            </div>
          ))}
        </dl>
      </section>
      <details>
        <summary className="cursor-pointer text-xs text-cyber-text-dim">{t("As it is in the data")}</summary>
        <pre className="text-xs whitespace-pre-wrap break-words">{JSON.stringify(data, null, 2)}</pre>
      </details>
    </article>
  );
}

export function Does({ meaning }: { meaning: Meaning }) {
  return (
    <>
      <List title={t("What the app does with it")} all={meaning.does} />
      <List title={t("What the app leaves to you")} all={meaning.not} dim />
      {meaning.does.length + meaning.not.length === 0 && (
        <p className="text-cyber-text-dim">{t("It has no bonuses. The app uses the numbers below where they matter.")}</p>
      )}
    </>
  );
}

function List({ title, all, dim }: { title: string; all: Said[]; dim?: boolean }) {
  if (all.length === 0) return null;
  return (
    <section>
      <h3 className="text-cyber-heading font-mono text-xs mb-1">{title}</h3>
      <ul className={`list-disc ml-5 ${dim ? "text-cyber-yellow" : ""}`}>
        {all.map((one, i) => <li key={i}>{said(one)}</li>)}
      </ul>
    </section>
  );
}
