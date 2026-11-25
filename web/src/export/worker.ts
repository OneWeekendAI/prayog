// Dedicated export worker: same wasm engine and same drawScene as the player, on an OffscreenCanvas.
import { BufferTarget, EncodedPacket, EncodedVideoPacketSource, Mp4OutputFormat, Output, WebMOutputFormat } from "mediabunny";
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

async function exportVideo(req: Extract<WorkerRequest, { type: "video" }>) {
  const { engine, meta } = await openEngine(req.sceneJson);
  const { width, height, fps, container } = req;
  const range = normalizeRange(meta.duration, req.start, req.end);
  if (!range) throw new Error("The chosen range is empty.");
  const total = frameCount(range, fps);

  const chosen = await negotiate(container, width, height, fps);
  if (!chosen) {
    const err = new Error("This browser has no video encoder for the chosen format and size.");
    (err as Error & { unsupported?: boolean }).unsupported = true;
    throw err;
  }

  const target = new BufferTarget();
  const output = new Output({ format: container === "mp4" ? new Mp4OutputFormat() : new WebMOutputFormat(), target });
  const source = new EncodedVideoPacketSource(chosen.codec);
  output.addVideoTrack(source, { frameRate: fps });
  await output.start();

  const canvas = new OffscreenCanvas(width, height);
  const ctx = canvas.getContext("2d")!;
  let encodeError: Error | null = null;
  let pending: Promise<void> = Promise.resolve();
  const encoder = new VideoEncoder({
    output: (chunk, meta2) => {
      // Keep packets in order; mediabunny applies writer backpressure through the returned promise.
      pending = pending.then(() => source.add(EncodedPacket.fromEncodedChunk(chunk), meta2));
      pending.catch((e) => (encodeError = e as Error));
    },
    error: (e) => (encodeError = e as Error),
  });
  encoder.configure(chosen.config);

  let lastPost = 0;
  for (let i = 0; i < total; i++) {
    if (encodeError) throw encodeError;
    const items: Item[] = withoutHidden(JSON.parse(engine.frame_json(frameTime(range, fps, i))), req.hidden);
    drawScene(ctx, items, meta, width, height);
    const frame = new VideoFrame(canvas, { timestamp: frameTimestampUs(fps, i), duration: Math.round(1e6 / fps) });
    encoder.encode(frame, { keyFrame: isKeyFrame(fps, i) });
    frame.close();
    // Backpressure: never let the encoder queue (and the GPU frames behind it) run away.
    while (encoder.encodeQueueSize > 6) await new Promise<void>((r) => encoder.addEventListener("dequeue", () => r(), { once: true }));
    const now = performance.now();
    if (now - lastPost > 80 || i === total - 1) {
      lastPost = now;
      post({ type: "progress", done: i + 1, total });
    }
  }
  await encoder.flush();
  encoder.close();
  await pending;
  if (encodeError) throw encodeError;
  await output.finalize();
  engine.free();
  const buffer = (target.buffer as ArrayBuffer).slice(0);
  post(
    { type: "done", buffer, mime: container === "mp4" ? "video/mp4" : "video/webm", ext: container, codec: chosen.string, label: chosen.label },
    [buffer],
  );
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
