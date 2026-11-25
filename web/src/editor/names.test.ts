import { describe, expect, it } from "vitest";
import { realSchema } from "../test-wasm";
import { displayNames } from "./names";
import { normalizeScene, type Scene } from "./schema";

realSchema(); // initialises wasm

const ax = (id: string) => ({ id, type: "axes", x_range: [-1, 1, 1], y_range: [-1, 1, 1], rect: [0, 0, 10, 10] });
const mk = (objects: unknown[]) => normalizeScene({ version: "0.1", duration: 1, objects }) as Scene;

describe("derived object names", () => {
  const scene = mk([
    ax("a1"), ax("a2"),
    { id: "g", type: "graph", on: "a1", expr: "sin(x)" },
    { id: "d", type: "derivative_graph", on: "a2", of: "g" },
    { id: "p", type: "point", on: "a1", graph: "g", x: "0" },
    { id: "t", type: "tangent", on: "a1", graph: "g", x: "0", length: 10 },
    { id: "r", type: "trace", on: "a1", graph: "g", x_from: "0", x_to: "1" },
    { id: "x", type: "text", text: "A very long caption that goes on and on", pos: [0, 0], size: 10 },
    { id: "s", type: "text", text: "Short", pos: [0, 0], size: 10 },
    { id: "l", type: "graph", on: "a1", expr: "x", label: "Line" },
  ]);
  const n = displayNames(scene);
  it("names each kind from its content", () => {
    expect(n.a1).toBe("Axes 1");
    expect(n.a2).toBe("Axes 2");
    expect(n.g).toBe("Graph of sin(x)");
    expect(n.d).toBe("Derivative of sin(x)");
    expect(n.p).toBe("Point on Graph of sin(x)");
    expect(n.t).toBe("Tangent to Graph of sin(x)");
    expect(n.r).toBe("Trace of Graph of sin(x)");
    expect(n.s).toBe("Short");
  });
  it("truncates long text and prefers a label", () => {
    expect(n.x.length).toBeLessThanOrEqual(28);
    expect(n.x.endsWith("…")).toBe(true);
    expect(n.l).toBe("Line");
  });
});
