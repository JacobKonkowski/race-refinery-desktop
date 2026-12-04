import { useCallback, useEffect, useState } from "react";
import {
  buildOpenKneeboardUrl,
  checkVrHudHealth,
  getMonitorOverlayStatus,
  getNativeVrStatus,
  getVrLayerDiagnostics,
  getVrOverlayStatus,
  installVrLayer,
  openVrHudPreview,
  recenterVr,
  startMonitorOverlay,
  startVrOverlay,
  stopMonitorOverlay,
  stopVrOverlay,
  uninstallVrLayer,
} from "../../shared/api";
import { Slider } from "../../shared/Slider";
import { StatusDot } from "../../shared/StatusDot";
import { showToast } from "../../shared/toast";
import {
  defaultOverlayLayout,
  WIDGET_KINDS,
  WIDGET_LABELS,
  type AppSettings,
  type MonitorOverlayStatus,
  type NativeVrStatus,
  type VrLayerDiagnostics,
  type VrOverlayStatus,
  type WidgetPlacement,
} from "../../shared/types";
import { MonitorLayoutEditor } from "./MonitorLayoutEditor";
import { RecenterPanel } from "./RecenterPanel";
import { useOverlaySettings } from "./useOverlaySettings";

const VR_PREVIEW_URL = "http://127.0.0.1:17342/vr";

export function OverlaysPage() {
  const { settings, update, updateWidget, saveNow, flush } = useOverlaySettings();
  const [selected, setSelected] = useState(0);
  const [monitor, setMonitor] = useState<MonitorOverlayStatus | null>(null);
  const [vr, setVr] = useState<VrOverlayStatus | null>(null);
  const [nativeVr, setNativeVr] = useState<NativeVrStatus | null>(null);
  const [layer, setLayer] = useState<VrLayerDiagnostics | null>(null);
  const [hudHealthy, setHudHealthy] = useState<boolean | null>(null);

  const refresh = useCallback(async () => {
    const [m, v, l] = await Promise.all([
      getMonitorOverlayStatus().catch(() => null),
      getVrOverlayStatus().catch(() => null),
      getVrLayerDiagnostics().catch(() => null),
    ]);
    setMonitor(m);
    setVr(v);
    setLayer(l);
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  useEffect(() => {
    if (!vr?.active) {
      setHudHealthy(null);
      setNativeVr(null);
      return;
    }
    let active = true;
    const poll = () => {
      checkVrHudHealth()
        .then((ok) => active && setHudHealthy(ok))
        .catch(() => active && setHudHealthy(false));
      if (vr.mode === "native") {
        getNativeVrStatus()
          .then((s) => active && setNativeVr(s))
          .catch(() => undefined);
      }
    };
    poll();
    const id = setInterval(poll, 3000);
    return () => {
      active = false;
      clearInterval(id);
    };
  }, [vr?.active, vr?.mode]);

  const run = async (label: string, fn: () => Promise<void>) => {
    try {
      await flush();
      await fn();
    } catch (e) {
      showToast(`${label}: ${String(e)}`, "error");
    }
    await refresh();
  };

  if (!settings) return <div className="loading">Loading overlays…</div>;

  const widgets = settings.overlayLayout.widgets;
  const widget = widgets[selected];
  const native = settings.vrMode !== "web";
  const hudUrl = vr?.hudUrl
    ? buildOpenKneeboardUrl(settings, vr.hudUrl.split("?")[0])
    : VR_PREVIEW_URL;

  return (
    <div className="ov-page">
      <div className="ov-col">
        <section className="an-card" aria-label="Widgets">
          <div className="an-card-head">
            <h2 className="section-title">Widgets</h2>
            <span className="muted small">On or off for both your monitor and your headset.</span>
          </div>
          <div className="ov-widgets">
            {WIDGET_KINDS.map((kind, i) => (
              <div key={kind} className={`ov-row${i === selected ? " selected" : ""}`}>
                <label className="toggle-row">
                  <input
                    type="checkbox"
                    checked={widgets[i].enabled}
                    onChange={(e) => updateWidget(i, { enabled: e.target.checked })}
                  />
                  <span>{WIDGET_LABELS[kind]}</span>
                </label>
                <button
                  type="button"
                  className="btn btn-ghost"
                  aria-pressed={i === selected}
                  onClick={() => setSelected(i)}
                >
                  Place
                </button>
              </div>
            ))}
          </div>
        </section>

        <section className="an-card" aria-label="Monitor layout">
          <div className="an-card-head">
            <h2 className="section-title">On your monitor</h2>
            <span className="an-spacer" />
            {monitor?.active ? (
              <button
                type="button"
                className="btn"
                title="Reopen the overlays at their new places"
                onClick={() =>
                  run("Apply layout", async () => {
                    await stopMonitorOverlay();
                    await startMonitorOverlay();
                  })
                }
              >
                Apply layout
              </button>
            ) : null}
            <button
              type="button"
              className="btn btn-primary"
              onClick={() =>
                run(
                  monitor?.active ? "Stop overlays" : "Start overlays",
                  monitor?.active ? stopMonitorOverlay : startMonitorOverlay,
                )
              }
            >
              {monitor?.active ? "Stop overlays" : "Start overlays"}
            </button>
          </div>
          <MonitorLayoutEditor
            widgets={widgets}
            selected={selected}
            onSelect={setSelected}
            onChange={updateWidget}
          />
          <p className="muted small">{monitor?.message ?? "Monitor overlay stopped"}</p>
        </section>
      </div>

      <div className="ov-col">
        <section className="an-card" aria-label="Headset">
          <div className="an-card-head">
            <h2 className="section-title">In your headset</h2>
            <span className="an-spacer" />
            <button
              type="button"
              className="btn btn-primary"
              onClick={() =>
                run(vr?.active ? "Stop HUD" : "Start HUD", vr?.active ? stopVrOverlay : startVrOverlay)
              }
            >
              {vr?.active ? "Stop HUD" : "Start HUD"}
            </button>
          </div>

          <div className="btn-row">
            <span className="muted small settings-inline-label">Mode</span>
            <button
              type="button"
              className={`tab${native ? " active" : ""}`}
              aria-pressed={native}
              onClick={() => update({ vrMode: "native" })}
            >
              Native layer
            </button>
            <button
              type="button"
              className={`tab${!native ? " active" : ""}`}
              aria-pressed={!native}
              onClick={() => update({ vrMode: "web" })}
            >
              Web (browser, OpenKneeboard)
            </button>
          </div>
          <p className="muted small">
            {native
              ? "Draws widgets directly in the headset through the Race Refinery OpenXR layer."
              : "Serves the HUD for a browser or an OpenKneeboard tab."}{" "}
            Takes effect the next time you start the HUD.
          </p>
          {hudHealthy === false ? <p className="slow small">HUD server not responding.</p> : null}

          <VrPlacement
            name={WIDGET_LABELS[WIDGET_KINDS[selected]]}
            widget={widget}
            defaults={defaultOverlayLayout().widgets[selected]}
            onChange={(patch) => updateWidget(selected, patch)}
          />
        </section>

        <section className="an-card" aria-label="OpenXR layer">
          <div className="an-card-head">
            <h2 className="section-title">OpenXR layer</h2>
            <span className="an-spacer" />
            <button
              type="button"
              className="btn"
              onClick={() => run("Install VR layer", installVrLayer)}
            >
              {layer?.registered ? "Reinstall" : "Install"}
            </button>
            {layer?.registered ? (
              <button
                type="button"
                className="btn btn-ghost btn-danger"
                onClick={() => run("Uninstall VR layer", uninstallVrLayer)}
              >
                Uninstall
              </button>
            ) : null}
          </div>
          <p className="ov-status">
            <StatusDot
              tone={
                !layer?.registered ? "off" : layer.ready && layer.issues.length === 0 ? "ok" : "wait"
              }
            />
            {!layer?.registered
              ? "Not installed"
              : layer.ready
                ? "Installed and ready"
                : "Installed, not ready"}
          </p>
          {layer && layer.issues.length > 0 ? (
            <ul className="muted small ov-issues">
              {layer.issues.map((issue) => (
                <li key={issue}>{issue}</li>
              ))}
            </ul>
          ) : null}
          <details className="ov-details">
            <summary>Before your first session</summary>
            <ul className="muted small">
              <li>Turn off RaceLab VR and other OpenXR API layers; two layers fight for the frame.</li>
              <li>Install the layer once, then restart iRacing in OpenXR mode.</li>
              <li>Start the HUD and check that the widgets appear.</li>
            </ul>
          </details>
          <Diagnostics settings={settings} vr={vr} layer={layer} nativeVr={nativeVr} />
        </section>

        <RecenterPanel
          settings={settings}
          saveNow={saveNow}
          onRecenter={() => void run("Recenter", recenterVr)}
        />

        <section className="an-card" aria-label="Browser HUD">
          <div className="an-card-head">
            <h2 className="section-title">Browser HUD</h2>
            <span className="an-spacer" />
            <button
              type="button"
              className="btn"
              onClick={() =>
                run("Open preview", async () => {
                  try {
                    await openVrHudPreview();
                  } catch {
                    window.open(VR_PREVIEW_URL, "_blank", "noopener,noreferrer");
                  }
                })
              }
            >
              Open preview
            </button>
          </div>
          <p className="muted small">
            <code>{hudUrl}</code>
          </p>
        </section>
      </div>
    </div>
  );
}

const meters = (v: number) => `${v >= 0 ? "+" : ""}${v.toFixed(2)} m`;

function VrPlacement({
  name,
  widget,
  defaults,
  onChange,
}: {
  name: string;
  widget: WidgetPlacement;
  defaults: WidgetPlacement;
  onChange: (patch: Partial<WidgetPlacement>) => void;
}) {
  const world = widget.vrLock === "world";
  return (
    <>
      <h3 className="ov-subhead">
        {name}
        {widget.enabled ? "" : " (off)"}
      </h3>
      <div className="btn-row">
        <span className="muted small settings-inline-label">Anchor</span>
        <button
          type="button"
          className={`tab${world ? " active" : ""}`}
          aria-pressed={world}
          onClick={() => onChange({ vrLock: "world" })}
        >
          Fixed in cockpit
        </button>
        <button
          type="button"
          className={`tab${!world ? " active" : ""}`}
          aria-pressed={!world}
          onClick={() => onChange({ vrLock: "head" })}
        >
          Follow head
        </button>
      </div>
      <div className="vr-sliders">
        <Slider
          label="Depth"
          value={widget.vrOffsetZ}
          min={-0.6}
          max={0.8}
          step={0.02}
          format={(v) =>
            v === 0 ? "default" : `${Math.abs(v).toFixed(2)} m ${v > 0 ? "closer" : "farther"}`
          }
          onChange={(v) => onChange({ vrOffsetZ: v })}
        />
        <Slider
          label="Left/right"
          value={widget.vrOffsetX}
          min={-1}
          max={1}
          step={0.02}
          format={meters}
          onChange={(v) => onChange({ vrOffsetX: v })}
        />
        <Slider
          label="Height"
          value={widget.vrOffsetY}
          min={-0.6}
          max={0.6}
          step={0.02}
          format={meters}
          onChange={(v) => onChange({ vrOffsetY: v })}
        />
        <Slider
          label="Tilt"
          value={widget.vrTiltDeg}
          min={-45}
          max={45}
          step={1}
          format={(v) => `${v.toFixed(0)}°`}
          onChange={(v) => onChange({ vrTiltDeg: v })}
        />
        <Slider
          label="Size"
          value={widget.vrScale}
          min={0.25}
          max={1.25}
          step={0.05}
          format={(v) => `${v.toFixed(2)}×`}
          onChange={(v) => onChange({ vrScale: v })}
        />
        <Slider
          label="Opacity"
          value={widget.vrOpacity}
          min={0.2}
          max={1}
          step={0.05}
          format={(v) => `${Math.round(v * 100)}%`}
          onChange={(v) => onChange({ vrOpacity: v })}
        />
      </div>
      <button
        type="button"
        className="btn btn-ghost"
        onClick={() =>
          onChange({
            vrLock: defaults.vrLock,
            vrOffsetX: defaults.vrOffsetX,
            vrOffsetY: defaults.vrOffsetY,
            vrOffsetZ: defaults.vrOffsetZ,
            vrTiltDeg: defaults.vrTiltDeg,
            vrScale: defaults.vrScale,
            vrOpacity: defaults.vrOpacity,
          })
        }
      >
        Reset headset placement
      </button>
      <p className="muted small">
        Changes show in the headset within a frame or two while the HUD is running.
      </p>
    </>
  );
}

function Diagnostics({
  settings,
  vr,
  layer,
  nativeVr,
}: {
  settings: AppSettings;
  vr: VrOverlayStatus | null;
  layer: VrLayerDiagnostics | null;
  nativeVr: NativeVrStatus | null;
}) {
  const yesNo = (v: boolean | undefined) => (v == null ? "—" : v ? "yes" : "no");
  const age = nativeVr?.writeAgeMs ?? nativeVr?.lastFrameAgeMs;
  const facts: [string, string][] = [
    ["HUD", vr?.message || "—"],
    ["Mode", vr?.mode || settings.vrMode],
    ["DLL present", yesNo(layer?.dllPresent)],
    ["Compositor", yesNo(nativeVr?.compositorActive)],
    ["Publishing telemetry", yesNo(nativeVr?.telemetryPublishing)],
    ["Last write", age != null ? `${age} ms ago` : "—"],
    ["Overlays drawn", nativeVr ? String(nativeVr.overlayCount) : "—"],
    ["Last error", nativeVr?.lastError || "—"],
  ];
  return (
    <details className="ov-details">
      <summary>Diagnostics</summary>
      <dl className="diag-grid">
        {facts.map(([k, v]) => (
          <div key={k} className="ov-fact">
            <dt>{k}</dt>
            <dd>{v}</dd>
          </div>
        ))}
      </dl>
    </details>
  );
}
