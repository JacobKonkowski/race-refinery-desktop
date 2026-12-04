import type { Feature } from "../registry";
import { OverlaysIcon } from "../../shell/icons";
import { OverlaysPage } from "./OverlaysPage";

export const overlaysFeature: Feature = {
  id: "overlays",
  label: "Overlays",
  path: "/overlays",
  Icon: OverlaysIcon,
  element: <OverlaysPage />,
};
