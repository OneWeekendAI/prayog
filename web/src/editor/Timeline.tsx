import { createMemo, For } from "solid-js";
import { IconButton } from "../ui";
import { kindIcon } from "./Outline";
import { Icon } from "../ui";
import type { Schema, SceneAction } from "./schema";
import { targetOf } from "./schema";
import type { EditorStore } from "./store";
import { displayNames } from "./names";

const SNAP = 0.05;
const snap = (v: number) => Math.round(v / SNAP) * SNAP;
const clamp = (v: number, a: number, b: number) => Math.max(a, Math.min(b, v));
const LABEL: Record<string, string> = { create: "Draw", fade_in: "Fade in", fade_out: "Fade out", tween: "Animate", recolor: "Colour" };

interface Lane { id: string; label: string; icon: ReturnType<typeof kindIcon>; tracker?: boolean }

/** One lane per object (plus one per animated value); actions are draggable bars. */
export function Timeline(props: { store: EditorStore; schema: Schema; time: () => number; onSeek: (t: number) => void }) {
  const s = props.store;
  const scene = () => s.state.scene;
  const scale = createMemo(() => Math.max(0.5, scene().duration, ...scene().timeline.map((a) => a.start + a.duration)));
  const lanes = createMemo<Lane[]>(() => [
    ...scene().objects.map((o) => ({ id: o.id, label: displayNames(scene())[o.id] ?? o.id, icon: kindIcon(o.type) })),
    ...Object.keys(scene().trackers).map((t) => ({ id: t, label: t, icon: "graph" as const, tracker: true })),
  ]);
  const barsOf = (lane: Lane) =>
    scene().timeline
      .map((a, index) => ({ a, index }))
      .filter(({ a }) => (lane.tracker ? a.action === "tween" && a.tracker === lane.id : targetOf(a) === lane.id));
  const ticks = createMemo(() => {
    const step = scale() > 30 ? 5 : scale() > 12 ? 2 : 1;
    return Array.from({ length: Math.floor(scale() / step) + 1 }, (_, i) => i * step);
  });
  const pct = (t: number) => `${(t / scale()) * 100}%`;
  const selectedObjectId = () => (s.state.selection.type === "object" ? (s.state.selection as { id: string }).id : undefined);

  const seekFrom = (e: PointerEvent) => {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    props.onSeek(clamp(((e.clientX - r.left) / r.width) * scale(), 0, scene().duration));
  };

  // Drag a bar (move) or its right edge (resize). Positions are snapped to 0.05 s.
  const startDrag = (e: PointerEvent, index: number, mode: "move" | "resize") => {
    e.stopPropagation();
    e.preventDefault();
    const track = (e.currentTarget as HTMLElement).closest(".tl-track") as HTMLElement;
    const width = track.getBoundingClientRect().width;
    const total = scale();
    const a0: SceneAction = { ...scene().timeline[index] };
    const x0 = e.clientX;
    let moved = false;
    s.select({ type: "action", index });
    s.breakCoalesce();
    const move = (ev: PointerEvent) => {
      const dt = ((ev.clientX - x0) / width) * total;
      if (Math.abs(ev.clientX - x0) > 2) moved = true;
      if (!moved) return;
      if (mode === "move") s.setField({ type: "action", index }, "start", +clamp(snap(a0.start + dt), 0, Math.max(0, total - a0.duration)).toFixed(2));
      else s.setField({ type: "action", index }, "duration", +clamp(snap(a0.duration + dt), SNAP, Math.max(SNAP, total - a0.start)).toFixed(2));
    };
    const up = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      s.breakCoalesce();
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  };

  return (
    <div class="timeline" role="region" aria-label="Timeline">
      <div class="tl-row tl-head">
        <div class="tl-label">
          <IconButton
            icon="plus"
            size="sm"
            label="Add action"
            disabled={!selectedObjectId()}
            title={selectedObjectId() ? `Add an action to ${displayNames(scene())[selectedObjectId()!] ?? selectedObjectId()}` : "Select an object first"}
            onClick={() => s.addAction(props.schema, selectedObjectId()!, props.time())}
          />
          <span>Timeline</span>
        </div>
        <div class="tl-track tl-ruler" data-testid="ruler" onPointerDown={(e) => { seekFrom(e); (e.currentTarget as HTMLElement).setPointerCapture?.(e.pointerId); }}
          onPointerMove={(e) => e.buttons === 1 && seekFrom(e)}>
          <For each={ticks()}>{(t) => <span class="tl-tick" style={{ left: pct(t) }}>{t}s</span>}</For>
          <div class="tl-playhead" style={{ left: pct(props.time()) }} data-testid="playhead" />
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
              <div class="tl-track" onPointerDown={(e) => e.target === e.currentTarget && seekFrom(e)}>
                <For each={barsOf(lane)}>
                  {({ a, index }) => (
                    <div
                      class={`tl-bar ${a.action} ${s.state.selection.type === "action" && (s.state.selection as { index: number }).index === index ? "selected" : ""}`}
                      data-action-index={index}
                      style={{ left: pct(a.start), width: pct(Math.max(a.duration, 0.05)) }}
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
        <div class="tl-playline" style={{ left: `calc(var(--tl-label-w) + (100% - var(--tl-label-w)) * ${props.time() / scale()})` }} />
      </div>
    </div>
  );
}
