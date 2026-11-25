// Canvas2D renderer for the engine's display list.
export type Item =
  | { type: "path"; points: [number, number][]; stroke: string; width: number; opacity: number; closed: boolean; fill?: string }
  | { type: "circle"; c: [number, number]; r: number; fill: string; opacity: number }
  | { type: "text"; pos: [number, number]; text: string; size: number; color: string; align: string; opacity: number };

export interface Meta {
  title: string;
  duration: number;
  background: string;
  viewport: { w: number; h: number };
}

/** Draw items letterboxed into the canvas (CSS size cw x ch, device pixel ratio dpr). */
export function draw(
  canvas: HTMLCanvasElement,
  items: Item[],
  meta: Meta,
  cw: number,
  ch: number,
  dpr: number,
) {
  const w = Math.max(1, Math.round(cw * dpr));
  const h = Math.max(1, Math.round(ch * dpr));
  if (canvas.width !== w || canvas.height !== h) {
    canvas.width = w;
    canvas.height = h;
  }
  const ctx = canvas.getContext("2d")!;
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.fillStyle = "#07080c";
  ctx.fillRect(0, 0, w, h);

  const { w: vw, h: vh } = meta.viewport;
  const s = Math.min(w / vw, h / vh);
  ctx.setTransform(s, 0, 0, s, (w - vw * s) / 2, (h - vh * s) / 2);
  ctx.fillStyle = meta.background;
  ctx.fillRect(0, 0, vw, vh);
  ctx.beginPath();
  ctx.rect(0, 0, vw, vh);
  ctx.clip();
  ctx.lineCap = "round";
  ctx.lineJoin = "round";

  for (const it of items) {
    ctx.globalAlpha = Math.max(0, Math.min(1, it.opacity));
    if (it.type === "path") {
      if (it.points.length < 2) continue;
      ctx.beginPath();
      ctx.moveTo(it.points[0][0], it.points[0][1]);
      for (let i = 1; i < it.points.length; i++) ctx.lineTo(it.points[i][0], it.points[i][1]);
      if (it.closed) ctx.closePath();
      if (it.fill) {
        ctx.fillStyle = it.fill;
        ctx.fill();
      }
      ctx.strokeStyle = it.stroke;
      ctx.lineWidth = it.width;
      ctx.stroke();
    } else if (it.type === "circle") {
      ctx.beginPath();
      ctx.arc(it.c[0], it.c[1], it.r, 0, Math.PI * 2);
      ctx.fillStyle = it.fill;
      ctx.fill();
    } else {
      ctx.font = `${it.size}px system-ui, -apple-system, "Segoe UI", sans-serif`;
      ctx.fillStyle = it.color;
      ctx.textAlign = it.align === "center" ? "center" : it.align === "right" ? "right" : "left";
      ctx.fillText(it.text, it.pos[0], it.pos[1]);
    }
  }
  ctx.globalAlpha = 1;
}
