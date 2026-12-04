import { useEffect, useMemo, useState } from "react";
import type { Feature } from "../features/registry";
import { getImportStatus, onImportStatus } from "../shared/api";
import { HEADER_ACTIONS_ID, HEADER_LEFT_ID } from "../shared/HeaderSlot";
import { onNavigateToFeature } from "../shared/navigation";
import { StatusDot } from "../shared/StatusDot";
import { ToastHost } from "../shared/ToastHost";
import type { ImportStatus } from "../shared/types";
import { liveStatusLabel, liveStatusTone, useLiveStatus } from "../shared/useLiveStatus";
import { FeatureNav } from "./FeatureNav";
import { SessionPicker } from "./SessionPicker";

interface Props {
  features: Feature[];
}

/**
 * Feature-agnostic application shell: left rail, a header with slots for the
 * active feature's title and actions, import and live status, the session
 * picker, and the feature outlet.
 */
export function AppShell({ features }: Props) {
  const [activeId, setActiveId] = useState(features[0]?.id ?? "");
  const active = useMemo(
    () => features.find((f) => f.id === activeId) ?? features[0],
    [features, activeId],
  );

  useEffect(() => onNavigateToFeature(setActiveId), []);

  if (!active) return null;
  const HeaderActions = active.HeaderActions;

  return (
    <div className="app-shell">
      <FeatureNav features={features} activeId={active.id} onSelect={setActiveId} />

      <div className="app-body">
        <header className="app-header">
          <div className="app-header-left" id={HEADER_LEFT_ID}>
            {active.ownsTitle ? null : <h1>{active.label}</h1>}
          </div>
          <GlobalStatus />
          <div className="app-header-actions" aria-label="Page actions" id={HEADER_ACTIONS_ID}>
            {HeaderActions ? <HeaderActions /> : null}
          </div>
          <LiveIndicator />
        </header>

        <main className="app-outlet" id="main-content" tabIndex={-1} aria-label={active.label}>
          {active.element}
        </main>
      </div>
      <SessionPicker />
      <ToastHost />
    </div>
  );
}

function LiveIndicator() {
  const status = useLiveStatus();
  return (
    <span className="live-indicator" title={status?.message}>
      <StatusDot tone={liveStatusTone(status)} />
      {liveStatusLabel(status)}
    </span>
  );
}

/** Import progress lives in the shell so every page shows it. */
function GlobalStatus() {
  const [status, setStatus] = useState<ImportStatus | null>(null);

  useEffect(() => {
    getImportStatus().then(setStatus).catch(() => undefined);
    const unlisten = onImportStatus(setStatus);
    return () => {
      unlisten.then((fn) => fn()).catch(() => undefined);
    };
  }, []);

  if (!status || (!status.active && !status.message)) return null;

  return (
    <div className="app-status" title={status.currentFile ?? status.message}>
      <span>{status.message}</span>
      {status.active ? (
        <div className="status-bar">
          <span style={{ width: `${Math.min(100, Math.max(0, status.progressPct))}%` }} />
        </div>
      ) : null}
    </div>
  );
}
