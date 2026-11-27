export interface PlayerParams {
  scene: string;
  start: number;
  autoplay: boolean;
  /** Narration audio URL from `narration=`, or "" (then the page derives `<scene>.wav` when the scene has narration). */
  narration: string;
}

/** Query string of player.html: `scene` (URL), `t` (start seconds), `autoplay` (1/true), `narration` (WAV URL; default: the scene URL with .wav). */
export function playerParams(search: string): PlayerParams {
  const q = new URLSearchParams(search);
  const t = parseFloat(q.get("t") ?? "");
  const ap = q.get("autoplay");
  return { scene: q.get("scene") ?? "", start: Number.isFinite(t) && t > 0 ? t : 0, autoplay: ap === "1" || ap === "true", narration: q.get("narration") ?? "" };
}
