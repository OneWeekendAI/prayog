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

export async function negotiate(container: Container, width: number, height: number, fps: number): Promise<Negotiated | null> {
  const bitrate = bitrateFor(width, height, fps);
  for (const c of candidates(container, width, height, fps)) {
    const config: VideoEncoderConfig = {
      codec: c.string,
      width,
      height,
      bitrate,
      framerate: fps,
      latencyMode: "quality",
      ...(c.codec === "avc" ? { avc: { format: "avc" as const } } : {}),
    };
    try {
      const r = await VideoEncoder.isConfigSupported(config);
      if (r.supported) return { ...c, config: r.config ?? config };
    } catch {
      /* try the next candidate */
    }
  }
  return null;
}
