// How the pages of a PDF are numbered in print. Only types come from pdf.js here, so that Node can run it, see
// tools/book_pages.

/** What this needs of a PDF. */
export interface Paged {
  numPages: number;
  getPageLabels(): Promise<string[] | null>;
  getPage(number: number): Promise<{
    view: number[];
    getTextContent(): Promise<{ items: unknown[] }>;
    cleanup(): unknown;
  }>;
}

/** Covers and advertisements before page 1, or a book that begins later. */
const FEWEST = -12;
const MOST = 20;

/** The most frequent one, if it stands out. */
function clear(counts: Map<number, number>, least: number): number | null {
  const [first, second] = [...counts].sort((a, b) => b[1] - a[1]);
  if (!first || first[1] < least || (second && second[1] * 2 > first[1])) return null;
  return first[0];
}

const count = (counts: Map<number, number>, one: number) => counts.set(one, (counts.get(one) ?? 0) + 1);

/** The numbers alone in the margin at the top or bottom of a page. */
async function printed(pdf: Paged, at: number): Promise<Set<number>> {
  const page = await pdf.getPage(at);
  const [, low, , high] = page.view;
  const margin = (high - low) * 0.12;
  const { items } = await page.getTextContent();
  const found = new Set<number>();
  for (const item of items as { str?: string; transform?: number[] }[]) {
    const text = item.str?.trim() ?? "";
    const y = item.transform?.[5] ?? 0;
    if (/^\d{1,3}$/.test(text) && (y < low + margin || y > high - margin)) found.add(Number(text));
  }
  page.cleanup();
  return found;
}

/** How far the count of pages is ahead of the printed numbers. null: it can't be told. */
export async function aheadOf(pdf: Paged, going: () => boolean = () => true): Promise<number | null> {
  const labels = await pdf.getPageLabels();
  const labelled = new Map<number, number>();
  labels?.forEach((label, i) => /^\d+$/.test(label) && count(labelled, i + 1 - Number(label)));
  const told = clear(labelled, pdf.numPages / 2);
  if (told !== null && told >= FEWEST && told <= MOST) return told;

  const counts = new Map<number, number>();
  const seen = new Set<number>();
  const look = async (every: number) => {
    for (let at = 1; at <= pdf.numPages; at += every) {
      if (seen.has(at)) continue;
      if (!going()) return;
      seen.add(at);
      for (const number of await printed(pdf, at)) {
        const ahead = at - number;
        if (ahead >= FEWEST && ahead <= MOST) count(counts, ahead);
      }
    }
  };
  // Some pages are enough for most books.
  await look(Math.max(1, Math.floor(pdf.numPages / 30)));
  if (!going()) return null;
  const some = clear(counts, Math.max(3, seen.size / 3));
  if (some !== null) return some;
  await look(1);
  if (!going()) return null;
  return clear(counts, Math.max(4, pdf.numPages / 12));
}

/** The first number in what the game data says, such as "72-73". null: it has none. */
export function pageIn(text: string): number | null {
  const number = Number(/\d+/.exec(text)?.[0] ?? 0);
  return number > 0 ? number : null;
}
