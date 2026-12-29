import type { Edition } from "../../store/types";
import { name, num, said, t, type Said } from "../../lang";

/** What a player package has or would have in it. */
export interface Contents {
  name: string;
  edition: Edition;
  /** null: those of the build method. */
  rules: string | null;
  method: string | null;
  custom: string[];
  notes: Said[];
  /** Bytes. null: none. */
  game_data: number | null;
}

export const KIND = "personafix";

export const megabytes = (bytes: number) => t("{n} MB", { n: num(Math.max(1, Math.round(bytes / 1e6))) });

/** A build method as it is shown. In SR6 its name has parts. */
export const methodShown = (edition: Edition, method: string) =>
  edition === "SR6" ? method.split(", ").map((part) => name("settings/settings", part)).join(", ") : name("settings/settings", method);

export function Summary({ of }: { of: Contents }) {
  const lines: [string, string][] = [
    [t("Campaign"), `${of.name} · ${of.edition}`],
    [t("Build method"), of.method === null ? "–" : methodShown(of.edition, of.method)],
    [t("House rules"), of.rules === null ? t("As the build method has them") : of.rules || t("The rulebook's own rules, with every book")],
    [t("Custom data"), of.custom.length > 0 ? of.custom.join(", ") : "–"],
  ];
  return (
    <>
      <dl className="text-sm grid grid-cols-[auto_1fr] gap-x-3 gap-y-1">
        {lines.map(([label, value]) => (
          <div key={label} className="contents">
            <dt className="text-cyber-text-dim">{label}</dt>
            <dd className="text-cyber-text break-words min-w-0">{value}</dd>
          </div>
        ))}
      </dl>
      {of.notes.map((note) => <p key={note.english} className="text-sm text-cyber-yellow break-words">{said(note)}</p>)}
    </>
  );
}
