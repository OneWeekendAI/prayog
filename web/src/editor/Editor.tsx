import { normalizeViewport } from "./layout";
import { createEffect, createMemo, createSignal, lazy, onCleanup, onMount, Show, Suspense } from "solid-js";
import { Button, IconButton, Select, Switch, Tabs, Toaster, toast, getTheme, setTheme } from "../ui";
import { draw, hitTest, measureText, toScene, type Item, type Meta } from "../render";
import { Engine, validate_expr, validate_json } from "../wasm";
import { mapErrors } from "./errors";
import { IconPicker } from "./IconPicker";
import { Inspector } from "./Inspector";
import { Outline } from "./Outline";
import { Timeline } from "./Timeline";
import { looksLikeScene, normalizeScene, type Scene, type Schema } from "./schema";
import { createEditorStore } from "./store";
import "./editor.css";

// All export code (worker, muxer, codecs) loads on first use.
const ExportDialog = lazy(() => import("../export/ExportDialog"));

const STORAGE_KEY = "prayog.scene.v1";
const THEME_KEY = "prayog.theme";
const SPEEDS = [0.5, 1, 2].map((s) => ({ value: String(s), label: `${s}x` }));
const fmt = (s: number) => `${s.toFixed(2)}s`;

export interface SceneEntry { name: string; src: string }

export default function Editor(props: { schema: Schema; demo: string; scenes: SceneEntry[] }) {
  const parse = (src: string): Scene => normalizeScene(JSON.parse(src)) as Scene;
  const loadInitial = (): Scene => {
    try {
      const saved = localStorage.getItem(STORAGE_KEY);
      if (saved) {
        const s = normalizeScene(JSON.parse(saved));
        if (looksLikeScene(s)) return normalizeViewport(s, props.schema);
      }
    } catch { /* fall back to the demo */ }
    return normalizeViewport(parse(props.demo), props.schema);
  };
  const store = createEditorStore(loadInitial());
  const scene = () => store.state.scene;

  let canvas!: HTMLCanvasElement;
  let stage!: HTMLDivElement;
  let engine: Engine | undefined;
  let meta: Meta = { title: "", duration: 1, background: "#000", viewport: { w: 1280, h: 720 } };
  let last = 0;
  let raf = 0;

  const [time, setTime] = createSignal(0);
  const [rev, setRev] = createSignal(0);
  const [playing, setPlaying] = createSignal(false);
  const [speed, setSpeed] = createSignal(1);
  const [exportOpen, setExportOpen] = createSignal(false);
  const [advanced, setAdvanced] = createSignal(false);
  const [jsonText, setJsonText] = createSignal(store.json());
  const [jsonError, setJsonError] = createSignal("");
  // null = closed; "add" or the id of the icon being replaced
  const [picker, setPicker] = createSignal<null | { replace?: string }>(null);
  const [rightTab, setRightTab] = createSignal("props");
  const [rawErrors, setRawErrors] = createSignal<string[]>([]);
  const errors = createMemo(() => mapErrors(rawErrors(), scene()));
  let skipText = false;

  // Memoised wasm frame: re-parse only when the engine (rev) or time changed, not on hide/resize repaints.
  let cache: { rev: number; t: number; items: Item[] } | undefined;
  const frameItems = (): Item[] => {
    const t = time();
    const rv = rev();
    if (cache && cache.rev === rv && cache.t === t) return cache.items;
    const items: Item[] = JSON.parse(engine!.frame_json(t));
    cache = { rev: rv, t, items };
    return items;
  };

  const paint = () => {
    rev();
    if (!engine || !stage) return;
    const items = frameItems();
    const hidden = store.state.hidden;
    const r = stage.getBoundingClientRect();
    // The canvas element itself takes the scene's aspect ratio and is centred (letterboxed) in the stage.
    const fit = Math.min(r.width / meta.viewport.w, r.height / meta.viewport.h);
    const cw = Math.max(1, Math.floor(meta.viewport.w * fit));
    const ch = Math.max(1, Math.floor(meta.viewport.h * fit));
    canvas.style.width = `${cw}px`;
    canvas.style.height = `${ch}px`;
    draw(canvas, hidden.length ? items.filter((i) => !i.id || !hidden.includes(i.id)) : items, meta, cw, ch, window.devicePixelRatio || 1);
  };
  createEffect(() => {
    time();
    rev();
    store.state.hidden.length;
    JSON.stringify(store.state.hidden);
    paint();
  });

  // Re-create the engine after edits (debounced); keep the current time. Invalid scenes keep the last good engine.
  let timer: ReturnType<typeof setTimeout> | undefined;
  const applyScene = (json: string) => {
    const errs: string[] = JSON.parse(validate_json(json));
    setRawErrors(errs);
    if (errs.length) return;
    engine?.free();
    engine = new Engine(json);
    meta = JSON.parse(engine.meta_json());
    if (time() > engine.duration()) setTime(engine.duration());
    setRev((r) => r + 1);
  };
  createEffect(() => {
    const json = JSON.stringify(scene());
    clearTimeout(timer);
    timer = setTimeout(() => applyScene(json), 50);
    // Autosave
    try { localStorage.setItem(STORAGE_KEY, json); } catch { /* storage full or blocked */ }
  });
  onCleanup(() => clearTimeout(timer));

  // Keep the JSON text in sync with UI edits (but not while the text itself is being edited).
  createEffect(() => {
    const jsonOpen = advanced() && rightTab() === "json";
    const sc = scene(); // always track, so the text refreshes when the tab opens
    if (!jsonOpen || skipText) return;
    setJsonText(JSON.stringify(sc, null, 2));
    setJsonError("");
  });
  const onJsonInput = (text: string) => {
    setJsonText(text);
    try {
      const raw = JSON.parse(text);
      skipText = true;
      const ok = store.replaceScene(raw, "json-edit");
      skipText = false;
      setJsonError(ok ? "" : "That JSON is not a scene yet (needs version, duration, objects, timeline, trackers). Your last valid scene is still in use.");
    } catch (e) {
      skipText = false;
      setJsonError(`Not valid JSON yet: ${(e as Error).message}. Your last valid scene is still in use.`);
    }
  };

  const duration = () => scene().duration;
  const seek = (t: number) => setTime(Math.max(0, Math.min(duration(), t)));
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
      } else seek(next);
    }
    last = now;
    raf = requestAnimationFrame(tick);
  };

  const onKey = (e: KeyboardEvent) => {
    const el = e.target as HTMLElement;
    const tag = el.tagName;
    const typing = tag === "TEXTAREA" || (tag === "INPUT" && (el as HTMLInputElement).type === "text");
    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "z" && !typing) {
      e.preventDefault();
      e.shiftKey ? store.redo() : store.undo();
    } else if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "y" && !typing) {
      e.preventDefault();
      store.redo();
    } else if (e.code === "Space" && !typing && tag !== "BUTTON" && tag !== "SELECT" && tag !== "INPUT") {
      e.preventDefault();
      toggle();
    }
  };

  onMount(() => {
    const th = localStorage.getItem(THEME_KEY);
    if (th === "light" || th === "dark") setTheme(th);
    applyScene(JSON.stringify(scene()));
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

  const onCanvasClick = (e: MouseEvent) => {
    if (!engine) return;
    const r = canvas.getBoundingClientRect();
    const p = toScene(meta, r.width, r.height, e.clientX - r.left, e.clientY - r.top);
    const items: Item[] = frameItems().filter((i: Item) => !i.id || !store.state.hidden.includes(i.id));
    const id = hitTest(items, p.x, p.y, 8 / p.scale, measureText);
    store.select(id ? { type: "object", id } : { type: "scene" });
  };

  const toggleTheme = () => {
    const t = getTheme() === "dark" ? "light" : "dark";
    setTheme(t);
    localStorage.setItem(THEME_KEY, t);
    setThemeName(t);
  };
  const [themeName, setThemeName] = createSignal(getTheme());
  const reset = () => {
    store.replaceScene(parse(props.demo));
    setTime(0);
    toast("Reset to the demo scene", "success");
  };
  const pickScene = (name: string) => {
    const sc = props.scenes.find((x) => x.name === name);
    if (sc && store.replaceScene(parse(sc.src))) setTime(0);
  };

  return (
    <div class="editor ui-text">
      <header class="topbar">
        <strong class="brand">Prayog</strong>
        <span class="scene-title">{scene().title || "Untitled"}</span>
        <span class="spacer" />
        <IconButton icon="undo" label="Undo" disabled={!store.canUndo()} onClick={() => store.undo()} />
        <IconButton icon="redo" label="Redo" disabled={!store.canRedo()} onClick={() => store.redo()} />
        <Select label="Scene" value="" options={[{ value: "", label: "Open sample..." }, ...props.scenes.map((s) => ({ value: s.name, label: s.name }))]} onChange={pickScene} />
        <Button size="sm" icon="reset" onClick={reset}>Reset to demo</Button>
        <Button size="sm" variant="primary" icon="download" onClick={() => setExportOpen(true)}>Export</Button>
        <IconButton icon={themeName() === "dark" ? "sun" : "moon"} label="Toggle theme" onClick={toggleTheme} />
        <Switch label="Advanced" checked={advanced()} onChange={setAdvanced} />
      </header>
      <aside class="left">
        <Outline store={store} schema={props.schema} errors={errors()} time={time} onAddIcon={() => setPicker({})} />
      </aside>
      <main class="centre">
        <div class="stage" ref={stage}>
          <canvas ref={canvas} data-testid="canvas" onClick={onCanvasClick} aria-label="Scene preview. Click an object to select it." />
        </div>
        <div class="controls">
          <IconButton icon={playing() ? "pause" : "play"} label={playing() ? "Pause" : "Play"} variant="secondary" onClick={toggle} />
          <input class="scrub" type="range" aria-label="Seek" min="0" max={duration()} step="0.001" value={time()} onInput={(e) => seek(parseFloat(e.currentTarget.value))} />
          <span class="time">{fmt(time())} / {fmt(duration())}</span>
          <Select label="Speed" value={String(speed())} options={SPEEDS} onChange={(v) => setSpeed(parseFloat(v))} />
        </div>
      </main>
      <aside class="right">
        <Show when={advanced()}>
          <Tabs label="Right panel" value={rightTab()} onChange={setRightTab} tabs={[{ id: "props", label: "Properties" }, { id: "json", label: "JSON" }]} />
        </Show>
        <div class="right-body">
          <Show when={!advanced() || rightTab() === "props"}>
            <Inspector store={store} schema={props.schema} errors={errors()} validateExpr={validate_expr} advanced={advanced()} onReplaceIcon={(id) => setPicker({ replace: id })} />
          </Show>
        </div>
        <Show when={advanced()}>
          <div class="json-panel" style={{ display: rightTab() === "json" ? "flex" : "none" }}>
            <textarea class="ui-input mono" aria-label="Scene JSON" spellcheck={false} value={jsonText()} onInput={(e) => onJsonInput(e.currentTarget.value)} />
            <Show when={jsonError()}><div class="ui-error" role="alert">{jsonError()}</div></Show>
          </div>
        </Show>
      </aside>
      <footer class="bottom">
        <Timeline store={store} schema={props.schema} time={time} playing={playing} onSeek={seek} />
      </footer>
      <Show when={exportOpen()}>
        <Suspense>
          <ExportDialog open={exportOpen()} onClose={() => setExportOpen(false)} scene={scene()} time={time()} hidden={[...store.state.hidden]} />
        </Suspense>
      </Show>
      <IconPicker
        open={picker() !== null}
        replacing={!!picker()?.replace}
        onClose={() => setPicker(null)}
        onPick={(icon) => {
          const p = picker();
          if (p?.replace) store.replaceIcon(p.replace, icon);
          else if (store.addIcon(props.schema, icon, +time().toFixed(2))) seek(time() + 0.6); // show it fully faded in
          setPicker(null);
        }}
      />
      <Toaster />
    </div>
  );
}
