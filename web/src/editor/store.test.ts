import { describe, expect, it } from "vitest";
import { realSchema } from "../test-wasm";
import { createEditorStore } from "./store";
import { normalizeScene, type Scene } from "./schema";
import demo from "../scenes/derivative-of-sin.json?raw";

const mk = () => createEditorStore(normalizeScene(JSON.parse(demo)) as Scene);

describe("editor store undo/redo", () => {
  it("round-trips edits through undo and redo", () => {
    const s = mk();
    const before = s.json();
    s.setField({ type: "object", id: "sin" }, "color", "#ff0000");
    s.setField({ type: "action", index: 3 }, "start", 2.5);
    const after = s.json();
    expect(after).not.toBe(before);
    expect(s.canUndo()).toBe(true);
    s.undo();
    s.undo();
    expect(s.json()).toBe(before);
    expect(s.canRedo()).toBe(true);
    s.redo();
    s.redo();
    expect(s.json()).toBe(after);
    s.undo();
    s.setField({ type: "scene" }, "title", "x");
    expect(s.canRedo()).toBe(false);
  });

  it("coalesces rapid edits of the same field into one step", () => {
    const s = mk();
    const before = s.json();
    for (const v of [1, 2, 3, 4]) s.setField({ type: "object", id: "sin" }, "width", v);
    s.undo();
    expect(s.json()).toBe(before);
  });

  it("add, duplicate and delete objects are undoable and keep refs consistent", () => {
    const schema = realSchema();
    const s = mk();
    const before = s.json();
    const id = s.addObject(schema, "graph");
    expect(id).toBeTruthy();
    expect(s.state.scene.objects.find((o) => o.id === id)?.on).toBe("ax1");
    s.duplicateObject("sin");
    s.deleteObject("sin");
    expect(s.state.scene.timeline.some((a) => a.target === "sin")).toBe(false);
    s.undo();
    s.undo();
    s.undo();
    // Key order may differ after reconcile; compare structurally.
    expect(JSON.parse(s.json())).toEqual(JSON.parse(before));
  });

  it("rejects structurally broken scenes without touching state", () => {
    const s = mk();
    const before = s.json();
    expect(s.replaceScene({ version: "0.1", duration: 1, objects: "nope" })).toBe(false);
    expect(s.json()).toBe(before);
  });
});
