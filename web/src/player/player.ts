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

/** A multiple-choice question: playback pauses at `beat` (seconds). */
export interface Quiz {
  id: string;
  question: string;
  choices: string[];
  answer: number;
  beat: number;
  explain?: string;
}

export interface PlayableScene {
  duration: number;
  objects: { id: string; type: string; text?: unknown; role?: unknown }[];
  timeline: { action: string; target?: unknown; start: number; duration: number }[];
  trackers?: Record<string, number>;
  interactive?: Interactive[];
  quiz?: Quiz[];
  /** Voice-over lines (`narrate`): one per caption; `duration` is set once the audio was synthesized. */
  narration?: { caption: string; text?: string; duration?: number }[];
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

/** Valid questions only (2+ choices, answer in range, beat inside the scene), in time order. Old scenes have none. */
export function quizzesOf(scene: PlayableScene): Quiz[] {
  return (scene.quiz ?? [])
    .filter(
      (q) =>
        q && typeof q.question === "string" && Array.isArray(q.choices) && q.choices.length >= 2 && Number.isInteger(q.answer) && q.answer >= 0 && q.answer < q.choices.length &&
        Number.isFinite(q.beat) && q.beat >= 0 && q.beat <= scene.duration,
    )
    .sort((a, b) => a.beat - b.beat);
}

/** The first question whose beat is passed when moving from `prev` to `next` (prev < beat <= next), if any. */
export function crossedQuiz(prev: number, next: number, quizzes: Quiz[]): Quiz | undefined {
  return quizzes.find((q) => q.beat > prev + EPS && q.beat <= next + EPS);
}

export interface Graded {
  correct: boolean;
  /** Index of the right choice, to mark it when the viewer picked another. */
  answer: number;
}

/** Grade the viewer's pick (a choice index). */
export function gradeAnswer(q: Quiz, picked: number): Graded {
  return { correct: picked === q.answer, answer: q.answer };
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

/** Does the scene have synthesized voice-over? Then the player looks for the audio next to the scene. */
export const hasNarration = (scene: PlayableScene): boolean => (scene.narration ?? []).some((n) => Number.isFinite(n.duration) && (n.duration ?? 0) > 0);

/** `lesson.json` -> `lesson.wav` (query string kept off, a name without .json just gets .wav). */
export function narrationUrlFor(sceneUrl: string): string {
  const [path] = sceneUrl.split(/[?#]/);
  return path.replace(/\.json$/i, "") + ".wav";
}

/** Audio is allowed to drift this far from the scene clock (seconds) before it is re-seeked. */
export const AUDIO_DRIFT = 0.25;

export interface AudioCmd {
  /** Seek the audio element to this time first (absent: leave it). */
  seek?: number;
  /** Whether the audio should be playing afterwards. */
  play: boolean;
}

/** What to do with the audio element so it follows the scene clock `t` (the audio track is as long as the scene):
 *  play only while the scene plays and the audio has not ended, jump when it drifts or after a seek. */
export function syncAudio(t: number, audioT: number, playing: boolean, audioDuration: number, drift = AUDIO_DRIFT): AudioCmd {
  const inside = t < audioDuration - 1e-3;
  const cmd: AudioCmd = { play: playing && inside };
  if (Math.abs(audioT - t) > (playing ? drift : 0.02)) cmd.seek = Math.min(Math.max(t, 0), Math.max(audioDuration - 1e-3, 0));
  return cmd;
}
