import type { Annotation, CursorClickEvent, CursorMoveEvent } from "../types";

export interface TrailPoint extends CursorMoveEvent {
  id: number;
  ts: number;
}

export interface ClickRipple extends CursorClickEvent {
  id: number;
}

interface OverlayCanvasProps {
  annotations: Annotation[];
  trail: TrailPoint[];
  ripples: ClickRipple[];
  accentColor?: string;
}

function buildSmoothSvgPath(points: { x: number; y: number }[]): string {
  if (points.length === 0) return "";
  if (points.length === 1) return `M ${points[0].x} ${points[0].y}`;
  let d = `M ${points[0].x} ${points[0].y}`;
  for (let i = 1; i < points.length - 1; i++) {
    const midX = (points[i].x + points[i + 1].x) / 2;
    const midY = (points[i].y + points[i + 1].y) / 2;
    d += ` Q ${points[i].x} ${points[i].y} ${midX} ${midY}`;
  }
  const last = points[points.length - 1];
  d += ` L ${last.x} ${last.y}`;
  return d;
}

export function OverlayCanvas({
  annotations,
  trail,
  ripples,
  accentColor = "#22d3ee",
}: OverlayCanvasProps) {
  const trailPath =
    trail.length >= 2
      ? trail
          .map((p, i) => `${i === 0 ? "M" : "L"} ${p.x} ${p.y}`)
          .join(" ")
      : "";
  const latestCursor = trail.length > 0 ? trail[trail.length - 1] : null;

  return (
    <div className="pointer-events-none fixed inset-0 overflow-hidden">
      <svg
        viewBox="0 0 1000 1000"
        preserveAspectRatio="none"
        className="w-full h-full"
      >
        <defs>
          <marker
            id="opendive-arrowhead"
            markerWidth="10"
            markerHeight="10"
            refX="7"
            refY="3.5"
            orient="auto"
          >
            <polygon points="0 0, 8 3.5, 0 7" fill={accentColor} />
          </marker>
          <filter id="opendive-glow" x="-20%" y="-20%" width="140%" height="140%">
            <feGaussianBlur stdDeviation="3" result="blur" />
            <feMerge>
              <feMergeNode in="blur" />
              <feMergeNode in="SourceGraphic" />
            </feMerge>
          </filter>
        </defs>

        {/* Live Mouse Trail */}
        {trailPath && (
          <path
            d={trailPath}
            fill="none"
            stroke={accentColor}
            strokeWidth={3}
            strokeLinecap="round"
            strokeLinejoin="round"
            strokeOpacity={0.72}
            vectorEffect="non-scaling-stroke"
            filter="url(#opendive-glow)"
          />
        )}

        {/* Annotations */}
        {annotations.map((ann, idx) => {
          const stroke = ann.color || accentColor;

          if (ann.type === "circle") {
            const radius = Math.max(14, Math.min(90, (ann.w ?? 46) / 2));
            return (
              <g key={`ann-${idx}`} filter="url(#opendive-glow)">
                <circle
                  cx={ann.x}
                  cy={ann.y}
                  r={radius}
                  fill={stroke}
                  fillOpacity={0.09}
                  stroke={stroke}
                  strokeWidth={2.5}
                  vectorEffect="non-scaling-stroke"
                  className="opendive-pulse"
                />
                <circle
                  cx={ann.x}
                  cy={ann.y}
                  r={Math.max(5, radius * 0.36)}
                  fill="none"
                  stroke={stroke}
                  strokeWidth={1.75}
                  strokeOpacity={0.85}
                  vectorEffect="non-scaling-stroke"
                />
                <circle cx={ann.x} cy={ann.y} r={3} fill="#ffffff" />
              </g>
            );
          }

          if (ann.type === "arrow") {
            const x2 = ann.x2 ?? Math.min(1000, ann.x + 80);
            const y2 = ann.y2 ?? Math.max(0, ann.y - 60);
            return (
              <g key={`ann-${idx}`} filter="url(#opendive-glow)">
                <line
                  x1={ann.x}
                  y1={ann.y}
                  x2={x2}
                  y2={y2}
                  stroke={stroke}
                  strokeWidth={3}
                  strokeLinecap="round"
                  vectorEffect="non-scaling-stroke"
                  markerEnd="url(#opendive-arrowhead)"
                  className="opendive-dash"
                />
              </g>
            );
          }

          if (ann.type === "box") {
            const w = Math.max(20, ann.w ?? 120);
            const h = Math.max(18, ann.h ?? 48);
            const left = Math.max(0, ann.x - w / 2);
            const top = Math.max(0, ann.y - h / 2);
            return (
              <g key={`ann-${idx}`} filter="url(#opendive-glow)">
                <rect
                  x={left}
                  y={top}
                  width={w}
                  height={h}
                  rx={6}
                  fill={stroke}
                  fillOpacity={0.1}
                  stroke={stroke}
                  strokeWidth={2.5}
                  vectorEffect="non-scaling-stroke"
                />
              </g>
            );
          }

          // Freehand smooth curve
          const pts =
            ann.points && ann.points.length >= 2
              ? ann.points
              : [
                  { x: ann.x, y: ann.y },
                  { x: ann.x2 ?? ann.x + 40, y: ann.y2 ?? ann.y + 20 },
                ];
          const pathData = buildSmoothSvgPath(pts);
          return (
            <path
              key={`ann-${idx}`}
              d={pathData}
              fill="none"
              stroke={stroke}
              strokeWidth={3}
              strokeLinecap="round"
              strokeLinejoin="round"
              vectorEffect="non-scaling-stroke"
              filter="url(#opendive-glow)"
              className="opendive-freehand"
            />
          );
        })}
      </svg>

      {/* Non-stretched HTML Cursor Dot + Click Ripples + Floating Labels */}
      {latestCursor && (
        <div
          style={{
            left: `${latestCursor.x / 10}%`,
            top: `${latestCursor.y / 10}%`,
            borderColor: accentColor,
          }}
          className="absolute -translate-x-1/2 -translate-y-1/2 w-4 h-4 rounded-full border-2 bg-cyan-300/40 shadow-[0_0_16px_rgba(34,211,238,0.8)]"
        />
      )}

      {ripples.map((rp) => (
        <div
          key={rp.id}
          style={{
            left: `${rp.x / 10}%`,
            top: `${rp.y / 10}%`,
            borderColor: rp.button === "right" ? "#f59e0b" : accentColor,
          }}
          className="opendive-ripple absolute w-9 h-9 rounded-full border-2 bg-cyan-400/15"
        />
      ))}

      {annotations.map((ann, idx) => {
        if (!ann.label) return null;
        const labelX = ann.type === "arrow" ? ann.x2 ?? ann.x : ann.x;
        const labelY =
          ann.type === "box"
            ? Math.max(20, ann.y - (ann.h ?? 48) / 2 - 14)
            : Math.max(20, (ann.type === "arrow" ? ann.y2 ?? ann.y : ann.y) - 24);
        return (
          <div
            key={`lbl-${idx}`}
            style={{
              left: `${labelX / 10}%`,
              top: `${labelY / 10}%`,
              borderColor: ann.color || accentColor,
            }}
            className="opendive-fade-in absolute -translate-x-1/2 -translate-y-full px-2.5 py-1 rounded-lg bg-slate-950/90 border text-xs font-semibold text-white shadow-lg whitespace-nowrap"
          >
            {ann.label}
          </div>
        );
      })}
    </div>
  );
}
