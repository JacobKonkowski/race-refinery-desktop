import { useRef, useState, type KeyboardEvent, type PointerEvent } from "react";
import { WIDGET_KINDS, WIDGET_LABELS, type WidgetPlacement } from "../../shared/types";
import { editorBounds, moved, rectOf, resized, toPlacement, type Rect } from "./layoutMath";

const NUDGE = 8;
const ARROWS: Record<string, [number, number]> = {
  ArrowLeft: [-1, 0],
  ArrowRight: [1, 0],
  ArrowUp: [0, -1],
  ArrowDown: [0, 1],
};

interface Props {
  widgets: WidgetPlacement[];
  selected: number;
  onSelect: (index: number) => void;
  onChange: (index: number, patch: Partial<WidgetPlacement>) => void;
}

interface Drag {
  index: number;
  resize: boolean;
  startX: number;
  startY: number;
  from: Rect;
  /** Fixed for the whole drag, so the canvas doesn't rescale under the pointer. */
  bounds: Rect;
  /** Screen pixels per editor pixel. */
  ratio: number;
}

/** A scaled screen: drag widgets to place them, drag the corner to resize. */
export function MonitorLayoutEditor({ widgets, selected, onSelect, onChange }: Props) {
  const canvasRef = useRef<HTMLDivElement>(null);
  const [drag, setDrag] = useState<Drag | null>(null);

  const screen = { w: window.screen.width, h: window.screen.height };
  const enabled = widgets.map((w, i) => ({ w, i })).filter(({ w }) => w.enabled);
  const bounds = drag?.bounds ?? editorBounds(screen, enabled.map(({ w }) => rectOf(w)));

  const start = (e: PointerEvent, index: number, resize: boolean) => {
    if (e.button !== 0 || !canvasRef.current) return;
    e.preventDefault();
    e.stopPropagation();
    (e.currentTarget as HTMLElement).focus();
    e.currentTarget.setPointerCapture(e.pointerId);
    onSelect(index);
    setDrag({
      index,
      resize,
      startX: e.clientX,
      startY: e.clientY,
      from: rectOf(widgets[index]),
      bounds,
      ratio: bounds.w / canvasRef.current.getBoundingClientRect().width,
    });
  };

  const move = (e: PointerEvent) => {
    if (!drag) return;
    const dx = (e.clientX - drag.startX) * drag.ratio;
    const dy = (e.clientY - drag.startY) * drag.ratio;
    const next = (drag.resize ? resized : moved)(drag.from, dx, dy, drag.bounds);
    onChange(drag.index, toPlacement(next));
  };

  const onKey = (e: KeyboardEvent, index: number) => {
    const dir = ARROWS[e.key];
    if (!dir) return;
    e.preventDefault();
    const step = e.shiftKey ? resized : moved;
    onChange(
      index,
      toPlacement(step(rectOf(widgets[index]), dir[0] * NUDGE, dir[1] * NUDGE, bounds)),
    );
  };

  const pct = (v: number, of: number) => `${(v / of) * 100}%`;

  return (
    <>
      <div
        ref={canvasRef}
        className="ov-canvas"
        style={{ aspectRatio: `${bounds.w} / ${bounds.h}` }}
      >
        <div
          className="ov-screen"
          style={{
            left: pct(-bounds.x, bounds.w),
            top: pct(-bounds.y, bounds.h),
            width: pct(screen.w, bounds.w),
            height: pct(screen.h, bounds.h),
          }}
        />
        {enabled.map(({ w, i }) => {
          const r = rectOf(w);
          return (
            <div
              key={i}
              role="button"
              tabIndex={0}
              className={`ov-widget${i === selected ? " selected" : ""}`}
              aria-label={`${WIDGET_LABELS[WIDGET_KINDS[i]]} at ${r.x}, ${r.y}, ${r.w} by ${r.h}. Arrow keys move, Shift and arrow keys resize.`}
              style={{
                left: pct(r.x - bounds.x, bounds.w),
                top: pct(r.y - bounds.y, bounds.h),
                width: pct(r.w, bounds.w),
                height: pct(r.h, bounds.h),
              }}
              onFocus={() => onSelect(i)}
              onKeyDown={(e) => onKey(e, i)}
              onPointerDown={(e) => start(e, i, false)}
              onPointerMove={move}
              onPointerUp={() => setDrag(null)}
              onPointerCancel={() => setDrag(null)}
            >
              <span>{WIDGET_LABELS[WIDGET_KINDS[i]]}</span>
              <span
                className="ov-handle"
                aria-hidden
                onPointerDown={(e) => start(e, i, true)}
                onPointerMove={move}
                onPointerUp={() => setDrag(null)}
                onPointerCancel={() => setDrag(null)}
              />
            </div>
          );
        })}
        {enabled.length === 0 ? <p className="muted">Turn on a widget to place it.</p> : null}
      </div>
      <p className="muted small">
        Drag to move and use the corner to resize. With a widget focused, arrow keys move it and
        Shift with arrow keys resizes it.
        {widgets[selected]?.enabled
          ? ` ${WIDGET_LABELS[WIDGET_KINDS[selected]]}: ${rectText(rectOf(widgets[selected]))}.`
          : ""}
      </p>
    </>
  );
}

function rectText(r: Rect): string {
  return `${Math.round(r.w)} × ${Math.round(r.h)} at ${Math.round(r.x)}, ${Math.round(r.y)}`;
}
