// WebM -> H.264 MP4 with ffmpeg.wasm (single thread, no COOP/COEP needed). Loaded only when MP4 is chosen.
import { CancelledError, type Job, type Result } from "./run";

const CACHE = "lemma-ffmpeg-v1";
const LOAD_STALL_MS = 30_000;
const CONVERT_STALL_MS = 90_000;

export type Stage = { kind: "download" | "convert"; ratio?: number };

/** The core files as URLs only (never imported into the main bundle). Vite emits them as separate hashed assets. */
async function coreUrls() {
  const [js, wasm] = await Promise.all([import("../../node_modules/@ffmpeg/core/dist/esm/ffmpeg-core.js?url"), import("../../node_modules/@ffmpeg/core/dist/esm/ffmpeg-core.wasm?url")]);
  return { js: js.default as string, wasm: wasm.default as string };
}

/** Fetches a file through the Cache API so later exports skip the download. Reports progress as a 0..1 ratio. */
async function cachedBlobUrl(url: string, type: string, onRatio: (r: number | undefined) => void, signal: AbortSignal): Promise<string> {
  const cache = typeof caches !== "undefined" ? await caches.open(CACHE) : null;
  let res = await cache?.match(url);
  if (!res) {
    const net = await fetch(url, { signal });
    if (!net.ok || !net.body) throw new Error(`Could not download the converter (HTTP ${net.status}).`);
    const total = Number(net.headers.get("content-length")) || 0;
    const chunks: Uint8Array[] = [];
    let got = 0;
    const reader = net.body.getReader();
    for (;;) {
      const { done, value } = await reader.read();
      if (done) break;
      chunks.push(value);
      got += value.length;
      onRatio(total ? got / total : undefined);
    }
    res = new Response(new Blob(chunks as BlobPart[], { type }), { headers: { "content-type": type } });
    await cache?.put(url, res.clone()).catch(() => {});
  }
  return URL.createObjectURL(new Blob([await res.arrayBuffer()], { type }));
}

export function convertToMp4(webm: Blob, o: { fps: number; seconds: number }, onStage: (s: Stage) => void): Job {
  const abort = new AbortController();
  let kill: () => void = () => {};
  let fail!: (e: Error) => void;
  const stalled = new Promise<never>((_, rej) => (fail = rej));
  stalled.catch(() => {});
  const promise = (async (): Promise<Result> => {
    const { FFmpeg } = await import("@ffmpeg/ffmpeg");
    const ffmpeg = new FFmpeg();
    kill = () => {
      abort.abort();
      ffmpeg.terminate();
    };
    let lastEvent = performance.now();
    let stallMs = LOAD_STALL_MS;
    const alive = () => (lastEvent = performance.now());
    const timer = setInterval(() => {
      if (performance.now() - lastEvent > stallMs) fail(new Error(`The MP4 converter stopped responding (no progress for ${stallMs / 1000} s).`));
    }, 500);
    let logTail = "";
    ffmpeg.on("log", ({ message }) => {
      alive();
      logTail = message;
    });
    ffmpeg.on("progress", ({ time }) => {
      alive();
      onStage({ kind: "convert", ratio: Math.min(1, Math.max(0, time / 1e6 / o.seconds)) });
    });
    try {
      const urls = await coreUrls();
      onStage({ kind: "download", ratio: 0 });
      const parts = [0, 0];
      const report = (i: number) => (r: number | undefined) => {
        alive();
        parts[i] = r ?? 0;
        onStage({ kind: "download", ratio: parts[0] * 0.01 + parts[1] * 0.99 });
      };
      const [coreURL, wasmURL] = await Promise.race([
        Promise.all([cachedBlobUrl(urls.js, "text/javascript", report(0), abort.signal), cachedBlobUrl(urls.wasm, "application/wasm", report(1), abort.signal)]),
        stalled,
      ]);
      onStage({ kind: "convert", ratio: 0 });
      await Promise.race([ffmpeg.load({ coreURL, wasmURL }), stalled]);
      stallMs = CONVERT_STALL_MS;
      alive();
      await ffmpeg.writeFile("in.webm", new Uint8Array(await webm.arrayBuffer()));
      const args = ["-i", "in.webm", "-an", "-r", String(o.fps), "-vf", "scale=out_range=tv,format=yuv420p", "-c:v", "libx264", "-preset", "veryfast", "-crf", "20", "-movflags", "+faststart", "out.mp4"];
      const code = await Promise.race([ffmpeg.exec(args), stalled]);
      if (code !== 0) throw new Error(`The MP4 converter failed (exit ${code}). ${logTail}`);
      const data = (await ffmpeg.readFile("out.mp4")) as Uint8Array;
      onStage({ kind: "convert", ratio: 1 });
      return { blob: new Blob([data.slice().buffer as ArrayBuffer], { type: "video/mp4" }), ext: "mp4", codec: "H.264 via ffmpeg" };
    } catch (e) {
      if (abort.signal.aborted) throw new CancelledError();
      throw e;
    } finally {
      clearInterval(timer);
      ffmpeg.terminate();
    }
  })();
  return { promise, cancel: () => (kill(), fail(new CancelledError())) };
}
