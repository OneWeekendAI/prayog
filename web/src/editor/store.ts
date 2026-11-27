import { batch, createSignal } from "solid-js";
import { createStore, reconcile, unwrap } from "solid-js/store";
import { readPalette } from "../ui/fields";
import { setPath } from "./stylePath";
import { fitContent, type Viewport } from "./layout";
import { looksLikeScene, normalizeScene, targetOf, type FieldDesc, type Scene, type SceneAction, type SceneObj, type Schema, type Selection } from "./schema";

/** A drawing from `import_svg` plus where it came from. */
export interface IconImport {
  paths: Record<string, unknown>[];
  view_box: [number, number, number, number];
  multicolour: boolean;
  source?: string;
  licence?: string;
}

/** Colour for a new icon: the scene's accent role, else the first palette swatch. */
function accentColour(d: Scene): string {
  const p = d.palette as Record<string, string> | undefined;
  return p?.accent ?? readPalette()[0];
}

const clone = <T,>(v: T): T => JSON.parse(JSON.stringify(v));
const REF_KEYS = ["on", "of", "graph", "target"];

/** Reorder the keys of `raw` (recursively) to match `want`, so the store serialises exactly like the snapshot. */
function matchKeyOrder(raw: unknown, want: unknown) {
  if (!raw || !want || typeof raw !== "object" || typeof want !== "object") return;
  const r = raw as Record<string, unknown>;
  const w = want as Record<string, unknown>;
  if (Array.isArray(raw)) {
    if (Array.isArray(want)) raw.forEach((x, i) => matchKeyOrder(x, want[i]));
    return;
  }
  const wk = Object.keys(w);
  const rk = Object.keys(r);
  if (wk.length === rk.length && wk.every((k, i) => k === rk[i])) {
    for (const k of wk) matchKeyOrder(r[k], w[k]);
    return;
  }
  const vals = wk.map((k) => r[k]);
  for (const k of rk) delete r[k];
  wk.forEach((k, i) => (r[k] = vals[i]));
  for (const k of wk) matchKeyOrder(r[k], w[k]);
}

export type FieldTarget =
  | { type: "scene" }
  | { type: "object"; id: string }
  | { type: "action"; index: number };

/** One Solid store for the scene; every edit goes through `exec` so it can be undone. */
export function createEditorStore(initial: Scene) {
  const [state, setState] = createStore({
    scene: clone(initial),
    selection: { type: "scene" } as Selection,
    hidden: [] as string[],
  });
  let undoStack: Scene[] = [];
  let redoStack: Scene[] = [];
  const [counts, setCounts] = createSignal({ undo: 0, redo: 0 });
  const sync = () => setCounts({ undo: undoStack.length, redo: redoStack.length });
  let lastKey = "";
  let lastAt = 0;

  const snapshot = (): Scene => clone(unwrap(state.scene) as Scene);
  /** Make `target` the scene (fine-grained merge so inputs keep focus), then restore its exact key order. */
  const apply = (target: Scene) => {
    setState("scene", reconcile(target, { key: "id", merge: true }));
    matchKeyOrder(unwrap(state.scene), target);
  };

  /** Run an edit on a draft copy of the scene. `coalesce` merges rapid edits (typing, dragging) into one undo step. */
  function exec(fn: (draft: Scene) => void, coalesce?: string) {
    const before = snapshot();
    const draft = clone(before);
    fn(draft);
    if (JSON.stringify(draft) === JSON.stringify(before)) return;
    const now = Date.now();
    if (!(coalesce && coalesce === lastKey && now - lastAt < 800)) {
      undoStack.push(before);
      if (undoStack.length > 200) undoStack.shift();
    }
    lastKey = coalesce ?? "";
    lastAt = now;
    redoStack = [];
    batch(() => {
      apply(draft);
      sync();
    });
  }
  const breakCoalesce = () => (lastKey = "");

  function undo() {
    const prev = undoStack.pop();
    if (!prev) return;
    redoStack.push(snapshot());
    lastKey = "";
    batch(() => { apply(prev); fixSelection(); sync(); });
  }
  function redo() {
    const next = redoStack.pop();
    if (!next) return;
    undoStack.push(snapshot());
    lastKey = "";
    batch(() => { apply(next); fixSelection(); sync(); });
  }
  function fixSelection() {
    const s = state.selection;
    if (s.type === "object" && !state.scene.objects.some((o) => o.id === s.id)) setState("selection", { type: "scene" });
    if (s.type === "action" && s.index >= state.scene.timeline.length) setState("selection", { type: "scene" });
  }

  const select = (s: Selection) => setState("selection", s);
  const toggleHidden = (id: string) =>
    setState("hidden", (h) => (h.includes(id) ? h.filter((x) => x !== id) : [...h, id]));

  const uniqueId = (scene: Scene, base: string) => {
    let n = 1;
    while (scene.objects.some((o) => o.id === `${base}${n}`)) n++;
    return `${base}${n}`;
  };

  /** Set (or clear, with undefined) one field. */
  function setField(t: FieldTarget, key: string, value: unknown) {
    exec((d) => {
      const obj: Record<string, unknown> | undefined =
        t.type === "scene" ? d : t.type === "object" ? d.objects.find((o) => o.id === t.id) : d.timeline[t.index];
      if (!obj) return;
      if (value === undefined) delete obj[key];
      else obj[key] = value;
    }, `${JSON.stringify(t)}.${key}`);
  }

  /** Set (or clear) one value of an object's `style` by dotted path; an emptied style is removed. */
  function setStyleField(id: string, path: string, value: unknown) {
    exec((d) => {
      const o = d.objects.find((x) => x.id === id);
      if (!o) return;
      const next = setPath(o.style as Record<string, unknown> | undefined, path, value);
      if (next) o.style = next;
      else delete o.style;
    }, `style.${id}.${path}`);
  }

  /** Choose a preset (undefined = none). Fine overrides stay, as the preset only fills what they leave open. */
  const setStylePreset = (id: string, preset: string | undefined) => setStyleField(id, "preset", preset);

  /** Change the canvas shape (or re-fit at the current shape): content is rescaled and centred, as one undo step. */
  function setViewport(schema: Schema, vp: Viewport) {
    exec((d) => {
      const next = fitContent(d, schema, vp);
      for (const k of Object.keys(d)) delete (d as Record<string, unknown>)[k];
      Object.assign(d, next);
    }, `viewport.${vp.w}x${vp.h}`);
  }
  const fitToCanvas = (schema: Schema) => setViewport(schema, { ...state.scene.viewport });

  function renameObject(oldId: string, newId: string) {
    if (!newId || newId === oldId || state.scene.objects.some((o) => o.id === newId)) return false;
    exec((d) => {
      for (const o of d.objects) {
        if (o.id === oldId) o.id = newId;
        for (const k of REF_KEYS) if (o[k] === oldId) o[k] = newId;
      }
      for (const a of d.timeline) if (a.target === oldId) a.target = newId;
    }, `rename.${oldId}`);
    if (state.selection.type === "object" && state.selection.id === oldId) select({ type: "object", id: newId });
    return true;
  }

  function addObject(schema: Schema, kind: string, atTime = 0, patch?: (o: SceneObj, d: Scene) => void): string | undefined {
    const desc = schema.objects[kind];
    if (!desc) return;
    let newId: string | undefined;
    exec((d) => {
      const firstOf = (kinds: string[]) => d.objects.find((o) => kinds.length === 0 || kinds.includes(o.type))?.id;
      // Sensible defaults reference existing axes; make some when the scene has none.
      const needsAxes = desc.fields.some((f) => f.kind === "object_ref" && f.ref_kinds?.includes("axes"));
      if (needsAxes && !firstOf(["axes"])) {
        const ad = schema.objects.axes;
        const axes: SceneObj = { id: uniqueId(d, "axes"), type: "axes" };
        for (const f of ad.fields) if (f.default !== undefined) axes[f.key] = clone(f.default);
        d.objects.push(axes);
        d.timeline.push({ action: "create", target: axes.id, start: atTime, duration: 1, ease: "smooth" });
      }
      const o: SceneObj = { id: uniqueId(d, kind.replace(/_graph$/, "")), type: kind };
      for (const f of desc.fields) {
        if (f.key === "id") continue;
        if (f.kind === "object_ref") {
          const ref = firstOf(f.ref_kinds ?? []);
          if (ref && !f.optional) o[f.key] = ref;
        } else if (f.default !== undefined && !f.optional) o[f.key] = clone(f.default);
        else if (f.default !== undefined && f.key === "align") o[f.key] = clone(f.default);
      }
      if (kind === "point") {
        const g = d.objects.find((x) => x.type === "graph" || x.type === "derivative_graph");
        const tr = Object.keys(d.trackers)[0];
        if (tr) o.x = tr;
        if (g) o.graph = g.id;
        else o.y = "0";
      }
      if (kind === "tangent" || kind === "trace" || kind === "point") {
        const tr = Object.keys(d.trackers)[0];
        if (tr && kind === "tangent") o.x = tr;
        if (tr && kind === "trace") o.x_to = tr;
      }
      if (kind === "graph" && !o.expr) o.expr = "sin(x)";
      patch?.(o, d);
      d.objects.push(o);
      d.timeline.push({ action: "fade_in", target: o.id, start: atTime, duration: 0.6, ease: "smooth" });
      newId = o.id;
    });
    if (newId) select({ type: "object", id: newId });
    return newId;
  }

  /** Add an imported icon centred on the canvas, sized to the canvas, in the scene's accent colour (one undo step). */
  function addIcon(schema: Schema, imp: IconImport, atTime = 0): string | undefined {
    return addObject(schema, "icon", atTime, (o, d) => {
      o.paths = clone(imp.paths);
      o.view_box = [...imp.view_box];
      o.pos = [String(Math.round(d.viewport.w / 2)), String(Math.round(d.viewport.h / 2))];
      o.size = String(Math.round(Math.min(d.viewport.w, d.viewport.h) / 5));
      o.color = accentColour(d);
      if (imp.multicolour) o.keep_colors = true;
      if (imp.source) o.source = imp.source;
      if (imp.licence) o.licence = imp.licence;
    });
  }

  /** Swap the drawing of an icon; position, size, rotation, colour, style and timeline stay. */
  function replaceIcon(id: string, imp: IconImport) {
    exec((d) => {
      const o = d.objects.find((x) => x.id === id && x.type === "icon");
      if (!o) return;
      o.paths = clone(imp.paths);
      o.view_box = [...imp.view_box];
      if (imp.multicolour) o.keep_colors = true;
      else delete o.keep_colors;
      if (imp.source) o.source = imp.source;
      else delete o.source;
      if (imp.licence) o.licence = imp.licence;
      else delete o.licence;
    });
  }

  function duplicateObject(id: string) {
    let newId: string | undefined;
    exec((d) => {
      const src = d.objects.find((o) => o.id === id);
      if (!src) return;
      const copy = clone(src);
      copy.id = uniqueId(d, `${id.replace(/\d+$/, "")}`);
      d.objects.splice(d.objects.indexOf(src) + 1, 0, copy);
      for (const a of d.timeline.filter((x) => x.target === id)) d.timeline.push({ ...clone(a), target: copy.id });
      newId = copy.id;
    });
    if (newId) select({ type: "object", id: newId });
  }

  function deleteObject(id: string) {
    exec((d) => {
      d.objects = d.objects.filter((o) => o.id !== id);
      d.timeline = d.timeline.filter((a) => a.target !== id);
    });
    fixSelection();
  }

  function addAction(schema: Schema, targetId: string, start: number) {
    const kind = schema.actions.fade_in ? "fade_in" : Object.keys(schema.actions)[0];
    let idx = -1;
    exec((d) => {
      d.timeline.push({ action: kind, target: targetId, start: Math.max(0, +start.toFixed(2)), duration: 1, ease: "smooth" });
      idx = d.timeline.length - 1;
    });
    if (idx >= 0) select({ type: "action", index: idx });
  }

  function addTween(tracker: string, start: number) {
    let idx = -1;
    exec((d) => {
      const v = d.trackers[tracker] ?? 0;
      d.timeline.push({ action: "tween", tracker, from: v, to: v + 1, start: Math.max(0, +start.toFixed(2)), duration: 1, ease: "smooth" });
      idx = d.timeline.length - 1;
    });
    if (idx >= 0) select({ type: "action", index: idx });
  }

  function deleteAction(index: number) {
    exec((d) => void d.timeline.splice(index, 1));
    fixSelection();
  }

  function setActionKind(schema: Schema, index: number, kind: string) {
    exec((d) => {
      const a = d.timeline[index];
      if (!a || a.action === kind) return;
      const fields = schema.actions[kind]?.fields ?? [];
      const keep = new Set(["start", "duration", "ease", ...fields.map((f) => f.key)]);
      for (const k of Object.keys(a)) if (k !== "action" && !keep.has(k)) delete a[k];
      a.action = kind;
      for (const f of fields) if (a[f.key] === undefined && f.default !== undefined) a[f.key] = clone(f.default);
      if (a.tracker === undefined && kind === "tween") a.tracker = Object.keys(d.trackers)[0] ?? "t";
      if (kind !== "tween" && a.target === undefined) a.target = d.objects[0]?.id ?? "";
    });
  }

  function setTracker(name: string, value: number | undefined) {
    exec((d) => {
      if (value === undefined) delete d.trackers[name];
      else d.trackers[name] = value;
    }, `tracker.${name}`);
  }
  function addTracker() {
    exec((d) => {
      let n = 1;
      while (`v${n}` in d.trackers) n++;
      d.trackers[`v${n}`] = 0;
    });
  }
  function renameTracker(oldName: string, name: string) {
    if (!name || name === oldName || name in state.scene.trackers || !/^[A-Za-z_][A-Za-z0-9_]*$/.test(name)) return false;
    exec((d) => {
      const entries = Object.entries(d.trackers).map(([k, v]) => [k === oldName ? name : k, v] as const);
      d.trackers = Object.fromEntries(entries);
      for (const a of d.timeline) if (a.tracker === oldName) a.tracker = name;
    });
    return true;
  }

  /** Replace the whole scene (JSON editor, scene picker, reset). Returns false when the shape is unusable. */
  function replaceScene(raw: unknown, coalesce?: string): boolean {
    const full = raw && typeof raw === "object" ? normalizeScene(raw as Record<string, unknown>) : raw;
    if (!looksLikeScene(full)) return false;
    exec((d) => {
      for (const k of Object.keys(d)) delete d[k];
      Object.assign(d, clone(full));
    }, coalesce);
    fixSelection();
    return true;
  }

  const actionsOf = (id: string): { a: SceneAction; index: number }[] =>
    state.scene.timeline.map((a, index) => ({ a, index })).filter((x) => targetOf(x.a) === id);

  return {
    state, exec, undo, redo, select, toggleHidden, setField, setStyleField, setStylePreset, setViewport, fitToCanvas, renameObject, addObject, addIcon, replaceIcon, duplicateObject, deleteObject,
    addAction, addTween, deleteAction, setActionKind, setTracker, addTracker, renameTracker, replaceScene, actionsOf, breakCoalesce,
    canUndo: () => counts().undo > 0,
    canRedo: () => counts().redo > 0,
    json: () => JSON.stringify(unwrap(state.scene), null, 2),
  };
}
export type EditorStore = ReturnType<typeof createEditorStore>;
export type { FieldDesc };
