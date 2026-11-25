// WebVTT captions from a scene: every text object with role "caption" becomes a cue over its visible interval.

interface SceneLike {
  duration: number;
  objects: { id: string; type: string; text?: unknown; role?: unknown }[];
  timeline: { action: string; target?: unknown; start: number; duration: number }[];
}

export interface Cue {
  start: number;
  end: number;
  text: string;
}

/**
 * Visible interval of a caption: from its first reveal (create / fade_in) until the next fade_out begins,
 * or the end of the scene. Cues are ordered by start time. Captions never revealed produce no cue.
 */
export function captionCues(scene: SceneLike, hidden: readonly string[] = []): Cue[] {
  const cues: Cue[] = [];
  for (const o of scene.objects) {
    if (hidden.includes(o.id) || o.type !== "text" || o.role !== "caption" || typeof o.text !== "string" || !o.text.trim()) continue;
    const acts = scene.timeline.filter((a) => a.target === o.id).sort((a, b) => a.start - b.start);
    const reveal = acts.find((a) => a.action === "fade_in" || a.action === "create");
    if (!reveal) continue;
    const out = acts.find((a) => a.action === "fade_out" && a.start >= reveal.start);
    const end = Math.min(scene.duration, out ? out.start : scene.duration);
    if (end > reveal.start) cues.push({ start: reveal.start, end, text: o.text.trim() });
  }
  return cues.sort((a, b) => a.start - b.start || a.end - b.end);
}

export function vttTime(sec: number): string {
  const ms = Math.round(Math.max(0, sec) * 1000);
  const h = Math.floor(ms / 3_600_000);
  const m = Math.floor((ms % 3_600_000) / 60_000);
  const s = Math.floor((ms % 60_000) / 1000);
  const p = (n: number, w = 2) => String(n).padStart(w, "0");
  return `${p(h)}:${p(m)}:${p(s)}.${p(ms % 1000, 3)}`;
}

const escapeText = (t: string) => t.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/\r?\n\s*\n/g, "\n");

/** Whole file. With a range, cues are clipped to it and shifted so the exported video starts at 0. */
export function toVtt(cues: Cue[], range?: { start: number; end: number }): string {
  const out = ["WEBVTT", ""];
  let n = 0;
  for (const c of cues) {
    let { start, end } = c;
    if (range) {
      start = Math.max(start, range.start) - range.start;
      end = Math.min(end, range.end) - range.start;
    }
    if (end <= start) continue;
    out.push(String(++n), `${vttTime(start)} --> ${vttTime(end)}`, escapeText(c.text), "");
  }
  return out.join("\n");
}
