import { useEffect, useState } from "react";
import { captureControllerButton } from "../../shared/api";
import { showToast } from "../../shared/toast";
import type { AppSettings } from "../../shared/types";
import { acceleratorFromEvent } from "./accelerator";

interface Props {
  settings: AppSettings;
  saveNow: (patch: Partial<AppSettings>) => Promise<void>;
  onRecenter: () => void;
}

/** Recenter now, or bind it to a key and a wheel button. */
export function RecenterPanel({ settings, saveNow, onRecenter }: Props) {
  const [capturingKey, setCapturingKey] = useState(false);
  const [capturingButton, setCapturingButton] = useState(false);
  const button = settings.vrRecenterButton;

  useEffect(() => {
    if (!capturingKey) return;
    const onKey = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.code === "Escape") {
        setCapturingKey(false);
        return;
      }
      const accel = acceleratorFromEvent(e);
      if (!accel) return;
      setCapturingKey(false);
      void saveNow({ vrRecenterHotkey: accel });
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [capturingKey, saveNow]);

  const bindButton = async () => {
    setCapturingButton(true);
    try {
      const binding = await captureControllerButton();
      if (binding) await saveNow({ vrRecenterButton: binding });
      else showToast("No button pressed", "error");
    } catch (e) {
      showToast(String(e), "error");
    } finally {
      setCapturingButton(false);
    }
  };

  return (
    <section className="an-card" aria-label="Recenter">
      <div className="an-card-head">
        <h2 className="section-title">Recenter</h2>
        <span className="an-spacer" />
        <button type="button" className="btn" onClick={onRecenter}>
          Recenter now
        </button>
      </div>
      <p className="muted small">
        Places cockpit-fixed widgets in front of where your head is right now. Bindings work while
        iRacing has focus, and iRacing still receives the press.
      </p>
      <div className="bind-row">
        <span className="bind-label">Keyboard</span>
        <span className="bind-value">
          {capturingKey ? (
            "Press a key combo… (Esc to cancel)"
          ) : settings.vrRecenterHotkey ? (
            <code>{settings.vrRecenterHotkey}</code>
          ) : (
            <span className="muted">Not set</span>
          )}
        </span>
        <button
          type="button"
          className="btn"
          disabled={capturingButton}
          onClick={() => setCapturingKey((v) => !v)}
        >
          {capturingKey ? "Cancel" : "Bind"}
        </button>
        <button
          type="button"
          className="btn btn-ghost"
          disabled={!settings.vrRecenterHotkey || capturingKey}
          onClick={() => void saveNow({ vrRecenterHotkey: "" })}
        >
          Clear
        </button>
      </div>
      <div className="bind-row">
        <span className="bind-label">Wheel button</span>
        <span className="bind-value">
          {capturingButton ? (
            "Press a button on your wheel or button box…"
          ) : button ? (
            <code>
              {button.deviceName || "Controller"} – Button {button.button + 1}
            </code>
          ) : (
            <span className="muted">Not set</span>
          )}
        </span>
        <button
          type="button"
          className="btn"
          disabled={capturingButton || capturingKey}
          onClick={() => void bindButton()}
        >
          Bind
        </button>
        <button
          type="button"
          className="btn btn-ghost"
          disabled={!button || capturingButton}
          onClick={() => void saveNow({ vrRecenterButton: null })}
        >
          Clear
        </button>
      </div>
      <p className="muted small">
        Keyboard combos need a modifier (Ctrl, Alt, Shift) unless you use F-keys, the numpad, Pause,
        Scroll Lock, or Insert. The combo is reserved system-wide while Race Refinery runs.
      </p>
    </section>
  );
}
