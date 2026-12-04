const MODIFIER_CODES = new Set([
  "ControlLeft",
  "ControlRight",
  "ShiftLeft",
  "ShiftRight",
  "AltLeft",
  "AltRight",
  "MetaLeft",
  "MetaRight",
]);

/** Keys that are safe to bind without a modifier (they rarely type anything). */
const BARE_KEY = /^(F\d{1,2}|Numpad.+|Pause|ScrollLock|Insert)$/;

/**
 * Build a global-shortcut accelerator (e.g. "Ctrl+Shift+R") from a key event.
 * Returns null for modifier-only presses and for bare typing keys.
 */
export function acceleratorFromEvent(e: KeyboardEvent): string | null {
  if (MODIFIER_CODES.has(e.code)) return null;
  const key = e.code.replace(/^Key/, "").replace(/^Digit/, "");
  const mods = [
    e.ctrlKey && "Ctrl",
    e.altKey && "Alt",
    e.shiftKey && "Shift",
    e.metaKey && "Super",
  ].filter(Boolean) as string[];
  if (mods.length === 0 && !BARE_KEY.test(key)) return null;
  return [...mods, key].join("+");
}
