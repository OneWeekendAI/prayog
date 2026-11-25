// Runs one export job. Video and PNG go to a dedicated worker; MediaRecorder is the real-time fallback.
import { drawScene, type Item, type Meta } from "../render";
import { Engine } from "../wasm";
import type { Container } from "./codecs";
import type { WorkerRequest, WorkerResponse } from "./protocol";
import { frameCount, withoutHidden, type Range } from "./timing";

export interface Result {
  blob: Blob;
  ext: string;
  /** Human readable, e.g. "H.264 High (avc1.640028)". */
  codec: string;
  realtime?: boolean;
}
export interface Job {
  promise: Promise<Result>;
  cancel: () => void;
}
export class CancelledError extends Error {
  constructor() {
    super("Export cancelled");
  }
}
/** Thrown when no encoder exists, so the UI can offer the MediaRecorder fallback. */
export class UnsupportedError extends Error {}

/** No progress message for this long means the export is stuck. */
export const DEFAULT_STALL_MS = 10_000;

export function runInWorker(req: WorkerRequest, onProgress: (done: number, total: number) => void, opts: { stallMs?: number } = {}): Job {
  const stallMs = opts.stallMs ?? DEFAULT_STALL_MS;
  const worker = new Worker(new URL("./worker.ts", import.meta.url), { type: "module" });
  let reject!: (e: Error) => void;
  let timer: ReturnType<typeof setInterval> | undefined;
  const promise = new Promise<Result>((res, rej) => {
    let settled = false;
    let lastDone = 0;
    let lastInfo = "no message received from the worker yet";
    let lastProgressAt = performance.now();
    const end = () => {
      settled = true;
      clearInterval(timer);
      worker.terminate();
    };
    reject = (e) => {
      if (settled) return;
      end();
      rej(e);
    };
    timer = setInterval(() => {
      const quiet = performance.now() - lastProgressAt;
      if (quiet > stallMs) reject(new Error(`Export stalled at frame ${lastDone} (no progress for ${(quiet / 1000).toFixed(0)} s). Details: ${lastInfo}`));
    }, 250);
    worker.onmessage = (e: MessageEvent<WorkerResponse>) => {
      if (settled) return;
      const m = e.data;
      lastProgressAt = performance.now();
      if (m.type === "progress") {
        lastDone = m.done;
        if (m.info) lastInfo = m.info;
        onProgress(m.done, m.total);
      } else if (m.type === "done") {
        end();
        res({ blob: new Blob([m.buffer], { type: m.mime }), ext: m.ext, codec: m.codec === "png" ? "PNG" : `${m.label} (${m.codec})` });
      } else {
        reject(m.unsupported ? new UnsupportedError(m.message) : new Error(`${m.message} (at frame ${lastDone}; ${lastInfo})`));
      }
    };
    worker.onerror = (e) => {
      e.preventDefault?.();
      reject(new Error(`The export worker crashed: ${e.message || "unknown error"}${e.filename ? ` (${e.filename}:${e.lineno})` : ""}. Frame ${lastDone}; ${lastInfo}`));
    };
    worker.onmessageerror = () => reject(new Error(`The export worker sent a message the page could not read. Frame ${lastDone}; ${lastInfo}`));
    worker.postMessage(req);
  });
  return {
    promise,
    cancel: () => reject(new CancelledError()),
  };
}

/** Real-time WebM through MediaRecorder on a canvas stream. Used only when WebCodecs is unavailable. */
export function recordRealtime(
  sceneJson: string,
  o: { width: number; height: number; fps: number; range: Range; hidden: string[] },
  onProgress: (done: number, total: number) => void,
): Job {
  let cancelled = false;
  let stop: () => void = () => {};
  const promise = (async (): Promise<Result> => {
    if (typeof MediaRecorder === "undefined") throw new Error("This browser cannot record video.");
    const engine = new Engine(sceneJson);
    const meta: Meta = JSON.parse(engine.meta_json());
    const canvas = document.createElement("canvas");
    canvas.width = o.width;
    canvas.height = o.height;
    const ctx = canvas.getContext("2d")!;
    const total = frameCount(o.range, o.fps);
    const paint = (t: number) => drawScene(ctx, withoutHidden(JSON.parse(engine.frame_json(t)) as Item[], o.hidden), meta, o.width, o.height);
    paint(o.range.start);
    const stream = canvas.captureStream(o.fps);
    const mime = ["video/webm;codecs=vp9", "video/webm;codecs=vp8", "video/webm"].find((m) => MediaRecorder.isTypeSupported(m)) ?? "";
    const rec = new MediaRecorder(stream, { ...(mime ? { mimeType: mime } : {}), videoBitsPerSecond: 8_000_000 });
    const parts: Blob[] = [];
    rec.ondataavailable = (e) => e.data.size && parts.push(e.data);
    const stopped = new Promise<void>((r) => (rec.onstop = () => r()));
    rec.start(250);
    stop = () => rec.state !== "inactive" && rec.stop();
    const t0 = performance.now();
    const dur = o.range.end - o.range.start;
    for (;;) {
      if (cancelled) break;
      const el = (performance.now() - t0) / 1000;
      paint(Math.min(o.range.end, o.range.start + el));
      onProgress(Math.min(total, Math.floor(el * o.fps)), total);
      if (el >= dur) break;
      await new Promise((r) => setTimeout(r, 1000 / o.fps));
    }
    stop();
    await stopped;
    stream.getTracks().forEach((t) => t.stop());
    engine.free();
    if (cancelled) throw new CancelledError();
    onProgress(total, total);
    return { blob: new Blob(parts, { type: "video/webm" }), ext: "webm", codec: `MediaRecorder (${mime || "webm"})`, realtime: true };
  })();
  return { promise, cancel: () => ((cancelled = true), stop()) };
}

export type { Container };
