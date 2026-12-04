import { useLayoutEffect, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";

export const HEADER_LEFT_ID = "app-header-left";
export const HEADER_ACTIONS_ID = "app-header-actions";

/** Renders into the shell header, so a page can own its title and actions. */
export function HeaderSlot({ side, children }: { side: "left" | "actions"; children: ReactNode }) {
  const [target, setTarget] = useState<HTMLElement | null>(null);

  useLayoutEffect(() => {
    setTarget(document.getElementById(side === "left" ? HEADER_LEFT_ID : HEADER_ACTIONS_ID));
  }, [side]);

  return target ? createPortal(children, target) : null;
}
