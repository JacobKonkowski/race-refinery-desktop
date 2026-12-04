import type { Feature } from "../registry";
import { AnalyzeIcon } from "../../shell/icons";
import { AnalyzePage } from "./AnalyzePage";

export const analyzeFeature: Feature = {
  id: "analyze",
  label: "Analyze",
  path: "/analyze",
  Icon: AnalyzeIcon,
  ownsTitle: true,
  element: <AnalyzePage />,
};
