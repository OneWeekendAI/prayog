Shows two +1e-6 C charges 0.3 m apart (field arrows and lines), F = 0.1 N, then r doubled to 0.6 m giving 0.025 N, with a live r and F readout (33 s).
Tools: phys_world, phys_field (arrows + lines, twice), text_add, text_value, anim_tween_var. Workaround: world relabelled "Field world" and x axis hidden because lint flags phys_field arrows as unlabelled vectors and the "nC" tags / tick labels (tool gap).
Cas checks: F at 0.3 m (twice), F at 0.6 m, doubling r gives F ratio 0.25.
