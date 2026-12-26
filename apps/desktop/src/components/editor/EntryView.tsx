import type { ReactNode } from "react";
import type { Explained, Meaning } from "../../store/editor";

/** What an entry is and does, in words. */
export default function EntryView({ shown, children }: { shown: Explained; children?: ReactNode }) {
  const { entry, kind, book, facts, needs, meaning, data } = shown;
  const place = entry.source ? `${book || entry.source}${entry.page && `, p. ${entry.page}`}` : "No book is given";
  return (
    <article className="space-y-4 text-sm">
      <header>
        <h2 className="text-lg text-cyber-heading font-semibold">{entry.name}</h2>
        <p className="text-cyber-text-dim">{[kind, entry.category].filter(Boolean).join(" · ")}</p>
        <p className="text-cyber-text-dim">{place}</p>
        {entry.from && (
          <p className="text-cyber-yellow">
            {entry.removed ? `"${entry.from}" takes it out of the game`
              : entry.changed ? `Changed by your custom data "${entry.from}"`
              : `Added by your custom data "${entry.from}"`}
          </p>
        )}
      </header>
      {children}
      <Does meaning={meaning} />
      <List title="Who can have it" all={needs} />
      <section>
        <h3 className="text-cyber-heading font-mono text-xs mb-1">What is written about it</h3>
        <dl className="grid grid-cols-[minmax(8rem,1fr)_2fr] gap-x-3 gap-y-0.5">
          {facts.map((f) => (
            <div key={f.label} className="contents">
              <dt className="text-cyber-text-dim">{f.label}</dt>
              <dd className="break-words">
                {f.value || "nothing"}
                {f.was !== null && <span className="text-cyber-yellow"> (before: {f.was || "nothing"})</span>}
              </dd>
            </div>
          ))}
        </dl>
      </section>
      <details>
        <summary className="cursor-pointer text-xs text-cyber-text-dim">As it is in the data</summary>
        <pre className="text-xs whitespace-pre-wrap break-words">{JSON.stringify(data, null, 2)}</pre>
      </details>
    </article>
  );
}

export function Does({ meaning }: { meaning: Meaning }) {
  return (
    <>
      <List title="What the app does with it" all={meaning.does} />
      <List title="What the app leaves to you" all={meaning.not} dim />
      {meaning.does.length + meaning.not.length === 0 && (
        <p className="text-cyber-text-dim">It has no bonuses. The app uses the numbers below where they matter.</p>
      )}
    </>
  );
}

function List({ title, all, dim }: { title: string; all: string[]; dim?: boolean }) {
  if (all.length === 0) return null;
  return (
    <section>
      <h3 className="text-cyber-heading font-mono text-xs mb-1">{title}</h3>
      <ul className={`list-disc ml-5 ${dim ? "text-cyber-yellow" : ""}`}>
        {all.map((text, i) => <li key={i}>{text}</li>)}
      </ul>
    </section>
  );
}
