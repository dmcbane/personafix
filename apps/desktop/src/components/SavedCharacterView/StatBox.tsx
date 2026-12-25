export default function StatBox({ label, value, accent }: { label: string; value: string | number; accent?: "green" | "blue" | "purple" }) {
  const valueColor = accent === "green" ? "text-cyber-green" : accent === "blue" ? "text-cyber-blue" : accent === "purple" ? "text-cyber-purple" : "text-cyber-heading";
  return (
    <div className="bg-cyber-surface border border-cyber-border rounded px-3 py-2 text-center">
      <div className="text-cyber-text-dim text-xs font-mono">{label}</div>
      <div className={`text-lg font-bold font-mono ${valueColor}`}>{value}</div>
    </div>
  );
}
