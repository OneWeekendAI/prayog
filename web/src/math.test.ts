// The `math` object: the real wasm engine emits one "shape" item per glyph/rule (typeset in Rust), and render.ts
// fills each as a Path2D built from the engine's path data. The native rasteriser consumes the very same items,
// so geometry cannot differ. A recording context stands in for the canvas.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { beforeAll, describe, expect, it } from "vitest";
import { Engine, initSync } from "./wasm/prayog_wasm";
import { drawScene, hitTest, shapeBox, type Item, type Meta } from "./render";

const SCENE = JSON.stringify({
  version: "0.1",
  duration: 4,
  viewport: { w: 400, h: 200 },
  objects: [
    { id: "m", type: "math", tex: "\\frac{\\id{a}{x}+1}{2}=y^2", pos: [200, 120], size: 40, align: "center", color: "#ffffff", node_colors: { a: "#ff0000" } },
  ],
  timeline: [{ action: "create", target: "m", start: 0, duration: 2, ease: "linear", mode: "glyph" }],
});

type Shape = Extract<Item, { type: "shape" }>;
const shapes = (items: Item[]) => items.filter((i): i is Shape => i.type === "shape");

class FakePath2D {
  static made: string[] = [];
  constructor(public d: string) {
    FakePath2D.made.push(d);
  }
}

function recorder() {
  const fills: { d: string; style: unknown; alpha: number }[] = [];
  const state = { fillStyle: "" as unknown, globalAlpha: 1 };
  const ctx: any = {
    get fillStyle() { return state.fillStyle; },
    set fillStyle(v) { state.fillStyle = v; },
    get globalAlpha() { return state.globalAlpha; },
    set globalAlpha(v) { state.globalAlpha = v; },
    save() {}, restore() {}, setTransform() {}, fillRect() {}, beginPath() {}, rect() {}, clip() {},
    fill: (p: unknown) => fills.push({ d: (p as FakePath2D).d, style: state.fillStyle, alpha: state.globalAlpha }),
  };
  return { ctx, fills };
}

let engine: Engine;
let meta: Meta;
beforeAll(() => {
  (globalThis as any).Path2D = FakePath2D;
  initSync({ module: readFileSync(join(process.cwd(), "src/wasm/prayog_wasm_bg.wasm")) });
  engine = new Engine(SCENE);
  meta = JSON.parse(engine.meta_json()) as Meta;
});

describe("math objects through the real engine and render.ts", () => {
  it("the engine emits shape items with the object id, node ids and 2-decimal path data", () => {
    const sh = shapes(JSON.parse(engine.frame_json(3)) as Item[]);
    expect(sh.length).toBeGreaterThanOrEqual(6);
    for (const s of sh) {
      expect(s.id).toBe("m");
      expect(Number.isInteger(s.node)).toBe(true);
      expect(s.d).toMatch(/^M[-\d. ]+/);
      expect(s.d).not.toMatch(/\.\d{3}/);
      expect(s.d).toMatch(/Z$/);
    }
    expect(new Set(sh.map((s) => s.fill))).toEqual(new Set(["#ff0000", "#ffffff"]));
    expect(new Set(sh.map((s) => s.node)).size).toBeGreaterThan(3);
  });

  it("drawScene fills every shape with its colour, opacity and exact path data", () => {
    const items = JSON.parse(engine.frame_json(3)) as Item[];
    const { ctx, fills } = recorder();
    drawScene(ctx, items, meta, 400, 200);
    const sh = shapes(items);
    expect(fills.map((f) => f.d)).toEqual(sh.map((s) => s.d));
    expect(fills.map((f) => f.style)).toEqual(sh.map((s) => s.fill));
    expect(fills.every((f) => f.alpha === 1)).toBe(true);
  });

  it("reveal 0.5 draws the first half in glyph order", () => {
    const all = shapes(JSON.parse(engine.frame_json(3)) as Item[]);
    const half = shapes(JSON.parse(engine.frame_json(1)) as Item[]);
    expect(half.length).toBe(Math.ceil(all.length / 2));
    expect(half.map((s) => s.d)).toEqual(all.slice(0, half.length).map((s) => s.d));
    const { ctx, fills } = recorder();
    drawScene(ctx, half, meta, 400, 200);
    expect(fills.length).toBe(half.length);
  });

  it("Path2D objects are cached by path string across frames", () => {
    const items = JSON.parse(engine.frame_json(3)) as Item[];
    const { ctx } = recorder();
    drawScene(ctx, items, meta, 400, 200);
    const before = FakePath2D.made.length;
    drawScene(ctx, items, meta, 400, 200);
    expect(FakePath2D.made.length).toBe(before);
  });

  it("hit-testing finds the math object inside a glyph box and nothing far away", () => {
    const items = JSON.parse(engine.frame_json(3)) as Item[];
    const s = shapes(items)[0];
    const b = shapeBox(s.d)!;
    const w = () => 0;
    expect(hitTest(items, (b[0] + b[2]) / 2, (b[1] + b[3]) / 2, 2, w)).toBe("m");
    expect(hitTest(items, 5, 5, 2, w)).toBeNull();
  });
});
