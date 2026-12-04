import { useEffect, useState } from "react";
import { getLiveStatus, onLiveStatus } from "./api";
import type { LiveStatus } from "./types";

/** Live monitor state, kept current by backend events. `null` until known. */
export function useLiveStatus(): LiveStatus | null {
  const [status, setStatus] = useState<LiveStatus | null>(null);

  useEffect(() => {
    let active = true;
    getLiveStatus()
      .then((s) => active && setStatus(s))
      .catch(() => undefined);
    const unlisten = onLiveStatus((s) => active && setStatus(s));
    return () => {
      active = false;
      unlisten.then((fn) => fn()).catch(() => undefined);
    };
  }, []);

  return status;
}

/** The monitor only knows about iRacing while it runs, so "off" says so. */
export function liveStatusLabel(status: LiveStatus | null): string {
  switch (status?.state) {
    case "connected":
      return "iRacing connected";
    case "waitingForSession":
      return "Waiting for iRacing";
    case "reconnecting":
      return "Reconnecting to iRacing";
    case "error":
      return "Live monitor error";
    default:
      return "Live monitor off";
  }
}

export type StatusTone = "ok" | "wait" | "error" | "off";

export function liveStatusTone(status: LiveStatus | null): StatusTone {
  switch (status?.state) {
    case "connected":
      return "ok";
    case "waitingForSession":
    case "reconnecting":
      return "wait";
    case "error":
      return "error";
    default:
      return "off";
  }
}
