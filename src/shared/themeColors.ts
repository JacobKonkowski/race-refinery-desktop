/**
 * Theme palette for Recharts / SVG and other JS color props.
 * CSS custom properties are the source of truth (`tokens.css`); this helper
 * resolves them from computed styles so chart libs get concrete color strings.
 */

export type ThemeColors = {
  bg: string;
  surface: string;
  surfaceAlt: string;
  border: string;
  borderStrong: string;
  text: string;
  textMuted: string;
  textFaint: string;
  accent: string;
  accentStrong: string;
  fast: string;
  slow: string;
  warning: string;
  sessionBest: string;
  candidate: string;
  reference: string;
  delta: string;
  chartGrid: string;
  chartTick: string;
  chartZero: string;
  tooltipBg: string;
  tooltipBorder: string;
  tireLf: string;
  tireRf: string;
  tireLr: string;
  tireRr: string;
  sessionRace: string;
  sessionQualy: string;
  sessionPractice: string;
  sessionTt: string;
  mapCandidate: string;
  mapReference: string;
  pedalBrake: string;
  pedalThrottle: string;
  pedalCoast: string;
};

/** Fallback hex matching `:root` in `tokens.css` (Default dark theme). */
export const DEFAULT_THEME_COLORS: ThemeColors = {
  bg: "#0c0d10",
  surface: "#15171c",
  surfaceAlt: "#1b1e25",
  border: "#23272f",
  borderStrong: "#333945",
  text: "#eceef2",
  textMuted: "#9aa1ad",
  textFaint: "#7d8594",
  accent: "#5ab0ff",
  accentStrong: "#1f6feb",
  fast: "#3ddc84",
  slow: "#ff7b72",
  warning: "#e0a030",
  sessionBest: "#b48cff",
  candidate: "#5ab0ff",
  reference: "#ffb84d",
  delta: "#a371f7",
  chartGrid: "#23272f",
  chartTick: "#9aa1ad",
  chartZero: "#5b6472",
  tooltipBg: "#15171c",
  tooltipBorder: "#333945",
  tireLf: "#ff7b72",
  tireRf: "#5ab0ff",
  tireLr: "#ffb84d",
  tireRr: "#3ddc84",
  sessionRace: "#e5484d",
  sessionQualy: "#a855f7",
  sessionPractice: "#46a758",
  sessionTt: "#e6b800",
  mapCandidate: "#5ab0ff",
  mapReference: "#ffb84d",
  pedalBrake: "#ff6b6b",
  pedalThrottle: "#5dffa8",
  pedalCoast: "#ffb347",
};

const CSS_VARS: Record<keyof ThemeColors, string> = {
  bg: "--color-bg",
  surface: "--color-surface",
  surfaceAlt: "--color-surface-alt",
  border: "--color-border",
  borderStrong: "--color-border-strong",
  text: "--color-text",
  textMuted: "--color-text-muted",
  textFaint: "--color-text-faint",
  accent: "--color-accent",
  accentStrong: "--color-accent-strong",
  fast: "--color-fast",
  slow: "--color-slow",
  warning: "--color-warning",
  sessionBest: "--color-session-best",
  candidate: "--color-candidate",
  reference: "--color-reference",
  delta: "--color-delta",
  chartGrid: "--color-chart-grid",
  chartTick: "--color-chart-tick",
  chartZero: "--color-chart-zero",
  tooltipBg: "--color-tooltip-bg",
  tooltipBorder: "--color-tooltip-border",
  tireLf: "--color-tire-lf",
  tireRf: "--color-tire-rf",
  tireLr: "--color-tire-lr",
  tireRr: "--color-tire-rr",
  sessionRace: "--color-session-race",
  sessionQualy: "--color-session-qualy",
  sessionPractice: "--color-session-practice",
  sessionTt: "--color-session-tt",
  mapCandidate: "--pw-map-candidate",
  mapReference: "--pw-map-reference",
  pedalBrake: "--pw-pedal-brake",
  pedalThrottle: "--pw-pedal-throttle",
  pedalCoast: "--pw-pedal-coast",
};

/**
 * Read the active theme palette from computed CSS variables.
 * Falls back to {@link DEFAULT_THEME_COLORS} when DOM styles are unavailable
 * (unit tests) or a property is missing.
 */
export function getThemeColors(el?: Element | null): ThemeColors {
  const root =
    el ??
    (typeof document !== "undefined" ? document.documentElement : null);
  if (!root || typeof getComputedStyle === "undefined") {
    return { ...DEFAULT_THEME_COLORS };
  }
  const style = getComputedStyle(root);
  const out = { ...DEFAULT_THEME_COLORS };
  for (const key of Object.keys(CSS_VARS) as (keyof ThemeColors)[]) {
    const value = style.getPropertyValue(CSS_VARS[key]).trim();
    if (value) out[key] = value;
  }
  return out;
}
