// Text wrapping is decided by the engine (prayog-core), never by the browser: the native rasteriser and the Canvas
// renderer both receive one display item per line with identical break points and baselines. This test loads the
// real wasm engine and checks the same fixture as `wrapped_text_is_one_item_per_line` in crates/prayog-core
// (lines and baselines), then draws it through `drawScene` with a recording context to prove the canvas puts every
// line exactly where the engine said.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { Engine, initSync, wrap_lines_json } from "./wasm/prayog_wasm";
import { drawScene, type Item, type Meta } from "./render";

const TEXT = "The slope of the tangent line changes as the point moves along the curve";
// keep in sync with WRAP_FIXTURE in crates/prayog-core/src/motion.rs
const FIXTURE = JSON.stringify({
  version: "0.1",
  duration: 2,
  viewport: { w: 720, h: 1280 },
  objects: [{ id: "w", type: "text", text: TEXT, pos: [360, 100], size: 28, align: "center", max_width: 300 }],
  timeline: [{ action: "fade_in", target: "w", start: 0, duration: 0 }],
});
const GOLDEN = ["The slope of the", "tangent line changes", "as the point moves", "along the curve"];

function engine() {
  initSync({ module: readFileSync(join(process.cwd(), "src/wasm/prayog_wasm_bg.wasm")) });
  return new Engine(FIXTURE);
}

/** A Canvas2D stand-in that records where text is drawn (scene units: the transform is translate + identity). */
function recorder() {
  const calls: { text: string; x: number; y: number }[] = [];
  let tx = 0, ty = 0;
  const stack: [number, number][] = [];
  const ctx: any = {
    save: () => stack.push([tx, ty]),
    restore: () => ([tx, ty] = stack.pop() ?? [0, 0]),
    translate: (x: number, y: number) => ((tx += x), (ty += y)),
    setTransform: () => {},
    fillRect: () => {}, beginPath: () => {}, rect: () => {}, clip: () => {}, rotate: () => {},
    measureText: (t: string) => ({ width: t.length * 14 }), // any font: breaks must not depend on it
    fillText: (text: string, x: number, y: number) => calls.push({ text, x: tx + x, y: ty + y }),
  };
  return { ctx, calls };
}

describe("shared text wrapping", () => {
  it("the engine breaks lines at the golden points and spaces baselines by 1.25 x size", () => {
    const e = engine();
    const items = JSON.parse(e.frame_json(1)) as Item[];
    const lines = items.filter((i) => i.type === "text") as Extract<Item, { type: "text" }>[];
    expect(lines.map((l) => l.text)).toEqual(GOLDEN);
    lines.forEach((l, k) => {
      expect(l.pos[0]).toBe(360);
      expect(l.pos[1]).toBeCloseTo(100 + 35 * k, 3);
      expect(l.align).toBe("center");
    });
  });

  it("the exported wrap function gives the same lines (what prayog-raster uses)", () => {
    engine();
    expect(JSON.parse(wrap_lines_json(TEXT, 28, 300))).toEqual(GOLDEN);
    expect(JSON.parse(wrap_lines_json("short", 28, 300))).toEqual(["short"]);
  });

  it("the canvas draws every line at the engine's baseline whatever the browser font measures", () => {
    const e = engine();
    const meta = JSON.parse(e.meta_json()) as Meta;
    const items = JSON.parse(e.frame_json(1)) as Item[];
    const { ctx, calls } = recorder();
    drawScene(ctx, items, meta, 720, 1280);
    expect(calls.map((c) => c.text)).toEqual(GOLDEN);
    calls.forEach((c, k) => expect(c.y).toBeCloseTo(100 + 35 * k, 3));
    // centred: each line is offset by half ITS OWN measured width, so x differs per line but the anchor stays 360
    calls.forEach((c, k) => expect(c.x + (GOLDEN[k].length * 14) / 2).toBeCloseTo(360, 3));
  });
});
