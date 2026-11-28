// Icon editing in the store: insert is one undo step, replace keeps place and style, multicolour icons keep their colours,
// and the real wasm importer turns SVG text into a drawing (or a readable error).
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { realSchema } from "../test-wasm";
import { createEditorStore, type IconImport } from "./store";
import { normalizeScene, type Scene } from "./schema";
import { importSvgText } from "./IconPicker";
import demo from "../scenes/derivative-of-sin.json?raw";

const fixture = (n: string) => readFileSync(join(process.cwd(), "../crates/prayog-tools/tests/icons", n), "utf8");
const mk = () => createEditorStore(normalizeScene(JSON.parse(demo)) as Scene);
const load = (n: string, src?: string): IconImport => {
  realSchema();
  const r = importSvgText(fixture(n), src);
  if (!r.ok) throw new Error(r.error);
  return r.icon;
};

describe("icons in the store", () => {
  it("adds a centred, sized, coloured icon as one undo step", () => {
    const sch = realSchema();
    const s = mk();
    const before = s.json();
    const id = s.addIcon(sch, load("lucide-heart.svg", "lucide:heart"), 1)!;
    const o = s.state.scene.objects.find((x) => x.id === id)!;
    expect(o.type).toBe("icon");
    expect(o.pos).toEqual([String(s.state.scene.viewport.w / 2), String(s.state.scene.viewport.h / 2)]);
    expect(Number(o.size)).toBeGreaterThan(50);
    expect(o.color).toMatch(/^#[0-9a-f]{6}$/i);
    expect(o.source).toBe("lucide:heart");
    expect(o.keep_colors).toBeUndefined();
    s.undo();
    expect(s.json()).toBe(before);
  });

  it("flags multicolour icons and keeps them on replace, with position and style", () => {
    const sch = realSchema();
    const s = mk();
    const id = s.addIcon(sch, load("multicolour-flask.svg"), 0)!;
    expect(s.state.scene.objects.find((x) => x.id === id)!.keep_colors).toBe(true);
    s.setField({ type: "object", id }, "pos", ["100", "200"]);
    s.setField({ type: "object", id }, "size", "150");
    s.setStyleField(id, "preset", "raised");
    s.replaceIcon(id, load("lucide-rocket.svg", "lucide:rocket"));
    const o = s.state.scene.objects.find((x) => x.id === id)!;
    expect(o.pos).toEqual(["100", "200"]);
    expect(o.size).toBe("150");
    expect(o.style).toEqual({ preset: "raised" });
    expect(o.source).toBe("lucide:rocket");
    expect(o.keep_colors).toBeUndefined();
    s.undo();
    expect(s.state.scene.objects.find((x) => x.id === id)!.keep_colors).toBe(true);
  });

  it("reports a bad SVG instead of throwing", () => {
    realSchema();
    const r = importSvgText("this is not an svg");
    expect(r.ok).toBe(false);
    const r2 = importSvgText("<svg xmlns='http://www.w3.org/2000/svg'><path d='M0'/></svg>");
    expect(r2.ok).toBe(false);
  });
});
