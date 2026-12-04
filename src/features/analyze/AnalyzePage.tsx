import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import {
  checkIracingConfig,
  compareLaps,
  getSession,
  listPersonalBests,
  listSessions,
  loadLaps,
  reimportSession,
} from "../../shared/api";
import {
  getAnalyzeOpen,
  openSessionInAnalyze,
  subscribeAnalyzeOpen,
  type AnalyzeOpen,
} from "../../shared/analyzeOpen";
import { formatDate } from "../../shared/format";
import { HeaderSlot } from "../../shared/HeaderSlot";
import { openSessionPicker } from "../../shared/sessionPicker";
import { showToast } from "../../shared/toast";
import type {
  CornerDelta,
  IracingConfigCheck,
  LapComparison,
  LapSummary,
  PersonalBest,
  SessionDetail,
  SetLap,
} from "../../shared/types";
import { useTrackMap } from "../../shared/useTrackMap";
import { findPersonalBest, newestSession } from "../home/homeStats";
import { compareMode } from "./compareMode";
import { ConfigBanner } from "./ConfigBanner";
import { CornerPanel } from "./CornerPanel";
import { CornerTable, SectorTable } from "./CornerTable";
import { FuelTirePanel } from "./FuelTirePanel";
import { InsightsStrip } from "./InsightsStrip";
import { defaultCandidateLap, defaultReferenceLap } from "./lapMarks";
import { LapRail } from "./LapRail";
import { LapSlots, type Slot } from "./LapSlots";
import { LapTable } from "./LapTable";
import { LossStrip } from "./LossStrip";
import { computeSessionStats } from "./sessionStats";
import { FULL_LAP, zoomToCorner, type Range } from "./traceMath";
import { TraceStack } from "./TraceStack";
import { TrackMapPanel } from "./TrackMapPanel";
import { useImportActions } from "./useImportActions";

/** A reference lap that isn't in the open session (the all-time best). */
interface ExternalLap {
  lap: LapSummary;
  sessionDate: string;
}

function outingLabel(rows: SetLap[]) {
  const byId = new Map(rows.map((row) => [row.lap.id, row]));
  return (lap: LapSummary) => {
    const row = byId.get(lap.id);
    const date = row ? formatDate(row.sessionDate) : "";
    return {
      key: `${row?.sessionId ?? 0}:${lap.sessionNum}`,
      label: [date, row?.car ?? "", lap.sessionType].filter(Boolean).join(" · "),
      date,
      car: row?.car ?? "",
      sessionType: lap.sessionType,
    };
  };
}

export function AnalyzePage() {
  const [open, setOpen] = useState<AnalyzeOpen>(() => getAnalyzeOpen());
  const [detail, setDetail] = useState<SessionDetail | null>(null);
  const [rows, setRows] = useState<SetLap[]>([]);
  /** The open request the loaded laps belong to. */
  const [loadedFor, setLoadedFor] = useState<AnalyzeOpen | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [noSessions, setNoSessions] = useState(false);
  const [bests, setBests] = useState<PersonalBest[]>([]);
  const [candidateLapId, setCandidateLapId] = useState<number | null>(null);
  const [referenceLapId, setReferenceLapId] = useState<number | null>(null);
  const [external, setExternal] = useState<ExternalLap | null>(null);
  const [reimporting, setReimporting] = useState(false);

  useEffect(() => subscribeAnalyzeOpen(() => setOpen(getAnalyzeOpen())), []);

  // Nothing asked for: start on the session driven last.
  useEffect(() => {
    if (open.kind !== "empty") return;
    let active = true;
    listSessions()
      .then((sessions) => {
        if (!active) return;
        const newest = newestSession(sessions);
        if (newest) openSessionInAnalyze(newest.id);
        else setNoSessions(true);
      })
      .catch((e) => active && setLoadError(String(e)));
    return () => {
      active = false;
    };
  }, [open.kind]);

  useEffect(() => {
    if (open.kind === "empty") return;
    let active = true;
    setLoadError(null);
    const apply = (laps: LapSummary[], wanted: number | null) => {
      const ref = defaultReferenceLap(laps);
      const asked = laps.find((l) => l.id === wanted) ?? null;
      setReferenceLapId(ref?.id ?? null);
      setCandidateLapId((asked ?? defaultCandidateLap(laps, ref))?.id ?? null);
      setExternal(null);
      setLoadedFor(open);
    };
    const load =
      open.kind === "session"
        ? getSession(open.sessionId).then((d) => {
            if (!active) return;
            setRows([]);
            setDetail(d);
            apply(d?.laps ?? [], open.candidateLapId);
          })
        : loadLaps(open.lapIds).then((next) => {
            if (!active) return;
            setDetail(null);
            setRows(next);
            apply(
              next.map((r) => r.lap),
              null,
            );
          });
    load.catch((e) => {
      if (!active) return;
      setLoadError(String(e));
      showToast(`Failed to load laps: ${String(e)}`, "error");
    });
    listPersonalBests()
      .then((b) => active && setBests(b))
      .catch(() => undefined);
    return () => {
      active = false;
    };
  }, [open]);

  const laps = useMemo(
    () => (open.kind === "selection" ? rows.map((r) => r.lap) : (detail?.laps ?? [])),
    [open.kind, rows, detail],
  );
  const groupLabel = useMemo(
    () => (open.kind === "selection" ? outingLabel(rows) : undefined),
    [open.kind, rows],
  );
  const pb = useMemo(
    () => (detail ? findPersonalBest(bests, detail.session) : null),
    [bests, detail],
  );

  const selectReference = useCallback((id: number) => {
    setExternal(null);
    setReferenceLapId(id);
  }, []);

  const selectPersonalBest = useCallback(async () => {
    if (!pb) return;
    if (laps.some((l) => l.id === pb.lapId)) {
      selectReference(pb.lapId);
      return;
    }
    try {
      const [row] = await loadLaps([pb.lapId]);
      if (!row) throw new Error("lap not found");
      setExternal({ lap: row.lap, sessionDate: row.sessionDate });
      setReferenceLapId(row.lap.id);
    } catch (e) {
      showToast(`Could not load your all-time best: ${String(e)}`, "error");
    }
  }, [pb, laps, selectReference]);

  const handleReimport = async (sessionId: number) => {
    setReimporting(true);
    try {
      openSessionInAnalyze(await reimportSession(sessionId));
      showToast("Session re-imported with the latest analysis.", "success");
    } catch (e) {
      showToast(String(e), "error");
    } finally {
      setReimporting(false);
    }
  };

  const selection = open.kind === "selection" ? open : null;
  const track = selection ? selection.track : (detail?.session.track ?? "");
  const title = selection
    ? selection.name.trim() || "Selection"
    : detail?.session.track || (open.kind === "session" ? "Unknown track" : "Choose a session");
  const subtitle = selection
    ? `${selection.track} · ${laps.length} laps`
    : detail
      ? [detail.session.car, sessionTypes(detail), formatDate(detail.session.sessionDate)]
          .filter(Boolean)
          .join(" · ")
      : "";

  let body: ReactNode;
  if (loadError) {
    body = <Message title="Could not load these laps" text={loadError} />;
  } else if (noSessions) {
    body = <NoSessions />;
  } else if (loadedFor !== open) {
    body = <div className="loading">Loading laps…</div>;
  } else if (laps.length === 0) {
    body = <Message title="No laps here" text="Choose another session with Ctrl K." />;
  } else {
    body = (
      <Workspace
        key={open.kind === "empty" ? 0 : open.openSeq}
        laps={laps}
        track={track}
        pb={pb}
        wholeSession={selection == null}
        groupLabel={groupLabel}
        candidate={laps.find((l) => l.id === candidateLapId) ?? null}
        reference={
          laps.find((l) => l.id === referenceLapId) ??
          (external?.lap.id === referenceLapId ? external.lap : null)
        }
        referenceDate={external?.lap.id === referenceLapId ? external.sessionDate : null}
        focusPct={open.kind === "session" ? (open.focusPct ?? null) : null}
        onSelectCandidate={setCandidateLapId}
        onSelectReference={selectReference}
        onPersonalBest={() => void selectPersonalBest()}
      />
    );
  }

  return (
    <>
      <HeaderSlot side="left">
        <button
          type="button"
          className="an-session"
          onClick={openSessionPicker}
          title={detail ? `${detail.session.ibtPath}\nClick to switch session` : "Switch session"}
        >
          <span className="an-session-text">
            <span className="an-session-title">{title}</span>
            <span className="an-session-sub">{subtitle}</span>
          </span>
          <svg
            aria-hidden
            width="16"
            height="16"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            strokeWidth="2"
          >
            <path d="M6 9l6 6 6-6" />
          </svg>
        </button>
        <span className="an-session-hint">
          Switch session <kbd>Ctrl K</kbd>
        </span>
      </HeaderSlot>
      {detail ? (
        <HeaderSlot side="actions">
          <button
            type="button"
            className="btn"
            disabled={reimporting}
            title="Re-analyze this session's IBT with the latest analysis"
            onClick={() => void handleReimport(detail.session.id)}
          >
            {reimporting ? "Re-importing…" : "Re-import"}
          </button>
        </HeaderSlot>
      ) : null}
      {body}
    </>
  );
}

function sessionTypes(detail: SessionDetail): string {
  return [...new Set(detail.laps.map((l) => l.sessionType).filter(Boolean))].join(" → ");
}

function Message({ title, text }: { title: string; text: string }) {
  return (
    <div className="empty-state">
      <h2>{title}</h2>
      <p className="muted">{text}</p>
    </div>
  );
}

function NoSessions() {
  const { busy, handleImport, handleScan } = useImportActions();
  const [config, setConfig] = useState<IracingConfigCheck | null>(null);

  useEffect(() => {
    checkIracingConfig().then(setConfig).catch(() => undefined);
  }, []);

  return (
    <div className="empty-state">
      <h2>No sessions yet</h2>
      <p className="muted">Import an IBT, or scan your telemetry folder.</p>
      {config && !config.diskEnabled ? (
        <p className="muted">
          Tip: set <code>irsdkEnableDisk=1</code> in <code>Documents\iRacing\app.ini</code> to record
          IBT files.
        </p>
      ) : null}
      <div className="empty-actions">
        <button type="button" className="btn" onClick={handleScan} disabled={busy}>
          Scan folder
        </button>
        <button type="button" className="btn btn-primary" onClick={handleImport} disabled={busy}>
          Import IBT
        </button>
      </div>
    </div>
  );
}

/** Compare the chosen laps; B alone is compared with itself to reuse one pipeline. */
function useComparison(candidate: LapSummary | null, reference: LapSummary | null) {
  const [state, setState] = useState<{ comparison: LapComparison | null; error: string | null }>({
    comparison: null,
    error: null,
  });
  const referenceId = reference?.id ?? null;
  const candidateId = candidate?.id ?? referenceId;

  useEffect(() => {
    if (referenceId == null || candidateId == null) {
      setState({ comparison: null, error: null });
      return;
    }
    let active = true;
    compareLaps(candidateId, referenceId)
      .then((comparison) => active && setState({ comparison, error: null }))
      .catch((e) => active && setState({ comparison: null, error: String(e) }));
    return () => {
      active = false;
    };
  }, [candidateId, referenceId]);

  const { comparison } = state;
  const fresh =
    comparison?.candidateLapId === candidateId && comparison?.referenceLapId === referenceId;
  return { comparison: fresh ? comparison : null, error: state.error };
}

interface WorkspaceProps {
  laps: LapSummary[];
  track: string;
  pb: PersonalBest | null;
  /** One whole session, rather than laps picked from several. */
  wholeSession: boolean;
  groupLabel?: ReturnType<typeof outingLabel>;
  candidate: LapSummary | null;
  reference: LapSummary | null;
  referenceDate: string | null;
  /** Corner to open on, as a lap fraction. */
  focusPct: number | null;
  onSelectCandidate: (id: number) => void;
  onSelectReference: (id: number) => void;
  onPersonalBest: () => void;
}

function Workspace({
  laps,
  track,
  pb,
  wholeSession,
  groupLabel,
  candidate,
  reference,
  referenceDate,
  focusPct,
  onSelectCandidate,
  onSelectReference,
  onPersonalBest,
}: WorkspaceProps) {
  const [armed, setArmed] = useState<Slot>("a");
  const [cleanOnly, setCleanOnly] = useState(false);
  const [moreColumns, setMoreColumns] = useState(false);
  const [view, setView] = useState<Range>(FULL_LAP);
  /** Lap fraction under the pointer, shared by traces and map. */
  const [cursor, setCursor] = useState<number | null>(null);
  const [mapFocus, setMapFocus] = useState<{ pct: number; seq: number } | null>(null);
  /** Apex of the chosen corner; corner numbers can shift between comparisons. */
  const [chosenApex, setChosenApex] = useState<number | null>(focusPct);
  const pendingFocus = useRef(focusPct);

  const outline = useTrackMap(track);
  const stats = useMemo(() => computeSessionStats(laps), [laps]);
  const sessionBest = useMemo(() => defaultReferenceLap(laps), [laps]);
  const { comparison, error } = useComparison(candidate, reference);
  const solo = compareMode(candidate, reference) === "solo";
  const comparing = !solo && candidate != null && reference != null;

  const corners = useMemo(() => comparison?.corners ?? [], [comparison]);
  const corner = useMemo(() => pickCorner(corners, chosenApex), [corners, chosenApex]);

  const selectCorner = useCallback((c: CornerDelta) => {
    setChosenApex(c.apexPct);
    setView(zoomToCorner(c.entryPct, c.exitPct));
    setMapFocus((prev) => ({ pct: c.apexPct, seq: (prev?.seq ?? 0) + 1 }));
  }, []);

  useEffect(() => {
    if (pendingFocus.current == null || corners.length === 0) return;
    const target = pickCorner(corners, pendingFocus.current);
    pendingFocus.current = null;
    if (target) selectCorner(target);
  }, [corners, selectCorner]);

  const pick = (id: number) => (armed === "a" ? onSelectCandidate(id) : onSelectReference(id));
  const noPaceFlags =
    wholeSession && !laps.some((l) => l.paceEligible) && laps.every((l) => l.deltaBestOk === null);
  const traffic =
    corner != null &&
    (comparison?.candidateTraffic ?? []).some(
      (t) => t.distPct >= corner.entryPct && t.distPct <= corner.exitPct,
    );
  // The scatter stays inside one sub-session; an outside reference borrows A's.
  const scatterSession = !wholeSession
    ? undefined
    : referenceDate != null
      ? candidate?.sessionNum
      : reference?.sessionNum;

  return (
    <div className="an-grid">
      <div className="an-col an-col-laps">
        <LapRail
          laps={laps}
          pb={pb}
          candidateLapId={candidate?.id ?? null}
          referenceLapId={reference?.id ?? null}
          onPick={pick}
          onSelectReference={onSelectReference}
          cleanOnly={cleanOnly}
          onCleanOnly={setCleanOnly}
          groupLabel={groupLabel}
        />
      </div>

      <div className="an-col an-col-main">
        <LapSlots
          candidate={candidate}
          reference={reference}
          referenceDate={referenceDate}
          pb={pb}
          sessionBest={sessionBest}
          theoreticalMs={stats.theoreticalBestMs}
          armed={armed}
          onArm={setArmed}
          onSessionBest={() => sessionBest && onSelectReference(sessionBest.id)}
          onPersonalBest={onPersonalBest}
        />
        {noPaceFlags ? <ConfigBanner /> : null}
        {reference == null ? (
          <p className="muted an-empty">Select slot B, then click the lap to compare against.</p>
        ) : error ? (
          <p className="slow an-empty">Compare failed: {error}</p>
        ) : !comparison ? (
          <p className="muted an-empty">Comparing…</p>
        ) : (
          <>
            {comparing ? (
              <LossStrip
                corners={corners}
                estimated={comparison.timing === "estimated"}
                selected={corner?.number ?? null}
                onSelect={selectCorner}
                onHover={setCursor}
              />
            ) : null}
            {comparison.timing == null ? (
              <p className="muted an-empty">
                Not enough trace data on {solo ? "this lap" : "these laps"} to time corners.
              </p>
            ) : null}
            <TraceStack
              comparison={comparison}
              solo={solo}
              labelA={candidate ? `Lap ${candidate.lapNumber}` : ""}
              labelB={`Lap ${reference.lapNumber}`}
              view={view}
              onView={setView}
              cursor={cursor}
              onCursor={setCursor}
            />
            <details className="an-card an-more">
              <summary>All corners and sectors</summary>
              <SectorTable comparison={comparison} solo={solo} />
              <CornerTable
                comparison={comparison}
                solo={solo}
                selected={corner?.number ?? null}
                onSelect={selectCorner}
                onHover={setCursor}
              />
            </details>
          </>
        )}
        <details className="an-card an-more">
          <summary>Lap details</summary>
          <label className="lap-filter">
            <input
              type="checkbox"
              checked={moreColumns}
              onChange={(e) => setMoreColumns(e.target.checked)}
            />
            Tire temperatures
          </label>
          <LapTable
            laps={laps}
            candidateLapId={candidate?.id ?? null}
            referenceLapId={reference?.id ?? null}
            onSelectCandidate={onSelectCandidate}
            onSelectReference={onSelectReference}
            paceOnly={cleanOnly}
            showTireTemps={moreColumns}
            deltaHeading={wholeSession ? undefined : "Δ Set"}
            groupLabel={groupLabel}
          />
        </details>
        {wholeSession ? (
          <details className="an-card an-more">
            <summary>Fuel, tires and session notes</summary>
            <InsightsStrip stats={stats} />
            <FuelTirePanel laps={laps} />
          </details>
        ) : null}
      </div>

      <aside className="an-col an-col-side" aria-label="Corner detail">
        <TrackMapPanel
          outline={outline}
          track={track}
          candidate={candidate}
          reference={reference}
          corners={comparing ? corners : NO_CORNERS}
          highlightPct={cursor}
          focus={mapFocus}
        />
        {comparing && corner ? (
          <CornerPanel
            corner={corner}
            laps={laps}
            candidate={candidate}
            reference={reference}
            traffic={traffic}
            sessionNum={scatterSession}
          />
        ) : reference != null && solo ? (
          <p className="muted an-empty">Click another lap to compare it with B.</p>
        ) : null}
      </aside>
    </div>
  );
}

const NO_CORNERS: CornerDelta[] = [];

/** The corner nearest the chosen apex, or the biggest loss when none is chosen. */
function pickCorner(corners: CornerDelta[], apex: number | null): CornerDelta | null {
  if (corners.length === 0) return null;
  return corners.reduce((best, c) =>
    apex == null
      ? c.timeDeltaMs > best.timeDeltaMs
        ? c
        : best
      : Math.abs(c.apexPct - apex) < Math.abs(best.apexPct - apex)
        ? c
        : best,
  );
}
