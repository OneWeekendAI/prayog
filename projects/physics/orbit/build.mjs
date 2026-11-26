// Physics lesson 6: Kepler orbit. One recipe call (RK4 two-body, equal-area wedges), CAS checks of the returned
// numbers, lint, contact sheet, export. MCP tool calls only.
import { lesson } from "../lib.mjs";

const a = 3, e = 0.5;
await lesson("orbit", async ({ call, check, log }) => {
  await call("scene_new", { title: "Kepler's laws", aspect: "16:9", audience: "secondary" });
  const r = await call("recipe_kepler_orbit", { a, e, orbits: 2, wedges: 3, title: "Kepler's laws" });
  const d = r.data;
  log(`T ${d.period} s, Kepler ${d.period_kepler} s, T^2/a^3 ${d.t2_over_a3}, drift ${d.energy_drift}`);
  await check("T = 2 pi sqrt(a^3/GM)", "2*pi*sqrt(a^3/(4*pi^2))", { a }, d.period_kepler);
  await check("T^2/a^3 = 4 pi^2/GM", "4*pi^2/(4*pi^2)", {}, d.kepler_constant);
  if (d.energy_drift > 1e-3) throw new Error("energy drift too large");
});
