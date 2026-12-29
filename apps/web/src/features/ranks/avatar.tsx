import { avatarTraces } from "./avatar-pattern";
import "./avatar.css";

/** The avatar is decoration: the handle next to it carries the name. */
export function TraceAvatar({ id, className }: { id: string; className?: string }) {
  const traces = avatarTraces(id);
  return (
    <svg
      className={className ? `trace-avatar ${className}` : "trace-avatar"}
      viewBox="0 0 24 24"
      aria-hidden="true"
      focusable="false"
    >
      <rect className="trace-avatar-body" x="1" y="1" width="22" height="22" rx="7" />
      {traces.map((trace) => (
        <g key={trace.points.flat().join(",")}>
          <polyline
            className="trace-avatar-trace"
            points={trace.points.map((point) => point.join(",")).join(" ")}
          />
          <rect
            className="trace-avatar-pad"
            x={trace.pad[0] - 1.5}
            y={trace.pad[1] - 1.5}
            width="3"
            height="3"
            rx="1"
          />
        </g>
      ))}
    </svg>
  );
}
