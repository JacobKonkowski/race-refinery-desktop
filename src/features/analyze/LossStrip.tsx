import type { CSSProperties } from "react";
import { describeCorner, evidenceFromComparison } from "../../shared/cornerText";
import { formatShortDelta } from "../../shared/format";
import type { CornerDelta } from "../../shared/types";

/** Smaller differences stay neutral. */
const LEVEL_MS = 20;

interface Props {
  corners: CornerDelta[];
  estimated: boolean;
  selected: number | null;
  onSelect: (corner: CornerDelta) => void;
  onHover: (pct: number | null) => void;
}

/** The lap as a row of corners, each tinted by time gained or lost. */
export function LossStrip({ corners, estimated, selected, onSelect, onHover }: Props) {
  if (corners.length === 0) return null;
  const worst = Math.max(LEVEL_MS, ...corners.map((c) => Math.abs(c.timeDeltaMs)));

  return (
    <section className="an-card" aria-label="Where the time went">
      <div className="an-card-head">
        <h2 className="section-title">Where the time went</h2>
        <span className="muted small">
          {estimated ? "Estimated from speed. " : ""}
          Time lost (+) or gained (−) in each corner. Click one to zoom.
        </span>
      </div>
      <div className="loss-strip">
        {corners.map((c) => {
          const level = Math.abs(c.timeDeltaMs) < LEVEL_MS;
          const tint = level ? 0 : Math.round(14 + (Math.abs(c.timeDeltaMs) / worst) * 42);
          const style = {
            flexGrow: Math.max(1, Math.round((c.exitPct - c.entryPct) * 1000)),
            "--tint": `${tint}%`,
          } as CSSProperties;
          return (
            <button
              key={c.number}
              type="button"
              className={`loss-cell${level ? "" : c.timeDeltaMs > 0 ? " lost" : " gained"}`}
              style={style}
              aria-pressed={selected === c.number}
              title={describeCorner(evidenceFromComparison(c))}
              onClick={() => onSelect(c)}
              onMouseEnter={() => onHover(c.apexPct)}
              onMouseLeave={() => onHover(null)}
            >
              <span>C{c.number}</span>
              <span className="mono">{formatShortDelta(c.timeDeltaMs)}</span>
            </button>
          );
        })}
      </div>
    </section>
  );
}
