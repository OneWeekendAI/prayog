//! The math font: STIX Two Math (OFL), parsed once. Everything in em units, y up.
//! The embedded font is a subset (assets/subset.sh); the full font is not vendored.

use crate::PathCmd;
use std::sync::OnceLock;
use ttf_parser::{math, Face, GlyphId, OutlineBuilder};

static FONT_BYTES: &[u8] = include_bytes!("../assets/STIXTwoMath-subset.otf");

/// MATH-table constants in em.
#[derive(Debug, Clone, Default)]
pub struct Consts {
    pub script_scale: f32,
    pub script_script_scale: f32,
    pub display_op_min_height: f32,
    pub axis_height: f32,
    pub accent_base_height: f32,
    pub sub_shift_down: f32,
    pub sub_top_max: f32,
    pub sub_baseline_drop_min: f32,
    pub sup_shift_up: f32,
    pub sup_shift_up_cramped: f32,
    pub sup_bottom_min: f32,
    pub sup_baseline_drop_max: f32,
    pub sub_sup_gap_min: f32,
    pub sup_bottom_max_with_sub: f32,
    pub space_after_script: f32,
    pub upper_limit_gap_min: f32,
    pub upper_limit_rise_min: f32,
    pub lower_limit_gap_min: f32,
    pub lower_limit_drop_min: f32,
    pub stack_top_shift_up: f32,
    pub stack_top_display_shift_up: f32,
    pub stack_bottom_shift_down: f32,
    pub stack_bottom_display_shift_down: f32,
    pub stack_gap_min: f32,
    pub stack_display_gap_min: f32,
    pub frac_num_shift_up: f32,
    pub frac_num_display_shift_up: f32,
    pub frac_den_shift_down: f32,
    pub frac_den_display_shift_down: f32,
    pub frac_num_gap_min: f32,
    pub frac_num_display_gap_min: f32,
    pub frac_rule: f32,
    pub frac_den_gap_min: f32,
    pub frac_den_display_gap_min: f32,
    pub overbar_gap: f32,
    pub overbar_rule: f32,
    pub overbar_extra: f32,
    pub underbar_gap: f32,
    pub underbar_rule: f32,
    pub underbar_extra: f32,
    pub radical_gap: f32,
    pub radical_display_gap: f32,
    pub radical_rule: f32,
    pub radical_extra: f32,
    pub radical_kern_before: f32,
    pub radical_kern_after: f32,
    pub radical_degree_raise: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct Variant {
    pub gid: GlyphId,
    /// Size along the stretch direction, em.
    pub size: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct Part {
    pub gid: GlyphId,
    pub start_conn: f32,
    pub end_conn: f32,
    pub full: f32,
    pub extender: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Construction {
    pub variants: Vec<Variant>,
    pub parts: Vec<Part>,
}

pub struct MathFont {
    face: Face<'static>,
    math: math::Table<'static>,
    upem: f32,
    pub c: Consts,
    min_overlap: f32,
}

pub fn font() -> &'static MathFont {
    static F: OnceLock<MathFont> = OnceLock::new();
    F.get_or_init(MathFont::load)
}

struct Builder {
    cmds: Vec<PathCmd>,
    s: f32,
    ox: f32,
    oy: f32,
}

impl Builder {
    fn p(&self, x: f32, y: f32) -> [f32; 2] {
        [self.ox + x * self.s, self.oy - y * self.s]
    }
}

impl OutlineBuilder for Builder {
    fn move_to(&mut self, x: f32, y: f32) {
        let p = self.p(x, y);
        self.cmds.push(PathCmd::Move(p));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        let p = self.p(x, y);
        self.cmds.push(PathCmd::Line(p));
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (a, b) = (self.p(x1, y1), self.p(x, y));
        self.cmds.push(PathCmd::Quad(a, b));
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (a, b, c) = (self.p(x1, y1), self.p(x2, y2), self.p(x, y));
        self.cmds.push(PathCmd::Cubic(a, b, c));
    }
    fn close(&mut self) {
        self.cmds.push(PathCmd::Close);
    }
}

impl MathFont {
    fn load() -> MathFont {
        let face = Face::parse(FONT_BYTES, 0).expect("bundled math font parses");
        let math = face.tables().math.expect("font has a MATH table");
        let upem = face.units_per_em() as f32;
        let k = math.constants.expect("MATH constants");
        let v = |m: math::MathValue| m.value as f32 / upem;
        let c = Consts {
            script_scale: k.script_percent_scale_down() as f32 / 100.0,
            script_script_scale: k.script_script_percent_scale_down() as f32 / 100.0,
            display_op_min_height: k.display_operator_min_height() as f32 / upem,
            axis_height: v(k.axis_height()),
            accent_base_height: v(k.accent_base_height()),
            sub_shift_down: v(k.subscript_shift_down()),
            sub_top_max: v(k.subscript_top_max()),
            sub_baseline_drop_min: v(k.subscript_baseline_drop_min()),
            sup_shift_up: v(k.superscript_shift_up()),
            sup_shift_up_cramped: v(k.superscript_shift_up_cramped()),
            sup_bottom_min: v(k.superscript_bottom_min()),
            sup_baseline_drop_max: v(k.superscript_baseline_drop_max()),
            sub_sup_gap_min: v(k.sub_superscript_gap_min()),
            sup_bottom_max_with_sub: v(k.superscript_bottom_max_with_subscript()),
            space_after_script: v(k.space_after_script()),
            upper_limit_gap_min: v(k.upper_limit_gap_min()),
            upper_limit_rise_min: v(k.upper_limit_baseline_rise_min()),
            lower_limit_gap_min: v(k.lower_limit_gap_min()),
            lower_limit_drop_min: v(k.lower_limit_baseline_drop_min()),
            stack_top_shift_up: v(k.stack_top_shift_up()),
            stack_top_display_shift_up: v(k.stack_top_display_style_shift_up()),
            stack_bottom_shift_down: v(k.stack_bottom_shift_down()),
            stack_bottom_display_shift_down: v(k.stack_bottom_display_style_shift_down()),
            stack_gap_min: v(k.stack_gap_min()),
            stack_display_gap_min: v(k.stack_display_style_gap_min()),
            frac_num_shift_up: v(k.fraction_numerator_shift_up()),
            frac_num_display_shift_up: v(k.fraction_numerator_display_style_shift_up()),
            frac_den_shift_down: v(k.fraction_denominator_shift_down()),
            frac_den_display_shift_down: v(k.fraction_denominator_display_style_shift_down()),
            frac_num_gap_min: v(k.fraction_numerator_gap_min()),
            frac_num_display_gap_min: v(k.fraction_num_display_style_gap_min()),
            frac_rule: v(k.fraction_rule_thickness()),
            frac_den_gap_min: v(k.fraction_denominator_gap_min()),
            frac_den_display_gap_min: v(k.fraction_denom_display_style_gap_min()),
            overbar_gap: v(k.overbar_vertical_gap()),
            overbar_rule: v(k.overbar_rule_thickness()),
            overbar_extra: v(k.overbar_extra_ascender()),
            underbar_gap: v(k.underbar_vertical_gap()),
            underbar_rule: v(k.underbar_rule_thickness()),
            underbar_extra: v(k.underbar_extra_descender()),
            radical_gap: v(k.radical_vertical_gap()),
            radical_display_gap: v(k.radical_display_style_vertical_gap()),
            radical_rule: v(k.radical_rule_thickness()),
            radical_extra: v(k.radical_extra_ascender()),
            radical_kern_before: v(k.radical_kern_before_degree()),
            radical_kern_after: v(k.radical_kern_after_degree()),
            radical_degree_raise: k.radical_degree_bottom_raise_percent() as f32 / 100.0,
        };
        let min_overlap = math.variants.map(|v| v.min_connector_overlap as f32 / upem).unwrap_or(0.0);
        MathFont { face, math, upem, c, min_overlap }
    }

    pub fn min_overlap(&self) -> f32 {
        self.min_overlap
    }

    pub fn glyph(&self, ch: char) -> Option<GlyphId> {
        self.face.glyph_index(ch)
    }

    pub fn has_glyph(&self, ch: char) -> bool {
        self.glyph(ch).is_some()
    }

    pub fn advance(&self, g: GlyphId) -> f32 {
        self.face.glyph_hor_advance(g).unwrap_or(0) as f32 / self.upem
    }

    /// `[xmin, ymin, xmax, ymax]`, y up. Empty glyphs give zeros.
    pub fn bbox(&self, g: GlyphId) -> [f32; 4] {
        match self.face.glyph_bounding_box(g) {
            Some(r) => [r.x_min as f32 / self.upem, r.y_min as f32 / self.upem, r.x_max as f32 / self.upem, r.y_max as f32 / self.upem],
            None => [0.0; 4],
        }
    }

    pub fn italic(&self, g: GlyphId) -> f32 {
        self.math
            .glyph_info
            .and_then(|i| i.italic_corrections)
            .and_then(|m| m.get(g))
            .map(|v| v.value as f32 / self.upem)
            .unwrap_or(0.0)
    }

    pub fn top_accent(&self, g: GlyphId) -> Option<f32> {
        self.math
            .glyph_info
            .and_then(|i| i.top_accent_attachments)
            .and_then(|m| m.get(g))
            .map(|v| v.value as f32 / self.upem)
    }

    /// MathKern cut-in at height `h` (em, relative to the glyph baseline) on the top-right
    /// (`top_right`) or bottom-right corner. Zero when the font has no entry.
    pub fn math_kern(&self, g: GlyphId, top_right: bool, h: f32) -> f32 {
        let Some(info) = self.math.glyph_info.and_then(|i| i.kern_infos).and_then(|k| k.get(g)) else { return 0.0 };
        let Some(kern) = (if top_right { info.top_right } else { info.bottom_right }) else { return 0.0 };
        let hu = h * self.upem;
        let n = kern.count();
        let at = |i: u16| kern.kern(i).map(|k| k.value as f32 / self.upem).unwrap_or(0.0);
        for i in 0..n {
            if let Some(ht) = kern.height(i) {
                if hu < ht.value as f32 {
                    return at(i);
                }
            }
        }
        at(n)
    }

    /// Size variants (smallest first) and assembly parts (bottom/left first).
    pub fn construction(&self, g: GlyphId, vertical: bool) -> Construction {
        let mut out = Construction::default();
        let Some(vars) = self.math.variants else { return out };
        let table = if vertical { vars.vertical_constructions } else { vars.horizontal_constructions };
        let Some(con) = table.get(g) else { return out };
        for v in con.variants {
            out.variants.push(Variant { gid: v.variant_glyph, size: v.advance_measurement as f32 / self.upem });
        }
        if let Some(asm) = con.assembly {
            for p in asm.parts {
                out.parts.push(Part {
                    gid: p.glyph_id,
                    start_conn: p.start_connector_length as f32 / self.upem,
                    end_conn: p.end_connector_length as f32 / self.upem,
                    full: p.full_advance as f32 / self.upem,
                    extender: p.part_flags.extender(),
                });
            }
        }
        out
    }

    /// Outline scaled by `size`, with the glyph origin at `(ox, oy)` in y-down layout space.
    pub fn outline(&self, g: GlyphId, size: f32, ox: f32, oy: f32) -> Vec<PathCmd> {
        let mut b = Builder { cmds: Vec::new(), s: size / self.upem, ox, oy };
        let _ = self.face.outline_glyph(g, &mut b);
        b.cmds
    }
}
