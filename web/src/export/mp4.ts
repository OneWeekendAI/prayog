// WebM -> H.264 MP4 with ffmpeg.wasm (single thread, no COOP/COEP needed). Loaded only when MP4 is chosen.
import { CancelledError, type Job, type Result } from "./run";

const CACHE = "prayog-ffmpeg-v1";
const LOAD_STALL_MS = 30_000;

export type Stage = { kind: "download" | "convert"; ratio?: number };

/** Self-hosted core (copied to public/ffmpeg by scripts/copy-ffmpeg-core.mjs), so dev and prod load the same files. */
function coreUrls() {
  const base = import.meta.env.BASE_URL;
  return { js: `${base}ffmpeg/ffmpeg-core.js`, wasm: `${base}ffmpeg/ffmpeg-core.wasm` };
}

/** An MP4 failure that keeps the last ffmpeg log lines, so the UI can show them. */
export class Mp4Error extends Error {
  constructor(message: string, readonly logs: string[]) {
    super(message);
  }
}

/** Seconds from an ffmpeg progress line such as "frame=  30 ... time=00:00:01.50 bitrate=...", or undefined. */
export function parseLogTime(line: string): number | undefined {
  const m = /time=(\d+):(\d{2}):(\d{2}(?:\.\d+)?)/.exec(line);
  return m ? Number(m[1]) * 3600 + Number(m[2]) * 60 + Number(m[3]) : undefined;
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
    const stallMs = LOAD_STALL_MS;
    const logs: string[] = [];
    let best = 0;
    const fire = (msg: string) => fail(new Mp4Error(msg, logs.slice(-10)));
    const alive = () => (lastEvent = performance.now());
    const timer = setInterval(() => {
      if (performance.now() - lastEvent > stallMs) fire(`The MP4 converter stopped responding (no activity for ${stallMs / 1000} s).`);
    }, 500);
    // Any activity counts: download bytes, ffmpeg log lines, progress events.
    const convertRatio = (r: number) => {
      best = Math.max(best, Math.min(1, Math.max(0, r)));
      onStage({ kind: "convert", ratio: best });
    };
    ffmpeg.on("log", ({ message }) => {
      alive();
      logs.push(message);
      if (logs.length > 200) logs.shift();
      const t = parseLogTime(message);
      if (t !== undefined && o.seconds > 0) convertRatio(t / o.seconds);
    });
    ffmpeg.on("progress", ({ progress, time }) => {
      alive();
      if (o.seconds > 0 && time > 0) convertRatio(time / 1e6 / o.seconds);
      else if (progress > 0 && progress <= 1) convertRatio(progress);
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
      alive();
      await ffmpeg.writeFile("in.webm", new Uint8Array(await webm.arrayBuffer()));
      const args = ["-i", "in.webm", "-an", "-r", String(o.fps), "-vf", "scale=out_range=tv,format=yuv420p", "-c:v", "libx264", "-preset", "veryfast", "-crf", "20", "-movflags", "+faststart", "out.mp4"];
      const code = await Promise.race([ffmpeg.exec(args), stalled]);
      if (code !== 0) throw new Mp4Error(`The MP4 converter failed (exit ${code}).`, logs.slice(-10));
      const data = (await ffmpeg.readFile("out.mp4")) as Uint8Array;
      onStage({ kind: "convert", ratio: 1 });
      return { blob: new Blob([data.slice().buffer as ArrayBuffer], { type: "video/mp4" }), ext: "mp4", codec: "H.264 via ffmpeg" };
    } catch (e) {
      if (abort.signal.aborted) throw new CancelledError();
      if (e instanceof Mp4Error || e instanceof CancelledError) throw e;
      throw new Mp4Error((e as Error).message || String(e), logs.slice(-10));
    } finally {
      clearInterval(timer);
      ffmpeg.terminate();
    }
  })();
  return { promise, cancel: () => (kill(), fail(new CancelledError())) };
}
