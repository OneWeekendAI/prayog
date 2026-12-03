// Quiz q3 (level 3): radius of a charge in a magnetic field. phys_world + phys_bfield (proton 1e6 m/s, 0.1 T, then 0.2 T) + one ui_quiz question: doubling B halves r.
import { lesson } from "../../lib.mjs";

const q = 1.602176634e-19, m = 1.67262192e-27;
const rad = (v, B) => (m * v) / (q * B);
await lesson("quiz/q3", async ({ call, check, caption, log }) => {
  await call("toolsets_enable", { names: ["linear"] });
  await call("scene_new", { title: "Charge in a magnetic field quiz", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "Charge in B: r = m v / (q B)", reveal: false });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0 });
  await call("phys_world", { x_min: -8, x_max: 8, y_min: -4.5, y_max: 4.5, y_axis: false, scale_bar: false, axis_labels: false, ground: false, rect: [30, 85, 980, 551], start: 0 });
  await call("object_set", { id: "world", fields: { label: "Field world", show_x_axis: false } });
  const base = { scale: 22, show_force: true, show_velocity: true, grid: 9, size: [15, 8], v0: 1e6, periods: 2, duration: 8 };
  const a = await call("phys_bfield", { ...base, id: "ba", b: 0.1, fade_out: true, start: 0.2 });
  const t2 = (a.data.end ?? 8.4) - 0.5;
  const b = await call("phys_bfield", { ...base, id: "bb", b: 0.2, fade_out: false, start: t2 });
  log(JSON.stringify(a.data).slice(0, 300), JSON.stringify(b.data).slice(0, 300));
  await check("r at 0.1 T", "m*v/(q*B)", { m, v: 1e6, q, B: 0.1 }, a.data.r_m, 5e-3);
  await check("r at 0.2 T", "m*v/(q*B)", { m, v: 1e6, q, B: 0.2 }, b.data.r_m, 5e-3);
  await check("doubling B halves r", "(m*v/(q*2*B))/(m*v/(q*B))", { m, v: 1e6, q, B: 0.1 }, 0.5);
  await caption("c1", `A proton enters a 0.1 T field at 1e6 m/s: r = ${rad(1e6, 0.1).toFixed(3)} m.`, 0.5, 4.6);
  await caption("c2", "Now the field is doubled to 0.2 T. What happens to the radius?", 4.6, t2 + 0.5);
  await caption("c3", `r = m v / (q B) is halved: r = ${rad(1e6, 0.2).toFixed(3)} m.`, t2 + 0.6, b.data.end);
  await call("ui_quiz", { id: "q3", question: "The same proton now moves in a field of 0.2 T instead of 0.1 T. What happens to the radius of its circle?", choices: ["It doubles", "It halves", "It stays the same", "It quadruples"], answer: 1, beat: 5.0, explain: "r = m v / (q B): r is proportional to 1 / B, so doubling B halves r (0.104 m to 0.052 m)." });
});
