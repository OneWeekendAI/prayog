// Icons: the real wasm engine turns the `icon` object into shape items (with `stroke`, `evenodd`, `fx`); render.ts draws them
// with Canvas2D: a stroke-only shape strokes with its cap, join and width, a filled one fills (even-odd when asked), effects
// reach shapes, and plain math shapes still draw as a single fill. A recording context stands in for the canvas.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { beforeAll, describe, expect, it } from "vitest";
import { Engine, initSync } from "./wasm/prayog_wasm";
import { drawScene, type Item, type Meta } from "./render";

class FakePath2D {
  constructor(public d: string) {}
}

const OUTLINE = { d: "M0 0L10 0L10 10", stroke: "currentColor", stroke_width: 2, cap: "square", join: "bevel" };
const RING = { d: "M0 0L10 0L10 10L0 10ZM3 3L7 3L7 7L3 7Z", fill: "#00ff00", evenodd: true };

function scene(paths: unknown[], extra: Record<string, unknown> = {}) {
  return JSON.stringify({
    version: "0.1",
    duration: 2,
    viewport: { w: 200, h: 200 },
    background: "#000000",
    objects: [{ id: "i", type: "icon", paths, view_box: [0, 0, 10, 10], pos: ["100", "100"], size: "100", color: "#ff0000", ...extra }],
    timeline: [{ action: "fade_in", target: "i", start: 0, duration: 0 }],
  });
}

function frame(json: string): { items: Item[]; meta: Meta } {
  const e = new Engine(json);
  return { items: JSON.parse(e.frame_json(1)), meta: JSON.parse(e.meta_json()) };
}

/** Records fill/stroke calls with the state at the time of the call. */
function recorder() {
  const ops: any[] = [];
  const state: any = { fillStyle: "", strokeStyle: "", lineWidth: 1, lineCap: "butt", lineJoin: "miter", globalAlpha: 1, shadowBlur: 0, shadowColor: "rgba(0,0,0,0)", shadowOffsetX: 0, shadowOffsetY: 0 };
  const ctx: any = new Proxy(state, {
    get(t, k: string) {
      if (k in t) return t[k];
      if (k === "getTransform") return () => ({ a: 1 });
      if (k === "createLinearGradient" || k === "createRadialGradient") return () => ({ addColorStop() {} });
      if (k === "fill") return (p: FakePath2D, rule?: string) => ops.push({ op: "fill", d: p?.d, rule: rule ?? "nonzero", ...t });
      if (k === "stroke") return (p: FakePath2D) => ops.push({ op: "stroke", d: p?.d, ...t });
      return () => {};
    },
    set(t, k, v) {
      t[k] = v;
      return true;
    },
  });
  return { ctx, ops };
}

beforeAll(() => {
  (globalThis as any).Path2D = FakePath2D;
  initSync({ module: readFileSync(join(process.cwd(), "src/wasm/prayog_wasm_bg.wasm")) });
});

describe("icons through the real engine and render.ts", () => {
  it("an outline icon arrives as a stroke-only shape with cap, join and a width scaled to the size", () => {
    const { items } = frame(scene([OUTLINE]));
    const sh = items.filter((i) => i.type === "shape") as Extract<Item, { type: "shape" }>[];
    expect(sh).toHaveLength(1);
    expect(sh[0].id).toBe("i");
    expect(sh[0].fill).toBe("none");
    // 2 view-box units at 10 px per unit
    expect(sh[0].stroke).toEqual({ color: "#ff0000", width: 20, cap: "square", join: "bevel" });
    expect(sh[0].d).toBe("M50 50L150 50L150 150");
  });

  it("drawScene strokes it (colour, width, cap, join) without filling, then restores the round defaults", () => {
    const { items, meta } = frame(scene([OUTLINE]));
    const { ctx, ops } = recorder();
    drawScene(ctx, items, meta, 200, 200);
    expect(ops.filter((o) => o.op === "fill")).toHaveLength(0);
    const st = ops.filter((o) => o.op === "stroke");
    expect(st).toHaveLength(1);
    expect([st[0].strokeStyle, st[0].lineWidth, st[0].lineCap, st[0].lineJoin]).toEqual(["#ff0000", 20, "square", "bevel"]);
    expect(st[0].d).toBe("M50 50L150 50L150 150");
    expect([ctx.lineCap, ctx.lineJoin]).toEqual(["round", "round"]);
  });

  it("even-odd fills with the evenodd rule, plain fills with nonzero", () => {
    const { items, meta } = frame(scene([RING, { d: "M0 0L4 0L4 4Z", fill: "#0000ff" }]));
    const { ctx, ops } = recorder();
    drawScene(ctx, items, meta, 200, 200);
    const fills = ops.filter((o) => o.op === "fill");
    expect(fills.map((f) => [f.fillStyle, f.rule])).toEqual([["#00ff00", "evenodd"], ["#0000ff", "nonzero"]]);
  });

  it("a styled icon gets its effects: shadow around the fill, border stroke replacing the outline", () => {
    const { items, meta } = frame(scene([{ d: "M0 0L10 0L10 10L0 10Z", fill: "currentColor", stroke: "#ffffff", stroke_width: 1 }], { style: { shadow: { dx: 0, dy: 6, blur: 4, opacity: 0.5 }, border: { color: "#00ff00", width: 3 } } }));
    const { ctx, ops } = recorder();
    drawScene(ctx, items, meta, 200, 200);
    const f = ops.find((o) => o.op === "fill")!;
    expect([f.shadowOffsetY, f.shadowBlur]).toEqual([6, 4]);
    const strokes = ops.filter((o) => o.op === "stroke");
    expect(strokes).toHaveLength(1);
    expect([strokes[0].strokeStyle, strokes[0].lineWidth]).toEqual(["#00ff00", 3]);
  });

  it("a stroke-only icon casts a shadow of its line", () => {
    const { items, meta } = frame(scene([OUTLINE], { style: { shadow: { dy: 8, blur: 6, opacity: 1 } } }));
    const { ctx, ops } = recorder();
    drawScene(ctx, items, meta, 200, 200);
    const s = ops.find((o) => o.op === "stroke")!;
    expect([s.shadowOffsetY, s.shadowBlur]).toEqual([8, 6]);
    expect(ctx.shadowBlur).toBe(0);
  });

  it("a shape item without stroke or fx (a math glyph) still draws as one plain fill", () => {
    const { ctx, ops } = recorder();
    const meta: Meta = { title: "", duration: 1, background: "#000", viewport: { w: 200, h: 200 } };
    drawScene(ctx, [{ type: "shape", id: "m", node: 1, d: "M0 0L5 0L5 5Z", fill: "#abcdef", opacity: 1 }], meta, 200, 200);
    expect(ops.map((o) => [o.op, o.fillStyle, o.rule])).toEqual([["fill", "#abcdef", "nonzero"]]);
  });
});
