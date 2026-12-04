/** Formatting helpers shared across the Analyze feature. */

/** `1:23.456` (or `23.456` under a minute). Non-positive / null -> em dash. */
export function formatLapTime(ms: number | null | undefined): string {
  if (ms == null || ms <= 0) return "—";
  // Round before splitting so 119999.6 ms reads 2:00.000, not 1:60.000.
  const whole = Math.round(ms);
  const min = Math.floor(whole / 60_000);
  const sec = (whole - min * 60_000) / 1000;
  return min > 0 ? `${min}:${sec.toFixed(3).padStart(6, "0")}` : sec.toFixed(3);
}

/** Signed seconds delta, e.g. `+0.184` / `-0.052`. */
export function formatDelta(ms: number | null | undefined): string {
  if (ms == null) return "—";
  const sign = ms >= 0 ? "+" : "";
  return `${sign}${(ms / 1000).toFixed(3)}`;
}

export function formatDate(iso: string): string {
  try {
    return new Date(iso).toLocaleString();
  } catch {
    return iso;
  }
}

/** Short day, with the year only when it isn't this one. Unparseable -> as given. */
export function formatShortDate(iso: string, now: Date = new Date()): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleDateString(undefined, {
    day: "numeric",
    month: "short",
    ...(d.getFullYear() === now.getFullYear() ? {} : { year: "numeric" }),
  });
}

/** Signed seconds to two places, e.g. `+0.31` / `−0.08`; tiny values read `0.00`. */
export function formatShortDelta(ms: number | null | undefined): string {
  if (ms == null) return "—";
  const abs = (Math.abs(ms) / 1000).toFixed(2);
  if (abs === "0.00") return abs;
  return `${ms > 0 ? "+" : "−"}${abs}`;
}

/** m/s -> km/h, rounded. */
export function formatSpeedKph(ms: number | null | undefined): string {
  if (ms == null) return "—";
  return `${Math.round(ms * 3.6)}`;
}

export function formatPct(fraction: number | null | undefined): string {
  if (fraction == null) return "—";
  return `${(fraction * 100).toFixed(1)}%`;
}

export function formatLiters(l: number | null | undefined): string {
  if (l == null) return "—";
  return `${l.toFixed(2)} L`;
}

export function formatTemp(c: number | null | undefined): string {
  if (c == null) return "—";
  return `${Math.round(c)}°`;
}

/** Sign of a delta for coloring: "fast" (negative), "slow" (positive), or "". */
export function deltaClass(ms: number | null | undefined): "fast" | "slow" | "" {
  if (ms == null || Math.abs(ms) < 1) return "";
  return ms < 0 ? "fast" : "slow";
}
