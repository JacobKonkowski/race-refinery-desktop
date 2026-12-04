/**
 * Feature registry — the seam that makes the app expandable.
 *
 * The shell renders whatever features are listed here; it knows nothing about
 * laps or any specific feature. Adding a surface is a single append here plus a
 * folder under `features/`.
 */
import type { ComponentType, ReactNode } from "react";
import { analyzeFeature } from "./analyze";
import { homeFeature } from "./home";
import { libraryFeature } from "./library";
import { liveFeature } from "./live";
import { overlaysFeature } from "./overlays";
import { settingsFeature } from "./settings";
import { voiceStudioFeature } from "./voice-studio";

export interface Feature {
  id: string;
  label: string;
  /** Shorter label for the rail. */
  navLabel?: string;
  path: string;
  Icon: ComponentType;
  /** Pin to the bottom of the rail instead of the top. */
  nav?: "bottom";
  /** The page renders its own header title through `HeaderSlot`. */
  ownsTitle?: boolean;
  /** The feature's page, rendered into the shell outlet. */
  element: ReactNode;
  /** Optional actions rendered into the shell header's action slot. */
  HeaderActions?: ComponentType;
}

export const features: Feature[] = [
  homeFeature,
  analyzeFeature,
  libraryFeature,
  liveFeature,
  overlaysFeature,
  voiceStudioFeature,
  settingsFeature,
];
