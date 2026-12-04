import type { Feature } from "../registry";
import { SettingsIcon } from "../../shell/icons";
import { SettingsPage } from "./SettingsPage";

export const settingsFeature: Feature = {
  id: "settings",
  label: "Settings",
  nav: "bottom",
  path: "/settings",
  Icon: SettingsIcon,
  element: <SettingsPage />,
};
