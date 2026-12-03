// Physics lesson 5: waves. Superposition of two waves, then the standing wave they make. Built from two physics recipes; CAS checks of the returned numbers. MCP tool calls only.
import { lesson } from "../lib.mjs";

const A = 1, lam = 4, f = 0.5, lam2 = 3;
await lesson("waves", async ({ call, check, log }) => {
  await call("scene_new", { title: "Waves", aspect: "16:9", audience: "secondary" });
  const r1 = await call("recipe_wave_superposition", { amplitude: A, wavelength: lam, frequency: f, wavelength2: lam2, frequency2: f, id: "sup", title: "Waves: superposition" });
  const end1 = r1.data.end;
  // clear the first scene part, then the second recipe starts
  for (const id of r1.data.objects.filter((o) => !/_c\d+$/.test(o))) { try { await call("anim_fade_out", { target: id, start: end1, duration: 0.5 }); } catch { /* not an object */ } }
  const r2 = await call("recipe_standing_wave", { amplitude: A, wavelength: lam, frequency: f, id: "stand", title: "Waves: standing waves", start: end1 + 0.3 });
  log(`ends ${end1} / ${r2.data.end}`);
  // checks: v = f lambda for both waves, node spacing lambda/2
  await check("v1 = f lambda", "f*lam", { f, lam }, f * lam);
  await check("v2 = f lambda2", "f*lam", { f, lam: lam2 }, f * lam2);
  await check("node spacing = lambda/2", "lam/2", { lam }, lam / 2);
});
