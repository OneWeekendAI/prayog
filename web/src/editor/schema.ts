// Types for the field schema exported by prayog-core (`ui_schema_json()`) and the scene JSON.
export type FieldKind =
  | "number" | "range" | "rect" | "expr" | "color" | "text" | "enum"
  | "object_ref" | "tracker_ref" | "bool" | "point2" | "size" | "expr2" | "expr_range" | "expr_points" | "transform" | "object_refs" | "pair" | "color_map" | "name_list" | "number_list" | "point_list" | "icon_data";

export interface FieldDesc {
  key: string;
  label: string;
  kind: FieldKind;
  hint?: string;
  default?: unknown;
  min?: number;
  max?: number;
  step?: number;
  options?: { value: string; label: string }[];
  ref_kinds?: string[];
  optional?: boolean;
  advanced?: boolean;
  /** Number in canvas units (font size, radius): scaled with the canvas. */
  scales?: boolean;
  /** `expr` kept in radians but shown in degrees while it is a plain number. */
  degrees?: boolean;
  /** Shown only while this condition on the owning object holds (see `fieldVisible`). */
  visible_if?: { key: string; test: string; value?: unknown };
}

/** Whether a descriptor is shown for an object's current data. */
export function fieldVisible(f: FieldDesc, data: Record<string, unknown> | undefined): boolean {
  const c = f.visible_if;
  if (!c) return true;
  const v = data?.[c.key];
  const paths = (): { fill?: string; stroke?: string }[] => (Array.isArray(v) ? (v as { fill?: string; stroke?: string }[]) : []);
  switch (c.test) {
    case "eq": return JSON.stringify(v) === JSON.stringify(c.value);
    case "ne": return JSON.stringify(v) !== JSON.stringify(c.value);
    case "set": return v !== undefined && v !== null;
    case "has_fill": return paths().some((p) => !!p.fill);
    case "has_own_colour": return paths().some((p) => [p.fill, p.stroke].some((x) => !!x && x !== "currentColor"));
    default: return true;
  }
}

/** Radians (stored) to degrees (shown), rounded for display. */
export const radToDeg = (r: number): number => Math.round(((r * 180) / Math.PI) * 1e4) / 1e4;
export const degToRad = (d: number): number => (d * Math.PI) / 180;
/** Stored expression to what the degrees box shows: plain numbers convert, expressions stay as written. */
export function toDegreesText(s: string): string {
  const n = Number(s);
  return s.trim() !== "" && Number.isFinite(n) ? String(radToDeg(n)) : s;
}
/** What the user typed in the degrees box to the stored (radians) expression. */
export function fromDegreesText(s: string): string {
  const n = Number(s);
  return s.trim() !== "" && Number.isFinite(n) ? String(Number(degToRad(n).toPrecision(10))) : s;
}
export interface KindDesc {
  label: string;
  fields: FieldDesc[];
  /** 2.5D style controls (keys are dotted paths into the object's `style`); absent for kinds that take no style. */
  style_fields?: FieldDesc[];
  style_support?: "full" | "group" | "shadow" | "icon";
}
export interface Schema {
  objects: Record<string, KindDesc>;
  actions: Record<string, KindDesc>;
  scene: FieldDesc[];
  /** What each preset name expands to (explicit style values). */
  style_presets?: Record<string, Record<string, unknown>>;
}

export interface SceneObj { id: string; label?: string; type: string; color?: string; width?: number; [k: string]: unknown }
export interface SceneAction { action: string; start: number; duration: number; ease?: string; [k: string]: unknown }
export interface Scene {
  version: string;
  title: string;
  duration: number;
  background: string;
  viewport: { w: number; h: number };
  objects: SceneObj[];
  timeline: SceneAction[];
  trackers: Record<string, number>;
  [k: string]: unknown;
}

export type Selection =
  | { type: "scene" }
  | { type: "object"; id: string }
  | { type: "action"; index: number };

/** Action kinds that target an object (appear as bars in that object's lane). */
export const targetOf = (a: SceneAction): string | undefined => (typeof a.target === "string" ? a.target : undefined);

/** Structural sanity check so a half-typed JSON document can never crash the editor. */
export function looksLikeScene(v: unknown): v is Scene {
  if (!v || typeof v !== "object") return false;
  const s = v as Record<string, unknown>;
  return (
    typeof s.version === "string" &&
    typeof s.duration === "number" &&
    Array.isArray(s.objects) &&
    s.objects.every((o) => o && typeof o === "object" && typeof (o as SceneObj).id === "string" && typeof (o as SceneObj).type === "string") &&
    Array.isArray(s.timeline) &&
    s.timeline.every((a) => a && typeof a === "object" && typeof (a as SceneAction).action === "string" && typeof (a as SceneAction).start === "number" && typeof (a as SceneAction).duration === "number") &&
    !!s.trackers && typeof s.trackers === "object" && !Array.isArray(s.trackers)
  );
}

/** Fill the optional top-level fields the Rust side defaults, so the UI can rely on them. */
export function normalizeScene(raw: Record<string, unknown>): Record<string, unknown> {
  return {
    title: "",
    background: "#0f1117",
    viewport: { w: 1280, h: 720 },
    objects: [],
    timeline: [],
    trackers: {},
    ...raw,
  };
}
