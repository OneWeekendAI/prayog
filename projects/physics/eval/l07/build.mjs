// Eval l07 (level 3): gas laws. phys_world + phys_gas isothermal (Boyle), isobaric (Charles), isochoric (Gay-Lussac) + cas checks.
import { lesson } from "../../lib.mjs";

const V1 = 12.3, V2 = 24.6, T1 = 300;
await lesson("eval/l07", async ({ call, check, caption, log }) => {
  await call("scene_new", { title: "Gas laws", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "Gas laws: PV = nRT", reveal: false });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0 });
  await call("phys_world", { x_min: -8, x_max: 8, y_min: -4.5, y_max: 4.5, y_axis: false, axes: false, scale_bar: false, axis_labels: false, rect: [10, 70, 1260, 600], start: 0 });
  await call("object_set", { id: "world", fields: { show_x_axis: false } });
  await call("object_delete", { ids: ["world_ground"] });
  const D = 10;
  const a = await call("phys_gas", { id: "g1", process: "isothermal", n: 1, t: T1, v1: V1, v2: V2, pressure_unit: "atm", size: 2.5, duration: D, fade_out: true, start: 0 });
  log(JSON.stringify(a.data).slice(0, 700));
  const b = await call("phys_gas", { id: "g2", process: "isobaric", n: 1, t: T1, v1: V1, v2: V2, pressure_unit: "atm", size: 2.5, duration: D, fade_out: true, start: a.data.chain_start });
  log(JSON.stringify(b.data).slice(0, 700));
  const c = await call("phys_gas", { id: "g3", process: "isochoric", n: 1, t: T1, v1: V1, t2: 600, pressure_unit: "atm", size: 2.5, duration: D, fade_out: false, start: b.data.chain_start });
  log(JSON.stringify(c.data).slice(0, 700));
  for (const [g, y, x] of [["g1", "-0.8", "30"], ["g2", "-0.8", "30"], ["g3", "-1.6", "14"]]) {
    await call("object_delete", { ids: [`${g}_cyl_l`] }).catch(async () => call("object_delete", { id: `${g}_cyl_l` }));
    await call("object_set", { id: `${g}_pv_xlab`, fields: { at: [x, y] } });
  }
  const s1 = a.data.segments[0], s2 = b.data.segments[0], s3 = c.data.segments[0];
  await check("P1 = nRT/V (atm)", "n*8.314462618*T/V/101.325", { n: 1, T: T1, V: V1 }, s1.p1_kpa / 101.325, 5e-3);
  await check("Boyle: P2 = P1 V1 / V2 (atm)", "n*8.314462618*T/V/101.325", { n: 1, T: T1, V: V2 }, s1.p2_kpa / 101.325, 5e-3);
  await check("Boyle: P1 V1 = P2 V2 (kPa L)", "p*V", { p: s1.p2_kpa, V: V2 }, s1.p1_kpa * V1, 5e-3);
  await check("Charles: T2 = T1 V2 / V1", "T*V2/V1", { T: T1, V1, V2 }, s2.t2_k, 5e-3);
  await check("Gay-Lussac: P2 = P1 T2 / T1 (atm)", "n*8.314462618*Tb/V/101.325", { n: 1, Tb: 600, V: V1 }, s3.p2_kpa / 101.325, 5e-3);
  const t0 = 0.9, t1 = a.data.end;
  await caption("c1", "Boyle (T = 300 K): P V is constant. V doubles, P halves.", t0, t1);
  await caption("c2", "Charles (P = 2 atm): V is proportional to T. V doubles as T doubles.", b.data.start + 0.9, b.data.end);
  await caption("c3", "Gay-Lussac (V = 12.3 L): P is proportional to T. T doubles, P doubles.", c.data.start + 0.9, c.data.end);
});
