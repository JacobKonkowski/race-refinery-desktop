import type { Feature } from "../registry";
import { VoiceIcon } from "../../shell/icons";
import { VoiceStudioPage } from "./VoiceStudioPage";

export const voiceStudioFeature: Feature = {
  id: "voice-studio",
  label: "Voice Studio",
  navLabel: "Voice",
  path: "/voice-studio",
  Icon: VoiceIcon,
  element: <VoiceStudioPage />,
};
