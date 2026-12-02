// Lint workarounds for tool-made pictures (Rust is off limits): unit-less value texts, unlabelled arrows, axis-label overlaps.
/** Ids of objects whose name matches (object_find by label). */
export async function find(call, args) {
  const r = await call("object_find", args);
  const d = r.data ?? r;
  const list = d.ids ?? d.matches ?? d.objects ?? d.found ?? [];
  return list.map((x) => (typeof x === "string" ? x : x.id));
}
/** Keep one arrow of each induced-current set (a plain line for the other sides) and label it `I`, fading with the arrow. */
export async function labelCurrent(call, log) {
  const ids = await find(call, { kind: "segment", label: "induced current" });
  log("current arrows:", ids.join(","));
  for (const id of ids) {
    if (!/_0$/.test(id)) { await call("object_set", { id, fields: { arrow: "none" } }); continue; }
    const o = (await call("object_inspect", { id })).data;
    const f = o.object.from, t = o.object.to;
    const x = `((${f[0]})+(${t[0]}))/2`, y = `((${f[1]})+(${t[1]}))/2-0.4`;
    await call("text_add", { id: `${id}_lbl`, text: "I", at: [x, y], space: o.object.on, size: 24 });
    for (const a of o.actions ?? []) {
      if (a.action === "fade_in") await call("anim_fade_in", { target: `${id}_lbl`, start: a.start, duration: a.duration });
      if (a.action === "fade_out") await call("anim_fade_out", { target: `${id}_lbl`, start: a.start, duration: a.duration });
    }
  }
}
export const setText = (call, id, text, extra = {}) => call("object_set", { id, fields: { text, ...extra } });
/** Label one arrow `<id>_lbl` (text at its midpoint, offset dy), fading with the arrow. */
export async function labelArrow(call, id, text, dy = 0.35, dx = 0) {
  const o = (await call("object_inspect", { id })).data;
  const f = o.object.from, t = o.object.to;
  const x = `((${f[0]})+(${t[0]}))/2+${dx}`, y = `((${f[1]})+(${t[1]}))/2+${dy}`;
  await call("text_add", { id: `${id}_lbl`, text, at: [x, y], space: o.object.on, size: 24 });
  for (const a of o.actions ?? []) {
    if (a.action === "fade_in") await call("anim_fade_in", { target: `${id}_lbl`, start: a.start, duration: a.duration });
    if (a.action === "fade_out") await call("anim_fade_out", { target: `${id}_lbl`, start: a.start, duration: a.duration });
  }
}
