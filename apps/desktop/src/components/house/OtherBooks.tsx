import type { OtherBook } from "../../store/types";

/** What a character has from books its table doesn't use. */
export default function OtherBooks({ books }: { books: OtherBook[] }) {
  if (books.length === 0) return null;
  return (
    <p className="px-6 py-2 text-xs font-mono text-cyber-yellow">
      From books that aren't selected: {books.map((b) => `${b.name} (${b.source})`).join(", ")}
    </p>
  );
}
