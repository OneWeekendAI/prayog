// Export dialog. Lazy-loaded from the editor; all heavy work happens in worker.ts.
import { createMemo, createSignal, Show } from "solid-js";
import { Button, Dialog, NumberField, ProgressBar, SegmentedControl, Select } from "../ui";
import type { Scene } from "../editor/schema";
import type { Stage } from "./mp4";
import { hasWebCodecs } from "./protocol";
import { CancelledError, recordRealtime, runInWorker, UnsupportedError, type Job, type Result } from "./run";
import { withoutHidden, FPS_CHOICES, fileBase, formatEta, frameCount, normalizeRange, scaleResolution, type ResolutionId } from "./timing";
import { captionCues, toVtt } from "./vtt";

type Format = "mp4" | "webm" | "png" | "vtt";
type Phase = "idle" | "running" | "done" | "error";

const FORMATS = [
  { value: "mp4", label: "MP4" },
  { value: "webm", label: "WebM" },
  { value: "png", label: "PNG (current frame)" },
  { value: "vtt", label: "Captions (.vtt)" },
];
const RESOLUTIONS = [
  { value: "720p", label: "720p" },
  { value: "1080p", label: "1080p" },
  { value: "4k", label: "4K" },
];

/** Query-string hooks so tests can inject a hanging frame or a failing encoder: ?exportTest=hang:5&exportStallMs=1500 */
function testOptions() {
  const q = new URLSearchParams(location.search);
  const num = (k: string) => (q.has(k) ? Number(q.get(k)) : undefined);
  const stallMs = num("exportStallMs");
  const hook = q.get("exportTest") ?? undefined;
  return {
    req: { ...(hook ? { testHook: hook } : {}), },
    run: stallMs ? { stallMs } : {},
  };
}

/** `prayog-mcp editor` serves /api/export (native H.264 encoder); any other host answers 404 and the in-browser path is used. */
let serverExport: Promise<boolean> | undefined;
const hasServerExport = () =>
  (serverExport ??= fetch("/api/health").then((r) => (r.ok ? r.json() : null)).then((j) => !!j?.editor, () => false));

async function exportOnServer(scene: unknown, width: number, fps: number): Promise<Blob> {
  const r = await fetch("/api/export", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ scene, args: { format: "mp4", width, fps } }) });
  if (!r.ok) throw new Error(((await r.json().catch(() => null)) as { error?: string } | null)?.error ?? `Server export failed (${r.status})`);
  return r.blob();
}

const kb = (n: number) => (n >= 1e6 ? `${(n / 1e6).toFixed(1)} MB` : `${Math.max(1, Math.round(n / 1000))} KB`);

function download(blob: Blob, name: string) {
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = name;
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 10_000);
}

export default function ExportDialog(props: { open: boolean; onClose: () => void; scene: Scene; time: number; hidden: string[] }) {
  const [format, setFormat] = createSignal<Format>("mp4");
  const [res, setRes] = createSignal<ResolutionId>("720p");
  const [fps, setFps] = createSignal("30");
  const [rangeMode, setRangeMode] = createSignal<"all" | "custom">("all");
  const [from, setFrom] = createSignal(0);
  const [to, setTo] = createSignal<number | undefined>(undefined);
  const [phase, setPhase] = createSignal<Phase>("idle");
  const [done, setDone] = createSignal(0);
  const [total, setTotal] = createSignal(0);
  const [eta, setEta] = createSignal("--");
  const [message, setMessage] = createSignal("");
  const [stage, setStage] = createSignal<Stage | null>(null);
  const [webm, setWebm] = createSignal<Blob | null>(null);
  const [logLines, setLogLines] = createSignal<string[]>([]);
  let job: Job | undefined;

  const cues = createMemo(() => captionCues(props.scene as never, props.hidden));
  const noWebCodecs = () => !hasWebCodecs() || new URLSearchParams(location.search).has("exportFallback");
  const isVideo = () => format() === "mp4" || format() === "webm";
  const duration = () => props.scene.duration;
  const range = () => (rangeMode() === "all" ? normalizeRange(duration(), 0, duration()) : normalizeRange(duration(), from(), to() ?? duration()));
  const size = () => scaleResolution(props.scene.viewport, res());
  const rangeError = () => (format() !== "png" && !range() ? "End must be after start, inside the scene." : "");
  const formatOptions = () => FORMATS.map((f) => (f.value === "vtt" && cues().length === 0 ? { ...f, disabled: true } : f));
  const running = () => phase() === "running";

  const finish = (r: Result) => {
    const name = `${fileBase(props.scene.title)}.${r.ext}`;
    download(r.blob, name);
    setPhase("done");
    setMessage(`Saved ${name} (${kb(r.blob.size)}). ${r.realtime ? "Recorded in real time with " : "Encoded with "}${r.codec}.`);
  };

  const start = async () => {
    setMessage("");
    setDone(0);
    setEta("--");
    setStage(null);
    const r = range();
    const sceneJson = JSON.stringify(props.scene);
    const f = format();
    const testOpts = testOptions();
    try {
      if (f === "vtt") {
        const rr = rangeMode() === "all" ? undefined : (r ?? undefined);
        finish({ blob: new Blob([toVtt(cues(), rr)], { type: "text/vtt" }), ext: "vtt", codec: "WebVTT" });
        return;
      }
      setPhase("running");
      const { width, height } = size();
      const t0 = performance.now();
      const onProgress = (d: number, t: number) => {
        setDone(d);
        setTotal(t);
        const el = (performance.now() - t0) / 1000;
        setEta(d > 2 ? formatEta((el / d) * (t - d)) : "--");
      };
      if (f === "png") {
        setTotal(1);
        const t = Math.max(0, Math.min(duration(), props.time));
        if (hasWebCodecs()) {
          job = runInWorker({ type: "png", sceneJson, width, height, t, hidden: props.hidden }, onProgress);
        } else {
          const { Engine } = await import("../wasm");
          const { drawScene } = await import("../render");
          const engine = new Engine(sceneJson);
          const c = document.createElement("canvas");
          c.width = width;
          c.height = height;
          drawScene(c.getContext("2d")!, withoutHidden(JSON.parse(engine.frame_json(t)), props.hidden), JSON.parse(engine.meta_json()), width, height);
          engine.free();
          const blob = await new Promise<Blob>((res2, rej) => c.toBlob((b) => (b ? res2(b) : rej(new Error("PNG encoding failed"))), "image/png"));
          job = { promise: Promise.resolve({ blob, ext: "png", codec: "PNG" }), cancel: () => {} };
        }
      } else if (!r) {
        throw new Error("The chosen range is empty.");
      } else if (f === "mp4" && rangeMode() === "all" && props.hidden.length === 0 && (await hasServerExport())) {
        setTotal(1);
        const blob = await exportOnServer(JSON.parse(sceneJson), width, Number(fps()));
        job = { promise: Promise.resolve({ blob, ext: "mp4", codec: "H.264 (native, local server)" }), cancel: () => {} };
      } else {
        const fpsN = Number(fps());
        setTotal(frameCount(r, fpsN));
        const opts = { width, height, fps: fpsN, range: r, hidden: props.hidden };
        const first: Job = noWebCodecs()
          ? recordRealtime(sceneJson, opts, onProgress)
          : runInWorker({ type: "video", sceneJson, width, height, fps: fpsN, start: r.start, end: r.end, hidden: props.hidden, ...testOpts.req }, onProgress, testOpts.run);
        let active = first;
        const encode = first.promise.catch((e) => {
          if (noWebCodecs() || !(e instanceof UnsupportedError)) throw e;
          setMessage("No video encoder is available here, so this is recorded in real time instead.");
          active = recordRealtime(sceneJson, opts, onProgress);
          return active.promise;
        });
        job = {
          cancel: () => active.cancel(),
          // MP4 = the WebM export above, transcoded to H.264 by ffmpeg.wasm (loaded only now).
          promise: encode.then(async (res) => {
            if (f !== "mp4" || res.realtime) return res;
            setWebm(res.blob);
            const { convertToMp4 } = await import("./mp4");
            active = convertToMp4(res.blob, { fps: fpsN, seconds: r.end - r.start }, setStage);
            return active.promise;
          }),
        };
      }
      finish(await job.promise);
    } catch (e) {
      if (e instanceof CancelledError) {
        setPhase("idle");
        setMessage("Export cancelled.");
      } else {
        setPhase("error");
        setMessage((e as Error).message);
        setLogLines((e as { logs?: string[] }).logs ?? []);
      }
    } finally {
      job = undefined;
    }
  };

  const cancel = () => job?.cancel();
  const close = () => {
    if (!running()) props.onClose();
  };

  return (
    <Dialog
      open={props.open}
      title="Export"
      onClose={close}
      dismissable={!running()}
      footer={
        <Show
          when={running()}
          fallback={
            <>
              <Button onClick={props.onClose}>Close</Button>
              <Show
                when={phase() === "error"}
                fallback={
                  <Button variant="primary" icon="download" data-testid="export-start" disabled={!!rangeError()} onClick={start}>
                    {phase() === "done" ? "Export again" : "Start export"}
                  </Button>
                }
              >
                <Button variant="primary" icon="download" data-testid="export-retry" disabled={!!rangeError()} onClick={start}>
                  Retry
                </Button>
              </Show>
            </>
          }
        >
          <Button variant="danger" onClick={cancel}>Cancel</Button>
        </Show>
      }
    >
      <Select label="Format" value={format()} options={formatOptions()} disabled={running()} onChange={(v) => setFormat(v as Format)}
        hint={cues().length === 0 ? "Captions need a text object with the Caption role (set it in the Inspector)." : undefined} />
      <Show when={format() !== "vtt"}>
        <SegmentedControl label="Resolution" value={res()} options={RESOLUTIONS} onChange={(v) => !running() && setRes(v as ResolutionId)}
          hint={`${size().width} x ${size().height} px`} />
      </Show>
      <Show when={isVideo()}>
        <SegmentedControl label="Frame rate" value={fps()} options={FPS_CHOICES.map((f) => ({ value: String(f), label: `${f} fps` }))} onChange={(v) => !running() && setFps(v)} />
      </Show>
      <Show when={format() !== "png"}>
        <SegmentedControl label="Range" value={rangeMode()} options={[{ value: "all", label: "Whole scene" }, { value: "custom", label: "Custom" }]}
          onChange={(v) => !running() && setRangeMode(v as "all" | "custom")} error={rangeError()} />
        <Show when={rangeMode() === "custom"}>
          <div class="ui-row">
            <NumberField label="Start (s)" value={from()} min={0} max={duration()} step={0.1} onChange={(v) => setFrom(v ?? 0)} />
            <NumberField label="End (s)" value={to() ?? duration()} min={0} max={duration()} step={0.1} onChange={(v) => setTo(v)} />
          </div>
        </Show>
      </Show>
      <Show when={format() === "png"}>
        <span class="ui-hint">Exports the frame at {props.time.toFixed(2)}s, where the player is now.</span>
      </Show>
      <Show when={isVideo() && noWebCodecs()}>
        <div class="ui-hint" role="note" data-testid="export-fallback-note">
          This browser has no WebCodecs, so the video is recorded in real time as WebM through MediaRecorder. It takes as long as the scene lasts.
        </div>
      </Show>
      <Show when={running()}>
        <Show
          when={stage()}
          fallback={<ProgressBar label="Export progress" value={total() ? done() / total() : undefined}
            detail={`${done()} / ${total()} frames, ${eta() === "--" ? "estimating time left" : `${eta()} left`}`} />}
        >
          {(st) => (
            <ProgressBar label="Export progress" value={st().ratio}
              detail={st().kind === "download" ? "Downloading converter (~30 MB, one time)…" : `Converting to MP4… ${Math.round((st().ratio ?? 0) * 100)}%`} />
          )}
        </Show>
      </Show>
      <Show when={message()}>
        <div class={phase() === "error" ? "ui-error" : "ui-hint"} role={phase() === "error" ? "alert" : "status"} data-testid="export-result" data-phase={phase()}>
          {message()}
        </div>
      </Show>
      <Show when={phase() === "error" && (logLines().length > 0 || webm())}>
        <Show when={logLines().length > 0}>
          <details data-testid="export-details">
            <summary>Details</summary>
            <pre class="ui-hint" style={{ "white-space": "pre-wrap", "max-height": "10em", overflow: "auto" }}>{logLines().join("\n")}</pre>
          </details>
        </Show>
        <Show when={webm()}>
          {(b) => <Button data-testid="export-download-webm" icon="download" onClick={() => download(b(), `${fileBase(props.scene.title)}.webm`)}>Download WebM instead</Button>}
        </Show>
      </Show>
    </Dialog>
  );
}
