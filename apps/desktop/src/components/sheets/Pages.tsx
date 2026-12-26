import { useEffect, useState } from "react";
import { t, tn, type Said } from "../../lang";

export interface Preview {
  sections: [string, string][];
  pages: string[];
  count: number;
  problems: Said[];
}

const NONE: string[] = [];

function useUrls(svgs: string[]) {
  const [urls, setUrls] = useState<string[]>([]);
  useEffect(() => {
    const made = svgs.map((svg) => URL.createObjectURL(new Blob([svg], { type: "image/svg+xml" })));
    setUrls(made);
    return () => made.forEach((url) => URL.revokeObjectURL(url));
  }, [svgs]);
  return urls;
}

/** The pages of a sheet. Only ever as pictures: nothing in those can run or load anything. */
export default function Pages({ preview }: { preview: Preview | null }) {
  return useUrls(preview?.pages ?? NONE).map((url, i) => (
    <img key={url} src={url} alt={t("Page {n}", { n: i + 1 })} className="block mx-auto w-full max-w-4xl bg-white shadow-lg" />
  ));
}

export function pageCount({ count, pages }: Preview) {
  const all = tn(count, "{n} page", "{n} pages");
  return pages.length < count ? t("{all}, of which the first {shown} are shown here", { all, shown: pages.length }) : all;
}
