//! Geometry from the core's display list: where things really are at a given time.
use prayog_core::{frame_compiled, Compiled, Item};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

impl Rect {
    pub fn area(&self) -> f64 {
        (self.x1 - self.x0).max(0.0) * (self.y1 - self.y0).max(0.0)
    }
    pub fn intersection_area(&self, o: &Rect) -> f64 {
        let w = self.x1.min(o.x1) - self.x0.max(o.x0);
        let h = self.y1.min(o.y1) - self.y0.max(o.y0);
        if w > 0.0 && h > 0.0 { w * h } else { 0.0 }
    }
    pub fn union(&self, o: &Rect) -> Rect {
        Rect { x0: self.x0.min(o.x0), y0: self.y0.min(o.y0), x1: self.x1.max(o.x1), y1: self.y1.max(o.y1) }
    }
    pub fn center(&self) -> [f64; 2] {
        [(self.x0 + self.x1) / 2.0, (self.y0 + self.y1) / 2.0]
    }
}

/// One drawn primitive with the object that produced it.
#[derive(Debug, Clone)]
pub struct Placed {
    pub id: String,
    pub rect: Rect,
    pub opacity: f32,
    pub is_text: bool,
}

/// Estimated box of a text item (the display list gives the baseline position and font size only).
pub fn text_rect(pos: [f32; 2], text: &str, size: f32, align: &str) -> Rect {
    let w = prayog_core::text::text_width(text, size) as f64;
    let (x, y, s) = (pos[0] as f64, pos[1] as f64, size as f64);
    let (x0, x1) = match align {
        "center" => (x - w / 2.0, x + w / 2.0),
        "right" | "end" => (x - w, x),
        _ => (x, x + w),
    };
    Rect { x0, y0: y - s * 0.8, x1, y1: y + s * 0.2 }
}

/// Everything drawn at time `t`, with boxes in scene units.
#[allow(unreachable_patterns)]
pub fn placed_at(cp: &Compiled, t: f64) -> Vec<Placed> {
    let mut out: Vec<Placed> = Vec::new();
    // a math object is many glyph shapes; its box is the union of their real outlines (one entry per object)
    let mut math: Vec<Placed> = Vec::new();
    for it in frame_compiled(cp, t) {
        match it {
            Item::Path { id, points, width, opacity, .. } => {
                if points.is_empty() {
                    continue;
                }
                let h = width as f64 / 2.0;
                let mut r = Rect { x0: f64::MAX, y0: f64::MAX, x1: f64::MIN, y1: f64::MIN };
                for p in &points {
                    r = r.union(&Rect { x0: p[0] as f64 - h, y0: p[1] as f64 - h, x1: p[0] as f64 + h, y1: p[1] as f64 + h });
                }
                out.push(Placed { id, rect: r, opacity, is_text: false });
            }
            Item::Circle { id, c, r, opacity, .. } => {
                let (x, y, r) = (c[0] as f64, c[1] as f64, r as f64);
                out.push(Placed { id, rect: Rect { x0: x - r, y0: y - r, x1: x + r, y1: y + r }, opacity, is_text: false });
            }
            Item::Text { id, pos, text, size, align, opacity, .. } => {
                out.push(Placed { id, rect: text_rect(pos, &text, size, &align), opacity, is_text: true });
            }
            Item::Shape { id, d, opacity, stroke, .. } => {
                let Some(b) = prayog_core::display::path_bbox(&d) else { continue };
                let h = stroke.as_ref().map_or(0.0, |s| s.width as f64 / 2.0);
                let r = Rect { x0: b[0] as f64 - h, y0: b[1] as f64 - h, x1: b[2] as f64 + h, y1: b[3] as f64 + h };
                // an icon is a picture, not text, though it is built from the same shape items as a formula
                let is_icon = cp.scene.object(&id).is_some_and(|o| matches!(o.kind, prayog_core::ir::Kind::Icon { .. }));
                match math.iter_mut().find(|p| p.id == id) {
                    Some(p) => {
                        p.rect = p.rect.union(&r);
                        p.opacity = p.opacity.max(opacity);
                    }
                    None => math.push(Placed { id, rect: r, opacity, is_text: !is_icon }),
                }
            }
            _ => {}
        }
    }
    out.extend(math);
    out
}

/// Times worth looking at: an even grid plus every action start and end.
pub fn sample_times(scene: &prayog_core::Scene) -> Vec<f64> {
    let d = scene.duration.max(0.0);
    let mut v: Vec<f64> = (0..=40).map(|i| d * i as f64 / 40.0).collect();
    for a in &scene.timeline {
        v.push(a.start.min(d));
        v.push((a.start + a.duration).min(d));
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    v.dedup_by(|a, b| (*a - *b).abs() < 0.02);
    if v.len() > 120 {
        let step = v.len() as f64 / 120.0;
        v = (0..120).map(|i| v[(i as f64 * step) as usize]).collect();
    }
    v
}

/// What the scene draws with EVERYTHING revealed (hidden objects included), at t = 0.
/// Layout tools need this: objects are hidden until animated, but must still be measurable.
pub fn full_display(scene: &serde_json::Value) -> crate::outcome::Result<Vec<Item>> {
    use prayog_core::ir::{Action, ActionKind, Ease};
    let typed = crate::session::check_scene(scene).map_err(|e| crate::outcome::ToolError(format!("scene is invalid:\n- {}", e.join("\n- "))))?;
    // a morphing equation is measured as written AND as it ends up after each morph step (boxes are unioned per object)
    let mut items = Vec::new();
    for mut v in prayog_core::morph_variants(&typed) {
        v.timeline.retain(|a| matches!(a.kind, ActionKind::Tween { .. }));
        let ids: Vec<String> = v.objects.iter().map(|o| o.id.clone()).collect();
        for id in ids {
            v.timeline.push(Action { kind: ActionKind::FadeIn { target: id }, start: 0.0, duration: 0.0, ease: Ease::Linear });
        }
        items.extend(frame_compiled(&Compiled::new(v), 0.0));
    }
    Ok(items)
}

/// Drawn box of every object (a group's box is the union of its descendants'), keyed by id.
pub fn object_boxes(scene: &serde_json::Value) -> crate::outcome::Result<std::collections::BTreeMap<String, Rect>> {
    use crate::scene::{arr, kind_of, obj_id};
    let items = full_display(scene)?;
    let mut map: std::collections::BTreeMap<String, Rect> = Default::default();
    // reuse placed_at's box maths by wrapping the items in a throwaway call
    for it in &items {
        let (id, r) = match it {
            Item::Path { id, points, width, .. } => {
                if points.is_empty() {
                    continue;
                }
                let h = *width as f64 / 2.0;
                let mut r = Rect { x0: f64::MAX, y0: f64::MAX, x1: f64::MIN, y1: f64::MIN };
                for p in points {
                    r = r.union(&Rect { x0: p[0] as f64 - h, y0: p[1] as f64 - h, x1: p[0] as f64 + h, y1: p[1] as f64 + h });
                }
                (id, r)
            }
            Item::Circle { id, c, r, .. } => {
                let (x, y, r) = (c[0] as f64, c[1] as f64, *r as f64);
                (id, Rect { x0: x - r, y0: y - r, x1: x + r, y1: y + r })
            }
            Item::Text { id, pos, text, size, align, .. } => (id, text_rect(*pos, text, *size, align)),
            Item::Shape { id, d, stroke, .. } => {
                let Some(b) = prayog_core::display::path_bbox(d) else { continue };
                let h = stroke.as_ref().map_or(0.0, |s| s.width as f64 / 2.0);
                (id, Rect { x0: b[0] as f64 - h, y0: b[1] as f64 - h, x1: b[2] as f64 + h, y1: b[3] as f64 + h })
            }
        };
        if id.is_empty() {
            continue;
        }
        map.entry(id.clone()).and_modify(|e| *e = e.union(&r)).or_insert(r);
    }
    // groups: union of children (children may themselves be groups; a few passes settle any depth)
    for _ in 0..8 {
        for o in arr(scene, "objects") {
            if kind_of(o) != "group" {
                continue;
            }
            let mut acc: Option<Rect> = None;
            for c in o.get("children").and_then(|c| c.as_array()).into_iter().flatten().filter_map(|c| c.as_str()) {
                if let Some(r) = map.get(c) {
                    acc = Some(acc.map_or(*r, |a| a.union(r)));
                }
            }
            if let Some(a) = acc {
                map.insert(obj_id(o).to_string(), a);
            }
        }
    }
    Ok(map)
}
