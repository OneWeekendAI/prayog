// Eval n06: plane mirror reflection. Composed from phys_world + phys_rays (mirror mode with virtual image) at 25, 40 and 55 deg, object always 2 m from the mirror.
import { lesson } from "../../lib.mjs";

const d = 2; // object distance in m
await lesson("eval/n06", async ({ call, check, caption, log }) => {
  await call("scene_new", { title: "Plane mirror reflection", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "Reflection in a plane mirror", reveal: false });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0 });
  await call("phys_world", { x_min: -7.6, x_max: 7.6, y_min: -4.2, y_max: 4.2, y_axis: false, axes: false, scale_bar: false, axis_labels: false, rect: [60, 95, 1160, 590], start: 0 });
  const A = [40, 50, 60], T = [0], out = [];
  for (let k = 0; k < 3; k++) {
    const size = d / Math.cos((A[k] * Math.PI) / 180);
    const o = await call("phys_rays", { id: "m" + A[k], mode: "mirror", angle: A[k], size, duration: 3.5, hold: k < 2 ? 1.2 : 1.0, start: T[k], fade_out: k < 2, labels: true });
    T.push(o.data.chain_start);
    for (const q of ["i", "r"]) await call("object_delete", { ids: [`m${A[k]}_lbl_${q}`] });
    await call("text_add", { id: "rd" + k, text: `angle in = ${A[k]} deg      angle out = ${A[k]} deg`, at: [640, 100], size: 32, align: "center", reveal: false, style: { color: "#ffd166" } });
    await call("anim_fade_in", { target: "rd" + k, start: T[k] + (k ? 0.4 : 0), duration: k ? 0.4 : 0 });
    if (k < 2) await call("anim_fade_out", { target: "rd" + k, start: o.data.fade_out_at, duration: 0.4 });
    out.push(o.data);
    log(`i=${A[k]} out=${o.data.r}`);
  }
  for (let k = 0; k < 3; k++) {
    await check(`angle out = angle in at ${A[k]} deg`, "a", { a: A[k] }, out[k].reflected_angle_deg, 5e-3);
    await check(`image distance at ${A[k]} deg`, "s*cos(a*pi/180)", { s: d / Math.cos((A[k] * Math.PI) / 180), a: A[k] }, out[k].virtual.image_distance, 5e-3);
  }
  await caption("c1", "A ray hits the mirror at 40 deg. It leaves at 40 deg: angle in = angle out.", 0.9, T[1] - 0.2);
  await caption("c2", `At 50 deg in, it leaves at 50 deg. The object is ${d} m from the mirror.`, T[1] + 0.9, T[2] - 0.2);
  await caption("c3", `At 60 deg in, 60 deg out. Image is ${d} m behind the mirror, like the object.`, T[2] + 0.9, T[2] + 6.0);
});
