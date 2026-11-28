import { createEffect, createSignal, onCleanup, onMount, Show } from "solid-js";
import { Badge, IconButton } from "../ui";
import { draw, type Item, type Meta } from "../render";
import { Engine, validate_json } from "../wasm";
import { badgeLabel, clampTime, createPulse, startLive, type LiveState } from "./live";
import "./live.css";

const fmt = (s: number) => `${s.toFixed(2)}s`;
const TONE = { connecting: "warning", connected: "success", reconnecting: "warning" } as const;

/** Read-only player for ?live=1: shows the scene the MCP server holds and follows every edit.
 *  Deliberately separate from the editor: it never reads or writes the editor's autosave. */
export default function LivePlayer() {
  let canvas!: HTMLCanvasElement;
  let stage!: HTMLDivElement;
  let engine: Engine | undefined;
  let meta: Meta = { title: "", duration: 1, background: "#000", viewport: { w: 1280, h: 720 } };
  let last = 0;
  let raf = 0;

  const [state, setState] = createSignal<LiveState>("connecting");
  const [error, setError] = createSignal("");
  const [title, setTitle] = createSignal("");
  const [duration, setDuration] = createSignal(1);
  const [time, setTime] = createSignal(0);
  const [rev, setRev] = createSignal(0);
  const [playing, setPlaying] = createSignal(true);
  const [loaded, setLoaded] = createSignal(false);
  const [revision, setRevision] = createSignal<number | undefined>(undefined);
  const [pulsing, setPulsing] = createSignal(false);
  const pulse = createPulse(setPulsing);

  const paint = () => {
    rev();
    if (!engine || !stage) return;
    const items: Item[] = JSON.parse(engine.frame_json(time()));
    const r = stage.getBoundingClientRect();
    const fit = Math.min(r.width / meta.viewport.w, r.height / meta.viewport.h);
    const cw = Math.max(1, Math.floor(meta.viewport.w * fit));
    const ch = Math.max(1, Math.floor(meta.viewport.h * fit));
    canvas.style.width = `${cw}px`;
    canvas.style.height = `${ch}px`;
    draw(canvas, items, meta, cw, ch, window.devicePixelRatio || 1);
  };
  createEffect(() => {
    time();
    rev();
    paint();
  });

  const onScene = (json: string) => {
    const errs: string[] = JSON.parse(validate_json(json));
    if (errs.length) {
      setError("The scene is mid-edit and not valid yet. Showing the last good version.");
      return;
    }
    setError("");
    engine?.free();
    engine = new Engine(json);
    meta = JSON.parse(engine.meta_json());
    setTitle(meta.title);
    setDuration(engine.duration());
    setTime((t) => clampTime(t, engine!.duration()));
    setLoaded(true);
    setRev((r) => r + 1);
  };

  const tick = (now: number) => {
    if (playing() && loaded()) {
      const next = time() + (now - last) / 1000;
      if (next >= duration()) {
        setTime(0); // loop, so the user keeps seeing the latest edit
      } else setTime(next);
    }
    last = now;
    raf = requestAnimationFrame(tick);
  };

  onMount(() => {
    const stop = startLive({
      onScene,
      onState: setState,
      onError: setError,
      onEvent: (r) => {
        setRevision(r);
        pulse.fire();
      },
    });
    last = performance.now();
    raf = requestAnimationFrame(tick);
    const ro = new ResizeObserver(paint);
    ro.observe(stage);
    onCleanup(() => {
      stop();
      pulse.dispose();
      cancelAnimationFrame(raf);
      ro.disconnect();
      engine?.free();
    });
  });

  return (
    <div class="live ui-text">
      <header class="live-top">
        <strong class="brand">Prayog</strong>
        <span class="scene-title">{title() || "Waiting for a scene"}</span>
        <span class="spacer" />
        <Badge tone={TONE[state()]} label={badgeLabel(state(), revision())} pulse={pulsing()} />
      </header>
      <div class="live-stage" ref={stage}>
        <canvas ref={canvas} data-testid="canvas" aria-label="Live scene preview" />
      </div>
      <Show when={error()}>
        <div class="ui-error" role="alert">{error()}</div>
      </Show>
      <div class="live-controls">
        <IconButton icon={playing() ? "pause" : "play"} label={playing() ? "Pause" : "Play"} variant="secondary" onClick={() => setPlaying(!playing())} />
        <input class="scrub" type="range" aria-label="Seek" min="0" max={duration()} step="0.001" value={time()} onInput={(e) => setTime(parseFloat(e.currentTarget.value))} />
        <span class="time">{fmt(time())} / {fmt(duration())}</span>
      </div>
    </div>
  );
}
