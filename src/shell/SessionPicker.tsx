import { useEffect, useMemo, useRef, useState } from "react";
import { openSessionInAnalyze } from "../shared/analyzeOpen";
import { listSessions } from "../shared/api";
import { formatLapTime, formatShortDate } from "../shared/format";
import { navigateToFeature } from "../shared/navigation";
import { onOpenSessionPicker, searchSessions } from "../shared/sessionPicker";
import { showToast } from "../shared/toast";
import type { SessionSummary } from "../shared/types";

/** Most results worth rendering; typing narrows the rest. */
const MAX_RESULTS = 60;

/** Ctrl+K: find a session and open it in Analyze without leaving the page. */
export function SessionPicker() {
  const [open, setOpen] = useState(false);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setOpen((v) => !v);
      }
    };
    window.addEventListener("keydown", onKey);
    const off = onOpenSessionPicker(() => setOpen(true));
    return () => {
      window.removeEventListener("keydown", onKey);
      off();
    };
  }, []);

  return open ? <PickerDialog onClose={() => setOpen(false)} /> : null;
}

function PickerDialog({ onClose }: { onClose: () => void }) {
  const [sessions, setSessions] = useState<SessionSummary[] | null>(null);
  const [query, setQuery] = useState("");
  const [active, setActive] = useState(0);
  const dialogRef = useRef<HTMLDialogElement>(null);
  const listRef = useRef<HTMLUListElement>(null);

  useEffect(() => {
    if (dialogRef.current && !dialogRef.current.open) dialogRef.current.showModal();
    listSessions()
      .then(setSessions)
      .catch((e) => {
        setSessions([]);
        showToast(`Failed to list sessions: ${String(e)}`, "error");
      });
  }, []);

  const results = useMemo(
    () => searchSessions(sessions ?? [], query).slice(0, MAX_RESULTS),
    [sessions, query],
  );

  useEffect(() => setActive(0), [query]);
  useEffect(() => {
    listRef.current
      ?.querySelector('[aria-selected="true"]')
      ?.scrollIntoView({ block: "nearest" });
  }, [active]);

  const choose = (session: SessionSummary | undefined) => {
    if (!session) return;
    onClose();
    openSessionInAnalyze(session.id);
    navigateToFeature("analyze");
  };

  return (
    <dialog
      ref={dialogRef}
      className="session-picker"
      aria-label="Find a session"
      onClose={onClose}
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="session-picker-body">
        <input
          type="search"
          autoFocus
          role="combobox"
          aria-expanded
          aria-controls="session-picker-list"
          aria-activedescendant={results[active] ? `session-option-${results[active].id}` : undefined}
          placeholder="Track, car, type, date…"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "ArrowDown") {
              e.preventDefault();
              setActive((i) => Math.min(results.length - 1, i + 1));
            } else if (e.key === "ArrowUp") {
              e.preventDefault();
              setActive((i) => Math.max(0, i - 1));
            } else if (e.key === "Enter") {
              e.preventDefault();
              choose(results[active]);
            } else if (e.key === "Escape") {
              e.preventDefault();
              onClose();
            }
          }}
        />
        <ul id="session-picker-list" role="listbox" aria-label="Sessions" ref={listRef}>
          {results.map((s, i) => (
            <li
              key={s.id}
              id={`session-option-${s.id}`}
              role="option"
              aria-selected={i === active}
              onMouseMove={() => setActive(i)}
              onClick={() => choose(s)}
            >
              <span className="session-picker-main">
                <span>{s.track || "Unknown track"}</span>
                <span className="muted small">
                  {[s.car, s.sessionType, formatShortDate(s.sessionDate), `${s.lapCount} laps`]
                    .filter(Boolean)
                    .join(" · ")}
                </span>
              </span>
              <span className="mono">{formatLapTime(s.bestLapMs)}</span>
            </li>
          ))}
        </ul>
        {sessions == null ? <p className="muted">Loading sessions…</p> : null}
        {sessions != null && results.length === 0 ? (
          <p className="muted">{sessions.length === 0 ? "No sessions imported yet." : "No matches."}</p>
        ) : null}
        <button
          type="button"
          className="btn btn-ghost"
          onClick={() => {
            onClose();
            navigateToFeature("library");
          }}
        >
          Manage all sessions
        </button>
      </div>
    </dialog>
  );
}
