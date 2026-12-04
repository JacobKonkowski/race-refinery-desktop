import type { StatusTone } from "./useLiveStatus";

/** Status marker that differs in shape as well as color. */
export function StatusDot({ tone }: { tone: StatusTone }) {
  return <span className={`status-dot status-dot-${tone}`} aria-hidden />;
}
