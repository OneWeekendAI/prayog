// V1c: synthetic parity scene (light background so shadows are visible): graph, area, point, circle, segment, polygon with every effect.
import { start, root } from "./v1c-mcp.mjs";
const m = await start();
await m.call("scene_new", { title: "v1c stress", background: "#dfe3ea" });
await m.call("layout_axes", { id: "ax", x_range: [-3, 3, 1], y_range: [-1, 5, 1], rect: [60, 120, 600, 480], reveal: true });
const sh = { dx: 5, dy: 8, blur: 10, color: "#000000", opacity: 0.6 };
await m.call("graph_function", { on: "ax", expr: "x^2/2", id: "g", reveal: true, style: { color: "#c2410c", width: 8, shadow: sh } });
await m.call("graph_area", { graph: "g", from: -1, to: 2, id: "ar", reveal: true, style: { color: "#2563eb", fill: "#2563eb", fill_opacity: 0.8, gradient: { kind: "linear", angle: 90, stops: ["#60a5fa", "#1e3a8a"] }, shadow: sh } });
await m.call("graph_point_on", { graph: "g", x: 2.2, id: "pt", reveal: true, style: { color: "#16a34a", preset: "raised" } });
await m.call("shape_circle", { center: [900, 250], radius: 90, id: "ci", reveal: true, style: { color: "#7c3aed", fill: "#7c3aed", fill_opacity: 1, gradient: { kind: "radial", angle: 0, stops: ["#c4b5fd", "#5b21b6"] }, border: { color: "#ffffff", width: 4 }, shadow: sh, extrude: { depth: 24, angle: 45, side_shade: 0.5 } } });
await m.call("shape_segment", { from: [760, 480], to: [1180, 540], id: "sg", reveal: true, style: { color: "#0f766e", width: 10, shadow: sh } });
await m.call("shape_regular_polygon", { center: [1000, 380], radius: 80, sides: 6, id: "hx", reveal: true, style: { color: "#b91c1c", fill: "#ef4444", fill_opacity: 1, corner_radius: 14, highlight: { color: "#ffffff", opacity: 0.6, width: 3 }, preset: "extruded", gradient: { kind: "linear", angle: 30, stops: ["#fca5a5", "#ef4444", "#7f1d1d"] } } });
await m.call("anim_style", { target: "hx", prop: "extrude.depth", from: 0, to: 30, start: 5.8, duration: 1 });
await m.call("anim_style", { target: "ci", prop: "shadow.blur", from: 2, to: 30, start: 5.8, duration: 1 });
console.log((await m.call("lint_scene", {})).summary);
await m.call("scene_save", { path: "exports/v1c/stress/scene.json" });
m.close();
