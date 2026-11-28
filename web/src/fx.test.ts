// 2.5D effects in the Canvas2D renderer: the engine (real wasm) emits `fx` on styled items and `drawScene` turns them into
// gradient fills, shadow state around the fill, and a border stroke, scaled by the letterbox transform and the item's alpha.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { Engine, initSync } from "./wasm/prayog_wasm";
import { drawScene, rgba, type Item, type Meta } from "./render";

const scene = (style: string, extra = "") =>
  JSON.stringify({
    version: "0.1",
    duration: 1,
    viewport: { w: 200, h: 200 },
    background: "#000000",
    objects: [
      { id: "ax", type: "axes", x_range: [0, 200, 50], y_range: [0, 200, 50], rect: [0, 0, 200, 200], show: false },
      { id: "sq", type: "polygon", on: "ax", points: [["50", "50"], ["130", "50"], ["130", "130"], ["50", "130"]], fill: "#3366cc", closed: true, style: JSON.parse(style), ...JSON.parse(extra || "{}") },
    ],
    timeline: [{ action: "fade_in", target: "sq", start: 0, duration: 0 }],
  });

function items(style: string, extra?: string): { items: Item[]; meta: Meta } {
  initSync({ module: readFileSync(join(process.cwd(), "src/wasm/prayog_wasm_bg.wasm")) });
  const e = new Engine(scene(style, extra));
  return { items: JSON.parse(e.frame_json(0.5)), meta: JSON.parse(e.meta_json()) };
}

/** Records the state at every fill/stroke call. `scale` is the transform's x scale. */
function recorder(scale: number) {
  const ops: any[] = [];
  const state: any = { shadowBlur: 0, shadowOffsetX: 0, shadowOffsetY: 0, shadowColor: "rgba(0,0,0,0)", globalAlpha: 1, fillStyle: "", strokeStyle: "", lineWidth: 1 };
  const grads: any[] = [];
  const ctx: any = new Proxy(state, {
    get(t, k: string) {
      if (k in t) return t[k];
      if (k === "getTransform") return () => ({ a: scale });
      if (k === "createLinearGradient" || k === "createRadialGradient") {
        return (...a: number[]) => {
          const g = { kind: k, args: a, stops: [] as [number, string][], addColorStop(o: number, c: string) { this.stops.push([o, c]); } };
          grads.push(g);
          return g;
        };
      }
      if (k === "fill" || k === "stroke") return () => ops.push({ op: k, ...t, fillStyle: t.fillStyle });
      return () => {};
    },
    set(t, k, v) {
      t[k] = v;
      return true;
    },
  });
  return { ctx, ops, grads };
}

describe("canvas effects", () => {
  it("rgba converts hex and multiplies alpha", () => {
    expect(rgba("#ff0000", 0.5)).toBe("rgba(255,0,0,0.5)");
    expect(rgba("#0f08")).toBe("#0f08"); // 4-digit form is not used by the engine; left untouched
    expect(rgba("#00000080", 0.5)).toBe("rgba(0,0,0,0.251)");
  });

  it("an unstyled item draws exactly as before: plain fill, no shadow, no gradient", () => {
    const { items: it, meta } = items("{}");
    const { ctx, ops, grads } = recorder(1);
    drawScene(ctx, it, meta, 200, 200);
    expect(grads.length).toBe(0);
    expect(ops.every((o) => o.shadowBlur === 0)).toBe(true);
  });

  it("gradient fill uses a CanvasGradient across the item's box", () => {
    const { items: it, meta } = items('{"gradient":{"kind":"linear","angle":0,"stops":["#ff0000","#0000ff"]}}');
    const { ctx, ops, grads } = recorder(1);
    drawScene(ctx, it, meta, 200, 200);
    expect(grads.length).toBe(1);
    expect(grads[0].kind).toBe("createLinearGradient");
    expect(grads[0].args).toEqual([50, 110, 130, 110]); // left to right over x 50..130 at mid height (screen y 70..150)
    expect(grads[0].stops).toEqual([[0, "#ff0000"], [1, "#0000ff"]]);
    expect(ops.some((o) => o.op === "fill" && o.fillStyle === grads[0])).toBe(true);
    const r = recorder(1);
    drawScene(r.ctx, items('{"gradient":{"kind":"radial","stops":["#fff","#000"]}}').items, meta, 200, 200);
    expect(r.grads[0].kind).toBe("createRadialGradient");
  });

  it("shadow is set during the fill (scaled to device pixels, with the item's opacity) and reset afterwards", () => {
    const { items: it, meta } = items('{"shadow":{"dx":10,"dy":4,"blur":8,"color":"#000000","opacity":0.5}}');
    const { ctx, ops } = recorder(2);
    drawScene(ctx, it, meta, 400, 400);
    const f = ops.find((o) => o.op === "fill" && o.shadowBlur > 0)!;
    expect(f).toBeTruthy();
    expect([f.shadowOffsetX, f.shadowOffsetY, f.shadowBlur]).toEqual([20, 8, 16]);
    expect(f.shadowColor).toBe("rgba(0,0,0,0.5)");
    expect(f.globalAlpha).toBe(1);
    expect(ctx.shadowBlur).toBe(0);
    const half = recorder(1);
    drawScene(half.ctx, items('{"shadow":{"opacity":1}}', '{"opacity":"0.5"}').items, meta, 200, 200);
    expect(half.ops.find((o) => o.shadowBlur > 0)!.globalAlpha).toBeCloseTo(0.5, 5);
  });

  it("border strokes the shape in the border colour and replaces the polygon outline", () => {
    const { items: it, meta } = items('{"border":{"color":"#00ff00","width":6}}');
    const { ctx, ops } = recorder(1);
    drawScene(ctx, it, meta, 200, 200);
    const strokes = ops.filter((o) => o.op === "stroke");
    expect(strokes.length).toBe(1);
    expect(strokes[0].strokeStyle).toBe("#00ff00");
    expect(strokes[0].lineWidth).toBe(6);
  });

  it("extrusion arrives as extra filled items drawn before the shape", () => {
    const { items: it } = items('{"extrude":{"depth":20,"side_shade":0.5}}');
    const fills = it.filter((i) => i.type === "path" && i.fill);
    expect(fills.length).toBeGreaterThanOrEqual(4);
    expect((fills[fills.length - 1] as any).fill).toBe("#3366cc");
    expect((fills[0] as any).fill).not.toBe("#3366cc");
  });
});
