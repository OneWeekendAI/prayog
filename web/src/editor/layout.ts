// Canvas shape handling. Scene units have a fixed short side of 720; pixel resolution is chosen at export time.
// Everything here is driven by the ui_schema field kinds (point2/rect = positions, `scales` numbers = sizes),
// so new object kinds are picked up automatically.
import type { Scene, SceneObj, Schema } from "./schema";

export const SHORT_SIDE = 720;
export type Viewport = { w: number; h: number };
export const ASPECTS: Record<string, [number, number]> = { "16:9": [16, 9], "9:16": [9, 16], "1:1": [1, 1], "4:3": [4, 3] };

/** Viewport in scene units for an aspect preset (short side fixed at 720). */
export function viewportForAspect(id: string): Viewport | undefined {
  const a = ASPECTS[id];
  if (!a) return;
  const k = SHORT_SIDE / Math.min(a[0], a[1]);
  return { w: Math.round(a[0] * k), h: Math.round(a[1] * k) };
}
/** Which preset has this shape (any scale), or "custom". */
export function aspectOf(vp: Viewport): string {
  for (const [id, [w, h]] of Object.entries(ASPECTS)) if (Math.abs(vp.w / vp.h - w / h) < 0.005) return id;
  return "custom";
}

type Box = { x0: number; y0: number; x1: number; y1: number };
const r2 = (n: number) => Math.round(n * 100) / 100;
const isNum = (v: unknown): v is number => typeof v === "number" && isFinite(v);
const nums = (v: unknown, n: number): number[] | undefined => (Array.isArray(v) && v.length >= n && v.slice(0, n).every(isNum) ? (v as number[]) : undefined);

/** Rough on-canvas extent of a text object (no font metrics available here). */
function textBox(o: SceneObj, x: number, y: number): Box {
  const size = isNum(o.size) ? o.size : 28;
  const w = String(o.text ?? "").length * size * 0.55;
  const align = o.align ?? "center";
  const x0 = align === "left" ? x : align === "right" ? x - w : x - w / 2;
  return { x0, y0: y - size / 2, x1: x0 + w, y1: y + size / 2 };
}

/** Bounding box of everything placed in canvas units, or undefined for an empty scene. */
export function contentBounds(scene: Scene, schema: Schema): Box | undefined {
  let b: Box | undefined;
  const add = (x0: number, y0: number, x1: number, y1: number) => {
    b = b ? { x0: Math.min(b.x0, x0), y0: Math.min(b.y0, y0), x1: Math.max(b.x1, x1), y1: Math.max(b.y1, y1) } : { x0, y0, x1, y1 };
  };
  for (const o of scene.objects) {
    for (const f of schema.objects[o.type]?.fields ?? []) {
      if (f.kind === "rect") {
        const r = nums(o[f.key], 4);
        if (r) add(r[0], r[1], r[0] + r[2], r[1] + r[3]);
      } else if (f.kind === "point2") {
        const p = nums(o[f.key], 2);
        if (!p || o.on) continue; // text placed on axes ignores its pixel position
        if (o.type === "text") {
          const t = textBox(o, p[0], p[1]);
          add(t.x0, t.y0, t.x1, t.y1);
        } else add(p[0], p[1], p[0], p[1]);
      }
    }
  }
  return b;
}

type Map1 = { s: number; ox: number; oy: number };
/** Apply x' = x*s+ox, y' = y*s+oy to every position and size field. Mutates `scene`. */
function transform(scene: Scene, schema: Schema, m: Map1) {
  for (const o of scene.objects) {
    for (const f of schema.objects[o.type]?.fields ?? []) {
      const v = o[f.key];
      if (f.kind === "rect") {
        const r = nums(v, 4);
        if (r) o[f.key] = [r2(r[0] * m.s + m.ox), r2(r[1] * m.s + m.oy), r2(r[2] * m.s), r2(r[3] * m.s), ...(v as number[]).slice(4)];
      } else if (f.kind === "point2") {
        const p = nums(v, 2);
        if (p) o[f.key] = [r2(p[0] * m.s + m.ox), r2(p[1] * m.s + m.oy), ...(v as number[]).slice(2)];
      } else if (f.scales && isNum(v)) o[f.key] = r2(v * m.s);
    }
  }
}

/**
 * Pure: return a copy of `scene` with viewport `vp`, content uniformly scaled to fit and centred.
 * The fit uses the content's bounding box (with a small margin) so switching 16:9 -> 9:16 -> 16:9 keeps
 * the content filling the frame instead of shrinking each time. Empty scenes only change viewport.
 */
export function fitContent(scene: Scene, schema: Schema, vp: Viewport): Scene {
  const out = JSON.parse(JSON.stringify(scene)) as Scene;
  const b = contentBounds(out, schema);
  if (b) {
    const bw = Math.max(b.x1 - b.x0, 1e-6);
    const bh = Math.max(b.y1 - b.y0, 1e-6);
    const m = 0.04 * Math.min(vp.w, vp.h);
    const s = Math.min((vp.w - 2 * m) / bw, (vp.h - 2 * m) / bh);
    transform(out, schema, { s, ox: vp.w / 2 - ((b.x0 + b.x1) / 2) * s, oy: vp.h / 2 - ((b.y0 + b.y1) / 2) * s });
  }
  out.viewport = { w: vp.w, h: vp.h };
  return out;
}

/**
 * Migration on load. A scene whose viewport has a preset's shape but another scale (e.g. 1920x1080) and whose
 * content already fits inside the normalised viewport just gets the viewport normalised; content is untouched.
 * Anything else (content genuinely laid out for the big canvas, or custom shapes) is left alone.
 */
export function normalizeViewport(scene: Scene, schema: Schema): Scene {
  const vp = scene.viewport;
  const id = aspectOf(vp);
  const target = viewportForAspect(id);
  if (!target || (target.w === vp.w && target.h === vp.h)) return scene;
  const b = contentBounds(scene, schema);
  if (b && (b.x0 < -1 || b.y0 < -1 || b.x1 > target.w + 1 || b.y1 > target.h + 1)) return scene;
  return { ...scene, viewport: target };
}
