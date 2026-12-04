import { useCallback, useEffect, useState } from "react";
import {
  getAudioCoachStatus,
  getLiveSnapshot,
  getLiveStatus,
  getSettings,
  onLiveStatus,
  onLiveTelemetry,
  patchSettings,
  startAudioCoach,
  startDemoClock,
  startLiveMonitor,
  stopAudioCoach,
  stopDemoClock,
  stopLiveMonitor,
  testAudioCoach,
} from "../../shared/api";
import {
  deltaClass,
  formatDelta,
  formatLapTime,
  formatLiters,
  formatSpeedKph,
  formatTemp,
} from "../../shared/format";
import { navigateToFeature } from "../../shared/navigation";
import { TierBadges } from "../../shared/TierBadges";
import { showToast } from "../../shared/toast";
import type {
  AppSettings,
  AudioCoachStatus,
  LiveSnapshot,
  LiveStatus,
} from "../../shared/types";
import { useLapTrail } from "../../shared/useLapTrail";
import { coachTestMessage } from "../../shared/voicePacks";
import { useTrackMap } from "../../shared/useTrackMap";
import { hasLiveData } from "../../widgets/format";
import { CoachWidget, TrackMapWidget } from "../../widgets";
import { SessionLeaderboard } from "./SessionLeaderboard";

function stateClass(state: LiveStatus["state"]): string {
  switch (state) {
    case "connected":
      return "live-pill live-pill-ok";
    case "waitingForSession":
    case "reconnecting":
      return "live-pill live-pill-wait";
    case "error":
      return "live-pill live-pill-err";
    default:
      return "live-pill";
  }
}

function stateLabel(state: LiveStatus["state"]): string {
  switch (state) {
    case "connected":
      return "Connected";
    case "waitingForSession":
      return "Waiting";
    case "reconnecting":
      return "Reconnecting";
    case "error":
      return "Error";
    default:
      return "Disconnected";
  }
}

export function LivePage() {
  const [status, setStatus] = useState<LiveStatus>({
    state: "disconnected",
    message: "Live monitor stopped",
  });
  const [snap, setSnap] = useState<LiveSnapshot | null>(null);
  const [running, setRunning] = useState(false);
  const [demoRunning, setDemoRunning] = useState(false);
  const [audioStatus, setAudioStatus] = useState<AudioCoachStatus | null>(null);
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [error, setError] = useState<string | null>(null);

  const refresh = useCallback(async () => {
    try {
      const [liveStatus, snapshot, audio, cfg] = await Promise.all([
        getLiveStatus(),
        getLiveSnapshot().catch(() => null),
        getAudioCoachStatus().catch(() => null),
        getSettings().catch(() => null),
      ]);
      setStatus(liveStatus);
      // The backend always returns a snapshot; before any frame it is all zeros.
      setSnap(liveStatus.state !== "disconnected" && hasLiveData(snapshot) ? snapshot : null);
      setRunning(liveStatus.state !== "disconnected");
      setAudioStatus(audio);
      setSettings(cfg);
    } catch (e) {
      setError(String(e));
    }
  }, []);

  useEffect(() => {
    refresh();
    const unsubs = Promise.all([
      onLiveTelemetry((payload) => {
        setSnap(payload);
        setRunning(true);
      }),
      onLiveStatus((payload) => {
        setStatus(payload);
        setRunning(payload.state !== "disconnected");
        if (payload.state === "disconnected") setSnap(null);
      }),
    ]);
    const audioPoll = setInterval(() => {
      getAudioCoachStatus().then(setAudioStatus).catch(() => undefined);
    }, 2000);
    return () => {
      clearInterval(audioPoll);
      unsubs.then((fns) => fns.forEach((fn) => fn())).catch(() => undefined);
    };
  }, [refresh]);

  const run = async (label: string, fn: () => Promise<void>) => {
    setError(null);
    try {
      await fn();
      await refresh();
    } catch (e) {
      const msg = `${label}: ${String(e)}`;
      setError(msg);
      showToast(msg, "error");
    }
  };

  const toggleAudioSetting = async (key: keyof AppSettings, value: boolean) => {
    try {
      const next = await patchSettings({ [key]: value } as Partial<AppSettings>);
      setSettings(next);
    } catch (e) {
      showToast(`Settings update failed: ${String(e)}`, "error");
    }
  };

  const fieldPace = settings?.overlayLayout?.fieldPaceMode ?? "best";
  const trackMap = useTrackMap(snap?.track);
  const lapTrail = useLapTrail(snap);

  return (
    <div className="live-page">
      <div className="panel live-header-panel">
        <div className="live-header-row">
          <div>
            <h2>Live telemetry</h2>
            <span className="muted">Real-time data from iRacing shared memory</span>
          </div>
          <span className={stateClass(status.state)}>{stateLabel(status.state)}</span>
        </div>
        <p className="live-status-msg">{status.message}</p>
        {!status.message.toLowerCase().includes("mem") && status.state === "disconnected" ? (
          <p className="muted small">
            Tip: set <code>irsdkEnableMem=1</code> in Documents\iRacing\app.ini for live telemetry.
          </p>
        ) : null}

        <div className="btn-row live-actions">
          {!running ? (
            <button type="button" className="btn btn-primary" onClick={() => run("Start live", startLiveMonitor)}>
              Start live monitor
            </button>
          ) : (
            <button type="button" className="btn" onClick={() => run("Stop live", stopLiveMonitor)}>
              Stop live
            </button>
          )}
          {!demoRunning ? (
            <button
              type="button"
              className="btn"
              onClick={() =>
                run("Start demo", async () => {
                  await startDemoClock();
                  setDemoRunning(true);
                })
              }
            >
              Start Demo
            </button>
          ) : (
            <button
              type="button"
              className="btn"
              onClick={() =>
                run("Stop demo", async () => {
                  await stopDemoClock();
                  setDemoRunning(false);
                })
              }
            >
              Stop Demo
            </button>
          )}
        </div>
        {error && <p className="live-error">{error}</p>}
      </div>

      <div className="live-columns">
        <div className="live-main">
          {!snap ? (
            <div className="empty-state panel" style={{ height: "auto", minHeight: 180 }}>
              <p className="muted">
                {running || demoRunning
                  ? "Waiting for telemetry…"
                  : "Start the live monitor (or Demo) to see metrics."}
              </p>
            </div>
          ) : (
            <>
              <div className="panel live-meta">
                <div className="panel-body" style={{ display: "flex", justifyContent: "space-between" }}>
                  <div>
                    <strong>{snap.track || "Live session"}</strong>
                    <span className="muted"> · {snap.car || "—"}</span>
                  </div>
                  <span className="muted">{snap.sessionType}</span>
                </div>
              </div>

              <div className="live-hero">
                <Hero label={`Lap ${snap.lap}`} value={formatLapTime(snap.lapTimeMs)} />
                <Hero
                  label="Δ best"
                  value={formatDelta(snap.deltaToBestMs)}
                  tone={deltaClass(snap.deltaToBestMs)}
                />
                <Hero label="Last" value={formatLapTime(snap.lastLapMs)} />
                <Hero label="Best" value={formatLapTime(snap.bestLapMs)} tone="best-session" />
                <Hero
                  label="Position"
                  value={snap.playerPosition != null ? `P${snap.playerPosition}` : "—"}
                />
                <Hero label="Fuel" value={formatLiters(snap.fuelLevel)} />
              </div>

              <div className="panel">
                <div className="panel-body live-metrics-grid">
                  <Metric label="Speed" value={`${formatSpeedKph(snap.speed)} km/h`} />
                  <Metric
                    label="Class"
                    value={snap.playerClassPosition != null ? `P${snap.playerClassPosition}` : "—"}
                  />
                  <Metric label="Incidents" value={String(snap.incidentCount)} />
                  <Metric label="LF" value={formatTemp(snap.lfTemp)} />
                  <Metric label="RF" value={formatTemp(snap.rfTemp)} />
                  <Metric label="LR" value={formatTemp(snap.lrTemp)} />
                  <Metric label="RR" value={formatTemp(snap.rrTemp)} />
                </div>
              </div>

              <div className="panel">
                <div className="panel-header">
                  <h2>Track map</h2>
                  <span className="muted">{snap.track}</span>
                </div>
                <div className="panel-body">
                  <div className="pw-widget live-trackmap-preview">
                    <TrackMapWidget
                      outline={trackMap}
                      snap={snap}
                      candidateTraces={lapTrail}
                    />
                  </div>
                </div>
              </div>

              <SessionLeaderboard competitors={snap.competitors} />

              <div className="panel">
                <div className="panel-header">
                  <h2>Coach HUD preview</h2>
                </div>
                <div className="panel-body">
                  <div className="pw-widget live-coach-preview">
                    <CoachWidget snap={snap} fieldPaceMode={fieldPace} />
                  </div>
                </div>
              </div>
            </>
          )}
        </div>

        <aside className="live-side">
          <div className="panel">
            <div className="panel-header">
              <h2>Audio coach</h2>
            </div>
            <div className="panel-body">
              <div className="btn-row">
                <button
                  type="button"
                  className="btn btn-primary"
                  onClick={() =>
                    run("Test coach", async () => {
                      const message = coachTestMessage(await testAudioCoach());
                      if (message) showToast(message);
                    })
                  }
                >
                  Test Coach
                </button>
                <button
                  type="button"
                  className="btn"
                  onClick={() =>
                    run(
                      audioStatus?.active ? "Stop coach" : "Start coach",
                      audioStatus?.active ? stopAudioCoach : startAudioCoach,
                    )
                  }
                >
                  {audioStatus?.active ? "Stop coach" : "Start coach"}
                </button>
              </div>
              {audioStatus ? (
                <div className="btn-row">
                  <span className="muted small">Voice: {audioStatus.packName}</span>
                  <TierBadges spotter={audioStatus.spotter} engineer={audioStatus.engineer} />
                </div>
              ) : null}
              {audioStatus?.lastMessage ? (
                <p className="audio-coach-last muted small">
                  <strong>Last spoken:</strong> {audioStatus.lastMessage}
                </p>
              ) : (
                <p className="muted small">No message yet.</p>
              )}
              {settings ? (
                <div className="audio-toggles">
                  <Toggle
                    label="Pack alerts"
                    checked={settings.audioPackAlertsEnabled}
                    onChange={(v) => toggleAudioSetting("audioPackAlertsEnabled", v)}
                  />
                  <Toggle
                    label="Flags"
                    checked={settings.audioFlagsEnabled}
                    onChange={(v) => toggleAudioSetting("audioFlagsEnabled", v)}
                  />
                  <Toggle
                    label="Incidents"
                    checked={settings.audioIncidentsEnabled}
                    onChange={(v) => toggleAudioSetting("audioIncidentsEnabled", v)}
                  />
                  <Toggle
                    label="Pace"
                    checked={settings.audioPaceEnabled}
                    onChange={(v) => toggleAudioSetting("audioPaceEnabled", v)}
                  />
                </div>
              ) : (
                <p className="muted small">Settings unavailable until backend registers.</p>
              )}
            </div>
          </div>

          <div className="panel">
            <div className="panel-header">
              <h2>Overlays</h2>
            </div>
            <div className="panel-body">
              <p className="muted small">
                Monitor windows, the headset HUD and widget placement are on the Overlays page.
              </p>
              <button type="button" className="btn" onClick={() => navigateToFeature("overlays")}>
                Open Overlays
              </button>
            </div>
          </div>
        </aside>
      </div>
    </div>
  );
}

function Hero({ label, value, tone = "" }: { label: string; value: string; tone?: string }) {
  return (
    <div>
      <span className="live-hero-label">{label}</span>
      <span className={`live-hero-value mono ${tone}`}>{value}</span>
    </div>
  );
}

function Metric({ label, value }: { label: string; value: string }) {
  return (
    <div className="fact">
      <span className="fact-label">{label}</span>
      <span className="fact-value">{value}</span>
    </div>
  );
}

function Toggle({
  label,
  checked,
  onChange,
}: {
  label: string;
  checked: boolean;
  onChange: (v: boolean) => void;
}) {
  return (
    <label className="toggle-row">
      <input type="checkbox" checked={checked} onChange={(e) => onChange(e.target.checked)} />
      <span>{label}</span>
    </label>
  );
}
