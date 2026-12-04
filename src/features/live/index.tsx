import type { Feature } from "../registry";
import { LiveIcon } from "../../shell/icons";
import { LivePage } from "./LivePage";

export const liveFeature: Feature = {
  id: "live",
  label: "Live",
  path: "/live",
  Icon: LiveIcon,
  element: <LivePage />,
};
