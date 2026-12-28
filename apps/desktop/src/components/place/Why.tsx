import { useScene } from "../../store/scene";
import type { Kind, Modifier } from "../../surroundings";
import { name, t } from "../../lang";

const called = ({ kind, what }: Modifier) => (kind === "sight" ? t("Sight") : kind === "background" ? t("Background count") : what || t("Surroundings"));

export const modifierShown = (m: Modifier) =>
  `${called(m)} ${m.dice > 0 ? "+" : "−"}${Math.abs(m.dice)}${m.page ? ` (${t("{book}, p. {page}", { book: name("books/books", m.source), page: m.page })})` : ""}`;

/** What the place does to a test, with its page. Nothing: nothing. */
export default function Why({ test }: { test: Kind }) {
  const all = useScene().all(test);
  if (all.length === 0) return null;
  return <span data-why={test} className="text-xs font-mono text-cyber-yellow">{all.map(modifierShown).join(" · ")}</span>;
}
