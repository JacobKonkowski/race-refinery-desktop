import type { Feature } from "../registry";
import { openSessionPicker } from "../../shared/sessionPicker";
import { HomeIcon } from "../../shell/icons";
import { useImportActions } from "../analyze/useImportActions";
import { HomePage } from "./HomePage";

function HomeHeaderActions() {
  const { busy, handleImport } = useImportActions();
  return (
    <>
      <button type="button" className="btn home-find" onClick={openSessionPicker}>
        Find a session, track or car <kbd>Ctrl K</kbd>
      </button>
      <button type="button" className="btn" onClick={handleImport} disabled={busy}>
        Import
      </button>
    </>
  );
}

export const homeFeature: Feature = {
  id: "home",
  label: "Home",
  path: "/",
  Icon: HomeIcon,
  element: <HomePage />,
  HeaderActions: HomeHeaderActions,
};
