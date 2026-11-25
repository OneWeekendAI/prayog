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

describe("undo restores the exact previous scene", () => {
  it("is string-identical after edits to a scene field, an object field and an action field", () => {
    const edits: [string, (s: ReturnType<typeof mk>) => void][] = [
      ["scene field", (s) => s.setField({ type: "scene" }, "title", "Renamed")],
      ["object field (adds then removes a key)", (s) => s.setField({ type: "object", id: "sin" }, "label", "Mine")],
      ["object field (clears a middle key)", (s) => s.setField({ type: "object", id: "sin" }, "label", undefined)],
      ["scene field (clears an early key)", (s) => s.setField({ type: "scene" }, "title", undefined)],
      ["action field", (s) => s.setField({ type: "action", index: 3 }, "duration", 3)],
      ["canvas size", (s) => s.setField({ type: "scene" }, "viewport", { w: 720, h: 1280 })],
    ];
    for (const [name, edit] of edits) {
      const s = mk();
      const before = JSON.stringify(s.state.scene);
      edit(s);
      expect(JSON.stringify(s.state.scene), name).not.toBe(before);
      s.undo();
      expect(JSON.stringify(s.state.scene), name).toBe(before);
      expect(s.json(), name).toBe(JSON.stringify(JSON.parse(before), null, 2));
      s.redo();
      s.undo();
      expect(JSON.stringify(s.state.scene), `${name} (redo/undo)`).toBe(before);
    }
  });

  it("keeps key order stable when editing", () => {
    const s = mk();
    const keys = () => Object.keys(s.state.scene.objects[3]).join(",");
    const before = keys();
    s.setField({ type: "object", id: "sin" }, "expr", "cos(x)");
    expect(keys()).toBe(before);
  });
});
