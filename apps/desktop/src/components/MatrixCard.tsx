import type { ComputedCharacter, LedgerEvent, MatrixDevice, OwnedItem } from "../store/types";

type Change = Extract<LedgerEvent, { ItemChanged: unknown }>["ItemChanged"]["change"];

const FIELD = "bg-cyber-card border border-cyber-border rounded px-2 py-0.5 text-xs text-cyber-text";

function find(items: OwnedItem[], id: string): OwnedItem | undefined {
  for (const item of items) {
    const found = item.id === id ? item : find(item.children, id);
    if (found) return found;
  }
}

/** The device in use, and what can be done in the Matrix with it. */
export default function MatrixCard({
  saved,
  wounds = 0,
  busy,
  apply,
  onRoll,
  damage,
  onDamage,
}: {
  saved: ComputedCharacter;
  /** Dice lost to wounds, as a negative number. */
  wounds?: number;
  busy: boolean;
  apply: (events: LedgerEvent[]) => void;
  onRoll: (pool: number, label: string) => void;
  /** Boxes of Matrix damage by device. */
  damage?: Record<string, number>;
  /** Marks damage. Without it, only the number of boxes is shown. */
  onDamage?: (id: string, boxes: number) => void;
}) {
  const { matrix, base } = saved;
  const sr4 = base.edition === "SR4";
  const device = matrix.devices.find((d) => d.active);
  const changed = (id: string, name: string, change: Change): LedgerEvent => ({
    ItemChanged: { item_id: id, item_name: name, change, nuyen: 0, karma: 0 },
  });
  const set = (d: MatrixDevice, change: Change) => apply([changed(d.item_id, d.name, change)]);
  const use = (id: string) => {
    const events = matrix.devices
      .filter((d) => d.item_id === id || d.active)
      .map((d) => changed(d.item_id, d.name, { active: d.item_id === id }));
    if (events.length > 0) apply(events);
  };
  const swap = (d: MatrixDevice, a: number, b: number) => {
    const own = find(base.items, d.item_id)?.array ?? [];
    const array = own.length === 4 ? [...own] : [0, 1, 2, 3];
    [array[a], array[b]] = [array[b], array[a]];
    set(d, { array });
  };
  const filled = device ? damage?.[device.item_id] ?? 0 : 0;

  return (
    <div className="space-y-2 text-xs font-mono text-cyber-text-dim">
      <label className="flex items-center gap-2">
        Using
        <select
          aria-label="Matrix device in use"
          value={device?.item_id ?? ""}
          disabled={busy}
          onChange={(e) => use(e.target.value)}
          className={FIELD}
        >
          {(!device || saved.resonance.persona) && (
            <option value="">{saved.resonance.persona ? "Living persona" : "No device"}</option>
          )}
          {matrix.devices.map((d) => (
            <option key={d.item_id} value={d.item_id}>{d.name}</option>
          ))}
        </select>
      </label>
      {device && (
        <>
          <div className="flex flex-wrap gap-x-4 gap-y-1 items-center">
            {device.attributes.map((a, i) => (
              <span key={a.name} className="flex items-center gap-1">
                <span>
                  {a.name} <span className="text-cyber-blue font-bold">{a.value}</span>
                </span>
                {device.can_swap && (
                  <select
                    aria-label={`Swap ${a.name}`}
                    value=""
                    disabled={busy}
                    onChange={(e) => swap(device, i, Number(e.target.value))}
                    className={`${FIELD} w-16`}
                  >
                    <option value="">swap</option>
                    {device.attributes.map((b, j) => j !== i && <option key={b.name} value={j}>{`with ${b.name}`}</option>)}
                  </select>
                )}
              </span>
            ))}
            {device.device_rating > 0 && (
              <span>
                Device rating <span className="text-cyber-blue font-bold">{device.device_rating}</span>
              </span>
            )}
            {device.overclocked !== null && (
              <label className="flex items-center gap-1">
                Overclocked
                <select
                  value={device.overclocked}
                  disabled={busy}
                  onChange={(e) => set(device, { overclocked: e.target.value })}
                  className={FIELD}
                >
                  <option value="">Nothing</option>
                  {device.attributes.map((a) => (
                    <option key={a.name}>{a.name}</option>
                  ))}
                </select>
              </label>
            )}
          </div>
          {onDamage ? (
            <div className="flex flex-wrap items-center gap-1">
              <span className="mr-1">Matrix damage</span>
              {Array.from({ length: device.boxes }).map((_, i) => (
                <button
                  key={i}
                  onClick={() => onDamage(device.item_id, filled === i + 1 ? i : i + 1)}
                  aria-label={`${device.name}: Matrix damage box ${i + 1}`}
                  className={`w-5 h-5 border rounded ${
                    i < filled ? "bg-cyber-red/20 border-cyber-red text-cyber-red" : "border-cyber-border"
                  }`}
                >
                  {i < filled ? "✕" : "○"}
                </button>
              ))}
              <span className="ml-1">
                {filled}/{device.boxes}
                {filled >= device.boxes && " destroyed"}
              </span>
            </div>
          ) : (
            <p>Matrix damage boxes {device.boxes}</p>
          )}
          {device.programs.length > 0 && (
            <div className="flex flex-wrap gap-x-4 gap-y-1">
              <span>
                Running {device.running.length}
                {sr4 ? `, slower from ${device.program_limit + 1}` : `/${device.program_limit}`}
              </span>
              {device.programs.map((p) => (
                <label key={p.item_id} className="flex items-center gap-1 text-cyber-text">
                  <input
                    type="checkbox"
                    aria-label={`Run ${p.name}`}
                    checked={p.running}
                    disabled={busy}
                    onChange={(e) => apply([changed(p.item_id, p.name, { equipped: e.target.checked })])}
                  />
                  {p.name}
                </label>
              ))}
            </div>
          )}
          {!sr4 && device.running.length > device.program_limit && (
            <p className="text-cyber-yellow">More programs are running than {device.name} can run.</p>
          )}
          <div className="flex flex-wrap gap-x-4">
            {matrix.initiative.map((m) => (
              <span key={m.mode}>
                {m.mode} initiative{" "}
                <span className="text-cyber-blue font-bold">
                  {sr4 ? `${m.score}, ${m.dice} passes` : `${m.score} + ${m.dice}d6`}
                </span>
              </span>
            ))}
          </div>
          <div className="grid grid-cols-1 md:grid-cols-2 gap-x-6">
            {matrix.pools.map((p) => {
              const dice = Math.max(0, p.dice + wounds);
              return (
                <div key={p.name} className="flex items-center gap-2">
                  <span className="flex-1 text-cyber-text">{p.name}</span>
                  {p.limit_name && <span>[{p.limit_name} {p.limit}]</span>}
                  <button
                    disabled={dice === 0}
                    onClick={() => onRoll(dice, `${p.name} (${dice})`)}
                    aria-label={`Roll ${p.name}`}
                    className="text-cyber-green font-bold hover:underline disabled:opacity-50"
                  >
                    {dice} dice
                  </button>
                </div>
              );
            })}
          </div>
        </>
      )}
      {matrix.problems.map((p) => (
        <p key={p} className="text-cyber-yellow">Not worked out: {p}</p>
      ))}
    </div>
  );
}
