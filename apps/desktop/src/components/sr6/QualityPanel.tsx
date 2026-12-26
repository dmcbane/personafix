import { useCharacterStore } from "../../store/characterStore";
import { qualityLabel } from "../../store/helpers";
import Unapplied from "../Unapplied";
import QualityPicker from "./QualityPicker";
import { change, RemoveButton, row, Title } from "./ui";

export default function QualityPanel() {
  const draft = useCharacterStore((s) => s.draft);
  const unapplied = useCharacterStore((s) => s.unapplied);
  if (!draft) return null;
  const has = (id: string) => draft.qualities.some((q) => q.id === id);
  return (
    <div>
      <Title>Qualities</Title>
      <QualityPicker
        price={(q) => q.cost}
        blocked={(q) => (has(q.id) ? "The character has it already." : "")}
        onAdd={(q) => change((d) => ({ ...d, qualities: [...d.qualities, q] }))}
      />
      <div className="space-y-1">
        {draft.qualities.map((q) => (
          <div key={q.id} className={row}>
            <span className="flex-1 text-cyber-text">
              {qualityLabel(q)} {q.option && <span className="text-xs text-cyber-text-dim">{q.option}</span>}
            </span>
            <span className="text-xs font-mono text-cyber-text-dim">
              {q.free ? "from the metatype" : `${q.cost} karma`}
            </span>
            {!q.free && (
              <RemoveButton
                name={q.name}
                onClick={() => change((d) => ({ ...d, qualities: d.qualities.filter((x) => x.id !== q.id) }))}
              />
            )}
          </div>
        ))}
      </div>
      <Unapplied unapplied={unapplied} />
    </div>
  );
}
