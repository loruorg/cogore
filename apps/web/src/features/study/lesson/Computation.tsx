import "./calculation.css";

export function Computation({ label, line }: { label: string; line: string }) {
  return (
    <details className="calculation">
      <summary>{label}</summary>
      <div className="tabular">{line}</div>
    </details>
  );
}
