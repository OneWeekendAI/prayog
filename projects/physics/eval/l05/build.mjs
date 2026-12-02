// Eval l05 (level 3): electromagnetic induction. phys_world + phys_induction loop (push into B, then twice as fast) + cas checks.
import { lesson } from "../../lib.mjs";
import { labelCurrent, setText } from "../_p3fix.mjs";

await lesson("eval/l05", async ({ call, check, caption, log }) => {
  await call("scene_new", { title: "Electromagnetic induction", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "Induction: emf = -N dPhi/dt", reveal: false });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0 });
  await call("phys_world", { x_min: -8, x_max: 8, y_min: -4.5, y_max: 4.5, y_axis: false, scale_bar: false, axis_labels: false, start: 0 });
  // 50 turns, 0.2 m x 0.1 m = 0.02 m^2, B = 0.5 T, pushed in at 2 m/s: flux 0 to 0.01 Wb in 0.1 s
  const a = await call("phys_induction", { id: "ia", mode: "loop", motion: "push_in", turns: 50, width: 0.1, height: 0.2, b: 0.5, speed: 1, size: 2.5, duration: 7, fade_out: true, start: 0 });
  log(JSON.stringify(a.data).slice(0, 900));
  const mk = async (id, extra, prev, dur, fo) => call("phys_induction", { id, mode: "loop", turns: 50, width: 0.1, height: 0.2, b: 0.5, size: 2.5, duration: dur, fade_out: fo, start: prev.data.chain_start, ...extra });
  const b = await mk("ib", { motion: "push_in", speed: 2 }, a, 6.5, true);
  log(JSON.stringify(b.data).slice(0, 300));
  const c = await mk("ic", { motion: "pull_out", speed: 1 }, b, 7, true);
  log(JSON.stringify(c.data).slice(0, 300));
  const d = await mk("id", { motion: "magnet" }, c, 7, false);
  log(JSON.stringify(d.data).slice(0, 300));
  for (const [p, hdr] of [["ia", "n = 50, v = 1 m/s"], ["ib", "n = 50, v = 2 m/s"], ["ic", "n = 50, v = 1 m/s, pulled out"], ["id", "n = 50, magnet passes through"]]) {
    await setText(call, `${p}_n`, "n = 50");
    await setText(call, `${p}_hdr`, hdr);
  }
  await labelCurrent(call, log);
  await call("object_set", { id: "world", fields: { show_x_axis: false } });
  for (const p of ["ia", "ib", "ic", "id"]) {
    await call("object_set", { id: `${p}_g1_xlab`, fields: { at: ["150", "-5.4"], align: "center" } }).catch(() => {});
    await call("object_set", { id: `${p}_g2_ylab`, fields: { at: ["3", "1.1"] } }).catch(() => {});
  }
  await call("object_set", { id: "ic_g2_xlab", fields: { at: ["300", "-3"] } });
  await check("flux = B A", "B*A", { B: 0.5, A: 0.02 }, 0.01);
  await check("emf = N dPhi/dt", "N*(B*A)/dt", { N: 50, B: 0.5, A: 0.02, dt: 0.1 }, 5);
  await check("emf = N B h v", "N*B*h*v", { N: 50, B: 0.5, h: 0.2, v: 1 }, 5);
  await check("double speed: emf = N B h v", "N*B*h*v", { N: 50, B: 0.5, h: 0.2, v: 2 }, 10);
  await caption("c1", "A loop of 50 turns, area 0.02 m^2, enters a field B = 0.5 T.", 0.9, 4);
  await caption("c2", "Flux rises 0 to 0.01 Wb in 0.1 s: emf = 50 x 0.01 Wb / 0.1 s = 5 V.", 4, a.data.end);
  await caption("c3", "Double the speed to 2 m/s: the flux changes twice as fast, so emf = 10 V.", b.data.start + 0.9, b.data.end);
  await caption("c4", "Pull the loop out: the flux falls, the emf flips sign (Lenz's law).", c.data.start + 0.9, c.data.end);
  await caption("c5", "A magnet through the loop: emf swings positive then negative.", d.data.start + 0.9, d.data.end);
});
