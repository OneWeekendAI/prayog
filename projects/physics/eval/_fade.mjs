// Fade out everything a recipe created (captions excluded: they fade themselves) so a second run can reuse the screen.
export async function fadeAll(call, objects, at, prefix, extra = [], extraAt = null) {
  for (const o of extra) await call("anim_fade_out", { target: o, start: extraAt ?? at, duration: 0.4 });
  for (const o of objects) {
    if (o.startsWith("fade") || new RegExp(`^${prefix}_c\\d$`).test(o)) continue;
    await call("anim_fade_out", { target: o, start: at, duration: 0.5 });
  }
}
