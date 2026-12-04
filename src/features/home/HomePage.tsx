import { useCallback, useEffect, useMemo, useState } from "react";
import {
  getSession,
  listPersonalBests,
  listSessions,
  onImportComplete,
  sessionDebrief,
} from "../../shared/api";
import { openSessionInAnalyze } from "../../shared/analyzeOpen";
import { describeCorner, evidenceFromDebrief } from "../../shared/cornerText";
import {
  formatDate,
  formatLapTime,
  formatLiters,
  formatShortDate,
  formatShortDelta,
} from "../../shared/format";
import { navigateToFeature } from "../../shared/navigation";
import { byNewest } from "../../shared/sessionPicker";
import { showToast } from "../../shared/toast";
import type {
  DebriefCorner,
  PersonalBest,
  SessionDebrief,
  SessionDetail,
  SessionSummary,
} from "../../shared/types";
import { classifySessionKind } from "../analyze/deltaColor";
import { computeSessionStats } from "../analyze/sessionStats";
import { useImportActions } from "../analyze/useImportActions";
import { bestLapNote, findPersonalBest, medianFuel, newestSession, trendPoints } from "./homeStats";
import { ReadyPanel } from "./ReadyPanel";

const RECENT_COUNT = 5;
const BESTS_COUNT = 8;
const DEBRIEF_COUNT = 3;
/** Losses this small aren't worth a line. */
const DEBRIEF_MIN_LOSS_MS = 20;

function openInAnalyze(
  sessionId: number,
  lapId: number | null = null,
  focusPct: number | null = null,
) {
  openSessionInAnalyze(sessionId, lapId, focusPct);
  navigateToFeature("analyze");
}

export function HomePage() {
  const [sessions, setSessions] = useState<SessionSummary[] | null>(null);
  const [bests, setBests] = useState<PersonalBest[]>([]);

  const refresh = useCallback(async () => {
    try {
      const [nextSessions, nextBests] = await Promise.all([
        listSessions(),
        listPersonalBests().catch(() => []),
      ]);
      setSessions(nextSessions);
      setBests(nextBests);
    } catch (e) {
      setSessions([]);
      showToast(`Failed to load sessions: ${String(e)}`, "error");
    }
  }, []);

  useEffect(() => {
    refresh();
    const unlisten = onImportComplete(() => void refresh());
    return () => {
      unlisten.then((fn) => fn()).catch(() => undefined);
    };
  }, [refresh]);

  const latest = useMemo(() => newestSession(sessions ?? []), [sessions]);
  const recent = useMemo(
    () => [...(sessions ?? [])].sort(byNewest).slice(0, RECENT_COUNT),
    [sessions],
  );

  if (sessions == null) return <div className="loading">Loading…</div>;

  return (
    <div className="home-page">
      <div className="home-row">
        {latest ? (
          <LastSession
            key={latest.id}
            session={latest}
            pb={findPersonalBest(bests, latest)}
          />
        ) : (
          <NoSessions />
        )}
        <ReadyPanel />
      </div>
      {latest ? (
        <div className="home-row">
          <PersonalBests bests={bests} />
          <RecentSessions sessions={recent} />
        </div>
      ) : null}
    </div>
  );
}

function NoSessions() {
  const { busy, handleImport, handleScan } = useImportActions();
  return (
    <section className="home-card home-main">
      <h2 className="home-track">No sessions yet</h2>
      <p className="muted">
        Import an iRacing <code>.ibt</code> file, or scan your telemetry folder. Record telemetry in
        the sim with <kbd>Alt L</kbd>.
      </p>
      <div className="btn-row">
        <button type="button" className="btn btn-primary" onClick={handleImport} disabled={busy}>
          Import IBT
        </button>
        <button type="button" className="btn" onClick={handleScan} disabled={busy}>
          Scan folder
        </button>
      </div>
    </section>
  );
}

function LastSession({ session, pb }: { session: SessionSummary; pb: PersonalBest | null }) {
  const [detail, setDetail] = useState<SessionDetail | null>(null);
  const [debrief, setDebrief] = useState<SessionDebrief | null | "loading" | "failed">("loading");

  useEffect(() => {
    let active = true;
    getSession(session.id)
      .then((d) => active && setDetail(d))
      .catch(() => undefined);
    sessionDebrief(session.id)
      .then((d) => active && setDebrief(d))
      .catch(() => active && setDebrief("failed"));
    return () => {
      active = false;
    };
  }, [session.id]);

  const laps = useMemo(() => detail?.laps ?? [], [detail]);
  const stats = useMemo(() => computeSessionStats(laps), [laps]);
  const fuel = useMemo(() => medianFuel(laps), [laps]);
  const cleanLaps = laps.filter((l) => l.paceEligible).length;
  const note = bestLapNote(session, pb);
  const onTable =
    session.bestLapMs != null && stats.theoreticalBestMs != null
      ? session.bestLapMs - stats.theoreticalBestMs
      : null;

  return (
    <section className="home-card home-main" aria-label="Last session">
      <div className="home-last-head">
        <div>
          <div className="home-eyebrow">Last session · {formatDate(session.sessionDate)}</div>
          <h2 className="home-track">{session.track || "Unknown track"}</h2>
          <div className="home-sub">
            {[
              session.car,
              session.sessionType,
              `${session.lapCount} laps${detail ? `, ${cleanLaps} clean` : ""}`,
            ]
              .filter(Boolean)
              .join(" · ")}
          </div>
        </div>
        <button
          type="button"
          className="btn home-open"
          onClick={() => openInAnalyze(session.id)}
        >
          Open in Analyze
        </button>
      </div>

      <div className="home-tiles">
        <Tile
          label="Best lap"
          value={formatLapTime(session.bestLapMs)}
          tone={note?.kind === "newBest" || note?.kind === "first" ? "best-personal" : "best-session"}
          note={
            note == null
              ? "No pace-eligible lap"
              : note.kind === "first"
                ? "First session here in this car"
                : note.kind === "newBest"
                  ? `New personal best, ${formatDeltaText(-note.gainMs)}`
                  : `${formatDeltaText(note.gapMs)} off your best`
          }
        />
        <Tile
          label="Theoretical best"
          value={formatLapTime(stats.theoreticalBestMs)}
          tone="best-session"
          note={onTable == null ? "Needs full sector times" : `${(onTable / 1000).toFixed(3)} s in hand`}
        />
        <Tile
          label="Consistency"
          value={stats.consistencyMs == null ? "—" : `±${(stats.consistencyMs / 1000).toFixed(2)} s`}
          note={
            stats.consistencyMs == null
              ? "Needs two clean laps"
              : `Spread over ${stats.paceLapCount} clean laps`
          }
        />
        <Tile label="Fuel" value={formatLiters(fuel)} note="Per lap, median of clean laps" />
      </div>

      <div>
        <h3 className="section-title">Where the time went</h3>
        <Debrief debrief={debrief} sessionId={session.id} />
      </div>
    </section>
  );
}

function formatDeltaText(ms: number): string {
  return `${ms < 0 ? "−" : "+"}${(Math.abs(ms) / 1000).toFixed(3)}`;
}

function Tile({
  label,
  value,
  note,
  tone = "",
}: {
  label: string;
  value: string;
  note: string;
  tone?: string;
}) {
  return (
    <div className="home-tile">
      <span className="home-eyebrow">{label}</span>
      <span className={`home-tile-value mono ${value === "—" ? "" : tone}`}>{value}</span>
      <span className="home-tile-note">{note}</span>
    </div>
  );
}

function Debrief({
  debrief,
  sessionId,
}: {
  debrief: SessionDebrief | null | "loading" | "failed";
  sessionId: number;
}) {
  if (debrief === "loading") return <p className="muted small">Reading your laps…</p>;
  if (debrief === "failed") return <p className="muted small">The debrief could not be loaded.</p>;
  const losses = (debrief?.corners ?? []).filter((c) => c.lossMs >= DEBRIEF_MIN_LOSS_MS);
  if (!debrief || debrief.corners.length === 0) {
    return <p className="muted small">Needs two clean laps in the same session to compare.</p>;
  }
  if (losses.length === 0) {
    return <p className="muted small">Your typical lap matches your best through every corner.</p>;
  }
  const shown = losses.slice(0, DEBRIEF_COUNT);
  const worst = shown[0].lossMs;
  return (
    <>
      <p className="muted small">
        {shown[0].lapCount === 1
          ? "Your other clean lap against your best, biggest loss first. "
          : `Your typical clean lap (median of ${shown[0].lapCount}) against your best, biggest loss first. `}
        Corners are numbered as detected, so they may differ from the official turn numbers.
      </p>
      <div className="home-debrief">
        {shown.map((c) => (
          <DebriefRow key={c.number} corner={c} worst={worst} sessionId={sessionId} />
        ))}
      </div>
    </>
  );
}

function DebriefRow({
  corner,
  worst,
  sessionId,
}: {
  corner: DebriefCorner;
  worst: number;
  sessionId: number;
}) {
  return (
    <button
      type="button"
      className="home-debrief-row"
      onClick={() => openInAnalyze(sessionId, null, corner.apexPct)}
    >
      <span className="home-debrief-name">Corner {corner.number}</span>
      <span className="mono slow">{formatShortDelta(corner.lossMs)}</span>
      <span className="home-debrief-bar" aria-hidden>
        <span style={{ width: `${Math.max(4, (corner.lossMs / worst) * 100)}%` }} />
      </span>
      <span>{describeCorner(evidenceFromDebrief(corner))}</span>
    </button>
  );
}

function PersonalBests({ bests }: { bests: PersonalBest[] }) {
  return (
    <section className="home-card home-main" aria-label="Personal bests">
      <div className="home-card-head">
        <h2 className="section-title">Personal bests</h2>
        <span className="muted small">Trend shows the best lap per session; lower is faster</span>
      </div>
      {bests.length === 0 ? (
        <p className="muted">No pace-eligible laps yet.</p>
      ) : (
        <div className="home-table-scroll">
          <table className="home-bests">
            <thead>
              <tr>
                <th>Track and car</th>
                <th>Best</th>
                <th>Theoretical</th>
                <th>Trend</th>
                <th className="end">Sessions</th>
              </tr>
            </thead>
            <tbody>
              {bests.slice(0, BESTS_COUNT).map((b) => (
                <tr key={`${b.track}|${b.car}`}>
                  <td>
                    <button
                      type="button"
                      className="home-link"
                      title="Open the session with this lap"
                      onClick={() => openInAnalyze(b.sessionId, b.lapId)}
                    >
                      {b.track}
                    </button>
                    <span className="muted small block">{b.car || "Unknown car"}</span>
                  </td>
                  <td className="mono best-personal">{formatLapTime(b.bestLapMs)}</td>
                  <td className="mono best-session">{formatLapTime(b.theoreticalMs)}</td>
                  <td>
                    <Trend bests={b} />
                  </td>
                  <td className="mono end">{b.sessions.length}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </section>
  );
}

function Trend({ bests }: { bests: PersonalBest }) {
  const values = bests.sessions.map((s) => s.bestLapMs);
  const points = trendPoints(values, 120, 28);
  const [x, y] = points.split(" ").pop()!.split(",");
  const newestIsBest = values[values.length - 1] === bests.bestLapMs;
  return (
    <svg
      role="img"
      aria-label={`Best lap per session: ${values.map((v) => formatLapTime(v)).join(", ")}`}
      width="120"
      height="28"
      viewBox="0 0 120 28"
    >
      {values.length > 1 ? <polyline className="home-trend" points={points} /> : null}
      <circle className={newestIsBest ? "home-trend-best" : "home-trend-dot"} cx={x} cy={y} r="3" />
    </svg>
  );
}

function RecentSessions({ sessions }: { sessions: SessionSummary[] }) {
  return (
    <section className="home-card home-side" aria-label="Recent sessions">
      <div className="home-card-head">
        <h2 className="section-title">Recent sessions</h2>
        <button type="button" className="home-link small" onClick={() => navigateToFeature("library")}>
          All sessions
        </button>
      </div>
      <div className="home-list">
        {sessions.map((s) => (
          <button
            key={s.id}
            type="button"
            className="home-recent"
            onClick={() => openInAnalyze(s.id)}
          >
            <span className={`home-kind home-kind-${classifySessionKind(s.sessionType)}`} aria-hidden />
            <span className="home-recent-main">
              <span className="home-recent-track">{s.track || "Unknown track"}</span>
              <span className="muted small">
                {[s.sessionType, formatShortDate(s.sessionDate), `${s.lapCount} laps`]
                  .filter(Boolean)
                  .join(" · ")}
              </span>
            </span>
            <span className="mono">{formatLapTime(s.bestLapMs)}</span>
          </button>
        ))}
      </div>
    </section>
  );
}
