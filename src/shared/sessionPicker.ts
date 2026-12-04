/** Opening the session picker from anywhere, and the search behind it. */
import { formatLapTime } from "./format";
import type { SessionSummary } from "./types";

const OPEN_EVENT = "race-refinery:session-picker";

export function openSessionPicker() {
  window.dispatchEvent(new Event(OPEN_EVENT));
}

export function onOpenSessionPicker(callback: () => void): () => void {
  window.addEventListener(OPEN_EVENT, callback);
  return () => window.removeEventListener(OPEN_EVENT, callback);
}

/** Newest first by when they were driven, not when they were imported. */
export function byNewest(a: SessionSummary, b: SessionSummary): number {
  return b.sessionDate.localeCompare(a.sessionDate) || b.id - a.id;
}

/** Every word must match the track, car, type, date, or best lap. */
export function searchSessions(sessions: SessionSummary[], query: string): SessionSummary[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  return sessions
    .filter((s) => {
      const text =
        `${s.track} ${s.car} ${s.sessionType} ${s.sessionDate} ${formatLapTime(s.bestLapMs)}`.toLowerCase();
      return words.every((w) => text.includes(w));
    })
    .sort(byNewest);
}
