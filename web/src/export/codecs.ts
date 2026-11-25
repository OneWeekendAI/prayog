// Codec negotiation with VideoEncoder.isConfigSupported.
import { bitrateFor } from "./timing";

export type Container = "mp4" | "webm";
/** Codec names as mediabunny knows them. */
export type VideoCodecName = "avc" | "vp9" | "vp8";

export interface Candidate {
  codec: VideoCodecName;
  /** WebCodecs codec string. */
  string: string;
  label: string;
}

// H.264 levels: [level_idc hex, max macroblocks/s, max frame size in macroblocks]
const AVC_LEVELS: [string, number, number][] = [
  ["1f", 108000, 3600], // 3.1
  ["28", 245760, 8192], // 4.0
  ["2a", 522240, 8704], // 4.2
  ["33", 983040, 36864], // 5.1
  ["34", 2073600, 36864], // 5.2
];

export function avcLevel(width: number, height: number, fps: number): string {
  const mbs = Math.ceil(width / 16) * Math.ceil(height / 16);
  for (const [lv, rate, size] of AVC_LEVELS) if (mbs <= size && mbs * fps <= rate) return lv;
  return "34";
}

export function vp9Level(width: number, height: number): string {
  const px = width * height;
  if (px <= 1280 * 720) return "31";
  if (px <= 1920 * 1088) return "40";
  return "51";
}

/** Candidates in preference order. MP4: H.264 High, Baseline, then VP9. WebM: VP9, then VP8. */
export function candidates(container: Container, width: number, height: number, fps: number): Candidate[] {
  const vp9: Candidate = { codec: "vp9", string: `vp09.00.${vp9Level(width, height)}.08`, label: "VP9" };
  if (container === "webm") return [vp9, { codec: "vp8", string: "vp8", label: "VP8" }];
  const lv = avcLevel(width, height, fps);
  return [
    { codec: "avc", string: `avc1.6400${lv}`, label: "H.264 High" },
    { codec: "avc", string: `avc1.4200${lv}`, label: "H.264 Baseline" },
    vp9,
  ];
}

export interface Negotiated extends Candidate {
  config: VideoEncoderConfig;
}

/**
 * Encoder attempts in preference order. Hardware H.264 encoders can stall (never dequeue) on some machines, so the
 * worker walks this list when an attempt errors or stalls: default first, then a software realtime encoder, then
 * H.264 Baseline, then the VP9/VP8 candidates.
 */
export async function negotiateAll(container: Container, width: number, height: number, fps: number): Promise<Negotiated[]> {
  const bitrate = bitrateFor(width, height, fps);
  const cs = candidates(container, width, height, fps);
  const plan: { c: Candidate; software: boolean }[] = [];
  cs.forEach((c, i) => {
    plan.push({ c, software: false });
    if (i === 0 || c.codec === "avc") plan.push({ c, software: true });
  });
  const out: Negotiated[] = [];
  for (const { c, software } of plan) {
    const config: VideoEncoderConfig = {
      codec: c.string,
      width,
      height,
      bitrate,
      framerate: fps,
      latencyMode: software ? "realtime" : "quality",
      ...(software ? { hardwareAcceleration: "prefer-software" as const } : {}),
      ...(c.codec === "avc" ? { avc: { format: "avc" as const } } : {}),
    };
    try {
      const r = await VideoEncoder.isConfigSupported(config);
      if (r.supported) out.push({ ...c, label: software ? `${c.label}, software` : c.label, config: r.config ?? config });
    } catch {
      /* try the next candidate */
    }
  }
  return out;
}

export async function negotiate(container: Container, width: number, height: number, fps: number): Promise<Negotiated | null> {
  return (await negotiateAll(container, width, height, fps))[0] ?? null;
}
