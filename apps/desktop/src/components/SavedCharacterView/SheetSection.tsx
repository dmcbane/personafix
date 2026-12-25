export default function SheetSection({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <div>
      <h3 className="text-sm font-mono text-cyber-text-dim mb-2">// {title}</h3>
      {children}
    </div>
  );
}
