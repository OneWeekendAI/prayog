// Eval n06: plane mirror reflection. Composed from phys_world + phys_rays (mirror mode with virtual image) at 25, 40 and 55 deg, object always 2 m from the mirror.
import { lesson } from "../../lib.mjs";

const d = 2; // object distance in m
await lesson("eval/n06", async ({ call, check, caption, log }) => {
  await call("scene_new", { title: "Plane mirror reflection", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "Reflection in a plane mirror", reveal: false });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0 });
  await call("phys_world", { x_min: -7.6, x_max: 7.6, y_min: -4.2, y_max: 4.2, y_axis: false, axes: false, scale_bar: false, axis_labels: false, rect: [60, 95, 1160, 590], start: 0 });
  const A = [40, 50, 60], T = [0], out = [];
  const SHARED = /_(medium|boundary|normal)$/;
  let prev = null;
  for (let k = 0; k < 3; k++) {
    const size = d / Math.cos((A[k] * Math.PI) / 180);
    const id = "m" + A[k];
    const o = await call("phys_rays", { id, mode: "mirror", angle: A[k], size, duration: 3.2, hold: k < 2 ? 0.7 : 0.1, start: T[k], fade_out: false, labels: true });
    // tighten: drop the built-in 0.8 s lead-in so the first ray moves at the very start of the phase
    const tl = (await call("timeline_list", {})).data.actions.filter((x) => x.id.includes(id + "_") && !x.id.startsWith("fade_out"));
    for (const x of tl) {
      if (x.start >= T[k] + 0.79) await call("timeline_retime", { id: x.id, shift: -0.8 });
      else if (k > 0 && x.duration > 0.3) await call("timeline_retime", { id: x.id, start: x.start, duration: 0.25 });
    }
    const cut = o.data.end - 0.8;
    T.push(cut);
    for (const q of ["i", "r"]) await call("object_delete", { ids: [`${id}_lbl_${q}`] });
    if (k > 0) await call("object_delete", { ids: o.created.filter((q) => SHARED.test(q)) });
    await call("text_add", { id: "rd" + k, text: `angle in = ${A[k]} deg      angle out = ${A[k]} deg`, at: [640, 100], size: 32, align: "center", reveal: false, style: { color: "#ffd166" } });
    await call("anim_fade_in", { target: "rd" + k, start: T[k], duration: 0 });
    if (k < 2) {
      await call("anim_fade_out", { target: "rd" + k, start: cut - 0.05, duration: 0.01 });
      for (const q of o.created.filter((q) => !SHARED.test(q) && !/_lbl_[ir]$/.test(q))) await call("anim_fade_out", { target: q, start: cut - 0.3, duration: 0.25 });
    }
    out.push(o.data);
    log(`i=${A[k]} out=${o.data.r} cut=${cut}`);
  }
  for (let k = 0; k < 3; k++) {
    await check(`angle out = angle in at ${A[k]} deg`, "a", { a: A[k] }, out[k].reflected_angle_deg, 5e-3);
    await check(`image distance at ${A[k]} deg`, "s*cos(a*pi/180)", { s: d / Math.cos((A[k] * Math.PI) / 180), a: A[k] }, out[k].virtual.image_distance, 5e-3);
  }
  await caption("c1", "Ray in at 40 deg, out at 40 deg: angle in = angle out.", 0.2, T[1] - 0.1);
  await caption("c2", `50 deg in, 50 deg out. Object is ${d} m from the mirror.`, T[1] + 0.1, T[2] - 0.1);
  await caption("c3", `60 deg in, 60 deg out. Image is ${d} m behind the mirror.`, T[2] + 0.1, T[3] - 0.1);
});
