import { useMemo } from "react";
import { formatLapTime } from "../../shared/format";
import type { LapSummary, PersonalBest } from "../../shared/types";
import { groupBests, lapMark, lapNote, sectorMark, type BestMark } from "./lapMarks";

interface Props {
  laps: LapSummary[];
  pb: PersonalBest | null;
  candidateLapId: number | null;
  referenceLapId: number | null;
  /** Fill the armed slot. */
  onPick: (id: number) => void;
  onSelectReference: (id: number) => void;
  cleanOnly: boolean;
  onCleanOnly: (v: boolean) => void;
  /** Group by outing (a lap selection) instead of sub-session. */
  groupLabel?: (lap: LapSummary) => { key: string; label: string };
}

interface Group {
  key: string;
  label: string;
  laps: LapSummary[];
}

function markClass(mark: BestMark): string {
  return mark == null ? "" : `best-${mark}`;
}

/** Every lap, one click from the armed comparison slot. */
export function LapRail({
  laps,
  pb,
  candidateLapId,
  referenceLapId,
  onPick,
  onSelectReference,
  cleanOnly,
  onCleanOnly,
  groupLabel,
}: Props) {
  // Bests come from every lap, so filtering the list can't change the colors.
  const groups = useMemo(() => {
    const out: Group[] = [];
    for (const lap of laps) {
      const { key, label } = groupLabel?.(lap) ?? {
        key: String(lap.sessionNum),
        label: lap.sessionType,
      };
      let group = out.find((g) => g.key === key);
      if (!group) {
        group = { key, label, laps: [] };
        out.push(group);
      }
      group.laps.push(lap);
    }
    return out.map((g) => ({ ...g, bests: groupBests(g.laps) }));
  }, [laps, groupLabel]);

  const shown = (lap: LapSummary) =>
    !cleanOnly || lap.paceEligible || lap.id === candidateLapId || lap.id === referenceLapId;

  return (
    <section className="an-card an-laps" aria-label="Laps">
      <div className="an-card-head an-laps-head">
        <h2 className="section-title">Laps</h2>
        <span className="an-spacer" />
        <label className="lap-filter">
          <input
            type="checkbox"
            checked={cleanOnly}
            onChange={(e) => onCleanOnly(e.target.checked)}
          />
          Clean only
        </label>
      </div>
      <div className="an-laps-legend">
        <span>
          <span className="mark-box session" />
          Session best
        </span>
        <span>
          <span className="mark-box personal" />
          All-time best
        </span>
      </div>
      <div className="an-laps-list">
        {groups.map((g) => (
          <div key={g.key}>
            {groups.length > 1 ? <div className="an-laps-group">{g.label || "Session"}</div> : null}
            {g.laps.filter(shown).map((lap) => {
              const isA = lap.id === candidateLapId;
              const isB = lap.id === referenceLapId;
              const mark = lapMark(lap, g.bests, pb);
              return (
                <button
                  key={lap.id}
                  type="button"
                  className={`an-lap${isA ? " is-a" : ""}${isB ? " is-b" : ""}${
                    lap.paceEligible ? "" : " dim"
                  }`}
                  title="Click to fill the selected slot; right-click or Shift-click to set B"
                  onClick={(e) => (e.shiftKey ? onSelectReference(lap.id) : onPick(lap.id))}
                  onContextMenu={(e) => {
                    e.preventDefault();
                    onSelectReference(lap.id);
                  }}
                >
                  <span className="an-lap-num mono">{lap.lapNumber}</span>
                  <span className="an-lap-badges">
                    {isA ? <span className="slot-badge a">A</span> : null}
                    {isB ? <span className="slot-badge b">B</span> : null}
                  </span>
                  <span className={`mono an-lap-time ${markClass(mark)}`}>
                    {formatLapTime(lap.lapTimeMs)}
                  </span>
                  <span className="an-lap-sectors">
                    {lap.sectors.map((s) => {
                      const m = sectorMark(s, lap, g.bests, pb);
                      return (
                        <span
                          key={s.sectorNum}
                          className={m ?? ""}
                          title={`S${s.sectorNum} ${(s.timeMs / 1000).toFixed(3)}${
                            m === "personal" ? ", all-time best" : m === "session" ? ", session best" : ""
                          }`}
                        />
                      );
                    })}
                  </span>
                  <span className="an-lap-note mono">
                    {lapNote(lap, mark)}
                    {lap.hasTraffic ? (
                      <span className="an-lap-traffic" title="Another car close by on this lap">
                        T
                      </span>
                    ) : null}
                  </span>
                </button>
              );
            })}
          </div>
        ))}
        {laps.some(shown) ? null : <p className="muted an-empty">No clean laps in this session.</p>}
      </div>
    </section>
  );
}
