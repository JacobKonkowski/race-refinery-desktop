import type { ReactNode } from "react";

function icon(paths: ReactNode) {
  return function Icon() {
    return (
      <svg
        aria-hidden
        width="20"
        height="20"
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        strokeWidth="1.8"
        strokeLinecap="round"
        strokeLinejoin="round"
      >
        {paths}
      </svg>
    );
  };
}

export const HomeIcon = icon(
  <>
    <path d="M3 11l9-7 9 7" />
    <path d="M5 10v10h14V10" />
  </>,
);
export const AnalyzeIcon = icon(
  <>
    <path d="M3 17l5-6 4 3 4-8 5 6" />
    <path d="M3 21h18" />
  </>,
);
export const LiveIcon = icon(
  <>
    <circle cx="12" cy="12" r="3" />
    <path d="M5.6 5.6a9 9 0 000 12.8M18.4 5.6a9 9 0 010 12.8" />
  </>,
);
export const OverlaysIcon = icon(
  <>
    <rect x="3" y="4" width="18" height="14" rx="2" />
    <rect x="6" y="7" width="6" height="4" rx="1" />
    <path d="M15 14h3" />
  </>,
);
export const VoiceIcon = icon(
  <>
    <rect x="9" y="3" width="6" height="11" rx="3" />
    <path d="M5 11a7 7 0 0014 0M12 18v3" />
  </>,
);
export const SettingsIcon = icon(
  <>
    <path d="M4 7h10M18 7h2M4 17h4M12 17h8" />
    <circle cx="16" cy="7" r="2" />
    <circle cx="10" cy="17" r="2" />
  </>,
);
export const LibraryIcon = icon(
  <>
    <path d="M4 6h16M4 12h16M4 18h10" />
  </>,
);
