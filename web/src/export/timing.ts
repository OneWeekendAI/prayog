// Pure helpers for export: resolution scaling, frame times, ranges, bitrate, file names. No DOM, so they are unit-tested.

export type ResolutionId = "720p" | "1080p" | "4k";
/** Short side in pixels for each preset (so 9:16 and 1:1 scenes stay at the same quality level). */
export const SHORT_SIDE: Record<ResolutionId, number> = { "720p": 720, "1080p": 1080, "4k": 2160 };
export const FPS_CHOICES = [24, 30, 60] as const;

const even = (n: number) => Math.max(2, Math.round(n / 2) * 2);

/** Output size for a preset, keeping the scene's aspect ratio. Both sides are even (H.264 needs that). */
export function scaleResolution(viewport: { w: number; h: number }, res: ResolutionId): { width: number; height: number } {
  const short = SHORT_SIDE[res];
  const { w, h } = viewport;
  if (w >= h) return { width: even((short * w) / h), height: even(short) };
  return { width: even(short), height: even((short * h) / w) };
}

export interface Range {
  start: number;
  end: number;
}

/** Clamp a requested range into [0, duration]; returns null when it is empty or not finite. */
export function normalizeRange(duration: number, start: number, end: number): Range | null {
  if (![duration, start, end].every(Number.isFinite)) return null;
  const s = Math.max(0, Math.min(duration, start));
  const e = Math.max(0, Math.min(duration, end));
  return e - s > 1e-9 ? { start: s, end: e } : null;
}

/** Drop items whose object is hidden in the editor, exactly as the preview does. */
export function withoutHidden<T extends { id?: string }>(items: T[], hidden: readonly string[]): T[] {
  return hidden.length ? items.filter((i) => !i.id || !hidden.includes(i.id)) : items;
}

/** Number of frames covering [start, end) at `fps`. */
export function frameCount(range: Range, fps: number): number {
  return Math.max(1, Math.ceil((range.end - range.start) * fps - 1e-9));
}

/** Time of frame i: exactly start + i / fps (no accumulated error). */
export const frameTime = (range: Range, fps: number, i: number): number => range.start + i / fps;

/** Presentation timestamp of frame i in microseconds, relative to the start of the export. */
export const frameTimestampUs = (fps: number, i: number): number => Math.round((i * 1e6) / fps);

/** Keyframe every 2 seconds. */
export const keyFrameInterval = (fps: number): number => Math.round(fps * 2);
export const isKeyFrame = (fps: number, i: number): boolean => i % keyFrameInterval(fps) === 0;

/** Bitrate scaled to pixels per second; clamped to a sane band. */
export function bitrateFor(width: number, height: number, fps: number, bitsPerPixel = 0.09): number {
  return Math.round(Math.min(80_000_000, Math.max(1_000_000, width * height * fps * bitsPerPixel)));
}

export function formatEta(seconds: number): string {
  if (!Number.isFinite(seconds) || seconds < 0) return "--";
  const s = Math.round(seconds);
  return s >= 60 ? `${Math.floor(s / 60)}m ${String(s % 60).padStart(2, "0")}s` : `${s}s`;
}

/** A safe download file name from the scene title. */
export function fileBase(title: string): string {
  const base = title
    .normalize("NFKD")
    .replace(/[̀-ͯ]/g, "")
    .replace(/[^A-Za-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .toLowerCase();
  return base || "prayog-scene";
}
