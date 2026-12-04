import { useMemo, useState } from "react";
import { deltaClass, formatDelta, formatSpeedKph } from "../../shared/format";
import type { CornerDelta, LapComparison } from "../../shared/types";

interface Props {
  comparison: LapComparison;
  /** One lap on its own: times without a comparison. */
  solo: boolean;
  selected: number | null;
  onSelect: (corner: CornerDelta) => void;
  onHover: (pct: number | null) => void;
}

function cornerTime(ms: number | null): string {
  return ms == null || !Number.isFinite(ms) || ms < 0 ? "—" : (ms / 1000).toFixed(3);
}

/** "12 m later" / "8 m earlier" / "same". */
function metres(m: number | null): string {
  if (m == null) return "—";
  const r = Math.round(m);
  if (Math.abs(r) < 2) return "same";
  return `${Math.abs(r)} m ${r > 0 ? "later" : "earlier"}`;
}

/** Every corner with its full numbers; clicking one selects it. */
export function CornerTable({ comparison, solo, selected, onSelect, onHover }: Props) {
  const [byLoss, setByLoss] = useState(false);
  const corners = comparison.corners;
  const traffic = solo ? comparison.referenceTraffic : comparison.candidateTraffic;
  const rows = useMemo(
    () => (byLoss ? [...corners].sort((a, b) => b.timeDeltaMs - a.timeDeltaMs) : corners),
    [corners, byLoss],
  );

  if (corners.length === 0) return <p className="muted">No corners detected on lap B.</p>;

  return (
    <div className="corner-analysis">
      {comparison.timing === "estimated" ? (
        <p className="muted small">
          Imported before lap timing was stored, so corner times are estimated from speed. Re-import
          the session for exact numbers.
        </p>
      ) : null}
      {solo ? null : (
        <label className="lap-filter">
          <input type="checkbox" checked={byLoss} onChange={(e) => setByLoss(e.target.checked)} />
          Biggest loss first
        </label>
      )}
      <table className="data-table corner-table">
        <thead>
          <tr>
            <th title="Detected from lap B's speed; may not match official turn numbers">Corner</th>
            {solo ? null : <th className="num">A</th>}
            <th className="num">B</th>
            {solo ? (
              <th className="num">Min km/h</th>
            ) : (
              <>
                <th className="num">Δ</th>
                <th className="num">Entry Δ</th>
                <th className="num">Exit Δ</th>
                <th className="num">Brake vs B</th>
                <th className="num">Min km/h A / B</th>
                <th className="num">Throttle vs B</th>
              </>
            )}
          </tr>
        </thead>
        <tbody>
          {rows.map((c) => (
            <tr
              key={c.number}
              className={selected === c.number ? "selected" : undefined}
              onMouseEnter={() => onHover(c.apexPct)}
              onMouseLeave={() => onHover(null)}
              onClick={() => onSelect(c)}
            >
              <td>
                <button type="button" className="home-link">
                  C{c.number}
                </button>
                <span className="muted corner-pos"> {(c.apexPct * 100).toFixed(0)}%</span>
                {traffic.some((t) => t.distPct >= c.entryPct && t.distPct <= c.exitPct) ? (
                  <span className="pill traffic">traffic</span>
                ) : null}
              </td>
              {solo ? null : <td className="num">{cornerTime(c.candidateTimeMs)}</td>}
              <td className="num">{cornerTime(c.referenceTimeMs)}</td>
              {solo ? (
                <td className="num">{formatSpeedKph(c.referenceMinSpeed)}</td>
              ) : (
                <>
                  <td className={`num ${deltaClass(c.timeDeltaMs)}`}>{formatDelta(c.timeDeltaMs)}</td>
                  <td className={`num ${deltaClass(c.entryDeltaMs)}`}>
                    {formatDelta(c.entryDeltaMs)}
                  </td>
                  <td className={`num ${deltaClass(c.exitDeltaMs)}`}>
                    {formatDelta(c.exitDeltaMs)}
                  </td>
                  <td className="num">{metres(c.brakePointDeltaM)}</td>
                  <td className="num">
                    {formatSpeedKph(c.candidateMinSpeed)} / {formatSpeedKph(c.referenceMinSpeed)}
                  </td>
                  <td className="num">{metres(c.throttlePointDeltaM)}</td>
                </>
              )}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

/** Sector times for both laps, or B alone. */
export function SectorTable({ comparison, solo }: { comparison: LapComparison; solo: boolean }) {
  if (comparison.sectorDeltas.length === 0) {
    return <p className="muted">No sector times for these laps.</p>;
  }
  const time = (ms: number | null) => (ms == null ? "—" : (ms / 1000).toFixed(3));
  return (
    <table className="data-table sector-table">
      <thead>
        <tr>
          <th>Sector</th>
          {solo ? null : <th className="num">A</th>}
          <th className="num">B</th>
          {solo ? null : <th className="num">Δ</th>}
        </tr>
      </thead>
      <tbody>
        {comparison.sectorDeltas.map((s) => (
          <tr key={s.sectorNum}>
            <td>S{s.sectorNum}</td>
            {solo ? null : <td className="num">{time(s.candidateMs)}</td>}
            <td className="num">{time(s.referenceMs)}</td>
            {solo ? null : (
              <td className={`num ${deltaClass(s.deltaMs)}`}>{formatDelta(s.deltaMs)}</td>
            )}
          </tr>
        ))}
      </tbody>
    </table>
  );
}
