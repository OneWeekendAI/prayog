import { describe, expect, it } from "vitest";
import { realSchema } from "../test-wasm";
import { aspectOf, contentBounds, fitContent, normalizeViewport, viewportForAspect } from "./layout";
import { createEditorStore } from "./store";
import { normalizeScene, type Scene } from "./schema";
import demo from "../scenes/derivative-of-sin.json?raw";
import pyth from "../scenes/pythagoras.json?raw";

const schema = realSchema();
const load = (src: string) => normalizeScene(JSON.parse(src)) as Scene;

describe("fitContent", () => {
  for (const [name, src] of [["derivative demo", demo], ["pythagoras", pyth]] as const) {
    it(`${name}: 16:9 -> 9:16 -> 16:9 stays on canvas, centred, and round-trips`, () => {
      const a = load(src);
      const v916 = viewportForAspect("9:16")!;
      const v169 = viewportForAspect("16:9")!;
      expect(v916).toEqual({ w: 720, h: 1280 });
      const b = fitContent(a, schema, v916);
      expect(b.viewport).toEqual(v916);
      const bb = contentBounds(b, schema)!;
      expect(bb.x0).toBeGreaterThanOrEqual(0);
      expect(bb.y0).toBeGreaterThanOrEqual(0);
      expect(bb.x1).toBeLessThanOrEqual(720);
      expect(bb.y1).toBeLessThanOrEqual(1280);
      expect(Math.abs((bb.x0 + bb.x1) / 2 - 360)).toBeLessThan(1);
      expect(Math.abs((bb.y0 + bb.y1) / 2 - 640)).toBeLessThan(1);
      const c = fitContent(b, schema, v169);
      const ab = contentBounds(a, schema)!;
      const cb = contentBounds(c, schema)!;
      expect(cb.x0).toBeGreaterThanOrEqual(0);
      expect(cb.x1).toBeLessThanOrEqual(1280);
      expect(cb.y0).toBeGreaterThanOrEqual(0);
      expect(cb.y1).toBeLessThanOrEqual(720);
      expect(Math.abs((cb.x0 + cb.x1) / 2 - 640)).toBeLessThan(1);
      // round trip: same size within 12% and same centre within 30 units
      const wr = (cb.x1 - cb.x0) / (ab.x1 - ab.x0);
      const hr = (cb.y1 - cb.y0) / (ab.y1 - ab.y0);
      expect(Math.abs(wr - 1)).toBeLessThan(0.12);
      expect(Math.abs(hr - 1)).toBeLessThan(0.12);
      expect(Math.abs((cb.x0 + cb.x1) / 2 - (ab.x0 + ab.x1) / 2)).toBeLessThan(30);
      expect(Math.abs((cb.y0 + cb.y1) / 2 - (ab.y0 + ab.y1) / 2)).toBeLessThan(30);
      expect(c.viewport).toEqual(v169);
    });
  }
  it("does not mutate its input and scales sizes flagged by the schema", () => {
    const a = load(demo);
    const before = JSON.stringify(a);
    const b = fitContent(a, schema, { w: 720, h: 1280 });
    expect(JSON.stringify(a)).toBe(before);
    const t0 = a.objects.find((o) => o.type === "text")!;
    const t1 = b.objects.find((o) => o.id === t0.id)!;
    expect(t1.size).not.toBe(t0.size);
  });
  it("is a single undoable edit in the store", () => {
    const s = createEditorStore(load(demo));
    const before = s.json();
    s.setViewport(schema, { w: 720, h: 1280 });
    expect(s.state.scene.viewport).toEqual({ w: 720, h: 1280 });
    s.undo();
    expect(s.json()).toBe(before);
    expect(s.canUndo()).toBe(false);
  });
});

describe("aspect + migration", () => {
  it("detects aspects at any scale", () => {
    expect(aspectOf({ w: 1920, h: 1080 })).toBe("16:9");
    expect(aspectOf({ w: 1080, h: 1920 })).toBe("9:16");
    expect(aspectOf({ w: 1000, h: 300 })).toBe("custom");
  });
  it("normalises 1920x1080 only when content fits 1280x720", () => {
    const fits = { ...load(demo), viewport: { w: 1920, h: 1080 } };
    expect(normalizeViewport(fits, schema).viewport).toEqual({ w: 1280, h: 720 });
    const big = load(demo);
    big.viewport = { w: 1920, h: 1080 };
    (big.objects.find((o) => o.type === "text")!.pos as number[]) = [1800, 1000];
    expect(normalizeViewport(big, schema).viewport).toEqual({ w: 1920, h: 1080 });
  });
});
