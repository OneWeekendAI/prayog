// Eval n06: plane mirror reflection. Composed from phys_world + phys_rays (mirror mode with virtual image) at 25, 40 and 55 deg, object always 2 m from the mirror.
import { lesson } from "../../lib.mjs";

const d = 2; // object distance in m
await lesson("eval/n06", async ({ call, check, caption, log }) => {
  await call("scene_new", { title: "Plane mirror reflection", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "Reflection in a plane mirror", reveal: false });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0 });
  await call("phys_world", { x_min: -6, x_max: 6, y_min: -3.3, y_max: 3.3, y_axis: false, scale_bar: false, axis_labels: true, rect: [140, 110, 1000, 420], start: 0 });
  const A = [25, 35, 45, 55], T = [0, 6, 12, 18], out = [];
  for (let k = 0; k < 4; k++) {
    const size = d / Math.cos((A[k] * Math.PI) / 180);
    const o = await call("phys_rays", { id: "m" + A[k], mode: "mirror", angle: A[k], size, duration: 5, start: T[k], fade_out: k < 3, labels: false });
    await call("text_add", { id: "rd" + k, text: `angle in = ${A[k]} deg      angle out = ${A[k]} deg`, at: [640, 96], size: 30, align: "center", reveal: false, style: { color: "#ffd166" } });
    await call("anim_fade_in", { target: "rd" + k, start: T[k] + (k ? 0.4 : 0), duration: k ? 0.4 : 0 });
    if (k < 3) await call("anim_fade_out", { target: "rd" + k, start: T[k] + 5.35, duration: 0.4 });
    out.push(o.data);
    log(`i=${A[k]} out=${o.data.r}`);
  }
  for (let k = 0; k < 4; k++) {
    await check(`angle out = angle in at ${A[k]} deg`, "a", { a: A[k] }, out[k].reflected_angle_deg, 5e-3);
    await check(`image distance at ${A[k]} deg`, "s*cos(a*pi/180)", { s: d / Math.cos((A[k] * Math.PI) / 180), a: A[k] }, out[k].virtual.image_distance, 5e-3);
  }
  await caption("c1", "A ray hits the mirror at 25 deg. It leaves at 25 deg: angle in = angle out.", 0.9, 6.0);
  await caption("c2", `At 35 deg in, it leaves at 35 deg. The object is ${d} m from the mirror.`, 6.9, 12.0);
  await caption("c3", "At 45 deg in, 45 deg out. Dashed lines trace back to the image.", 12.9, 18.0);
  await caption("c4", `55 deg in, 55 deg out. Image is ${d} m behind the mirror, like the object.`, 18.9, 25.0);
});
