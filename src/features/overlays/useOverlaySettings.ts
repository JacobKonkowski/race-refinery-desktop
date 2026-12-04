import { useCallback, useEffect, useRef, useState } from "react";
import { getSettings, patchSettings } from "../../shared/api";
import { showToast } from "../../shared/toast";
import type { AppSettings, WidgetPlacement } from "../../shared/types";

const SAVE_DELAY_MS = 150;

/**
 * Overlay settings with debounced saves. Only the keys edited here are written,
 * so edits made elsewhere are never overwritten; leaving the page saves at once.
 */
export function useOverlaySettings() {
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const current = useRef<AppSettings | null>(null);
  const pending = useRef<Partial<AppSettings>>({});
  const timer = useRef<number | null>(null);

  const apply = useCallback((next: AppSettings) => {
    current.current = next;
    setSettings(next);
  }, []);

  const flush = useCallback(async () => {
    if (timer.current !== null) window.clearTimeout(timer.current);
    timer.current = null;
    const patch = pending.current;
    if (Object.keys(patch).length === 0) return;
    pending.current = {};
    try {
      await patchSettings(patch);
    } catch (e) {
      showToast(`Settings save failed: ${String(e)}`, "error");
    }
  }, []);

  useEffect(() => {
    let active = true;
    getSettings()
      .then((s) => active && apply(s))
      .catch((e) => showToast(`Could not load settings: ${String(e)}`, "error"));
    return () => {
      active = false;
      void flush();
    };
  }, [apply, flush]);

  const update = useCallback(
    (patch: Partial<AppSettings>) => {
      if (!current.current) return;
      apply({ ...current.current, ...patch });
      pending.current = { ...pending.current, ...patch };
      if (timer.current !== null) window.clearTimeout(timer.current);
      timer.current = window.setTimeout(() => void flush(), SAVE_DELAY_MS);
    },
    [apply, flush],
  );

  const updateWidget = useCallback(
    (index: number, patch: Partial<WidgetPlacement>) => {
      const layout = current.current?.overlayLayout;
      if (!layout) return;
      const widgets = layout.widgets.map((w, i) => (i === index ? { ...w, ...patch } : w));
      update({ overlayLayout: { ...layout, widgets } });
    },
    [update],
  );

  /** Bindings are only kept if the backend accepts them (a hotkey may be taken). */
  const saveNow = useCallback(
    async (patch: Partial<AppSettings>) => {
      try {
        await flush();
        apply(await patchSettings(patch));
      } catch (e) {
        showToast(String(e), "error");
      }
    },
    [apply, flush],
  );

  return { settings, update, updateWidget, saveNow, flush };
}
