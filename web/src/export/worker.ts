// Dedicated export worker: same wasm engine and same drawScene as the player, on an OffscreenCanvas.
import { BufferTarget, EncodedPacket, EncodedVideoPacketSource, Output, WebMOutputFormat } from "mediabunny";
import { drawScene, type Item, type Meta } from "../render";
import { Engine, loadWasm } from "../wasm";
import { negotiate } from "./codecs";
import type { WorkerRequest, WorkerResponse } from "./protocol";
import { frameCount, frameTime, frameTimestampUs, isKeyFrame, normalizeRange, withoutHidden } from "./timing";

const post = (m: WorkerResponse, transfer: Transferable[] = []) => (self as unknown as Worker).postMessage(m, transfer);

async function openEngine(sceneJson: string) {
  await loadWasm();
  const engine = new Engine(sceneJson);
  const meta: Meta = JSON.parse(engine.meta_json());
  return { engine, meta };
}

const sleep = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));

/** Test hook syntax: "hang:5", "throw:5", "encoder-error:5" (frame index after the colon). */
function parseHook(h?: string): { kind: string; at: number } | null {
  if (!h) return null;
  const [kind, at] = h.split(":");
  return { kind, at: Number(at ?? 0) };
}

/** Always WebM (VP9/VP8) here; the MP4 option transcodes this file afterwards (see mp4.ts). */
async function exportVideo(req: Extract<WorkerRequest, { type: "video" }>) {
  const { engine, meta } = await openEngine(req.sceneJson);
  const { width, height, fps } = req;
  const range = normalizeRange(meta.duration, req.start, req.end);
  if (!range) throw new Error("The chosen range is empty.");
  const total = frameCount(range, fps);
  const chosen = await negotiate(width, height, fps);
  if (!chosen) {
    const err = new Error("This browser has no video encoder for the chosen size.");
    (err as Error & { unsupported?: boolean }).unsupported = true;
    throw err;
  }
  const hook = parseHook(req.testHook);
  const target = new BufferTarget();
  const output = new Output({ format: new WebMOutputFormat(), target });
  const source = new EncodedVideoPacketSource(chosen.codec);
  output.addVideoTrack(source, { frameRate: fps });
  await output.start();

  const canvas = new OffscreenCanvas(width, height);
  const ctx = canvas.getContext("2d")!;

  // `failed` rejects as soon as the encoder errors, so no await below can hang on a dead encoder.
  let rejectFail!: (e: Error) => void;
  const failed = new Promise<never>((_, rej) => (rejectFail = rej));
  failed.catch(() => {});
  let failure: Error | null = null;
  const fail = (e: Error) => {
    if (failure) return;
    failure = e;
    rejectFail(e);
  };
  let pending: Promise<void> = Promise.resolve();
  const encoder = new VideoEncoder({
    output: (chunk, meta2) => {
      // Keep packets in order; mediabunny applies writer backpressure through the returned promise.
      pending = pending.then(() => source.add(EncodedPacket.fromEncodedChunk(chunk), meta2));
      pending.catch((e) => fail(new Error(`Writing the video file failed: ${(e as Error).message}`)));
    },
    error: (e) => fail(new Error(`Video encoder error: ${e.name}: ${e.message}`)),
  });

  try {
    encoder.configure(chosen.config);
    let lastPost = 0;
    for (let i = 0; i < total; i++) {
      if (failure) throw failure;
      if (hook && hook.at === i) {
        if (hook.kind === "hang") for (;;) /* a frame that never finishes */;
        if (hook.kind === "throw") throw new Error("Injected frame error");
        if (hook.kind === "encoder-error") fail(new Error("Video encoder error: injected"));
      }
      const items: Item[] = withoutHidden(JSON.parse(engine.frame_json(frameTime(range, fps, i))), req.hidden);
      drawScene(ctx, items, meta, width, height);
      const frame = new VideoFrame(canvas, { timestamp: frameTimestampUs(fps, i), duration: Math.round(1e6 / fps) });
      if (frame.displayWidth !== width || frame.displayHeight !== height) {
        frame.close();
        throw new Error(`Frame is ${frame.displayWidth}x${frame.displayHeight}, expected ${width}x${height}`);
      }
      encoder.encode(frame, { keyFrame: isKeyFrame(fps, i) });
      frame.close();
      // Backpressure: never let the encoder queue (and the GPU frames behind it) run away.
      while (encoder.encodeQueueSize > 6) {
        await Promise.race([new Promise<void>((r) => encoder.addEventListener("dequeue", () => r(), { once: true })), failed, sleep(100)]);
      }
      const now = performance.now();
      if (now - lastPost > 50 || i % 10 === 0 || i === total - 1) {
        lastPost = now;
        post({ type: "progress", done: i + 1, total, info: `${chosen.label} ${chosen.string}, encoder state ${encoder.state}, queue ${encoder.encodeQueueSize}` });
      }
    }
    await Promise.race([encoder.flush(), failed]);
    await Promise.race([pending, failed]);
    if (failure) throw failure;
    await output.finalize();
  } finally {
    try {
      if (encoder.state !== "closed") encoder.close();
    } catch {
      /* already closed */
    }
  }
  engine.free();
  const buffer = (target.buffer as ArrayBuffer).slice(0);
  post({ type: "done", buffer, mime: "video/webm", ext: "webm", codec: chosen.string, label: chosen.label }, [buffer]);
}

async function exportPng(req: Extract<WorkerRequest, { type: "png" }>) {
  const { engine, meta } = await openEngine(req.sceneJson);
  const canvas = new OffscreenCanvas(req.width, req.height);
  drawScene(canvas.getContext("2d")!, withoutHidden(JSON.parse(engine.frame_json(req.t)) as Item[], req.hidden), meta, req.width, req.height);
  engine.free();
  const blob = await canvas.convertToBlob({ type: "image/png" });
  const buffer = await blob.arrayBuffer();
  post({ type: "done", buffer, mime: "image/png", ext: "png", codec: "png", label: "PNG" }, [buffer]);
}

self.onmessage = async (e: MessageEvent<WorkerRequest>) => {
  try {
    if (e.data.type === "video") await exportVideo(e.data);
    else await exportPng(e.data);
  } catch (err) {
    post({ type: "error", message: (err as Error).message || String(err), unsupported: (err as { unsupported?: boolean }).unsupported });
  }
};

// Anything that escapes the handler above must still reach the dialog.
self.addEventListener("unhandledrejection", (e) => {
  post({ type: "error", message: `Unhandled error in the export worker: ${(e as PromiseRejectionEvent).reason?.message ?? (e as PromiseRejectionEvent).reason}` });
});
self.addEventListener("error", (e) => {
  post({ type: "error", message: `Export worker error: ${(e as ErrorEvent).message}` });
});
