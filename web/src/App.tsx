import { createSignal, onCleanup, onMount, Show } from "solid-js";
import init, { Engine, validate_json } from "./wasm/lemma_wasm";
import demo from "./scenes/derivative-of-sin.json?raw";

// Every web/src/scenes/*.json, including ones saved by the MCP server.
const sceneFiles = import.meta.glob("./scenes/*.json", { query: "?raw", import: "default", eager: true }) as Record<string, string>;
const scenes = Object.entries(sceneFiles)
  .map(([p, src]) => ({ name: p.replace(/^.*\//, "").replace(/\.json$/, ""), src }))
  .sort((a, b) => a.name.localeCompare(b.name));
import { draw, type Item, type Meta } from "./render";

const SPEEDS = [0.5, 1, 2];
const fmt = (s: number) => `${s.toFixed(2)}s`;

export default function App() {
  let canvas!: HTMLCanvasElement;
  let stage!: HTMLDivElement;
  let engine: Engine | undefined;
  let meta: Meta = { title: "", duration: 1, background: "#000", viewport: { w: 1280, h: 720 } };
  let last = 0;

  const [ready, setReady] = createSignal(false);
  const [time, setTime] = createSignal(0);
  const [duration, setDuration] = createSignal(1);
  const [playing, setPlaying] = createSignal(false);
  const [speed, setSpeed] = createSignal(1);
  const [panel, setPanel] = createSignal(true);
  const [source, setSource] = createSignal(demo);
  const [sceneName, setSceneName] = createSignal("derivative-of-sin");
  const [errors, setErrors] = createSignal<string[]>([]);

  const paint = () => {
    if (!engine) return;
    const items: Item[] = JSON.parse(engine.frame_json(time()));
    const r = stage.getBoundingClientRect();
    draw(canvas, items, meta, r.width, r.height, window.devicePixelRatio || 1);
  };

  const seek = (t: number) => {
    setTime(Math.max(0, Math.min(duration(), t)));
    paint();
  };

  const pick = (name: string) => {
    const sc = scenes.find((x) => x.name === name);
    if (!sc) return;
    setSceneName(name);
    setSource(sc.src);
    setTime(0);
    apply();
  };

  const apply = () => {
    const errs: string[] = JSON.parse(validate_json(source()));
    setErrors(errs);
    if (errs.length) return;
    engine?.free();
    engine = new Engine(source());
    meta = JSON.parse(engine.meta_json());
    setDuration(engine.duration());
    seek(Math.min(time(), engine.duration()));
  };

  const toggle = () => {
    if (!playing() && time() >= duration()) setTime(0);
    setPlaying(!playing());
  };

  const tick = (now: number) => {
    if (playing()) {
      const next = time() + ((now - last) / 1000) * speed();
      if (next >= duration()) {
        setPlaying(false);
        seek(duration());
      } else {
        seek(next);
      }
    }
    last = now;
    raf = requestAnimationFrame(tick);
  };
  let raf = 0;

  const onKey = (e: KeyboardEvent) => {
    const tag = (e.target as HTMLElement).tagName;
    if (e.code === "Space" && tag !== "TEXTAREA" && tag !== "BUTTON") {
      e.preventDefault();
      toggle();
    }
  };

  onMount(async () => {
    await init();
    setReady(true);
    apply();
    last = performance.now();
    raf = requestAnimationFrame(tick);
    window.addEventListener("keydown", onKey);
    const ro = new ResizeObserver(paint);
    ro.observe(stage);
    onCleanup(() => {
      cancelAnimationFrame(raf);
      window.removeEventListener("keydown", onKey);
      ro.disconnect();
      engine?.free();
    });
  });

  return (
    <div class="app">
      <main class="main">
        <div class="stage" ref={stage}>
          <canvas ref={canvas} />
        </div>
        <div class="controls">
          <button onClick={toggle} disabled={!ready()}>
            {playing() ? "Pause" : "Play"}
          </button>
          <input
            class="scrub"
            type="range"
            min="0"
            max={duration()}
            step="0.001"
            value={time()}
            onInput={(e) => seek(parseFloat(e.currentTarget.value))}
          />
          <span class="time">
            {fmt(time())} / {fmt(duration())}
          </span>
          <select value={sceneName()} onChange={(e) => pick(e.currentTarget.value)} title="Scene">
            {scenes.map((sc) => (
              <option value={sc.name}>{sc.name}</option>
            ))}
          </select>
          <select value={speed()} onChange={(e) => setSpeed(parseFloat(e.currentTarget.value))}>
            {SPEEDS.map((s) => (
              <option value={s}>{s}x</option>
            ))}
          </select>
          <button onClick={() => setPanel(!panel())}>{panel() ? "Hide JSON" : "Show JSON"}</button>
        </div>
      </main>
      <Show when={panel()}>
        <aside class="panel">
          <textarea spellcheck={false} value={source()} onInput={(e) => setSource(e.currentTarget.value)} />
          <button onClick={apply}>Apply</button>
          <Show when={errors().length}>
            <ul class="errors">
              {errors().map((e) => (
                <li>{e}</li>
              ))}
            </ul>
          </Show>
        </aside>
      </Show>
    </div>
  );
}
