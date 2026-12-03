// Quiz q4 (level 4): time dilation. phys_world + phys_spacetime (dilation at 0.6c, readout hidden) + one ui_quiz question: t = gamma tau = 12.5 s.
import { lesson } from "../../lib.mjs";

await lesson("quiz/q4", async ({ call, check, caption, log }) => {
  await call("toolsets_enable", { names: ["linear"] });
  await call("scene_new", { title: "Time dilation quiz", aspect: "16:9", audience: "secondary" });
  await call("text_title", { id: "title", text: "Time dilation", reveal: false });
  await call("anim_fade_in", { target: "title", start: 0, duration: 0 });
  await call("phys_world", { x_min: 0, x_max: 16, y_min: 0, y_max: 9, y_axis: false, scale_bar: false, axis_labels: false, rect: [30, 75, 1220, 620], start: 0 });
  await call("object_set", { id: "world", fields: { show_x_axis: false } });
  const a = await call("phys_spacetime", { id: "st1", mode: "dilation", beta: 0.6, proper_time: 10, size: 2.5, duration: 17, fade_out: false, start: 0 });
  log(JSON.stringify(a.data).slice(0, 500));
  await check("gamma at 0.6c", "1/sqrt(1-b^2)", { b: 0.6 }, a.data.gamma);
  await check("dilated time t = gamma tau", "10/sqrt(1-b^2)", { b: 0.6 }, 12.5);
  await caption("c1", "A clock moves at 0.6c. It ticks off 10 s of its own (proper) time.", 0.8, 6);
  await caption("c2", "How long does that take by our clocks?", 6, 10);
  await caption("c3", "t = $\\gamma \\tau$ = 1.25 x 10 s = 12.5 s: the moving clock runs slow.", 10, (a.data.end ?? 17) - 0.5);
  await call("ui_quiz", { id: "q4", question: "A clock moving at 0.6c ticks 10 s of proper time. How much time passes in our frame?", choices: ["8 s", "10 s", "12.5 s", "6 s"], answer: 2, beat: 8.0, explain: "gamma = 1 / sqrt(1 - 0.36) = 1.25, so t = gamma x 10 s = 12.5 s. Moving clocks run slow." });
});
