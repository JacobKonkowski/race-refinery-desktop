import { useCallback, useEffect, useState, type ReactNode } from "react";
import {
  checkIracingConfig,
  getAudioCoachStatus,
  getVrLayerDiagnostics,
  installVrLayer,
  startLiveMonitor,
} from "../../shared/api";
import { navigateToFeature } from "../../shared/navigation";
import { StatusDot } from "../../shared/StatusDot";
import { showToast } from "../../shared/toast";
import type { AudioCoachStatus, IracingConfigCheck, VrLayerDiagnostics } from "../../shared/types";
import {
  liveStatusLabel,
  liveStatusTone,
  useLiveStatus,
  type StatusTone,
} from "../../shared/useLiveStatus";

/** Everything worth checking before going on track. */
export function ReadyPanel() {
  const live = useLiveStatus();
  const [config, setConfig] = useState<IracingConfigCheck | null>(null);
  const [vr, setVr] = useState<VrLayerDiagnostics | null>(null);
  const [voice, setVoice] = useState<AudioCoachStatus | null>(null);
  const [busy, setBusy] = useState(false);

  const refreshVr = useCallback(
    () => getVrLayerDiagnostics().then(setVr).catch(() => setVr(null)),
    [],
  );

  useEffect(() => {
    checkIracingConfig().then(setConfig).catch(() => undefined);
    getAudioCoachStatus().then(setVoice).catch(() => undefined);
    void refreshVr();
  }, [refreshVr]);

  const run = async (label: string, fn: () => Promise<void>) => {
    setBusy(true);
    try {
      await fn();
    } catch (e) {
      showToast(`${label}: ${String(e)}`, "error");
    } finally {
      setBusy(false);
    }
  };

  const liveOff = live == null || live.state === "disconnected";

  return (
    <section className="home-card home-side" aria-label="Ready to drive">
      <h2 className="section-title">Ready to drive</h2>
      <div className="home-list">
        <Row
          tone={liveStatusTone(live)}
          title={liveStatusLabel(live)}
          note={liveOff ? "Start it for live timing and the coach." : live.message}
          action={
            liveOff ? (
              <button
                type="button"
                className="btn"
                disabled={busy}
                onClick={() => run("Start live", startLiveMonitor)}
              >
                Start
              </button>
            ) : null
          }
        />
        {config ? (
          <Row
            tone={config.diskEnabled ? "ok" : "wait"}
            title="Telemetry recording"
            note={
              config.diskEnabled
                ? "Enabled in app.ini"
                : "Set irsdkEnableDisk=1 in Documents\\iRacing\\app.ini"
            }
          />
        ) : null}
        {config ? (
          <Row tone="ok" title="Auto-import" note={`Watching ${config.telemetryDir}`} />
        ) : null}
        {vr ? (
          <Row
            tone={!vr.registered ? "off" : vr.ready && vr.issues.length === 0 ? "ok" : "wait"}
            title="VR layer"
            note={
              !vr.registered
                ? "Not installed"
                : (vr.issues[0] ?? (vr.ready ? "Installed" : "Installed, not ready"))
            }
            action={
              !vr.registered ? (
                <button
                  type="button"
                  className="btn"
                  onClick={() => navigateToFeature("overlays")}
                >
                  Set up
                </button>
              ) : vr.issues.length > 0 ? (
                <button
                  type="button"
                  className="btn"
                  disabled={busy}
                  onClick={() =>
                    run("Reinstall VR layer", async () => {
                      await installVrLayer();
                      await refreshVr();
                    })
                  }
                >
                  Reinstall
                </button>
              ) : null
            }
          />
        ) : null}
        {voice ? (
          <Row
            tone={voice.spotter.recorded >= voice.spotter.total ? "ok" : "wait"}
            title="Voice coach"
            note={`${voice.packName} · Spotter ${voice.spotter.recorded}/${voice.spotter.total} · Engineer ${voice.engineer.recorded}/${voice.engineer.total}`}
          />
        ) : null}
      </div>
    </section>
  );
}

function Row({
  tone,
  title,
  note,
  action,
}: {
  tone: StatusTone;
  title: string;
  note: string;
  action?: ReactNode;
}) {
  return (
    <div className="home-ready">
      <StatusDot tone={tone} />
      <span className="home-ready-main">
        <span className="home-recent-track">{title}</span>
        <span className="muted small home-ready-note" title={note}>
          {note}
        </span>
      </span>
      {action}
    </div>
  );
}
