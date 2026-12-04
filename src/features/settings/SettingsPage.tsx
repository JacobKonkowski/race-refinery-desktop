import { useCallback, useEffect, useRef, useState } from "react";
import {
  getMcpStatus,
  getSettings,
  saveSettings,
  setActiveVoicePack,
  testAudioCoach,
} from "../../shared/api";
import { Slider } from "../../shared/Slider";
import { showToast } from "../../shared/toast";
import { applyTheme, BUILTIN_THEMES, DEFAULT_THEME_ID } from "../../shared/themes";
import type { AppSettings, McpStatus } from "../../shared/types";
import { coachTestMessage } from "../../shared/voicePacks";
import { VoicePackSection } from "./VoicePackSection";

type BoolKey = {
  [K in keyof AppSettings]-?: AppSettings[K] extends boolean | undefined ? K : never;
}[keyof AppSettings];

/** Coach callout categories, in the order drivers usually think about them. */
const COACH_CATEGORIES: { key: BoolKey; label: string }[] = [
  { key: "audioPackAlertsEnabled", label: "Spotter (cars alongside)" },
  { key: "audioPackPrecursorsEnabled", label: "Spotter early warnings" },
  { key: "audioFlagsEnabled", label: "Flags" },
  { key: "audioIncidentsEnabled", label: "Incidents" },
  { key: "audioGapAlertsEnabled", label: "Gaps ahead / behind" },
  { key: "audioPositionCalloutsEnabled", label: "Position changes" },
  { key: "audioPaceEnabled", label: "Lap and sector pace" },
  { key: "audioInvalidLapEnabled", label: "Invalid laps" },
  { key: "audioFuelRaceEnabled", label: "Fuel to finish (races)" },
  { key: "audioStrategyEnabled", label: "Fuel strategy / low fuel" },
  { key: "audioTyreAlertsEnabled", label: "Hot tyres" },
  { key: "audioRaceClockEnabled", label: "Laps / time remaining" },
  { key: "audioPitsOpenEnabled", label: "Pits open" },
  { key: "audioSessionIntroEnabled", label: "Session intro" },
];

export function SettingsPage() {
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [mcpStatus, setMcpStatus] = useState<McpStatus | null>(null);
  const settingsRef = useRef<AppSettings | null>(null);
  const saveTimer = useRef<number | null>(null);

  const refreshMcpStatus = useCallback(() => {
    getMcpStatus()
      .then(setMcpStatus)
      .catch(() => setMcpStatus(null));
  }, []);

  useEffect(() => {
    getSettings()
      .then((s) => {
        settingsRef.current = s;
        setSettings(s);
      })
      .catch((e) => showToast(`Could not load settings: ${String(e)}`, "error"));
    refreshMcpStatus();
    return () => {
      if (saveTimer.current !== null) window.clearTimeout(saveTimer.current);
    };
  }, [refreshMcpStatus]);

  const apply = (next: AppSettings) => {
    settingsRef.current = next;
    setSettings(next);
  };

  /** Write the latest settings to disk once edits (e.g. a slider drag) settle. */
  const scheduleSave = () => {
    if (saveTimer.current !== null) window.clearTimeout(saveTimer.current);
    saveTimer.current = window.setTimeout(() => {
      const latest = settingsRef.current;
      if (!latest) return;
      saveSettings(latest)
        .then(() => refreshMcpStatus())
        .catch((e) => showToast(`Settings save failed: ${String(e)}`, "error"));
    }, 150);
  };

  /** Write a pending edit now instead of waiting for the debounce. */
  const flushSave = useCallback(async () => {
    if (saveTimer.current === null) return;
    window.clearTimeout(saveTimer.current);
    saveTimer.current = null;
    if (settingsRef.current) await saveSettings(settingsRef.current);
  }, []);

  /** The test reads settings from disk, so land any pending edit (e.g. a new pack) first. */
  const testCoach = async () => {
    try {
      await flushSave();
      const message = coachTestMessage(await testAudioCoach());
      if (message) showToast(message);
    } catch (e) {
      showToast(`Coach test failed: ${String(e)}`, "error");
    }
  };

  const update = (patch: Partial<AppSettings>) => {
    const current = settingsRef.current;
    if (!current) return;
    apply({ ...current, ...patch });
    scheduleSave();
  };

  if (!settings) {
    return (
      <div className="settings-page">
        <p className="muted">Loading settings…</p>
      </div>
    );
  }

  const themeId = settings.themeId || DEFAULT_THEME_ID;
  const themeMeta = BUILTIN_THEMES.find((t) => t.id === themeId) ?? BUILTIN_THEMES[0];

  return (
    <div className="settings-page">
      <div className="panel">
        <div className="panel-header">
          <h2>MCP (Cursor)</h2>
        </div>
        <div className="panel-body">
          <label className="toggle-row">
            <input
              type="checkbox"
              checked={Boolean(settings.mcpEnabled)}
              onChange={(e) => update({ mcpEnabled: e.target.checked })}
            />
            <span>Expose local session data to Cursor via MCP</span>
          </label>
          <p className="muted small">
            Off by default. When on, Race Refinery listens only on this PC
            (`127.0.0.1`) with read-only tools — no shared secret, no cloud upload
            from the app. Cursor (or another MCP client) can read your imported
            sessions and lap analysis. Leave off unless you are using it.
          </p>
          {settings.mcpEnabled ? (
            <div className="settings-section">
              <p className="muted small">
                {mcpStatus?.listening && mcpStatus.url
                  ? `Listening at ${mcpStatus.url}`
                  : mcpStatus?.message || "Starting…"}
              </p>
              {mcpStatus?.url ? (
                <>
                  <p className="muted small">Add this to Cursor MCP settings (`~/.cursor/mcp.json`):</p>
                  <pre className="settings-code-block">{`{
  "mcpServers": {
    "race-refinery": {
      "url": "${mcpStatus.url}"
    }
  }
}`}</pre>
                </>
              ) : null}
            </div>
          ) : (
            <p className="muted small">Nothing is listening while this toggle is off.</p>
          )}
        </div>
      </div>

      <div className="panel">
        <div className="panel-header">
          <h2>Appearance</h2>
        </div>
        <div className="panel-body">
          <div className="settings-field">
            <label htmlFor="settings-theme" className="muted small settings-inline-label">
              Theme
            </label>
            <select
              id="settings-theme"
              value={themeId}
              onChange={(e) => {
                const nextId = e.target.value;
                applyTheme(nextId);
                update({ themeId: nextId });
              }}
            >
              {BUILTIN_THEMES.map((t) => (
                <option key={t.id} value={t.id}>
                  {t.name}
                </option>
              ))}
            </select>
          </div>
          <p className="muted small">{themeMeta.description}</p>
          <p className="muted small">
            Applies to Analyze and desktop chrome (including map pedals). Overlay HUD keeps its
            cyan Iron Man look.
          </p>
        </div>
      </div>

      <div className="panel">
        <div className="panel-header">
          <h2>Audio coach</h2>
        </div>
        <div className="panel-body">
          <label className="toggle-row">
            <input
              type="checkbox"
              checked={settings.audioCoachEnabled}
              onChange={(e) => update({ audioCoachEnabled: e.target.checked })}
            />
            <span>Enable the audio coach</span>
          </label>

          <VoicePackSection
            packId={settings.audioCoachPackId}
            flushSave={flushSave}
            onSettings={apply}
            onSelect={(id) => {
              void (async () => {
                try {
                  await flushSave();
                  apply(await setActiveVoicePack(id));
                } catch (e) {
                  showToast(String(e), "error");
                }
              })();
            }}
            onTest={() => void testCoach()}
          />

          <div className="vr-sliders">
            <Slider
              label="Volume"
              value={settings.audioCoachVolume}
              min={0}
              max={1}
              step={0.05}
              format={(v) => `${Math.round(v * 100)}%`}
              onChange={(v) => update({ audioCoachVolume: v })}
            />
            <Slider
              label="Pause"
              value={settings.audioInterMessageGapMs}
              min={0}
              max={2000}
              step={100}
              format={(v) => `${(v / 1000).toFixed(1)} s`}
              onChange={(v) => update({ audioInterMessageGapMs: v })}
            />
            <Slider
              label="Low fuel"
              value={settings.audioCoachFuelThreshold}
              min={0}
              max={20}
              step={0.5}
              format={(v) => (v === 0 ? "off" : `${v.toFixed(1)} L`)}
              onChange={(v) => update({ audioCoachFuelThreshold: v })}
            />
          </div>

          <div className="settings-section">
            <div className="btn-row">
              <span className="muted small settings-inline-label">Chatter</span>
              {(["minimal", "normal", "verbose"] as const).map((level) => (
                <button
                  key={level}
                  type="button"
                  className={`tab${settings.audioCoachChatterLevel === level ? " active" : ""}`}
                  onClick={() => update({ audioCoachChatterLevel: level })}
                >
                  {level[0].toUpperCase() + level.slice(1)}
                </button>
              ))}
            </div>
            <div className="btn-row">
              <span className="muted small settings-inline-label">Fuel calls</span>
              {(["normal", "conservative"] as const).map((mode) => (
                <button
                  key={mode}
                  type="button"
                  className={`tab${settings.audioFuelStrategySensitivity === mode ? " active" : ""}`}
                  onClick={() => update({ audioFuelStrategySensitivity: mode })}
                >
                  {mode === "normal" ? "Normal margin" : "Extra margin"}
                </button>
              ))}
            </div>
            <label className="toggle-row">
              <input
                type="checkbox"
                checked={settings.audioRadioEffectsEnabled}
                onChange={(e) => update({ audioRadioEffectsEnabled: e.target.checked })}
              />
              <span>Radio beep before each call</span>
            </label>
          </div>

          <div className="settings-section">
            <h3 className="settings-subhead">Callouts</h3>
            <div className="settings-toggle-grid">
              {COACH_CATEGORIES.map(({ key, label }) => (
                <label key={key} className="toggle-row">
                  <input
                    type="checkbox"
                    checked={Boolean(settings[key])}
                    onChange={(e) => update({ [key]: e.target.checked } as Partial<AppSettings>)}
                  />
                  <span>{label}</span>
                </label>
              ))}
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
