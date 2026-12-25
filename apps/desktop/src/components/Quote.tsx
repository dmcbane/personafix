import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { AugmentationGrade } from "../store/types";
import { fmtErr } from "../utils";

interface Quote {
  cost: number;
  max_cost: number | null;
  essence: number;
  max_rating: number | null;
  min_rating: number;
  ungraded: boolean;
}

/** The chosen item's price, with the rating and price the player picks. */
export function useQuote(
  edition: string,
  kind: string,
  name: string,
  grade: AugmentationGrade | null = null,
) {
  const [rating, setRating] = useState(1);
  const [price, setPrice] = useState<number | null>(null);
  const [quote, setQuote] = useState<Quote | null>(null);
  const [error, setError] = useState("");

  useEffect(() => {
    setRating(1);
    setPrice(null);
  }, [edition, kind, name]);

  useEffect(() => {
    setQuote(null);
    setError("");
    if (!name) return;
    let current = true;
    invoke<Quote>("quote_item", { edition, kind, name, rating, grade })
      .then((q) => current && setQuote(q))
      .catch((err) => current && setError(fmtErr(err)));
    return () => {
      current = false;
    };
  }, [edition, kind, name, rating, grade]);

  const max = quote?.max_cost ?? null;
  const cost = quote && max !== null ? Math.min(max, Math.max(quote.cost, price ?? 0)) : quote?.cost;
  return {
    quote,
    error,
    cost: cost ?? 0,
    rating: Math.max(rating, quote?.min_rating ?? 1),
    setRating,
    price,
    setPrice,
  };
}

const INPUT =
  "bg-cyber-card border border-cyber-border rounded px-1 py-0.5 text-center text-sm text-cyber-text";

export function QuoteLine({ quoted }: { quoted: ReturnType<typeof useQuote> }) {
  const { quote, error, cost, rating, setRating, price, setPrice } = quoted;
  if (error) return <p className="text-cyber-red text-xs font-mono mb-4">No price: {error}</p>;
  if (!quote) return null;
  return (
    <div className="flex items-center gap-4 text-xs font-mono text-cyber-text-dim mb-4">
      {quote.max_rating !== null && (
        <label className="flex items-center gap-2">
          Rating
          <input
            type="number"
            aria-label="Rating"
            min={quote.min_rating}
            max={quote.max_rating}
            value={rating}
            onChange={(e) =>
              setRating(Math.min(quote.max_rating!, Math.max(quote.min_rating, Number(e.target.value))))
            }
            className={`${INPUT} w-14`}
          />
        </label>
      )}
      {quote.max_cost !== null && (
        <label className="flex items-center gap-2">
          Price ({quote.cost.toLocaleString()}–{quote.max_cost.toLocaleString()}¥)
          <input
            type="number"
            value={price ?? quote.cost}
            onChange={(e) => setPrice(Number(e.target.value))}
            className={`${INPUT} w-28`}
          />
        </label>
      )}
      <span>
        Cost: <span className="text-cyber-blue">{cost.toLocaleString()}¥</span>
      </span>
    </div>
  );
}
