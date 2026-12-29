// Finds words on a page, whose text comes in pieces.

const plain = (text: string) => text.toLowerCase().normalize("NFKC").replace(/[’‘]/g, "'").replace(/[^\p{L}\p{N}']+/gu, "");

/** The pieces that have a part of it, by their place, for each time it is there. Spaces, hyphens and the like don't
 * count, as they are often missing between pieces or come from a line's end. */
export function piecesWith(pieces: string[], wanted: string): number[][] {
  const word = plain(wanted);
  if (!word) return [];
  let text = "";
  const from: number[] = [];
  pieces.forEach((piece, i) => {
    const own = plain(piece);
    text += own;
    for (let n = 0; n < own.length; n++) from.push(i);
  });
  const found: number[][] = [];
  for (let at = text.indexOf(word); at >= 0; at = text.indexOf(word, at + word.length)) {
    found.push([...new Set(from.slice(at, at + word.length))]);
  }
  return found;
}
