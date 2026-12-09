//! Physics lints for `lint_scene`, active only in scenes that contain physics objects (a `phys_world`, a body or a
//! vector made by the physics tools):
//! - `missing_units`: a visible physics axes without unit labels, or a number in a value label (not a caption or title) without a unit.
//! - `unlabelled_vector`: an arrow drawn on a physics frame that has no label.
//! - `body_off_world`: a body whose centre leaves its world's frame while it is visible.
//! - `ray_snell`: a phys_rays refraction whose recorded n1, n2, i, r break n1 sin i = n2 sin r (0.2 deg).
//! - `junction_current`: a phys_circuit junction whose recorded currents in and out differ by more than 1e-6 A.
//!   Both read constant trackers the tools leave in the scene (`<id>_snell_{n1,n2,i,r}`, `<id>_junction_{a,b}_{in,out}`).
use super::lint::Issue;
use crate::geometry::placed_at;
use crate::scene::{arr, find_object, kind_of, obj_id};
use prayog_core::Compiled;
use serde_json::Value;

/// Units that may follow a number (the run of letters right after it, spaces allowed in between).
const UNITS: &[&str] = &["m", "cm", "mm", "km", "s", "ms", "min", "h", "kg", "g", "N", "kN", "J", "kJ", "W", "kW", "Hz", "kHz", "MHz", "dB", "rad", "deg", "°", "K", "Pa", "kPa", "V", "A", "C", "Ohm", "Ω", "%", "x", "nC", "uC", "µC", "μC", "T", "F", "H", "turns", "kohm", "eV", "keV", "MeV", "GeV", "nm", "fs", "c", "ls", "ly", "mN", "µN", "µs", "µm", "MPa", "mPa", "ns", "L", "mol", "molecules", "kT", "RT", "°C", "kV", "pF", "nF", "µF", "μF", "mF", "µJ", "μJ", "mJ", "nJ", "pJ", "mV", "MV", "kC", "mC", "pC", "kF", "mA", "µA", "μA", "kA", "mH", "µH", "μH", "nH", "mΩ", "kΩ", "MΩ", "τ", "µV", "μV", "nV", "nA", "pA", "µW", "mW", "pm", "fm", "angstrom", "nT", "µT", "μT", "mT", "pT", "GHz", "THz", "PHz", "EHz", "AU", "yr", "pc", "Mpc", "Gyr", "arcsec", "solar", "MW"];

fn is_phys_world(o: &Value) -> bool {
    kind_of(o) == "axes" && o.get("label").and_then(Value::as_str) == Some("Physics world")
}

/// Axes made by the physics tools that need unit labels: (minimum count of unit labels, what to write).
fn needs_units(o: &Value) -> Option<(usize, &'static str)> {
    if kind_of(o) != "axes" || o.get("show").and_then(Value::as_bool) == Some(false) {
        return None;
    }
    match o.get("label").and_then(Value::as_str) {
        Some("Physics world") if o.get("show_x_axis").and_then(Value::as_bool) == Some(false) && o.get("phys_ticks").is_none() => None,
        Some("Physics world") if o.get("show_y_axis").and_then(Value::as_bool) == Some(false) => Some((1, "`x (m)`")),
        Some("Physics world") => Some((2, "`x (m)` and `y (m)`")),
        Some("Energy") => Some((1, "`E (J)`")),
        Some("x(t) graph") => Some((2, "`t (s)` and `x (m)`")),
        _ => None,
    }
}

fn is_body(o: &Value) -> bool {
    kind_of(o) == "group" && o.get("label").and_then(Value::as_str).is_some_and(|l| ["ball ", "block ", "cart "].iter().any(|p| l.starts_with(p)))
}

/// Does the scene contain physics objects at all?
pub fn is_physics_scene(scene: &Value) -> bool {
    arr(scene, "objects").iter().any(|o| {
        kind_of(o) == "axes" && o.get("label").and_then(Value::as_str).is_some_and(|l| matches!(l, "Physics world" | "Energy" | "x(t) graph") || l.starts_with("free-body frame"))
    })
}

/// Numbers in `text` that carry no unit: `(number as written, position)`.
pub fn unitless_numbers(text: &str) -> Vec<String> {
    let cs: Vec<char> = text.chars().collect();
    let mut out = vec![];
    let mut i = 0;
    while i < cs.len() {
        if !cs[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let start = i;
        let glued = start > 0 && (cs[start - 1].is_alphanumeric() || cs[start - 1] == '_' || cs[start - 1] == '.' || cs[start - 1] == '^' || cs[start - 1] == '/' || cs[start - 1] == ':');
        while i < cs.len() && (cs[i].is_ascii_digit() || (cs[i] == '.' && i + 1 < cs.len() && cs[i + 1].is_ascii_digit())) {
            i += 1;
        }
        // scientific notation (6.67e-11) is one number
        if i + 1 < cs.len() && (cs[i] == 'e' || cs[i] == 'E') {
            let mut q = i + 1;
            if q < cs.len() && (cs[q] == '-' || cs[q] == '+') {
                q += 1;
            }
            if q < cs.len() && cs[q].is_ascii_digit() {
                while q < cs.len() && cs[q].is_ascii_digit() {
                    q += 1;
                }
                i = q;
            }
        }
        let num: String = cs[start..i].iter().collect();
        // a dimensionless symbol before `=` (friction coefficient μ / μk / μ_s, restitution e / e_A, efficiency η, ε, n, k)
        let mut b = start;
        while b > 0 && cs[b - 1] == ' ' {
            b -= 1;
        }
        let mut dimensionless = false;
        if b > 0 && cs[b - 1] == '=' {
            b -= 1;
            while b > 0 && cs[b - 1] == ' ' {
                b -= 1;
            }
            let end = b;
            while b > 0 && (cs[b - 1].is_alphanumeric() || cs[b - 1] == '_') {
                b -= 1;
            }
            let tok: String = cs[b..end].iter().collect();
            dimensionless = tok.starts_with(['μ', 'η', 'ε', 'γ', 'β']) || matches!(tok.as_str(), "gamma" | "beta") || matches!(tok.as_str(), "e" | "n" | "k" | "K" | "Re" | "r" | "ratio" | "redshift" | "COP" | "COP_hp" | "form") || tok.starts_with("e_");
        }
        if glued || dimensionless || num.parse::<f64>().is_ok_and(|v| v == 0.0) {
            continue;
        }
        // a fraction, ratio or product of numbers (1/2, 2:1) and a number glued to π, √ or a superscript are not quantities
        let mut j = i;
        while j < cs.len() && cs[j] == ' ' {
            j += 1;
        }
        let next = cs.get(i).copied();
        if matches!(next, Some('/') | Some(':') | Some('π') | Some('√') | Some('²') | Some('³')) {
            continue;
        }
        let mut k = j;
        while k < cs.len() && (cs[k].is_alphabetic() || cs[k] == '°' || cs[k] == '%') && cs[k] != 'π' {
            k += 1;
        }
        let run: String = cs[j..k].iter().collect();
        if !UNITS.contains(&run.as_str()) {
            out.push(num);
        }
    }
    out
}

pub fn physics_issues(cp: &Compiled, scene: &Value, times: &[f64]) -> Vec<Issue> {
    let mut issues = vec![];
    if !is_physics_scene(scene) {
        return issues;
    }
    let objs = arr(scene, "objects");

    // ---- missing_units: axes
    for o in objs {
        let Some((min, what)) = needs_units(o) else { continue };
        let id = obj_id(o);
        let with_unit = objs
            .iter()
            .filter(|t| kind_of(t) == "text" && t.get("on").and_then(Value::as_str) == Some(id))
            .filter(|t| t.get("text").and_then(Value::as_str).is_some_and(|s| s.find('(').zip(s.find(')')).is_some_and(|(a, b)| b > a + 1)))
            .count();
        if with_unit < min {
            issues.push(Issue { severity: "warning", code: "missing_units", ids: vec![id.into()], message: format!("axes `{id}` has {with_unit} unit label(s) but needs {min}: write the units on the axes, e.g. {what}") });
        }
    }
    // ---- missing_units: numbers in value labels (captions and titles are exempt)
    for o in objs.iter().filter(|o| kind_of(o) == "text") {
        // captions and titles are prose: only value labels (axes, vector, body labels) are checked
        if matches!(o.get("role").and_then(Value::as_str), Some("title") | Some("caption")) {
            continue;
        }
        let Some(text) = o.get("text").and_then(Value::as_str) else { continue };
        // scale ticks along a floor edge carry their unit in the axis title
        if o.get("label").and_then(Value::as_str) == Some("tick label") || text.contains('{') || text.contains('$') {
            continue;
        }
        let bad = unitless_numbers(text);
        if !bad.is_empty() {
            let shown: Vec<String> = bad.iter().take(3).map(|b| format!("`{b}`")).collect();
            issues.push(Issue { severity: "warning", code: "missing_units", ids: vec![obj_id(o).into()], message: format!("text `{}` has a value without a unit ({}) in \"{}\": write it like `9.8 m/s^2`", obj_id(o), shown.join(", "), text.chars().take(60).collect::<String>()) });
        }
    }

    // ---- unlabelled_vector
    let on_physics = |o: &Value| o.get("on").and_then(Value::as_str).and_then(|w| find_object(scene, w)).is_some_and(|w| is_phys_world(w) || w.get("label").and_then(Value::as_str).is_some_and(|l| l.starts_with("free-body frame")));
    for o in objs.iter().filter(|o| kind_of(o) == "segment" && o.get("arrow").is_some_and(|a| a.as_str().is_some_and(|s| s != "none")) && on_physics(o)) {
        let id = obj_id(o);
        let owner = objs.iter().find(|g| kind_of(g) == "group" && arr(g, "children").iter().any(|c| c.as_str() == Some(id)));
        let labelled = match owner {
            Some(g) => arr(g, "children").iter().filter_map(Value::as_str).any(|c| find_object(scene, c).is_some_and(|c| kind_of(c) == "text")),
            None => ["_lbl", "_label"].iter().any(|suf| find_object(scene, &format!("{id}{suf}")).is_some_and(|t| kind_of(t) == "text")),
        };
        if !labelled {
            issues.push(Issue { severity: "warning", code: "unlabelled_vector", ids: vec![id.into()], message: format!("arrow `{id}` on a physics frame has no label: add one (e.g. `F = 12 N`, `v`) or make it with phys_vector") });
        }
    }

    // ---- body_off_world
    for b in objs.iter().filter(|o| is_body(o)) {
        let Some(shape) = arr(b, "children").first().and_then(Value::as_str) else { continue };
        let Some(world) = find_object(scene, shape).and_then(|s| s.get("on")).and_then(Value::as_str).and_then(|w| find_object(scene, w)) else { continue };
        let r: Vec<f64> = world.get("rect").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_f64).collect()).unwrap_or_default();
        if r.len() != 4 {
            continue;
        }
        let tol = 2.0;
        for &t in times {
            let Some(p) = placed_at(cp, t).into_iter().find(|p| p.id == shape && p.opacity > 0.05) else { continue };
            let c = p.rect.center();
            let side = if c[0] < r[0] - tol { "left" } else if c[0] > r[0] + r[2] + tol { "right" } else if c[1] < r[1] - tol { "top" } else if c[1] > r[1] + r[3] + tol { "bottom" } else { continue };
            issues.push(Issue { severity: "warning", code: "body_off_world", ids: vec![obj_id(b).into(), obj_id(world).into()], message: format!("body `{}` leaves its world `{}` through the {side} edge at t={t:.1}s: enlarge the world or shorten the motion", obj_id(b), obj_id(world)) });
            break;
        }
    }

    // ---- ray_snell / junction_current: read the constants the tools record as trackers
    if let Some(tr) = scene.get("trackers").and_then(Value::as_object) {
        let get = |k: String| tr.get(&k).and_then(Value::as_f64);
        for key in tr.keys() {
            if let Some(id) = key.strip_suffix("_snell_n1") {
                let (Some(n1), Some(n2), Some(i), Some(r)) = (get(key.clone()), get(format!("{id}_snell_n2")), get(format!("{id}_snell_i")), get(format!("{id}_snell_r"))) else { continue };
                // the angle the recorded n1, i and n2 imply for r, against the recorded r
                let want = (n1 * i.to_radians().sin() / n2).clamp(-1.0, 1.0).asin().to_degrees();
                if (want - r).abs() > 0.2 {
                    issues.push(Issue { severity: "warning", code: "ray_snell", ids: vec![id.into()], message: format!("rays `{id}`: n1 sin i = n2 sin r fails (n1 = {n1}, i = {i:.2} deg, n2 = {n2}, r = {r:.2} deg; Snell's law gives r = {want:.2} deg): fix the angle or the indices") });
                }
            }
            if let Some(id) = key.strip_suffix("_junction_a_in") {
                for j in ["a", "b"] {
                    let (Some(i_in), Some(i_out)) = (get(format!("{id}_junction_{j}_in")), get(format!("{id}_junction_{j}_out"))) else { continue };
                    if (i_in - i_out).abs() > 1e-6 {
                        issues.push(Issue { severity: "warning", code: "junction_current", ids: vec![id.into()], message: format!("circuit `{id}`: junction {} has {i_in} A in but {i_out} A out: the currents at a junction must sum equal (Kirchhoff)", j.to_uppercase()) });
                    }
                }
            }
        }
    }
    issues
}

#[cfg(test)]
mod tests {
    use super::unitless_numbers;

    #[test]
    fn number_scanner() {
        for ok in ["T = 2π√(m/k) = 2.01 s", "Range R = 40.8 m.", "mg = 19.62 N", "30° above horizontal", "p = 6 kg·m/s", "v_y = 0", "v1 = 3 m/s", "a = 9.8 m/s²", "KE 9 J to 6 J", "½at² = 10 m", "ratio 1/2", "x (m)", "r = 2 m, T = 2 s", "friction μ = 0.2", "e = 0.8", "μk = 0.3", "μ_s = 0.5", "e_A = 0.9", "G = 6.67e-11 N", "6.67e-11 N"] {
            assert!(unitless_numbers(ok).is_empty(), "{ok}: {:?}", unitless_numbers(ok));
        }
        assert_eq!(unitless_numbers("v1 = 1, v2 = 4 m/s"), ["1"]);
        assert_eq!(unitless_numbers("falls 9.8 each second"), ["9.8"]);
        assert_eq!(unitless_numbers("weighs 12."), ["12"]);
    }

    #[test]
    fn em_units_accepted() {
        for ok in ["q = 5 nC", "q = 2 uC", "q = 2 µC", "q = 2 μC", "B = 0.1 T", "C = 100 F", "L = 5 H", "N = 50 turns", "R = 4 kohm", "E = 0.376 eV", "L = 1 nm", "t = 2 fs"] {
            assert!(unitless_numbers(ok).is_empty(), "{ok}: {:?}", unitless_numbers(ok));
        }
    }
}
