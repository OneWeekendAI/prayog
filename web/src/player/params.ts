export interface PlayerParams {
  scene: string;
  start: number;
  autoplay: boolean;
}

/** Query string of player.html: `scene` (URL), `t` (start seconds), `autoplay` (1/true). */
export function playerParams(search: string): PlayerParams {
  const q = new URLSearchParams(search);
  const t = parseFloat(q.get("t") ?? "");
  const ap = q.get("autoplay");
  return { scene: q.get("scene") ?? "", start: Number.isFinite(t) && t > 0 ? t : 0, autoplay: ap === "1" || ap === "true" };
}
