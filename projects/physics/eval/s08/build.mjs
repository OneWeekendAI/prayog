import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { lesson } from "../../lib.mjs";
const phase = async (call, check, caption, log, o) => {
  const { tag, m1, v1, m2, v2, t0, title, k } = o;
  await call("text_title", { id: `${tag}_title`, text: title });
  await call("anim_fade_in", { target: `${tag}_title`, start: t0, duration: 0 });
  const w = await call("phys_world", { id: `${tag}_w`, x_max: 18, y_max: 6.5, rect: [20, 200, 1010, 380], scale_bar: false, y_axis: false, start: t0 });
  const cr = await call("phys_collision", { id: tag, world: `${tag}_w`, m1, v1, m2, v2, kind: "elastic", approach: o.ap, after: o.af, duration: 10, size: 3.6, bars_rect: [1070, 170, 190, 380], readout: true, fade_out: false, start: t0 });
  const d = cr.data;
  if (o.first || o.last) for (const q of new Set([...(w.created ?? []), ...(cr.created ?? []), `${tag}_w_xlab`, `${tag}_readout`, `${tag}_va`, `${tag}_vb`, `${tag}_va_label`, `${tag}_vb_label`, `${tag}_va_arrow`, `${tag}_vb_arrow`])) await call("anim_fade_in", { target: q, start: t0, duration: 0 });
  if (o.first || o.last) for (const q of [...(w.created ?? []), ...(cr.created ?? []), `${tag}_w_xlab`, `${tag}_readout`]) { try { await call("timeline_remove", { ids: [`create_${q}`] }); } catch {} }
  log(JSON.stringify(d));
  const vars = { m1, v1, m2, v2 };
  await check(`${tag} p before`, "m1*v1+m2*v2", vars, d.p_before);
  await check(`${tag} v1'`, "((m1-m2)*v1+2*m2*v2)/(m1+m2)", vars, d.v1_after);
  await check(`${tag} v2'`, "((m2-m1)*v2+2*m1*v1)/(m1+m2)", vars, d.v2_after);
  await check(`${tag} p after`, "m1*a+m2*b", { m1, m2, a: d.v1_after, b: d.v2_after }, d.p_before);
  await check(`${tag} KE before`, "(m1*v1^2+m2*v2^2)/2", vars, d.ke_before);
  await check(`${tag} KE after`, "(m1*a^2+m2*b^2)/2", { m1, m2, a: d.v1_after, b: d.v2_after }, d.ke_before);
  const tc = d.collision_time, me = d.motion_end;
  await caption(`${tag}_c1`, k[0](d), t0 + 0.3, tc - 0.3);
  await caption(`${tag}_c2`, k[1](d), tc - 0.1, tc + 2.7);
  await caption(`${tag}_c3`, k[2](d), tc + 2.8, me);
  if (!o.last) for (const id of new Set([`${tag}_title`, `${tag}_w`, ...(w.created ?? []), ...(cr.created ?? [])])) await call("anim_fade_out", { target: id, start: me - 0.05, duration: 0.05 });
  return d;
};
await lesson("eval/s08", async ({ call, check, caption, log, prompt, here }) => {
  writeFileSync(join(here, "prompt.txt"), await prompt("make_physics_lesson", { topic: "Momentum and an elastic collision", length: "30", audience: "high school" }));
  await call("scene_new", { title: "Momentum and an elastic collision", aspect: "16:9", audience: "secondary" });
  const d = await phase(call, check, caption, log, { first: true, tag: "a", ap: 0.9, af: 1.0, m1: 2, v1: 3, m2: 1, v2: 0, t0: 0, title: "Elastic collision: 2 kg hits 1 kg",
    k: [(d) => `Cart A (2 kg) at 3 m/s hits cart B (1 kg) at rest.`, (d) => `p = ${d.p_before} kg·m/s before and after.`, (d) => `KE kept (${d.ke_before} J): ${d.v1_after} and ${d.v2_after} m/s.`] });
  await phase(call, check, caption, log, { last: true, tag: "b", ap: 0.8, af: 0.4, m1: 1, v1: 4, m2: 1, v2: 0, t0: d.motion_end, title: "Equal masses swap velocities",
    k: [(d) => `Equal carts, 1 kg each: A at 4 m/s hits B at rest.`, (d) => `p = ${d.p_before} kg·m/s before and after.`, (d) => `They swap: A ${d.v1_after}, B ${d.v2_after} m/s.`] });
});
