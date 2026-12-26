import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Edition, RuleFact } from "../../store/types";
import { num, t } from "../../lang";
import { fmtErr } from "../../utils";

/** The rules a table can change in an edition, and why they couldn't be listed. */
export default function useRules(edition: Edition): [RuleFact[], string] {
  const [facts, setFacts] = useState<RuleFact[]>([]);
  const [error, setError] = useState("");
  useEffect(() => {
    invoke<RuleFact[]>("list_rules", { edition }).then(setFacts).catch((err) => setError(fmtErr(err)));
  }, [edition]);
  return [facts, error];
}

const UNITS = { number: "", percent: " %", nuyen: "¥", switch: "" };

/** A rule's value as it is shown. */
export const shown = (fact: RuleFact, value: number) =>
  fact.kind === "switch" ? (value ? t("yes") : t("no")) : `${num(value)}${UNITS[fact.kind]}`;
