// WebM encoder choice: VP9 if the browser can encode it at this size, else VP8.
import { bitrateFor } from "./timing";

export interface Negotiated {
  codec: "vp9" | "vp8";
  string: string;
  label: string;
  config: VideoEncoderConfig;
}

const vp9Level = (w: number, h: number) => (w * h <= 1280 * 720 ? "31" : w * h <= 1920 * 1088 ? "40" : "51");

export async function negotiate(width: number, height: number, fps: number): Promise<Negotiated | null> {
  const base = { width, height, bitrate: bitrateFor(width, height, fps), framerate: fps };
  const options = [
    { codec: "vp9" as const, string: `vp09.00.${vp9Level(width, height)}.08`, label: "VP9" },
    { codec: "vp8" as const, string: "vp8", label: "VP8" },
  ];
  for (const o of options) {
    const config: VideoEncoderConfig = { ...base, codec: o.string };
    try {
      const r = await VideoEncoder.isConfigSupported(config);
      if (r.supported) return { ...o, config: r.config ?? config };
    } catch {
      /* try the next one */
    }
  }
  return null;
}
