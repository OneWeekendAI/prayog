// Eval l04 (level 3): charge in a magnetic field. phys_world + phys_bfield x4 at a fixed scale (proton 1e6 m/s in 0.1 T; double v; double B; helix) + cas checks.
import { lesson } from "../../lib.mjs";

const q = 1.602176634e-19, m = 1.67262192e-27;
const rad = (v, B) => (m * v) / (q * B);
const per = (B) => (2 * Math.PI * m) / (q * B);
await lesson("eval/l04", async ({ call, check, caption, log }) => {
  await call("scene_new", { title: "Charge in a magnetic field", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "Charge in B: r = m v / (q B)", reveal: false });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0 });
  await call("phys_world", { x_min: -8, x_max: 8, y_min: -4.5, y_max: 4.5, y_axis: false, axes: false, scale_bar: false, axis_labels: false, ground: false, rect: [30, 85, 960, 540], start: 0 });
  await call("object_set", { id: "world", fields: { label: "Field world" } });
  // fixed scale: 20 world units per metre so the circles can be compared by eye
  const base = { scale: 20, show_force: true, show_velocity: true, grid: 9, size: [15, 8] };
  const runs = [
    { id: "ba", v0: 1e6, b: 0.1, periods: 2, duration: 7 },
    { id: "bb", v0: 1.4e6, b: 0.1, periods: 2, duration: 7 },
    { id: "bc", v0: 1e6, b: 0.2, periods: 2, duration: 7 },
    { id: "bd", v0: 1e6, b: 0.1, periods: 2, duration: 4, v_par: 3e5 },
  ];
  const outs = [], outs_c = [];
  let t = 0.2;
  for (let k = 0; k < runs.length; k++) {
    const o = await call("phys_bfield", { ...base, ...runs[k], fade_out: false, start: t });
    const cr = o.created || [];
    for (const q of cr) await call("anim_fade_in", { target: q, start: k ? t - 0.1 : 0, duration: k ? 0.12 : 0 });
    if (k) for (const q of outs_c[k - 1]) await call("anim_fade_out", { target: q, start: t - 0.05, duration: 0.12 });
    outs_c.push(cr);
    log(JSON.stringify(o.data).slice(0, 400));
    outs.push(o.data);
    t = (o.data.end ?? t + 9.3) - 0.5;
  }
  const line = async (id, text, y, tt, color, out) => {
    await call("text_add", { id, text, at: [1020, y], size: 26, align: "left", reveal: false, style: { color } });
    await call("anim_fade_in", { target: id, start: tt, duration: 0.5 });
    if (out) await call("anim_fade_out", { target: id, start: out, duration: 0.5 });
  };
  await call("text_add", { id: "intro", text: "A proton\nenters B", at: [1020, 190], size: 28, align: "left", reveal: false, style: { color: "#e8ecf4" } });
  await call("anim_fade_in", { target: "intro", start: 0, duration: 0 });
  await call("anim_fade_out", { target: "intro", start: 1.2, duration: 0.4 });
  const s = outs.map((o) => o.start), e = outs.map((o) => o.end);
  log("starts", s.join(","), "ends", e.join(","));
  const txt = [
    ["v = 1e6 m/s\nB = 0.1 T", `r = ${rad(1e6, 0.1).toFixed(3)} m`, `T = ${(per(0.1) * 1e6).toFixed(3)} us`],
    ["v x 1.4:\n1.4e6 m/s", `r = ${rad(1.4e6, 0.1).toFixed(3)} m`, "r x 1.4, T same"],
    ["B doubled:\n0.2 T", `r = ${rad(1e6, 0.2).toFixed(3)} m`, `T = ${(per(0.2) * 1e6).toFixed(3)} us`],
    ["v along B:\n3e5 m/s", "helix", `pitch = ${(3e5 * per(0.1)).toFixed(3)} m`],
  ];
  const cols = ["#ffd166", "#ff6b6b", "#4ecdc4", "#c3a6ff"];
  for (let k = 0; k < 4; k++) {
    const out = k < 3 ? e[k] - 0.6 : null;
    await line(`t${k}a`, txt[k][0], 190, s[k] + 0.3, cols[k], out);
    await line(`t${k}b`, txt[k][1], 290, s[k] + 2.5, cols[k], out);
    await line(`t${k}c`, txt[k][2], 340, s[k] + 4.5, cols[k], out);
  }
  await line("end1", "r ~ v / B", 450, s[2] + 6.2, "#8ab4ff", null);
  await check("r at 1e6 m/s, 0.1 T", "m*v/(q*B)", { m, v: 1e6, q, B: 0.1 }, rad(1e6, 0.1), 5e-3);
  await check("r is 0.104 m", "m*v/(q*B)", { m, v: 1e6, q, B: 0.1 }, 0.104, 5e-3);
  await check("period T = 2 pi m / (q B)", "2*pi*m/(q*B)", { m, q, B: 0.1 }, per(0.1), 5e-3);
  await check("T is 0.656 us", "2*pi*m/(q*B)*1000000", { m, q, B: 0.1 }, 0.656, 5e-3);
  await check("v x 1.4 gives r x 1.4", "(m*1.4*v/(q*B))/(m*v/(q*B))", { m, v: 1e6, q, B: 0.1 }, 1.4);
  await check("tool r at 1.4e6 m/s", "m*v/(q*B)", { m, v: 1.4e6, q, B: 0.1 }, outs[1].r_m, 5e-3);
  await check("double B halves r", "(m*v/(q*2*B))/(m*v/(q*B))", { m, v: 1e6, q, B: 0.1 }, 0.5);
  await check("tool r matches", "m*v/(q*B)", { m, v: 1e6, q, B: 0.1 }, outs[0].r_m, 5e-3);
  await caption("c1", "A proton at 1e6 m/s in B = 0.1 T: q v x B bends it into a circle.", 0.9, 5.5);
  await caption("c2", "r = m v / (q B) = 0.104 m. T = 2 pi m / (q B) = 0.656 us.", 5.5, e[0]);
  await caption("c3", `Speed x 1.4: the circle grows x 1.4, r = ${rad(1.4e6, 0.1).toFixed(3)} m. T stays the same.`, s[1] + 0.5, e[1]);
  await caption("c4", "Double B: r halves to 0.052 m, and the period halves too.", s[2] + 0.5, e[2]);
  await caption("c5", "Add speed along B: the circle stretches into a helix, one turn per period.", s[3] + 0.5, e[3]);
});
