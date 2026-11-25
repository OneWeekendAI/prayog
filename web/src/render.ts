// Canvas2D renderer for the engine's display list.
export type Item =
  | { type: "path"; id?: string; points: [number, number][]; stroke: string; width: number; opacity: number; closed: boolean; fill?: string; fill_opacity?: number; dash?: [number, number] }
  | { type: "circle"; id?: string; c: [number, number]; r: number; fill: string; opacity: number }
  | { type: "text"; id?: string; pos: [number, number]; text: string; size: number; color: string; align: string; opacity: number; rotate?: number; shown?: number };

export interface Meta {
  title: string;
  duration: number;
  background: string;
  viewport: { w: number; h: number };
}

/** Either kind of 2D context: the on-screen player and the export worker share one drawing path. */
export type Ctx2D = CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D;

/** Draw items letterboxed into a w x h pixel surface. The single drawing routine for player and export. */
export function drawScene(ctx: Ctx2D, items: Item[], meta: Meta, w: number, h: number) {
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.globalAlpha = 1;
  ctx.fillStyle = "#07080c";
  ctx.fillRect(0, 0, w, h);

  const { w: vw, h: vh } = meta.viewport;
  const s = Math.min(w / vw, h / vh);
  ctx.save();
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
        ctx.globalAlpha = Math.max(0, Math.min(1, it.fill_opacity ?? it.opacity));
        ctx.fillStyle = it.fill;
        ctx.fill();
        ctx.globalAlpha = Math.max(0, Math.min(1, it.opacity));
      }
      if (it.width > 0) {
        ctx.strokeStyle = it.stroke;
        ctx.lineWidth = it.width;
        if (it.dash) ctx.setLineDash(it.dash);
        ctx.stroke();
        if (it.dash) ctx.setLineDash([]);
      }
    } else if (it.type === "circle") {
      ctx.beginPath();
      ctx.arc(it.c[0], it.c[1], it.r, 0, Math.PI * 2);
      ctx.fillStyle = it.fill;
      ctx.fill();
    } else {
      ctx.font = `${it.size}px system-ui, -apple-system, "Segoe UI", sans-serif`;
      ctx.fillStyle = it.color;
      const w = ctx.measureText(it.text).width;
      const x0 = it.align === "center" ? -w / 2 : it.align === "right" ? -w : 0;
      ctx.textAlign = "left";
      ctx.save();
      ctx.translate(it.pos[0], it.pos[1]);
      if (it.rotate) ctx.rotate(it.rotate);
      ctx.fillText(it.shown === undefined ? it.text : Array.from(it.text).slice(0, it.shown).join(""), x0, 0);
      ctx.restore();
    }
  }
  ctx.globalAlpha = 1;
  ctx.restore();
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
  drawScene(canvas.getContext("2d")!, items, meta, w, h);
}

/** Canvas CSS pixel -> scene units (inverse of the letterbox transform in `draw`). */
export function toScene(meta: Meta, cw: number, ch: number, px: number, py: number) {
  const s = Math.min(cw / meta.viewport.w, ch / meta.viewport.h);
  return { x: (px - (cw - meta.viewport.w * s) / 2) / s, y: (py - (ch - meta.viewport.h * s) / 2) / s, scale: s };
}

const segDist = (px: number, py: number, a: [number, number], b: [number, number]) => {
  const dx = b[0] - a[0], dy = b[1] - a[1];
  const l2 = dx * dx + dy * dy;
  const t = l2 === 0 ? 0 : Math.max(0, Math.min(1, ((px - a[0]) * dx + (py - a[1]) * dy) / l2));
  return Math.hypot(px - (a[0] + t * dx), py - (a[1] + t * dy));
};

/**
 * Which object is at scene point (x, y)? Nearest path within `tol` scene px, circle, or text bbox.
 * Later items win ties (they are drawn on top). Items without an id are ignored.
 */
export function hitTest(
  items: Item[],
  x: number,
  y: number,
  tol: number,
  textWidth: (text: string, size: number) => number,
): string | null {
  let best: string | null = null;
  let bestD = Infinity;
  for (const it of items) {
    if (!it.id || it.opacity <= 0.02) continue;
    let d = Infinity;
    if (it.type === "path") {
      for (let i = 1; i < it.points.length; i++) d = Math.min(d, segDist(x, y, it.points[i - 1], it.points[i]) - it.width / 2);
      if (it.closed && it.points.length > 2) d = Math.min(d, segDist(x, y, it.points[it.points.length - 1], it.points[0]));
      if (d > tol) continue;
    } else if (it.type === "circle") {
      d = Math.hypot(x - it.c[0], y - it.c[1]) - it.r;
      if (d > tol) continue;
    } else {
      const w = textWidth(it.text, it.size);
      const x0 = it.align === "center" ? it.pos[0] - w / 2 : it.align === "right" ? it.pos[0] - w : it.pos[0];
      if (x < x0 || x > x0 + w || y < it.pos[1] - it.size || y > it.pos[1] + it.size * 0.25) continue;
      d = 0;
    }
    if (d <= bestD) {
      bestD = d;
      best = it.id;
    }
  }
  return best;
}

let measureCtx: CanvasRenderingContext2D | null = null;
/** Text width in scene px using the same font as `draw`. */
export function measureText(text: string, size: number): number {
  measureCtx ??= document.createElement("canvas").getContext("2d");
  if (!measureCtx) return text.length * size * 0.55;
  measureCtx.font = `${size}px system-ui, -apple-system, "Segoe UI", sans-serif`;
  return measureCtx.measureText(text).width;
}
