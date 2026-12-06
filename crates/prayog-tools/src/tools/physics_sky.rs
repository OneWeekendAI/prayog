//! Physics toolset, part 12: `phys_sky`. Earth and Moon geometry in a physics world: day and night, the seasons and the
//! phases of the Moon. The maths lives in `crate::physics::sky`. Motion is driven by trackers `<id>_ang` (spin or orbit angle,
//! radians) and, for the seasons, `<id>_yr` (year angle past the March equinox).
use super::build::n;
use super::physics::*;
use super::physics_look::{auto_look, is_25d, put_plate};
use crate::outcome::{Outcome, Result, ToolError};
use crate::physics::sky as m;
use crate::registry::ToolDef;
use crate::session::{Doc, Session};
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

const PI: &str = "3.14159265358979";
const C_EARTH: &str = "#2f6fb5";
const C_LIT: &str = "#ffe9a8";
const C_SUN: &str = "#ffd23f";
const C_ORBIT: &str = "#7d8794";

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("phys_sky", "physics", 2, "Earth and Moon geometry in a world. mode `day_night` (default): the Sun at the left, Earth seen from above the north pole with its lit half toward the Sun and a marked observer dot that spins through day and night (live local solar time); `speed` = rotations over `duration`. mode `seasons`: Earth at four orbit positions (March and September equinoxes, June and December solstices) with its 23.44 deg axis tilt fixed in direction, labelled with the subsolar latitude and the hours of daylight at latitude `lat`; a year marker with a live subsolar latitude moves around the orbit (`speed` = fraction of the year, up to 1). mode `phases`: the Moon orbits Earth with sunlight from the side, the lit half of the Moon, an `as seen from Earth` disc, the phase name and a live illuminated percentage (`speed` = fraction of the orbit, up to 1); `eclipse: true` adds a note on eclipses. Returns phase_names[], illuminated_fraction[], subsolar_lat_deg[] (plus elongation_deg[] for phases and daylight_hours[] / season_names[] for seasons).", SkyArgs, r#"{"id":"sky","mode":"phases"}"#, phys_sky)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SkyArgs {
    /// Id prefix (default `sky`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `day_night` (default), `seasons` or `phases`.
    pub mode: Option<String>,
    /// Seasons: observer latitude in degrees north for the daylight hours (default 40). Day_night: not used.
    pub lat: Option<f64>,
    /// Phases: add a note on solar and lunar eclipses (default false).
    pub eclipse: Option<bool>,
    /// Turns the motion covers over `duration`: day_night rotations (default 1, up to 6); seasons and phases the fraction of the orbit (default 1, up to 1).
    pub speed: Option<f64>,
    /// Drawing area `[x_min, y_min, x_max, y_max]` in world metres (default: inset in the world).
    pub rect: Option<[f64; 4]>,
    /// Drawing area `[width, height]` in metres, centred in the world (instead of `rect`).
    pub size: Option<[f64; 2]>,
    /// Seconds the motion lasts (default 6).
    pub duration: Option<f64>,
    /// Fade every object this tool created out over 0.45 s, ending when the motion ends (default false).
    pub fade_out: Option<bool>,
    /// Reveal time (default: end of the timeline); the motion starts 0.8 s later.
    pub start: Option<f64>,
    /// `2.5d` (default, inherits the world's `style`): a raised dark panel under the picture, a shaded glowing Sun, Earth and Moon, glowing rays, lit observer. `flat` is the plain lines and dots.
    pub style: Option<String>,
}

fn p2(x: f64, y: f64) -> [String; 2] {
    [n(x), n(y)]
}

struct Ctx {
    id: String,
    wid: String,
    start: f64,
    created: Vec<String>,
}

impl Ctx {
    fn add(&mut self, d: &mut Doc, v: Value, fade: bool) -> Result<()> {
        let id = v["id"].as_str().unwrap_or_default().to_string();
        fresh_check(d, &id)?;
        put(d, v);
        reveal(d, &id, self.start, 0.8, fade);
        self.created.push(id);
        Ok(())
    }
    #[allow(clippy::too_many_arguments)]
    fn seg(&mut self, d: &mut Doc, name: &str, a: [String; 2], b: [String; 2], color: &str, width: f64, arrow: bool) -> Result<()> {
        let v = seg_obj(&format!("{}_{name}", self.id), &self.wid.clone(), a, b, color, width, arrow);
        self.add(d, v, false)
    }
    fn text(&mut self, d: &mut Doc, name: &str, text: &str, at: [String; 2], color: &str, align: &str) -> Result<()> {
        let v = text_obj(&format!("{}_{name}", self.id), &self.wid.clone(), text, at, 22.0, color, align);
        self.add(d, v, false)
    }
    fn poly(&mut self, d: &mut Doc, name: &str, label: &str, pts: Vec<[String; 2]>, color: &str, fill: Option<f64>) -> Result<()> {
        let mut v = json!({"id": format!("{}_{name}", self.id), "label": label, "type": "polygon", "on": self.wid, "closed": true, "color": color, "width": 3, "points": pts});
        if let Some(o) = fill {
            v["fill"] = json!(color);
            v["fill_opacity"] = json!(o);
        }
        self.add(d, v, false)
    }
}

/// Points on an arc of radius `r` about `c`, angles in degrees (counter-clockwise from +x).
fn arc(c: [f64; 2], r: [f64; 2], a0: f64, a1: f64, steps: usize) -> Vec<[String; 2]> {
    (0..=steps)
        .map(|k| {
            let a = (a0 + (a1 - a0) * k as f64 / steps as f64).to_radians();
            p2(c[0] + r[0] * a.cos(), c[1] + r[1] * a.sin())
        })
        .collect()
}

/// Same, but the centre is an expression pair.
fn arc_e(cx: &str, cy: &str, r: f64, a0: f64, a1: f64, steps: usize) -> Vec<[String; 2]> {
    (0..=steps)
        .map(|k| {
            let a = (a0 + (a1 - a0) * k as f64 / steps as f64).to_radians();
            [format!("{cx}+({})", n(r * a.cos())), format!("{cy}+({})", n(r * a.sin()))]
        })
        .collect()
}

fn phys_sky(s: &mut Session, a: SkyArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "sky".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let mode = a.mode.clone().unwrap_or_else(|| "day_night".into());
    if !["day_night", "seasons", "phases"].contains(&mode.as_str()) {
        return Err(ToolError(format!("unknown mode `{mode}` (day_night, seasons or phases)")));
    }
    let dur = a.duration.unwrap_or(6.0);
    check_pos(dur, "duration")?;
    let speed = a.speed.unwrap_or(1.0);
    check_pos(speed, "speed")?;
    let max_speed = if mode == "day_night" { 6.0 } else { 1.0 };
    if speed > max_speed {
        return Err(ToolError(format!("speed for mode `{mode}` is at most {max_speed}")));
    }
    let lat = a.lat.unwrap_or(40.0);
    if !lat.is_finite() || lat.abs() > 90.0 {
        return Err(ToolError("lat is a latitude in degrees, -90 to 90".into()));
    }
    let mut data = json!({});
    let mut created: Vec<String> = vec![];
    let mut summary = String::new();
    s.edit(|d| {
        let w = get_world(d, &wid)?;
        let (xw, yh) = (w.x[1] - w.x[0], w.y[1] - w.y[0]);
        let start = default_start(d, a.start);
        let t0 = start + 0.8;
        let t_end = t0 + dur + 0.5;
        let area = [w.x[0] + 0.1 * xw, w.y[0] + 0.15 * yh, w.x[1] - 0.1 * xw, w.y[1] - 0.1 * yh];
        let r = match (a.rect, a.size) {
            (Some(_), Some(_)) => return Err(ToolError("give `rect` or `size`, not both".into())),
            (Some(r), None) => r,
            (None, Some(sz)) => {
                check_pos(sz[0], "size width")?;
                check_pos(sz[1], "size height")?;
                let (cx, cy) = ((area[0] + area[2]) / 2.0, (area[1] + area[3]) / 2.0);
                [cx - sz[0] / 2.0, cy - sz[1] / 2.0, cx + sz[0] / 2.0, cy + sz[1] / 2.0]
            }
            (None, None) => area,
        };
        let e = 1e-9;
        if !r.iter().all(|x| x.is_finite()) || r[2] <= r[0] || r[3] <= r[1] {
            return Err(ToolError("rect is [x_min, y_min, x_max, y_max] with max above min".into()));
        }
        if r[0] < w.x[0] - e || r[2] > w.x[1] + e || r[1] < w.y[0] - e || r[3] > w.y[1] + e {
            return Err(ToolError(format!("the drawing does not fit in the world: rect {:?} m is outside x {}..{} m, y {}..{} m", r, n(w.x[0]), n(w.x[1]), n(w.y[0]), n(w.y[1]))));
        }
        let (x0, y0, x1, y1) = (r[0], r[1], r[2], r[3]);
        let (rw, rh) = (x1 - x0, y1 - y0);
        let (xc, yc) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        let mm = rw.min(rh);
        let px = |p: f64| p / w.sy;
        let mut c = Ctx { id: id.clone(), wid: wid.clone(), start, created: vec![] };
        let look = is_25d(&w, &a.style)?;
        if look {
            put_plate(d, &format!("plate_{id}"), &wid, &w, start, &mut c.created)?;
        }
        let ang = format!("{id}_ang");
        match mode.as_str() {
            "day_night" => {
                let th0 = std::f64::consts::FRAC_PI_2; // 6 h: sunrise
                ensure_tracker(d, &ang, th0)?;
                tween(d, &ang, th0, th0 + std::f64::consts::TAU * speed, t0, dur)?;
                let (re, ex, ey) = (0.22 * mm, xc + 0.12 * rw, yc);
                let (rs, sx) = (0.1 * mm, x0 + 0.08 * rw);
                c.poly(d, "sun", "Sun", arc([sx, yc], [rs, rs], 0.0, 360.0, 36), C_SUN, Some(0.9))?;
                c.text(d, "sun_lbl", "Sun", p2(sx, yc - rs - px(30.0)), C_SUN, "center")?;
                for (k, dy) in [-0.8, 0.0, 0.8].iter().enumerate() {
                    c.seg(d, &format!("ray{}", k + 1), p2(sx + rs + 0.03 * rw, yc + dy * re), p2(ex - re - 0.04 * rw, yc + dy * re), C_SUN, 3.0, true)?;
                }
                c.poly(d, "earth", "Earth (north pole view)", arc([ex, ey], [re, re], 0.0, 360.0, 48), C_EARTH, Some(0.55))?;
                c.poly(d, "lit", "lit half", arc([ex, ey], [re, re], 90.0, 270.0, 24), C_LIT, Some(0.5))?;
                c.text(d, "day_lbl", "day", p2(ex - 0.5 * re, ey), C_TEXT, "center")?;
                c.text(d, "night_lbl", "night", p2(ex + 0.5 * re, ey), C_TEXT, "center")?;
                c.text(d, "earth_lbl", "Earth, seen from above the north pole", p2(ex, ey + re + px(34.0)), C_MUTED, "center")?;
                let ox = format!("({})+({})*cos({ang})", n(ex), n(re));
                let oy = format!("({})+({})*sin({ang})", n(ey), n(re));
                let obj = json!({"id": format!("{id}_observer"), "label": "observer", "type": "point", "on": wid, "x": ox, "y": oy, "radius": 12, "color": C_FORCE});
                c.add(d, obj, true)?;
                let lx = format!("({})+({})*cos({ang})", n(ex), n(re + px(36.0)));
                let ly = format!("({})+({})*sin({ang})", n(ey), n(re + px(36.0)));
                c.text(d, "observer_lbl", "you", [lx, ly], C_FORCE, "center")?;
                let read = format!("local solar time = {{(mod(12+({ang}*180/{PI}-180)/15,24)):.1f}} h");
                c.text(d, "time_readout", &read, p2(xc, y0 + px(10.0)), C_TEXT, "center")?;
                data = json!({"mode": "day_night", "phase_names": [], "illuminated_fraction": [], "subsolar_lat_deg": [0.0],
                    "start_local_hours": m::local_solar_hours(90.0), "rotations": speed, "tracker": ang});
                summary = format!("day and night `{id}`: observer spins {speed} turn(s)");
            }
            "seasons" => {
                let yr = format!("{id}_yr");
                ensure_tracker(d, &yr, 0.0)?;
                tween(d, &yr, 0.0, std::f64::consts::TAU * speed, t0, dur)?;
                let (rx, ry) = (0.36 * rw, 0.22 * rh);
                let re = 0.06 * mm;
                c.poly(d, "orbit", "Earth's orbit", arc([xc, yc], [rx, ry], 0.0, 360.0, 72), C_ORBIT, None)?;
                c.poly(d, "sun", "Sun", arc([xc, yc], [0.07 * mm, 0.07 * mm], 0.0, 360.0, 36), C_SUN, Some(0.9))?;
                c.text(d, "sun_lbl", "Sun", p2(xc - 0.07 * mm - 16.0 / w.sx, yc), C_SUN, "right")?;
                let tilt_dir = (90.0 - m::TILT_DEG).to_radians();
                let stations = [("March equinox", 0.0), ("June solstice", 90.0), ("September equinox", 180.0), ("December solstice", 270.0)];
                let mut lats = vec![];
                let mut hours = vec![];
                let mut names = vec![];
                for (k, (name, lam)) in stations.iter().enumerate() {
                    let phi = (90.0 + lam as &f64).to_radians();
                    let (ex, ey) = (xc + rx * phi.cos(), yc + ry * phi.sin());
                    let psi = (phi + std::f64::consts::PI).to_degrees(); // toward the Sun
                    let key = format!("e{}", k + 1);
                    c.poly(d, &format!("{key}_disc"), &format!("Earth at {name}"), arc([ex, ey], [re, re], 0.0, 360.0, 36), C_EARTH, Some(0.55))?;
                    c.poly(d, &format!("{key}_lit"), "lit half", arc([ex, ey], [re, re], psi - 90.0, psi + 90.0, 18), C_LIT, Some(0.5))?;
                    let (ax, ay) = (1.7 * re * tilt_dir.cos(), 1.7 * re * tilt_dir.sin());
                    c.seg(d, &format!("{key}_axis"), p2(ex - ax, ey - ay), p2(ex + ax, ey + ay), C_FORCE, 3.0, false)?;
                    let dec = m::subsolar_lat_deg(*lam);
                    let dl = m::daylight_hours(lat, dec);
                    // three lines on the outer side of the orbit: above the top Earth, below the others (never toward the Sun)
                    let (yn, yi, yd) = if k == 0 {
                        (ey + re + px(90.0), ey + re + px(60.0), ey + re + px(30.0))
                    } else if k == 1 || k == 3 {
                        // beside the Earth, above it: clear of the bottom Earth's labels (it sits at the centre column)
                        (ey + re + px(90.0), ey + re + px(60.0), ey + re + px(30.0))
                    } else {
                        (ey - re - px(30.0), ey - re - px(60.0), ey - re - px(90.0))
                    };
                    c.text(d, &format!("{key}_name"), name, p2(ex, yn), C_TEXT, "center")?;
                    c.text(d, &format!("{key}_info"), &format!("sun over {:.1} deg latitude", dec), p2(ex, yi), C_VEL, "center")?;
                    c.text(d, &format!("{key}_day"), &format!("daylight {:.1} h at {:.0} deg N", dl, lat), p2(ex, yd), C_ACC, "center")?;
                    lats.push(dec);
                    hours.push(dl);
                    names.push(*name);
                }
                let dot = json!({"id": format!("{id}_year"), "label": "year marker", "type": "point", "on": wid,
                    "x": format!("({})+({})*cos({yr}+{PI}/2)", n(xc), n(rx)), "y": format!("({})+({})*sin({yr}+{PI}/2)", n(yc), n(ry)), "radius": 8, "color": C_BODY});
                c.add(d, dot, true)?;
                let read = format!("subsolar latitude = {{({}*sin({yr})):.1f}} deg", n(m::TILT_DEG));
                c.text(d, "lat_readout", &read, p2(xc, w.y[0] + px(22.0)), C_TEXT, "center")?;
                c.text(d, "tilt_lbl", &format!("tilt {} deg", n(m::TILT_DEG)), p2(xc + 0.07 * mm + 16.0 / w.sx, yc), C_FORCE, "left")?;
                data = json!({"mode": "seasons", "phase_names": [], "illuminated_fraction": [], "subsolar_lat_deg": lats,
                    "season_names": names, "daylight_hours": hours, "lat_deg": lat, "tilt_deg": m::TILT_DEG, "tracker": yr});
                summary = format!("seasons `{id}`: subsolar latitude {:.2} to {:.2} deg", lats[3], lats[1]);
            }
            _ => {
                ensure_tracker(d, &ang, 0.0)?;
                let sweep = 360.0 * speed;
                tween(d, &ang, 0.0, sweep.to_radians(), t0, dur)?;
                let (re, ro) = (0.07 * mm, 0.3 * mm);
                let (ex, ey) = (xc + 0.1 * rw, yc);
                let (rs, sx) = (0.09 * mm, x0 + 0.07 * rw);
                let rm = 0.035 * mm;
                c.poly(d, "sun", "Sun", arc([sx, yc], [rs, rs], 0.0, 360.0, 36), C_SUN, Some(0.9))?;
                for (k, dy) in [-0.9, 0.0, 0.9].iter().enumerate() {
                    c.seg(d, &format!("ray{}", k + 1), p2(sx + rs + 0.02 * rw, yc + dy * ro), p2(ex - ro - 2.0 * rm - 0.02 * rw, yc + dy * ro), C_SUN, 3.0, true)?;
                }
                c.poly(d, "orbit", "Moon's orbit", arc([ex, ey], [ro, ro], 0.0, 360.0, 72), C_ORBIT, None)?;
                c.poly(d, "earth", "Earth", arc([ex, ey], [re, re], 0.0, 360.0, 36), C_EARTH, Some(0.6))?;
                c.poly(d, "earth_lit", "lit half of Earth", arc([ex, ey], [re, re], 90.0, 270.0, 18), C_LIT, Some(0.5))?;
                c.text(d, "earth_lbl", "Earth", p2(ex, ey - re - px(30.0)), C_TEXT, "center")?;
                let mx = format!("({})+({})*cos({ang}+{PI})", n(ex), n(ro));
                let my = format!("({})+({})*sin({ang}+{PI})", n(ey), n(ro));
                c.poly(d, "moon", "Moon", arc_e(&mx, &my, rm, 0.0, 360.0, 24), C_MUTED, Some(0.25))?;
                c.poly(d, "moon_lit", "lit half of Moon", arc_e(&mx, &my, rm, 90.0, 270.0, 12), C_LIT, Some(0.9))?;
                let lbl = json!({"id": format!("{id}_moon_lbl"), "type": "text", "text": "Moon", "pos": [0, 0], "size": (22.0 * LABEL_SCALE).round(), "align": "center", "on": wid,
                    "at": [mx.clone(), format!("{my}+({})", n(rm + px(30.0)))], "color": C_TEXT});
                c.add(d, lbl, false)?;
                c.text(d, "sun_lbl", "sunlight", p2(sx, yc - rs - px(30.0)), C_SUN, "center")?;
                // the Moon as seen from Earth: the lit region lies between a limb and the terminator
                let ri = 0.07 * mm;
                let (ix, iy) = (x1 - 1.6 * ri, y1 - 1.7 * ri);
                let sg = format!("sign(sin({ang})+0.000000001)");
                let mut pts: Vec<[String; 2]> = vec![];
                for k in 0..=12 {
                    let a = (-90.0 + 15.0 * k as f64).to_radians();
                    pts.push([format!("({})+{sg}*({})", n(ix), n(ri * a.cos())), p2(0.0, iy + ri * a.sin())[1].clone()]);
                }
                for k in (0..=12).rev() {
                    let a = (-90.0 + 15.0 * k as f64).to_radians();
                    pts.push([format!("({})+{sg}*({})*cos({ang})", n(ix), n(ri * a.cos())), n(iy + ri * a.sin())]);
                }
                c.poly(d, "view_disc", "Moon seen from Earth", arc([ix, iy], [ri, ri], 0.0, 360.0, 36), C_MUTED, Some(0.2))?;
                c.poly(d, "view_lit", "lit part seen from Earth", pts, C_LIT, Some(0.9))?;
                c.text(d, "view_lbl", "as seen from Earth", p2(ix, iy - ri - px(30.0)), C_MUTED, "center")?;
                let read = format!("illuminated = {{(100*(1-cos({ang}))/2):.0f}} %");
                c.text(d, "lit_readout", &read, p2(xc, y0 + px(46.0)), C_TEXT, "center")?;
                // phase names: one label per stretch of elongation, shown while the Moon is in it
                let bounds = [0.0, 22.5, 67.5, 112.5, 157.5, 202.5, 247.5, 292.5, 337.5, 360.0];
                let pieces: Vec<(f64, f64)> = bounds.windows(2).map(|b| (b[0], b[1])).filter(|p| p.0 < sweep - 1e-9).collect();
                let last = pieces.len() - 1;
                for (k, (lo, hi)) in pieces.iter().enumerate() {
                    let name = m::phase_name((lo + hi) / 2.0);
                    let oid = format!("{id}_phase_{}", k + 1);
                    fresh_check(d, &oid)?;
                    put(d, text_obj(&oid, &wid, name, p2(xc, y0 + px(10.0)), 26.0, C_BODY, "center"));
                    let ts = t0 + dur * lo / sweep;
                    let te = t0 + dur * hi.min(sweep) / sweep;
                    if k == 0 {
                        reveal(d, &oid, start, 0.8, false);
                    } else {
                        reveal(d, &oid, ts, 0.15, true);
                    }
                    if k != last {
                        fade_out(d, &oid, (te - 0.15).max(ts), 0.15);
                    }
                    c.created.push(oid);
                }
                if a.eclipse.unwrap_or(false) {
                    c.text(d, "eclipse_note", "Eclipse: Sun, Earth and Moon in line (new moon, solar; full moon, lunar). The Moon's orbit is tilted 5 deg, so most months miss.", p2(xc, y1 + px(4.0)), C_FORCE, "center")?;
                }
                let stations: Vec<f64> = (0..8).map(|k| 45.0 * k as f64).filter(|e| *e <= sweep + 1e-9).collect();
                data = json!({"mode": "phases", "elongation_deg": stations, "phase_names": stations.iter().map(|e| m::phase_name(*e)).collect::<Vec<_>>(),
                    "illuminated_fraction": stations.iter().map(|e| m::lit_fraction(*e)).collect::<Vec<_>>(), "subsolar_lat_deg": [],
                    "eclipse": a.eclipse.unwrap_or(false), "tracker": ang});
                summary = format!("phases `{id}`: {} stations over {:.0} deg of orbit", stations.len(), sweep);
            }
        }
        data["duration"] = json!(dur);
        data["start"] = json!(start);
        data["motion_starts"] = json!(r3(t0));
        data["motion_end"] = json!(r3(t_end));
        data["end"] = json!(r3(t_end));
        if look {
            auto_look(d, &c.created, &["sun", "earth", "moon"]);
        }
        created = c.created.clone();
        if a.fade_out.unwrap_or(false) {
            let f = fade_created(d, &created, &wid, t_end);
            data["fade_out_at"] = json!(f);
            data["chain_start"] = json!(r3(f + 0.15));
        }
        Ok(())
    })?;
    Ok(Outcome::new(summary).created(created).data(data))
}
