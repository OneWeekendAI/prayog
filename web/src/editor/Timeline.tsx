import { createEffect, createMemo, createSignal, For, on, onCleanup, onMount } from "solid-js";
import { Button, IconButton } from "../ui";
import { kindIcon } from "./Outline";
import { Icon } from "../ui";
import type { Schema, SceneAction } from "./schema";
import { targetOf } from "./schema";
import type { EditorStore } from "./store";
import { displayNames } from "./names";

const SNAP = 0.05;
const snap = (v: number) => Math.round(v / SNAP) * SNAP;
const clamp = (v: number, a: number, b: number) => Math.max(a, Math.min(b, v));
const LABEL: Record<string, string> = { create: "Draw", fade_in: "Fade in", fade_out: "Fade out", tween: "Animate", recolor: "Colour", morph: "Morph" };

const LABEL_W = 168;
/** Empty space after the end so the last ruler label and bar are never clipped. */
const END_PAD = 56;
const MAX_PPS = 800;
const STEPS = [0.1, 0.5, 1, 5, 10, 30];
const MIN_LABEL_GAP = 60;
const fmtTick = (t: number) => `${Number.isInteger(t) ? t : t.toFixed(1)}s`;

interface Lane { id: string; label: string; icon: ReturnType<typeof kindIcon>; tracker?: boolean }

/** One lane per object (plus one per animated value); actions are draggable bars. */
export function Timeline(props: { store: EditorStore; schema: Schema; time: () => number; playing?: () => boolean; onSeek: (t: number) => void }) {
  const s = props.store;
  const scene = () => s.state.scene;
  // While dragging, the extent never shrinks, so the content under the cursor does not shift.
  const [dragFloor, setDragFloor] = createSignal(0);
  const scale = createMemo(() => Math.max(0.5, dragFloor(), scene().duration, ...scene().timeline.map((a) => a.start + a.duration)));
  const lanes = createMemo<Lane[]>(() => [
    ...scene().objects.map((o) => ({ id: o.id, label: displayNames(scene())[o.id] ?? o.id, icon: kindIcon(o.type) })),
    ...Object.keys(scene().trackers).map((t) => ({ id: t, label: t, icon: "graph" as const, tracker: true })),
  ]);
  const barsOf = (lane: Lane) =>
    scene().timeline
      .map((a, index) => ({ a, index }))
      .filter(({ a }) => (lane.tracker ? a.action === "tween" && a.tracker === lane.id : targetOf(a) === lane.id));

  const [viewW, setViewW] = createSignal(0);
  const [scrollX, setScrollX] = createSignal(0);
  const [zoom, setZoom] = createSignal(1); // 1 = Fit
  let scroller!: HTMLDivElement;
  let userUntil = 0;
  const fitPps = createMemo(() => Math.max(1, (viewW() - LABEL_W - END_PAD) / scale()));
  const maxZoom = () => Math.max(1, MAX_PPS / fitPps());
  const pps = createMemo(() => fitPps() * clamp(zoom(), 1, maxZoom()));
  const trackW = createMemo(() => Math.floor(scale() * pps() + END_PAD));
  const px = (t: number) => t * pps();
  const step = createMemo(() => STEPS.find((st) => st * pps() >= MIN_LABEL_GAP) ?? STEPS[STEPS.length - 1]);
  // Only ticks near the viewport are rendered (10 min at 0.1 s steps would be 6000 labels).
  const ticks = createMemo(() => {
    const st = step();
    const lo = Math.max(0, Math.floor((scrollX() - 120) / pps() / st));
    const hi = Math.min(Math.floor(scale() / st + 1e-9), Math.ceil((scrollX() + viewW() + 120) / pps() / st));
    return Array.from({ length: Math.max(0, hi - lo + 1) }, (_, i) => +((lo + i) * st).toFixed(2));
  });

  /** Zoom keeping the time under viewport x (relative to the scroller's left edge) fixed. */
  const zoomTo = (next: number, anchorX = LABEL_W + (viewW() - LABEL_W) / 2) => {
    const tc = (scroller.scrollLeft + anchorX - LABEL_W) / pps();
    setZoom(clamp(next, 1, maxZoom()));
    scroller.scrollLeft = Math.max(0, tc * pps() + LABEL_W - anchorX);
    setScrollX(scroller.scrollLeft);
  };
  const fit = () => {
    setZoom(1);
    scroller.scrollLeft = 0;
    setScrollX(0);
  };
  createEffect(on(() => scene().title, () => scroller && fit(), { defer: true }));

  onMount(() => {
    const ro = new ResizeObserver(() => setViewW(scroller.clientWidth));
    ro.observe(scroller);
    setViewW(scroller.clientWidth);
    const wheel = (e: WheelEvent) => {
      userUntil = performance.now() + 1500;
      if (!(e.ctrlKey || e.metaKey)) return;
      e.preventDefault();
      zoomTo(zoom() * Math.exp(-e.deltaY * 0.0025), e.clientX - scroller.getBoundingClientRect().left);
    };
    scroller.addEventListener("wheel", wheel, { passive: false });
    onCleanup(() => {
      ro.disconnect();
      scroller.removeEventListener("wheel", wheel);
    });
  });

  // Keep the playhead in view during playback, unless the user is scrolling.
  createEffect(() => {
    const x = px(props.time());
    if (!props.playing?.() || !scroller || performance.now() < userUntil) return;
    const left = scroller.scrollLeft;
    const w = viewW() - LABEL_W;
    if (x < left || x > left + w - 24) {
      scroller.scrollLeft = Math.max(0, x - w * 0.15);
      setScrollX(scroller.scrollLeft);
    }
  });

  const selectedObjectId = () => (s.state.selection.type === "object" ? (s.state.selection as { id: string }).id : undefined);

  // Track elements scroll with the content, so their bounding rect already includes the scroll offset.
  const seekFrom = (e: PointerEvent) => {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    props.onSeek(clamp((e.clientX - r.left) / pps(), 0, scene().duration));
  };

  // Drag a bar (move) or its right edge (resize). Positions are snapped to 0.05 s.
  const startDrag = (e: PointerEvent, index: number, mode: "move" | "resize") => {
    e.stopPropagation();
    e.preventDefault();
    const total = scale();
    setDragFloor(total);
    const perSec = pps();
    const a0: SceneAction = { ...scene().timeline[index] };
    const x0 = e.clientX;
    let moved = false;
    s.select({ type: "action", index });
    s.breakCoalesce();
    const move = (ev: PointerEvent) => {
      const dt = (ev.clientX - x0) / perSec;
      if (Math.abs(ev.clientX - x0) > 2) moved = true;
      if (!moved) return;
      if (mode === "move") s.setField({ type: "action", index }, "start", +clamp(snap(a0.start + dt), 0, Math.max(0, total - a0.duration)).toFixed(2));
      else s.setField({ type: "action", index }, "duration", +clamp(snap(a0.duration + dt), SNAP, Math.max(SNAP, total - a0.start)).toFixed(2));
    };
    const up = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      setDragFloor(0);
      s.breakCoalesce();
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  };

  return (
    <div class="timeline" role="region" aria-label="Timeline">
      <div
        class="tl-scroll"
        ref={scroller}
        data-testid="timeline-viewport"
        onScroll={(e) => setScrollX(e.currentTarget.scrollLeft)}
        onPointerDown={(e) => e.target === e.currentTarget && (userUntil = performance.now() + 1500)}
      >
        <div class="tl-content" style={{ width: `${LABEL_W + trackW()}px` }}>
          <div class="tl-row tl-head">
            <div class="tl-label tl-corner">
              <IconButton
                icon="plus"
                size="sm"
                label="Add action"
                disabled={!selectedObjectId()}
                title={selectedObjectId() ? `Add an action to ${displayNames(scene())[selectedObjectId()!] ?? selectedObjectId()}` : "Select an object first"}
                onClick={() => s.addAction(props.schema, selectedObjectId()!, props.time())}
              />
              <IconButton icon="zoomOut" size="sm" label="Zoom out" disabled={zoom() <= 1} onClick={() => zoomTo(zoom() / 2)} />
              <IconButton icon="zoomIn" size="sm" label="Zoom in" disabled={zoom() >= maxZoom()} onClick={() => zoomTo(zoom() * 2)} />
              <Button size="sm" variant="ghost" title="Fit the whole scene in view" onClick={fit}>Fit</Button>
            </div>
            <div
              class="tl-track tl-ruler"
              data-testid="ruler"
              style={{ width: `${trackW()}px` }}
              onPointerDown={(e) => { seekFrom(e); (e.currentTarget as HTMLElement).setPointerCapture?.(e.pointerId); }}
              onPointerMove={(e) => e.buttons === 1 && seekFrom(e)}
            >
              <For each={ticks()}>{(t) => <span class="tl-tick" style={{ left: `${px(t)}px` }}>{fmtTick(t)}</span>}</For>
              <div class="tl-playhead" style={{ left: `${px(props.time())}px` }} data-testid="playhead" />
            </div>
          </div>
          <div class="tl-lanes">
            <For each={lanes()}>
              {(lane) => (
                <div class={`tl-row ${selectedObjectId() === lane.id && !lane.tracker ? "selected" : ""}`} data-lane={lane.id}>
                  <button type="button" class="tl-label" onClick={() => !lane.tracker && s.select({ type: "object", id: lane.id })}>
                    <Icon name={lane.icon} />
                    <span class="outline-name">{lane.tracker ? `value ${lane.label}` : lane.label}</span>
                  </button>
                  <div class="tl-track" style={{ width: `${trackW()}px` }} onPointerDown={(e) => e.target === e.currentTarget && seekFrom(e)}>
                    <For each={barsOf(lane)}>
                      {({ a, index }) => (
                        <div
                          class={`tl-bar ${a.action} ${s.state.selection.type === "action" && (s.state.selection as { index: number }).index === index ? "selected" : ""}`}
                          data-action-index={index}
                          style={{ left: `${px(a.start)}px`, width: `${px(Math.max(a.duration, 0.05))}px` }}
                          title={`${LABEL[a.action] ?? a.action}: ${a.start}s for ${a.duration}s`}
                          role="button"
                          tabindex="0"
                          aria-label={`${LABEL[a.action] ?? a.action} on ${lane.label}, starts at ${a.start} seconds, lasts ${a.duration} seconds`}
                          onPointerDown={(e) => startDrag(e, index, "move")}
                          onKeyDown={(e) => {
                            if (e.key === "Enter" || e.key === " ") s.select({ type: "action", index });
                            if (e.key === "ArrowLeft" || e.key === "ArrowRight") {
                              e.preventDefault();
                              s.setField({ type: "action", index }, "start", +Math.max(0, a.start + (e.key === "ArrowRight" ? 0.1 : -0.1)).toFixed(2));
                            }
                          }}
                        >
                          <span class="tl-bar-text">{LABEL[a.action] ?? a.action}</span>
                          <span class="tl-handle" data-handle="resize" onPointerDown={(e) => startDrag(e, index, "resize")} />
                        </div>
                      )}
                    </For>
                  </div>
                </div>
              )}
            </For>
          </div>
          <div class="tl-playline" style={{ left: `${LABEL_W + px(props.time())}px` }} />
        </div>
      </div>
    </div>
  );
}
