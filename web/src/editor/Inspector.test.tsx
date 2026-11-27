import { render } from "@solidjs/testing-library";
import { describe, expect, it } from "vitest";
import { realSchema, validate_expr } from "../test-wasm";
import { Inspector } from "./Inspector";
import { createEditorStore } from "./store";
import { fieldVisible, normalizeScene, type FieldDesc, type Scene, type SceneObj } from "./schema";

const schema = realSchema();

const sample = (f: FieldDesc): unknown => {
  if (f.default !== undefined) return f.default;
  switch (f.kind) {
    case "number": return 1;
    case "range": return [0, 1];
    default: return "x";
  }
};

function mount(scene: Record<string, unknown>, advanced = true) {
  const store = createEditorStore(normalizeScene(scene) as Scene);
  const empty = { objects: {}, actions: {}, scene: {}, general: [] as string[] };
  const r = render(() => <Inspector store={store} schema={schema} errors={empty} validateExpr={validate_expr} advanced={advanced} />);
  return { store, container: r.container };
}
const base = { version: "0.1", duration: 5 };
const fieldKeys = (c: HTMLElement) => new Set([...c.querySelectorAll("[data-field]")].map((e) => e.getAttribute("data-field")));

describe("Inspector generated from the real schema JSON", () => {
  it("schema covers every object and action kind", () => {
    expect(Object.keys(schema.objects).sort()).toEqual(["axes", "derivative_graph", "field", "graph", "group", "icon", "math", "parametric", "point", "polygon", "polyline", "right_angle", "segment", "tangent", "text", "trace"]);
    expect(Object.keys(schema.actions).sort()).toEqual(["create", "fade_in", "fade_out", "recolor", "style_tween", "tween"]);
  });

  it("hides the raw id unless Advanced is on, and offers a Name (label) field", () => {
    const obj = { id: "o1", type: "text", text: "hi", pos: [0, 0], size: 20 };
    const plain = fieldKeys(mount({ ...base, objects: [obj] }, false).container);
    expect(plain.has("id")).toBe(false);
    const { store, container } = mount({ ...base, objects: [obj] }, false);
    store.select({ type: "object", id: "o1" });
    expect(fieldKeys(container).has("label")).toBe(true);
    expect(fieldKeys(container).has("id")).toBe(false);
  });

  for (const [kind, desc] of Object.entries(schema.objects)) {
    it(`renders a field for every descriptor of object kind ${kind}`, () => {
      const obj: SceneObj = { id: "o1", type: kind };
      for (const f of desc.fields) if (f.key !== "id") obj[f.key] = sample(f);
      const { store, container } = mount({ ...base, objects: [obj] });
      store.select({ type: "object", id: "o1" });
      const keys = fieldKeys(container);
      for (const f of desc.fields) expect(keys.has(f.key), `${kind}.${f.key}`).toBe(fieldVisible(f, obj)); // hidden only by its visible_if
    });

    it(`renders optional fields of ${kind} even when absent`, () => {
      const { store, container } = mount({ ...base, objects: [{ id: "o1", type: kind }] });
      store.select({ type: "object", id: "o1" });
      const keys = fieldKeys(container);
      for (const f of desc.fields) expect(keys.has(f.key), `${kind}.${f.key}`).toBe(fieldVisible(f, { id: "o1", type: kind }));
    });
  }

  it("icon: Turn is typed in degrees and stored in radians", () => {
    const { store, container } = mount({ ...base, objects: [{ id: "i1", type: "icon", pos: ["1", "1"], size: "50", rotate: "1.5707963267948966", paths: [{ d: "M0 0L1 1", stroke: "currentColor", stroke_width: 1 }], view_box: [0, 0, 24, 24] }] });
    store.select({ type: "object", id: "i1" });
    const input = container.querySelector("[data-field='rotate'] input") as HTMLInputElement;
    expect(input.value).toBe("90");
    input.value = "180";
    input.dispatchEvent(new Event("input", { bubbles: true }));
    input.dispatchEvent(new Event("change", { bubbles: true }));
    input.blur();
    expect(Number((store.state.scene.objects[0] as Record<string, unknown>).rotate)).toBeCloseTo(Math.PI, 6);
  });

  it("icon: keep-colours shows only for multicolour icons; gradient and border only with a filled path", () => {
    const icon = (paths: unknown[]) => ({ id: "i1", type: "icon", pos: ["1", "1"], size: "50", paths, view_box: [0, 0, 24, 24] });
    const keys = (paths: unknown[]) => {
      const { store, container } = mount({ ...base, objects: [icon(paths)] });
      store.select({ type: "object", id: "i1" });
      return fieldKeys(container);
    };
    const outline = keys([{ d: "M0 0L1 1", stroke: "currentColor", stroke_width: 1 }]);
    expect(outline.has("keep_colors")).toBe(false);
    expect(outline.has("gradient.kind")).toBe(false);
    expect(outline.has("border.width")).toBe(false);
    expect(outline.has("shadow.blur")).toBe(true);
    const multi = keys([{ d: "M0 0L1 1Z", fill: "#ff0000" }, { d: "M0 0L1 1", stroke: "currentColor", stroke_width: 1 }]);
    expect(multi.has("keep_colors")).toBe(true);
    expect(multi.has("gradient.kind")).toBe(true);
    const mono = keys([{ d: "M0 0L1 1Z", fill: "currentColor" }]);
    expect(mono.has("keep_colors")).toBe(false);
    expect(mono.has("gradient.kind")).toBe(true);
  });

  for (const [kind, desc] of Object.entries(schema.actions)) {
    it(`renders a field for every descriptor of action kind ${kind}`, () => {
      const a: Record<string, unknown> = { action: kind };
      for (const f of desc.fields) a[f.key] = sample(f);
      const { store, container } = mount({ ...base, objects: [{ id: "x", type: "text", text: "a", pos: [0, 0], size: 10 }], trackers: { x: 0 }, timeline: [a] });
      store.select({ type: "action", index: 0 });
      const keys = fieldKeys(container);
      for (const f of desc.fields) expect(keys.has(f.key), `${kind}.${f.key}`).toBe(true);
    });
  }

  it("renders scene settings", () => {
    const { container } = mount(base);
    const keys = fieldKeys(container);
    for (const f of schema.scene) expect(keys.has(f.key)).toBe(true);
  });

  it("shows the engine's error inline for a bad formula", async () => {
    const { store, container } = mount({ ...base, objects: [{ id: "g", type: "graph", on: "a", expr: "sin(x" }] });
    store.select({ type: "object", id: "g" });
    expect(container.querySelector('[data-field="expr"] .ui-error')?.textContent).toBeTruthy();
  });

  it("accepts the new functions and rejects wrong argument counts (the engine's parser decides)", () => {
    for (const ok of ["min(a, 2)", "max(1, x)", "clamp(x, 0, 1)", "sign(x)*step(x - 1)", "floor(x) + mod(x, 2)", "sinc(x)", "ceil(x)"]) expect(validate_expr(ok), ok).toBe("");
    for (const bad of ["min(1)", "clamp(1, 2)", "mod(1, 2, 3)", "sin(1, 2)", "min(1,)", "foo(1, 2)"]) expect(validate_expr(bad), bad).not.toBe("");
    expect(validate_expr("min(1)")).toContain("takes 2 arguments");
  });

  it("shows range ends as expressions and writes plain numbers back as numbers", async () => {
    const { store, container } = mount({
      ...base,
      trackers: { hi: 2 },
      objects: [
        { id: "a", type: "axes", x_range: [0, 10, 1], y_range: [-1, 1, 1], rect: [0, 0, 100, 100] },
        { id: "g", type: "graph", on: "a", expr: "min(hi, 3)*x", x_range: [0, "hi"] },
        { id: "p", type: "parametric", on: "a", x: "s", y: "s", s_range: [0, "hi + 1"] },
      ],
    });
    store.select({ type: "object", id: "g" });
    const field = container.querySelector('[data-field="x_range"]')!;
    const inputs = [...field.querySelectorAll("input")] as HTMLInputElement[];
    expect(inputs.map((i) => i.value)).toEqual(["0", "hi"]);
    expect(field.querySelector(".ui-error")).toBeNull();
    inputs[1].value = "min(hi, 4)";
    inputs[1].dispatchEvent(new Event("input", { bubbles: true }));
    expect((store.state.scene.objects.find((o) => o.id === "g") as SceneObj).x_range).toEqual([0, "min(hi, 4)"]);
    inputs[1].value = "7";
    inputs[1].dispatchEvent(new Event("input", { bubbles: true }));
    expect((store.state.scene.objects.find((o) => o.id === "g") as SceneObj).x_range).toEqual([0, 7]);
    store.select({ type: "object", id: "p" });
    expect(([...container.querySelectorAll('[data-field="s_range"] input')] as HTMLInputElement[]).map((i) => i.value)).toEqual(["0", "hi + 1"]);
  });

  it("offers the helper flag in the Advanced view only", () => {
    const obj = { id: "g", type: "graph", on: "a", expr: "x" };
    const adv = mount({ ...base, objects: [{ id: "a", type: "axes", x_range: [0, 1, 1], y_range: [0, 1, 1], rect: [0, 0, 10, 10] }, obj] }, true);
    adv.store.select({ type: "object", id: "g" });
    expect(fieldKeys(adv.container).has("helper")).toBe(true);
  });

  it("shows a Style section with a preset dropdown for styled kinds; fine controls only under Advanced; none for text", () => {
    const poly = { id: "p", type: "polygon", on: "a", points: [["0", "0"], ["1", "0"], ["1", "1"]], fill: "#58c4dd" };
    const ax = { id: "a", type: "axes", x_range: [0, 1, 1], y_range: [0, 1, 1], rect: [0, 0, 10, 10] };
    const plain = mount({ ...base, objects: [ax, poly] }, false);
    plain.store.select({ type: "object", id: "p" });
    expect(plain.container.textContent).toContain("Style");
    const keys = fieldKeys(plain.container);
    expect(keys.has("preset")).toBe(true);
    expect(keys.has("shadow.dy")).toBe(false);
    const sel = plain.container.querySelector('[data-field="preset"] select') as HTMLSelectElement;
    expect([...sel.options].map((o) => o.value)).toEqual(["", "flat", "soft", "raised", "extruded", "glass"]);
    const adv = mount({ ...base, objects: [ax, poly] }, true);
    adv.store.select({ type: "object", id: "p" });
    const ak = fieldKeys(adv.container);
    for (const k of ["border.width", "border.color", "gradient.kind", "gradient.angle", "gradient.stops.0", "shadow.dy", "extrude.depth", "extrude.angle", "corner_radius", "highlight.opacity"]) expect(ak.has(k), k).toBe(true);
    // colour fields use the shared swatches
    expect(adv.container.querySelector('[data-field="shadow.color"] .ui-swatch')).not.toBeNull();
    const txt = mount({ ...base, objects: [{ id: "t", type: "text", text: "hi", pos: [0, 0], size: 20 }] }, true);
    txt.store.select({ type: "object", id: "t" });
    expect(fieldKeys(txt.container).has("preset")).toBe(false);
  });

  it("the Style section writes through the store, shows preset values and undo restores", () => {
    const poly = { id: "p", type: "polygon", on: "a", points: [["0", "0"], ["1", "0"], ["1", "1"]], fill: "#58c4dd" };
    const ax = { id: "a", type: "axes", x_range: [0, 1, 1], y_range: [0, 1, 1], rect: [0, 0, 10, 10] };
    const { store, container } = mount({ ...base, objects: [ax, poly] }, true);
    store.select({ type: "object", id: "p" });
    const style = () => (store.state.scene.objects.find((o) => o.id === "p") as SceneObj).style;
    const sel = () => container.querySelector('[data-field="preset"] select') as HTMLSelectElement;
    sel().value = "extruded";
    sel().dispatchEvent(new Event("change", { bubbles: true }));
    expect(style()).toEqual({ preset: "extruded" });
    // the preset's own value is shown in the control
    const depth = () => container.querySelector('[data-field="extrude.depth"] input') as HTMLInputElement;
    expect(depth().value).toBe("16");
    // an override is written as an explicit value
    depth().value = "30";
    depth().dispatchEvent(new Event("input", { bubbles: true }));
    depth().dispatchEvent(new Event("change", { bubbles: true }));
    depth().dispatchEvent(new Event("blur", { bubbles: true }));
    expect(style()).toEqual({ preset: "extruded", extrude: { depth: 30 } });
    store.undo();
    expect(style()).toEqual({ preset: "extruded" });
    store.undo();
    expect(style()).toBeUndefined();
    store.redo();
    expect(style()).toEqual({ preset: "extruded" });
    // choosing None removes the style
    sel().value = "";
    sel().dispatchEvent(new Event("change", { bubbles: true }));
    expect(style()).toBeUndefined();
  });

  it("edits per-part colours with a name/colour list, never raw JSON", () => {
    const { store, container } = mount({ ...base, objects: [{ id: "m", type: "math", tex: "\\id{a}{x}+1", pos: [0, 0], size: 40, node_colors: { a: "#ff0000" } }] });
    store.select({ type: "object", id: "m" });
    const field = container.querySelector('[data-field="node_colors"]')!;
    const get = () => (store.state.scene.objects.find((o) => o.id === "m") as SceneObj).node_colors;
    expect(field.querySelector("textarea")).toBeNull();
    expect(field.querySelectorAll("[data-colour-row]").length).toBe(1);
    const nameInput = field.querySelector("[data-colour-row] input") as HTMLInputElement;
    expect(nameInput.value).toBe("a");
    // add a row
    (([...field.querySelectorAll("button")] as HTMLButtonElement[]).find((b) => /Add part colour/.test(b.textContent ?? "")))!.click();
    expect(Object.keys(get() as object)).toEqual(["a", "part1"]);
    // rename the first part
    const first = container.querySelector('[data-field="node_colors"] [data-colour-row] input') as HTMLInputElement;
    first.value = "num";
    first.dispatchEvent(new Event("input", { bubbles: true }));
    first.dispatchEvent(new Event("change", { bubbles: true }));
    first.dispatchEvent(new Event("blur", { bubbles: true }));
    expect(Object.keys(get() as object)).toEqual(["num", "part1"]);
    expect((get() as Record<string, string>).num).toBe("#ff0000");
    // remove a row
    (container.querySelector('[aria-label="Remove colour for part1"]') as HTMLButtonElement).click();
    expect(get()).toEqual({ num: "#ff0000" });
    (container.querySelector('[aria-label="Remove colour for num"]') as HTMLButtonElement).click();
    expect(get()).toBeUndefined();
  });

  it("shows the formula as a plain text input and the display toggle for a math object", () => {
    const { store, container } = mount({ ...base, objects: [{ id: "m", type: "math", tex: "x^2", pos: [0, 0], size: 40 }] });
    store.select({ type: "object", id: "m" });
    const tex = container.querySelector('[data-field="tex"] input') as HTMLInputElement;
    expect(tex.value).toBe("x^2");
    const toggle = container.querySelector('[data-field="display"][role="switch"]') as HTMLButtonElement;
    expect(toggle.getAttribute("aria-checked")).toBe("true");
    toggle.click();
    expect((store.state.scene.objects.find((o) => o.id === "m") as SceneObj).display).toBe(false);
  });
  it("number_list widget adds, edits and removes values", () => {
    const { store, container } = mount({ ...base, objects: [{ id: "f", type: "field" }] });
    store.select({ type: "object", id: "f" });
    const get = () => (store.state.scene.objects.find((o) => o.id === "f") as SceneObj).levels;
    expect(container.querySelector('[data-field="levels"]')).not.toBeNull();
    (container.querySelector('[data-field="levels"] button') as HTMLButtonElement).click();
    expect(get()).toEqual([0]);
    const input = container.querySelector('[data-field="levels"] [data-number="0"] input') as HTMLInputElement;
    input.value = "2.5";
    input.dispatchEvent(new Event("input", { bubbles: true }));
    input.dispatchEvent(new Event("change", { bubbles: true }));
    input.dispatchEvent(new Event("blur", { bubbles: true }));
    expect(get()).toEqual([2.5]);
    (container.querySelector('[aria-label^="Remove Contour levels 1"]') as HTMLButtonElement).click();
    expect(get() ?? []).toEqual([]);
  });

  it("point_list widget adds, edits and removes points", () => {
    const { store, container } = mount({ ...base, objects: [{ id: "f", type: "field" }] });
    store.select({ type: "object", id: "f" });
    const get = () => (store.state.scene.objects.find((o) => o.id === "f") as SceneObj).gradient_at;
    (container.querySelector('[data-field="gradient_at"] button') as HTMLButtonElement).click();
    expect(get()).toEqual([[0, 0]]);
    const y = container.querySelector('[data-field="gradient_at"] [data-point="0"] input:nth-of-type(1)') as HTMLInputElement;
    const inputs = container.querySelectorAll('[data-field="gradient_at"] [data-point="0"] input');
    const yi = inputs[1] as HTMLInputElement;
    expect(y).not.toBeNull();
    yi.value = "3";
    yi.dispatchEvent(new Event("input", { bubbles: true }));
    yi.dispatchEvent(new Event("change", { bubbles: true }));
    yi.dispatchEvent(new Event("blur", { bubbles: true }));
    expect(get()).toEqual([[0, 3]]);
    (container.querySelector('[aria-label="Remove point 1"]') as HTMLButtonElement).click();
    expect(get() ?? []).toEqual([]);
  });
});
