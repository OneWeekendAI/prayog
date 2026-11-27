/** Pure logic of the interactive player: beats from a scene, beat navigation, pause points and slider overrides.
 *  No DOM and no engine, so it is unit-testable; the engine only gets the overrides as JSON. */
import { captionCues } from "../export/vtt";

export interface Beat {
  /** Beat id: the caption object's id without a `_caption` suffix (`beat2_caption` gives `beat2`). */
  id: string;
  start: number;
  end: number;
  /** The caption text, inline-math dollars removed. */
  text: string;
}

export interface Interactive {
  var: string;
  min: number;
  max: number;
  step?: number;
  label?: string;
  /** Pause at the end of this beat to offer the slider. */
  beat?: string;
}

export interface PlayableScene {
  duration: number;
  objects: { id: string; type: string; text?: unknown; role?: unknown }[];
  timeline: { action: string; target?: unknown; start: number; duration: number }[];
  trackers?: Record<string, number>;
  interactive?: Interactive[];
}

/** Beats = the caption intervals of the scene (what lesson_storyboard / timeline_beat produce), in time order. */
export function beatsOf(scene: PlayableScene): Beat[] {
  const out: Beat[] = [];
  for (const o of scene.objects) {
    for (const c of captionCues({ ...scene, objects: [o] })) {
      out.push({ id: o.id.replace(/_caption$/, ""), start: c.start, end: c.end, text: c.text.replace(/\$/g, "") });
    }
  }
  return out.sort((a, b) => a.start - b.start || a.end - b.end);
}

/** Valid interactive vars only (a known tracker, min < max). Old scenes have none. */
export function interactivesOf(scene: PlayableScene): Interactive[] {
  return (scene.interactive ?? []).filter(
    (i) => i && typeof i.var === "string" && Number.isFinite(i.min) && Number.isFinite(i.max) && i.min < i.max && (!scene.trackers || i.var in scene.trackers),
  );
}

const EPS = 1e-6;

/** Index of the beat playing at `t` (the last one that has started), -1 before the first. */
export function beatIndexAt(beats: Beat[], t: number): number {
  let k = -1;
  for (let i = 0; i < beats.length; i++) if (beats[i].start <= t + EPS) k = i;
  return k;
}

/** Caption shown at `t`: the beat's text while inside its interval, else "". */
export function captionAt(beats: Beat[], t: number): string {
  const b = beats[beatIndexAt(beats, t)];
  return b && t < b.end ? b.text : "";
}

/** Where "next beat" goes: the start of the next beat, or null after the last one. */
export function nextBeatTime(beats: Beat[], t: number): number | null {
  const n = beats.find((b) => b.start > t + 0.05);
  return n ? n.start : null;
}

/** Where "previous beat" goes: restart the current beat if it is well under way, else the one before; 0 at the start. */
export function prevBeatTime(beats: Beat[], t: number): number {
  const i = beatIndexAt(beats, t);
  if (i < 0) return 0;
  if (t - beats[i].start > 0.8) return beats[i].start;
  return i > 0 ? beats[i - 1].start : 0;
}

/** Times at which playback pauses to offer a slider: the end of each interactive var's beat. */
export function pauseTimes(beats: Beat[], interactive: Interactive[]): number[] {
  const ts = new Set<number>();
  for (const iv of interactive) {
    const b = iv.beat ? beats.find((x) => x.id === iv.beat) : undefined;
    if (b) ts.add(b.end);
  }
  return [...ts].sort((a, b) => a - b);
}

/** The pause point passed when moving from `prev` to `next` (prev < pause <= next), if any. */
export function crossedPause(prev: number, next: number, pauses: number[]): number | undefined {
  return pauses.find((p) => p > prev + EPS && p <= next + EPS);
}

/** Snap a slider value to its step grid (from min) and clamp it. */
export function snapValue(v: number, iv: Interactive): number {
  const step = iv.step && iv.step > 0 ? iv.step : (iv.max - iv.min) / 100;
  const k = Math.round((v - iv.min) / step);
  const r = Math.round((iv.min + k * step) * 1e9) / 1e9;
  return Math.min(iv.max, Math.max(iv.min, r));
}

export type Overrides = Readonly<Record<string, number>>;

/** A new override map with `name` pinned to `value` (the input is not mutated). */
export function setOverride(o: Overrides, name: string, value: number): Overrides {
  return Number.isFinite(value) ? { ...o, [name]: value } : o;
}

/** What the engine's `frame_json_with` takes. */
export const overridesJson = (o: Overrides): string => JSON.stringify(o);

/** Slider value to show: the override if the viewer set one, else the timeline value. */
export const shownValue = (name: string, o: Overrides, timeline: Record<string, number>): number => o[name] ?? timeline[name] ?? 0;

export const fmtTime = (s: number) => `${s.toFixed(1)}s`;
