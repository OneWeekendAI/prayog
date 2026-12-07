//! Tier 4 recipes: topic building blocks. Each is a scripted chain of tier 1-3 tools (shapes, texts, graphs,
//! geometry, animations and timeline beats) and returns `{group, beats, objects}`. This file holds the shared
//! builder; the recipes themselves live in `recipes_a` and `recipes_b`.
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::{call_nested, ToolDef};
use crate::scene::{find_object, kind_of, obj_id};
use crate::session::Session;
use crate::types::check_id;
use prayog_core::expr::Expr;
use serde_json::{json, Value};

pub fn defs() -> Vec<ToolDef> {
    let mut v = super::recipes_a::defs();
    v.extend(super::recipes_b::defs());
    v
}

/// Declares a recipe's arguments: the shared fields first, then the recipe's own.
macro_rules! recipe_args {
    ($(#[$m:meta])* $name:ident { $($body:tt)* }) => {
        $(#[$m])*
        #[derive(Debug, Clone, serde::Deserialize, schemars::JsonSchema)]
        #[serde(deny_unknown_fields)]
        pub struct $name {
            /// Id of the returned group and prefix of every part (letters, digits, _; at most 10 characters). Default: a short name for the recipe.
            pub id: Option<String>,
            /// Centre `[x, y]` of the region the recipe fills, in canvas units (default: the free area between title and caption).
            pub at: Option<[f64; 2]>,
            /// Size `[width, height]` of that region (default: 94% of the canvas width and 69% of its height).
            pub size: Option<[f64; 2]>,
            /// Title text at the top of the scene; "" for none (default: a fitting title).
            pub title: Option<String>,
            /// Pace: 1 is the default, 2 twice as fast, 0.5 half speed (0.25 to 4).
            pub speed: Option<f64>,
            /// Main colour: a palette role (a, b, c, accent ...) or a hex value.
            pub color: Option<String>,
            /// Second colour.
            pub accent: Option<String>,
            /// Start time in seconds of the recipe's first beat (default: right after everything built so far). A storyboard uses it to overlap the next beat with the previous one's fade-out.
            pub start: Option<f64>,
            /// `"flat"` (or `{"preset": "flat"}`) turns the 2.5D look off: no panels, shadows or gradients. Default: the restrained 2.5D look.
            pub style: Option<serde_json::Value>,
            $($body)*
        }
        impl $name {
            pub fn base(&self) -> $crate::tools::recipes::Base {
                $crate::tools::recipes::Base { id: self.id.clone(), at: self.at, size: self.size, title: self.title.clone(), speed: self.speed, color: self.color.clone(), accent: self.accent.clone(), start: self.start }
            }
        }
    };
}
pub(crate) use recipe_args;

/// Longest time, in seconds, that axes may show before the main content starts drawing.
pub const BARE_AXES: f64 = 0.4;

#[derive(Debug, Clone, Default)]
pub struct Base {
    pub id: Option<String>,
    pub at: Option<[f64; 2]>,
    pub size: Option<[f64; 2]>,
    pub title: Option<String>,
    pub speed: Option<f64>,
    pub color: Option<String>,
    pub accent: Option<String>,
    pub start: Option<f64>,
}

/// The rectangle a recipe fills (canvas units).
#[derive(Debug, Clone, Copy)]
pub struct Reg {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}
impl Reg {
    pub fn cx(&self) -> f64 {
        self.x + self.w / 2.0
    }
    pub fn cy(&self) -> f64 {
        self.y + self.h / 2.0
    }
    pub fn r(&self) -> f64 {
        self.x + self.w
    }
    pub fn b(&self) -> f64 {
        self.y + self.h
    }
}

pub struct Rb<'a> {
    pub s: &'a mut Session,
    caller: &'static str,
    /// Id prefix (and group id).
    pub p: String,
    pub speed: f64,
    pub reg: Reg,
    pub col: String,
    pub acc: String,
    objs: Vec<String>,
    beats: Vec<String>,
    title: Option<String>,
    /// Start of the first beat, until it has been used.
    first_start: Option<f64>,
    /// Start of the most recent beat, in seconds.
    pub t0: f64,
    /// End of the most recent beat's caption (seconds).
    pub t_end: f64,
}

pub fn r3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

/// Number to text: no trailing noise.
pub fn num(v: f64) -> String {
    let v = (v * 1e6).round() / 1e6;
    if v == 0.0 { "0".into() } else if v.fract() == 0.0 && v.abs() < 1e15 { format!("{}", v as i64) } else { format!("{v}") }
}

/// Value of `f(x)` for the CAS text `f`.
pub fn eval_at(f: &str, x: f64) -> Option<f64> {
    Expr::parse(f).ok()?.eval(&[("x", x)]).ok().filter(|v| v.is_finite())
}

/// A readable step size and outward-rounded bounds `[lo, hi, step]` for an axis covering lo..hi.
pub fn nice_axis(lo: f64, hi: f64) -> [f64; 3] {
    nice_axis_n(lo, hi, 6.0)
}

/// As `nice_axis`, aiming for about `n` ticks (fewer on a short axis, so tick labels do not crowd each other).
pub fn nice_axis_n(lo: f64, hi: f64, n: f64) -> [f64; 3] {
    let span = (hi - lo).max(1e-9);
    let raw = span / n.max(2.0);
    let mag = 10f64.powf(raw.log10().floor());
    let step = [1.0, 2.0, 2.5, 5.0, 10.0].iter().map(|m| m * mag).find(|s| *s >= raw).unwrap_or(10.0 * mag);
    [(lo / step).floor() * step, (hi / step).ceil() * step, step]
}

/// Range of f over [x0, x1] (finite values only, extreme outliers dropped), padded and rounded for an axis.
pub fn y_axis_for(fs: &[&str], x0: f64, x1: f64, include_zero: bool, trim: bool) -> Result<[f64; 3]> {
    let mut ys: Vec<f64> = vec![];
    for f in fs {
        for i in 0..=240 {
            if let Some(y) = eval_at(f, x0 + (x1 - x0) * i as f64 / 240.0) {
                ys.push(y);
            }
        }
    }
    if ys.len() < 10 {
        return Err(ToolError(format!("the function is not defined on [{}, {}] (fewer than 10 sample points are finite)", num(x0), num(x1))));
    }
    ys.sort_by(|a, b| a.total_cmp(b));
    let cut = if trim { ys.len() / 50 } else { 0 };
    let (k0, k1) = (cut, ys.len() - 1 - cut);
    let (mut lo, mut hi) = (ys[k0], ys[k1]);
    if include_zero {
        lo = lo.min(0.0);
        hi = hi.max(0.0);
    }
    let (lo, hi) = if hi - lo < 1e-9 { (lo - 1.0, hi + 1.0) } else { (lo, hi) };
    let pad = (hi - lo) * 0.12;
    let pad_lo = if include_zero && lo == 0.0 { 0.0 } else { pad };
    Ok(nice_axis(lo - pad_lo, hi + pad))
}

impl<'a> Rb<'a> {
    pub fn new(s: &'a mut Session, caller: &'static str, b: &Base, default_id: &str, col: &str, acc: &str) -> Result<Rb<'a>> {
        let p = b.id.clone().unwrap_or_else(|| default_id.to_string());
        check_id(&p)?;
        if p.len() > 10 {
            return Err(ToolError(format!("id `{p}` is too long: use at most 10 characters (it prefixes every part)")));
        }
        if p.contains('.') {
            return Err(ToolError(format!("id `{p}` must not contain a dot")));
        }
        if find_object(s.scene(), &p).is_some() || s.scene()["objects"].as_array().is_some_and(|o| o.iter().any(|x| obj_id(x).starts_with(&format!("{p}_")))) {
            return Err(ToolError(format!("id `{p}` is already used in this scene: pass another `id` so the recipe's parts get a fresh prefix")));
        }
        let speed = b.speed.unwrap_or(1.0);
        if !(0.25..=4.0).contains(&speed) {
            return Err(ToolError(format!("speed {speed} must be between 0.25 and 4")));
        }
        let (vw, vh) = (s.scene().pointer("/viewport/w").and_then(Value::as_f64).unwrap_or(1280.0), s.scene().pointer("/viewport/h").and_then(Value::as_f64).unwrap_or(720.0));
        let c = b.at.unwrap_or([vw / 2.0, vh * 0.52]);
        let sz = b.size.unwrap_or([vw * 0.94, vh * 0.69]);
        if !(sz[0].is_finite() && sz[1].is_finite() && sz[0] >= 300.0 && sz[1] >= 200.0) {
            return Err(ToolError(format!("size {sz:?} is too small: the region must be at least 300 x 200")));
        }
        let reg = Reg { x: c[0] - sz[0] / 2.0, y: c[1] - sz[1] / 2.0, w: sz[0], h: sz[1] };
        if reg.x < -1.0 || reg.y < -1.0 || reg.r() > vw + 1.0 || reg.b() > vh + 1.0 {
            return Err(ToolError(format!("the region (centre {c:?}, size {sz:?}) does not fit the {vw} x {vh} canvas")));
        }
        Ok(Rb { s, caller, p, speed, reg, col: b.color.clone().unwrap_or_else(|| col.into()), acc: b.accent.clone().unwrap_or_else(|| acc.into()), objs: vec![], beats: vec![], title: None, first_start: b.start.filter(|t| t.is_finite() && *t >= 0.0), t0: 0.0, t_end: 0.0 })
    }

    pub fn id(&self, name: &str) -> String {
        format!("{}_{name}", self.p)
    }

    /// The scene's audience sizes.
    pub fn sizes(&self) -> prayog_core::audience::Sizes {
        super::text::audience_sizes(self.s.scene())
    }

    /// A text size of at least `base` that is also readable for the scene's audience.
    pub fn fs(&self, base: f64) -> f64 {
        base.max(self.sizes().min_text as f64)
    }

    /// The recipe region with its bottom lifted clear of the tallest of the beat `captions` (a long caption at a large
    /// audience size wraps and grows upwards), so a caption never lies on the picture.
    pub fn clear_reg(&self, captions: &[&str]) -> Reg {
        let size = self.sizes().caption as f64;
        let (vw, vh) = (self.s.scene().pointer("/viewport/w").and_then(Value::as_f64).unwrap_or(1280.0), self.s.scene().pointer("/viewport/h").and_then(Value::as_f64).unwrap_or(720.0));
        let mw = vw * 0.9;
        let lines = captions.iter().map(|c| prayog_core::text::line_count(c, size as f32, Some(mw as f32)).max(1)).max().unwrap_or(1) as f64;
        let top = vh - 40.0 - (lines - 1.0) * size * prayog_core::text::LINE_HEIGHT as f64 - 0.8 * size;
        let mut r = self.reg;
        let bottom = r.b().min(top - 14.0);
        r.h = (bottom - r.y).max(200.0);
        r
    }

    /// Scale a duration by the pace.
    pub fn d(&self, secs: f64) -> f64 {
        r3(secs / self.speed)
    }

    /// Run a lower-tier tool; remember what it created.
    pub fn call(&mut self, tool: &str, args: Value) -> Result<Outcome> {
        let o = call_nested(self.s, self.caller, tool, args)?;
        for c in &o.created {
            if !self.objs.contains(c) {
                self.objs.push(c.clone());
            }
        }
        Ok(o)
    }

    /// Run a lower-tier tool whose `id` is `<prefix>_<name>`. Returns the id.
    pub fn make(&mut self, tool: &str, name: &str, mut args: Value) -> Result<String> {
        let id = self.id(name);
        args["id"] = json!(id);
        self.call(tool, args)?;
        Ok(id)
    }

    pub fn text(&mut self, name: &str, text: &str, at: [f64; 2], size: f64, color: &str, align: &str) -> Result<String> {
        // labels wrap inside the canvas safe area (90% of the width) instead of running off the edge
        let mw = super::text::safe_width(self.s.doc());
        self.make("text_add", name, json!({"text": text, "at": [r3(at[0]), r3(at[1])], "size": size, "align": align, "max_width": mw, "style": {"color": color}}))
    }

    /// The scene title (hidden until `title_step`).
    pub fn title(&mut self, title: &Option<String>, default: &str) -> Result<()> {
        let t = title.clone().unwrap_or_else(|| default.to_string());
        if !t.trim().is_empty() {
            let id = self.make("text_title", "title", json!({"text": t}))?;
            self.title = Some(id);
        }
        Ok(())
    }

    /// A step list entry (tier-1 tool run inside a beat). `at` and any `duration` are scaled by the pace.
    pub fn st(&self, tool: &str, mut args: Value, at: f64) -> Value {
        if let Some(d) = args.get("duration").and_then(Value::as_f64) {
            args["duration"] = json!(self.d(d));
        }
        json!({"tool": tool, "args": args, "at": self.d(at)})
    }

    /// Steps that fade the title in (empty without a title).
    pub fn title_steps(&self) -> Vec<Value> {
        self.title.iter().map(|t| self.st("anim_fade_in", json!({"target": t, "duration": 0.8}), 0.0)).collect()
    }

    /// One beat: caption + steps. Returns its start time; `t0`/`t_end` are updated.
    pub fn beat(&mut self, caption: &str, steps: Vec<Value>, min_secs: f64) -> Result<f64> {
        let steps = self.tighten_bare_axes(steps);
        let mut args = json!({"caption": caption, "steps": steps});
        if let Some(t) = self.first_start.take() {
            args["start"] = json!(r3(t));
        }
        args["min_duration"] = json!(self.d(min_secs));
        let o = self.call("timeline_beat", args)?;
        self.t0 = o.data["start"].as_f64().unwrap_or(0.0);
        self.t_end = o.data["beat_end"].as_f64().unwrap_or(self.t0);
        // a beat held longer than its content needs would leave dead time before its caption fades: close it
        // (the caption keeps its reading time; only the idle stretch shrinks)
        let t0 = self.t0;
        let mut saved = 0.0;
        for g in crate::tools::lint::dead_gaps_in(self.s.scene(), false).into_iter().rev().filter(|g| g.from >= t0 - 1e-6) {
            let Some(next) = g.next else { continue };
            let cut = (next - g.from) - crate::tools::lint::DEAD_KEEP;
            if cut > 1e-6 {
                self.call("timeline_insert_time", json!({"at": r3(next), "amount": -r3(cut)}))?;
                saved += r3(cut);
            }
        }
        self.t_end -= saved;
        if let Some(id) = o.data["action"].as_str() {
            self.beats.push(id.to_string());
        }
        Ok(self.t0)
    }

    /// A frame with axes but nothing drawn on them looks empty: pull the main content of a beat (the first step on
    /// anything that is not an axes frame, the title or a caption) to at most `BARE_AXES` seconds after the first
    /// axes step, moving every later step by the same amount.
    fn tighten_bare_axes(&self, mut steps: Vec<Value>) -> Vec<Value> {
        let scene = self.s.scene();
        let at = |st: &Value| st["at"].as_f64().unwrap_or(0.0);
        let target = |st: &Value| st["args"]["target"].as_str().map(String::from);
        let is_axes = |id: &str| find_object(scene, id).is_some_and(|o| kind_of(o) == "axes");
        let chrome = |id: &str| is_axes(id) || Some(id) == self.title.as_deref() || find_object(scene, id).is_some_and(|o| o.get("role").and_then(Value::as_str) == Some("caption"));
        let axes_first = steps.iter().filter(|st| target(st).is_some_and(|t| is_axes(&t))).map(at).reduce(f64::min);
        let main_first = steps.iter().filter(|st| st["tool"].as_str().is_some_and(|t| t.starts_with("anim_")) && target(st).is_some_and(|t| !chrome(&t))).map(at).reduce(f64::min);
        if let (Some(a), Some(m)) = (axes_first, main_first) {
            let delta = m - a - BARE_AXES;
            if delta > 1e-9 {
                for st in steps.iter_mut().filter(|st| at(st) >= m - 1e-9) {
                    st["at"] = json!(r3(at(st) - delta));
                }
            }
        }
        steps
    }

    /// Absolute time `off` seconds (unscaled) into the current beat.
    pub fn abs(&self, off: f64) -> f64 {
        r3(self.t0 + self.d(off))
    }

    /// Tween a variable inside a beat (adds the variable first).
    pub fn var(&mut self, name: &str, value: f64) -> Result<String> {
        let id = format!("{}_{name}", self.p);
        self.call("var_add", json!({"name": id, "value": value}))?;
        Ok(id)
    }

    /// Wrap everything made so far (except axes frames and captions, which cannot or should not be grouped) in the recipe group.
    pub fn finish(mut self, summary: &str, mut data: Value) -> Result<Outcome> {
        let scene = self.s.scene().clone();
        let owned: Vec<String> = scene["objects"].as_array().into_iter().flatten().filter(|o| kind_of(o) == "group").flat_map(|g| g["children"].as_array().cloned().unwrap_or_default()).filter_map(|c| c.as_str().map(String::from)).collect();
        let kids: Vec<String> = self
            .objs
            .iter()
            .filter(|i| find_object(&scene, i).is_some_and(|o| kind_of(o) != "axes" && o.get("role").and_then(Value::as_str) != Some("caption")))
            .filter(|i| !owned.contains(i))
            .cloned()
            .collect();
        let gid = self.p.clone();
        let mut objects: Vec<String> = self.objs.iter().filter(|i| find_object(&scene, i).is_some()).cloned().collect();
        if kids.is_empty() {
            return Err(ToolError("the recipe made nothing".into()));
        }
        let o = self.call("group_create", json!({"ids": kids, "id": gid, "label": summary}))?;
        objects.extend(o.created);
        let duration = self.s.scene()["duration"].as_f64().unwrap_or(0.0);
        data["group"] = json!(gid);
        data["beats"] = json!(self.beats);
        data["objects"] = json!(objects);
        data["end"] = json!(r3(self.t_end));
        data["duration"] = json!(duration);
        Ok(Outcome::new(format!("{summary}: group `{gid}`, {} beat(s), about {:.0}s", self.beats.len(), self.t_end)).created(objects).data(data))
    }
}

/// Fit the axes' pixel rectangle to `area` with equal scale on both axes. Returns `[x, y, w, h]`.
pub fn equal_rect(area: Reg, xr: [f64; 2], yr: [f64; 2]) -> [f64; 4] {
    let (sx, sy) = (xr[1] - xr[0], yr[1] - yr[0]);
    let ppu = (area.w / sx).min(area.h / sy);
    let (w, h) = (sx * ppu, sy * ppu);
    [r3(area.cx() - w / 2.0), r3(area.cy() - h / 2.0), r3(w), r3(h)]
}

/// Canvas position of axes coordinate (x, y) for an axes laid out in `rect`.
pub fn to_canvas(rect: [f64; 4], xr: [f64; 2], yr: [f64; 2], x: f64, y: f64) -> [f64; 2] {
    [rect[0] + (x - xr[0]) / (xr[1] - xr[0]) * rect[2], rect[1] + (yr[1] - y) / (yr[1] - yr[0]) * rect[3]]
}
