// Eval l11: banked curve. phys_rotation banked, three runs: v = 20 m/s (22.2 deg), half speed 10 m/s, then 30 m/s + cas checks.
import { lesson } from "../../lib.mjs";

await lesson("eval/l11", async ({ call, check, caption, log }) => {
  await call("scene_new", { title: "Banked curve", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "Banked curve: tan(theta) = v^2 / (r g)", reveal: false });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0 });
  await call("phys_world", { x_min: 0, x_max: 16, y_min: 0, y_max: 8.4, y_axis: false, axes: false, scale_bar: false, axis_labels: false, rect: [30, 85, 1220, 540], start: 0 });
  await call("object_set", { id: "world", fields: { show_x_axis: false } });
  const D = 8, T = [0];
  const V = [20, 10, 26];
  const o = [];
  for (let i = 0; i < 3; i++) {
    const r = await call("phys_rotation", { id: "b" + i, mode: "banked", speed: V[i], radius: 100, g: 9.81, mass: 1000, size: 1.25, duration: D, fade_out: i < 2, start: T[i] });
    T.push(r.data.chain_start ?? 0);
    o.push(r.data);
    // the tool's "towards the centre, r = ..." label runs under the car: shorten it so it stays clear
    await call("object_set", { id: `b${i}_to_centre_lbl`, fields: { text: "to centre", size: 22 } });
    // and move F_net label left so it ends before the tilted car's corner
    const lbl = (await call("object_inspect", { id: `b${i}_net_lbl` })).data.object;
    const car = (await call("object_inspect", { id: `b${i}_car` })).data.object;
    const carLeft = Math.min(...car.points.map((p) => Number(p[0])));
    await call("object_set", { id: `b${i}_net_lbl`, fields: { at: [String(+(carLeft - 0.1).toFixed(4)), lbl.at[1]] } });
    log(JSON.stringify(r.data).slice(0, 300));
  }
  await check("bank angle at 20 m/s", "atan(v^2/(r*g))*180/pi", { v: 20, r: 100, g: 9.81 }, o[0].theta_deg, 5e-3);
  await check("net force m v^2/r", "m*v^2/r", { m: 1000, v: 20, r: 100 }, o[0].f_net, 5e-3);
  await check("bank angle at 10 m/s (half v)", "atan(v^2/(r*g))*180/pi", { v: 10, r: 100, g: 9.81 }, o[1].theta_deg, 5e-3);
  await check("bank angle at 26 m/s", "atan(v^2/(r*g))*180/pi", { v: 26, r: 100, g: 9.81 }, o[2].theta_deg, 5e-3);
  await check("ideal speed at 22.2 deg", "sqrt(r*g*tan(th*pi/180))", { r: 100, g: 9.81, th: o[0].theta_deg }, o[0].v_ideal, 5e-3);
  const t = o.map((x) => x.theta_deg.toFixed(1));
  await caption("c1", `v = 20 m/s, r = 100 m: tan(theta) = 400/981, so theta = ${t[0]} deg.`, 0.9, 4.8);
  await caption("c2", `No friction needed: N sin(theta) supplies m v^2/r = ${o[0].f_net.toFixed(0)} N.`, 4.8, T[1] - 0.2);
  await caption("c3", `Half the speed, v = 10 m/s: v^2 is 4 times smaller, theta = ${t[1]} deg.`, T[1] + 0.9, T[2] - 0.2);
  await caption("c4", `Faster, v = 26 m/s: tan(theta) = 676/981, so theta = ${t[2]} deg.`, T[2] + 0.9, T[2] + 9.0);
});
