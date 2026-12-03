// Eval l08 (level 3): the PV diagram, work = area. phys_world + phys_gas isothermal (W = nRT ln(V2/V1)) then a rectangle cycle (net work = enclosed area) + cas checks.
import { lesson } from "../../lib.mjs";

const V1 = 12.3, V2 = 24.6, T1 = 300;
await lesson("eval/l08", async ({ call, check, caption, log }) => {
  await call("scene_new", { title: "PV diagram and work", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "PV diagram: work = area", reveal: false });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0 });
  await call("phys_world", { x_min: -8, x_max: 8, y_min: -4.5, y_max: 4.5, y_axis: false, scale_bar: false, axis_labels: false, start: 0 });
  const a = await call("phys_gas", { id: "g1", process: "isothermal", n: 1, t: T1, v1: V1, v2: V2, pressure_unit: "kPa", size: 2.5, duration: 9, fade_out: true, start: 0 });
  log(JSON.stringify(a.data).slice(0, 700));
  const b = await call("phys_gas", { id: "g2", process: "cycle", cycle: "rectangle", n: 1, t: T1, v1: V1, v2: V2, pressure_unit: "kPa", size: 2.5, duration: 20, fade_out: false, start: a.data.chain_start });
  log(JSON.stringify(b.data).slice(0, 1200));
  for (const g of ["g1", "g2"]) await call("object_delete", { ids: [`${g}_cyl_l`] });
  await call("object_set", { id: "g1_pv_xlab", fields: { at: ["30", "-0.8"] } });
  await call("object_set", { id: "g2_pv_xlab", fields: { at: ["30", "-90"] } });
  const pts = [["A", "11.3", "215", "right"], ["B", "25.8", "215", "left"], ["C", "25.8", "88", "left"], ["D", "11.3", "88", "right"]];
  for (let k = 0; k < 4; k++) await call("object_set", { id: `g2_pt${k}`, fields: { text: pts[k][0], at: [pts[k][1], pts[k][2]], align: pts[k][3] } });
  await call("object_set", { id: "g2_area_l", fields: { text: "1247 J", size: 22 } });
  await call("object_set", { id: "world", fields: { show_x_axis: false } });
  // final-frame bug: at u = 1 the compress leg divides by zero (V = 0 in the symbolic P), so clamp u in the live P readout
  const rp = await call("object_inspect", { id: "g2_rP" });
  const rpText = JSON.stringify(rp).match(/"text\\?":\\?"(P = [^"]*?kPa)\\?"/)?.[1];
  if (!rpText) throw new Error("g2_rP text not found");
  await call("object_set", { id: "g2_rP", fields: { text: rpText.replace(/\(g2_u\)/g, "(clamp(g2_u,0,0.995))") } });
  // shade the area under the isothermal curve: W = area
  const spts = [[V1, 0]];
  for (let k = 0; k <= 24; k++) { const v = V1 + (V2 - V1) * k / 24; spts.push([+v.toFixed(3), +(2494.338 / v).toFixed(3)]); }
  spts.push([V2, 0]);
  await call("shape_polygon", { id: "g1_shade", points: spts, space: "g1_pv_axes", style: { color: "accent", fill: "accent", fill_opacity: 0.3 } });
  await call("anim_fade_in", { target: "g1_shade", start: 5.2, duration: 0.6 });
  await call("anim_fade_out", { target: "g1_shade", start: a.data.fade_out_at, duration: 0.45 });
  await call("text_add", { id: "g1_shade_l", text: "area = W = 1729 J", at: ["18.5", "45"], space: "g1_pv_axes", size: 20 });
  await call("anim_fade_in", { target: "g1_shade_l", start: 5.4, duration: 0.6 });
  await call("anim_fade_out", { target: "g1_shade_l", start: a.data.fade_out_at, duration: 0.45 });
  const w1 = a.data.work_total_j;
  await check("isothermal W = nRT ln(V2/V1)", "n*8.314462618*T*ln(V2/V1)", { n: 1, T: T1, V1, V2 }, w1, 5e-3);
  await check("isothermal W = 1729 J", "8.314462618*300*ln(2)", {}, 1728.94, 5e-3);
  const s = b.data.segments;
  const p1 = s[0].p1_kpa, p2 = s[1].p2_kpa;
  await check("cycle area = (P1 - P2)(V2 - V1)", "(Pa-Pb)*(V2-V1)", { Pa: p1, Pb: p2, V1, V2 }, b.data.area_j, 5e-3);
  await check("isobaric leg W = P (V2 - V1)", "P*(V2-V1)", { P: p1, V1, V2 }, s[0].work_j, 5e-3);
  await caption("c1", "The gas expands at 300 K. Work = area under the curve.", 0.9, 4.2);
  await caption("c2", "Isothermal: W = nRT ln(V2/V1) = 1 mol x 8.31 J/(mol K) x 300 K x ln 2 = 1729 J.", 4.2, a.data.end);
  const t = b.data.start;
  await caption("c3", `A cycle: expand at ${p1.toFixed(0)} kPa, cool, compress at ${p2.toFixed(0)} kPa, heat.`, t + 0.9, t + 8);
  await caption("c4", `Net work = enclosed area = (${p1.toFixed(0)} kPa - ${p2.toFixed(0)} kPa) x 12.3 L = ${b.data.area_j.toFixed(0)} J.`, t + 8, t + 20.5);
});
