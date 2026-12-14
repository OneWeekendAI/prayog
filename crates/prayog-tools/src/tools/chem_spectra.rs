//! Chemistry toolset: `chem_spectra`. Four modes: `emission` (line spectra of H, He, Na and Hg on the visible strip; hydrogen
//! from the Rydberg formula), `ir` (transmittance against wavenumber with the characteristic bands), `mass` (stick plot with the
//! molecular ion, M+1, base peak and the 35Cl/37Cl pattern) and `nmr` (1H shifts 12 to 0 ppm with n + 1 splitting and
//! integration). The data lives in `crate::chemistry::spectra`.
use super::chem_card::*;
use super::chem_molecule::{draw2, Pen};
use super::chem_plot::*;
use super::physics_gauss::fin;
use crate::chemistry::spectra as sp;
use crate::outcome::{Outcome, Result, ToolError};
use crate::registry::ToolDef;
use crate::session::Session;
use crate::tool;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

pub fn defs() -> Vec<ToolDef> {
    vec![tool!("chem_spectra", "chemistry", 2, "Spectra, `mode` emission | ir | mass | nmr. `emission` (default): `element` H (default), He, Na, Hg or `all` as bright lines on the dark visible strip (380 to 750 nm) with a rainbow reference and the wavelengths in nm (air values, as in line tables); hydrogen from the Rydberg formula 1/lambda = R_H (1/n1^2 - 1/n2^2) with R_H = 1.0968e7 per m, the Balmer series n2 = 3 to 7 (H-alpha 656.3, H-beta 486.1, H-gamma 434.1, H-delta 410.2 nm), the formula typeset; Na shows the D doublet 589.0 / 589.6 nm. `ir`: `molecule` ethanol (default), ethanoic acid, propanone or ethylamine: transmittance against wavenumber 4000 to 400 per cm with the characteristic bands labelled and shaded (O-H broad 3200 to 3550, N-H 3300 to 3500, C-H 2850 to 3000, C=O 1680 to 1750, C-O 1000 to 1300). `mass`: `molecule` ethanol (default), propanone or chloromethane: a stick plot of relative abundance against m/z with the molecular ion M, the computed M+1 (13C), the base peak and the fragments listed; chloromethane shows M and M+2 at 50 and 52 in the 35Cl : 37Cl ratio of 3 : 1. `nmr`: `molecule` ethanol (default), ethyl ethanoate or propanone: the 1H spectrum on a chemical-shift scale from 12 to 0 ppm (reversed) with TMS at 0, each signal split by the n + 1 rule (triplet 1:2:1, quartet 1:3:3:1; the splitting is drawn wider than real so it can be seen), the integration trace and the proton counts (ethanol 3 : 2 : 1). 2.5D card look and `style: \"flat\"`. Returns the lines or bands or peaks or signals as `data`.", SpecArgs, r#"{"id":"spec","mode":"emission","element":"H"}"#, chem_spectra)]
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SpecArgs {
    /// Id prefix (default `spec`).
    pub id: Option<String>,
    /// World id (default `world`).
    pub world: Option<String>,
    /// `emission` (default), `ir`, `mass` or `nmr`.
    pub mode: Option<String>,
    /// emission: `H` (default), `He`, `Na`, `Hg` or `all`.
    pub element: Option<String>,
    /// ir, mass, nmr: the molecule (ethanol by default).
    pub molecule: Option<String>,
    /// Drawing area `[x_min, y_min, x_max, y_max]` in world metres (default: inset in the world).
    pub rect: Option<[f64; 4]>,
    /// Drawing area `[width, height]` in metres, centred in the world (instead of `rect`).
    pub size: Option<[f64; 2]>,
    /// Look: `2.5d` (default; inherits the world's `style`) or `flat`.
    pub style: Option<String>,
    /// Fade every object this tool created out over 0.45 s after the hold (default false).
    pub fade_out: Option<bool>,
    /// Reveal time (default: end of the timeline).
    pub start: Option<f64>,
    /// Seconds the finished picture stays after it appears (default 5).
    pub hold: Option<f64>,
}

const BOND_COL: [(&str, &str); 6] = [("O-H", "#4dd0e1"), ("N-H", "#c77dff"), ("C-H", "#ffd166"), ("C=O", "#ef5350"), ("C-O", "#66bb6a"), ("C-N", "#ff7eb6")];

fn bond_col(b: &str) -> &'static str {
    BOND_COL.iter().find(|x| x.0 == b).map(|x| x.1).unwrap_or("#e8eaed")
}

fn bar(p: &mut Pen, x0: f64, y0: f64, x1: f64, y1: f64, col: &str, op: f64) -> Result<()> {
    p.poly(&[(x0, y0), (x1, y0), (x1, y1), (x0, y1)], col, op, "#00000000", 0.0)
}

#[allow(clippy::needless_late_init)]
fn chem_spectra(s: &mut Session, a: SpecArgs) -> Result<Outcome> {
    let id = a.id.clone().unwrap_or_else(|| "spec".into());
    let wid = a.world.clone().unwrap_or_else(|| "world".into());
    let hold = fin(a.hold.unwrap_or(5.0), "hold")?;
    if hold <= 0.0 {
        return Err(ToolError("hold must be positive".into()));
    }
    let mode = a.mode.clone().unwrap_or_else(|| "emission".into()).to_lowercase();
    if !["emission", "ir", "mass", "nmr"].contains(&mode.as_str()) {
        return Err(ToolError(format!("unknown mode `{mode}` (`emission`, `ir`, `mass` or `nmr`)")));
    }
    if a.element.is_some() && mode != "emission" {
        return Err(ToolError("element is for mode `emission` only".into()));
    }
    if a.molecule.is_some() && mode == "emission" {
        return Err(ToolError("molecule is for the modes `ir`, `mass` and `nmr`".into()));
    }
    let cm = Common { wid: &wid, hold, rect: a.rect, size: a.size, style: &a.style, start: a.start };
    let fade = a.fade_out.unwrap_or(false);
    let mut data = json!({"mode": mode});
    let created;
    let summary;
    let mol = a.molecule.clone().unwrap_or_else(|| "ethanol".into());
    match mode.as_str() {
        "emission" => {
            let el = a.element.clone().unwrap_or_else(|| "H".into());
            let all = el.trim().eq_ignore_ascii_case("all");
            let els: Vec<&str> = if all {
                vec!["H", "He", "Na", "Hg"]
            } else {
                let e = ["H", "He", "Na", "Hg"].into_iter().find(|x| x.eq_ignore_ascii_case(el.trim())).ok_or_else(|| ToolError(format!("unknown element `{el}` (H, He, Na, Hg or all)")))?;
                vec![e]
            };
            data["elements"] = json!(els.iter().map(|e| json!({"element": e, "lines_nm": sp::emission_lines(e).unwrap().iter().map(|x| (x * 10.0).round() / 10.0).collect::<Vec<_>>()})).collect::<Vec<_>>());
            data["rydberg_constant_per_m"] = json!(sp::R_H);
            if els.contains(&"H") {
                data["hydrogen"] = json!((3..=7).map(|n| json!({"n_upper": n, "n_lower": 2, "wavelength_vacuum_nm": sp::h_vacuum_nm(2, n), "wavelength_air_nm": sp::balmer_air_nm(n)})).collect::<Vec<_>>());
                data["h_alpha_nm"] = json!(sp::balmer_air_nm(3));
            }
            let mut lines: Vec<(String, &str)> = vec![("visible emission lines".into(), TXT)];
            if els.contains(&"H") {
                lines.push((format!("H-alpha n=3→2: {} nm", num(sp::balmer_air_nm(3), 1)), "#ef5350"));
                lines.push((format!("H-beta n=4→2: {} nm", num(sp::balmer_air_nm(4), 1)), "#4dd0e1"));
                lines.push((format!("H-gamma n=5→2: {} nm", num(sp::balmer_air_nm(5), 1)), "#7f95ff"));
                lines.push((format!("H-delta n=6→2: {} nm", num(sp::balmer_air_nm(6), 1)), "#c77dff"));
                lines.push(("Balmer series: jumps down to n = 2".into(), C_DIM));
            }
            if els.contains(&"Na") {
                lines.push(("Na: the yellow D doublet 589.0 and 589.6 nm".into(), C_DOWN));
            }
            if els.contains(&"He") {
                lines.push(("He: lines from blue to red, yellow 587.6 nm".into(), C_UP));
            }
            if els.contains(&"Hg") {
                lines.push(("Hg: violet 404.7, blue 435.8, green 546.1, yellow 577.0 and 579.1 nm".into(), GREEN));
            }
            lines.push(("each line is one electron jump: E = h c / lambda".into(), C_DIM));
            let ttl = if all { "Emission spectra: H, He, Na, Hg".to_string() } else { format!("Emission spectrum of {}", els[0]) };
            let els2 = els.clone();
            created = draw2(s, 0.30, &cm, &id, &wid, &ttl, &lines, fade, &mut data, |c, d, l, t, look| {
                let mut p = Pen { c, d, cd: *l, t, k: 0, look };
                let (w, h) = (l.w(), l.h());
                let (xs0, xs1) = (46.0, w - 46.0);
                let xw = |nm: f64| xs0 + (nm - 380.0) / 370.0 * (xs1 - xs0);
                let n = els2.len();
                let (sh, top) = if n == 1 { (190.0, h - 150.0) } else { (48.0, h - 135.0) };
                let gap = if n == 1 { 0.0 } else { 64.0 };
                for (ei, e) in els2.iter().enumerate() {
                    let y1 = top - ei as f64 * (sh + gap);
                    let y0 = y1 - sh;
                    bar(&mut p, xs0, y0, xs1, y1, "#04060d", 1.0)?;
                    p.line(&[(xs0, y0), (xs1, y0), (xs1, y1), (xs0, y1), (xs0, y0)], "#4a5878", 1.5)?;
                    let mut lines_nm = sp::emission_lines(e).unwrap();
                    lines_nm.sort_by(|a_, b_| a_.partial_cmp(b_).unwrap());
                    for nm in &lines_nm {
                        let x = xw(*nm);
                        p.line(&[(x, y0 + 2.0), (x, y1 - 2.0)], &sp::wavelength_rgb(*nm), 4.0)?;
                    }
                    // labels: lines within 12 nm share one label; stagger neighbours
                    let mut groups: Vec<Vec<f64>> = vec![];
                    for nm in &lines_nm {
                        match groups.last_mut() {
                            Some(g) if nm - g[g.len() - 1] < 12.0 => g.push(*nm),
                            _ => groups.push(vec![*nm]),
                        }
                    }
                    for (gi, g) in groups.iter().enumerate() {
                        let x = xw(g.iter().sum::<f64>() / g.len() as f64);
                        let txt = g.iter().map(|v| num(*v, 1)).collect::<Vec<_>>().join(" / ");
                        let lift = if gi % 2 == 0 { 26.0 } else { 54.0 };
                        let col = sp::wavelength_rgb(g[0]);
                        let wd = tw(&txt, 20.0);
                        let xt = x.clamp(xs0 + wd / 2.0, xs1 - wd / 2.0);
                        let _ = col;
                        p.txt(&txt, xt, y1 + lift, 20.0, "#e8eaed", "center")?;
                    }
                    if n > 1 {
                        p.txt(e, xs0 + 10.0, y1 - 15.0, 24.0, "#ffffff", "left")?;
                    }
                    if n == 1 || ei == n - 1 {
                        // rainbow reference and wavelength ticks below the strip
                        let ry = y0 - 14.0;
                        for k in 0..37 {
                            let (a0, a1) = (380.0 + k as f64 * 10.0, 390.0 + k as f64 * 10.0);
                            bar(&mut p, xw(a0), ry - 16.0, xw(a1), ry, &sp::wavelength_rgb(a0 + 5.0), 0.9)?;
                        }
                        for nm in [400, 450, 500, 550, 600, 650, 700, 750] {
                            let x = xw(nm as f64);
                            p.line(&[(x, ry - 16.0), (x, ry - 24.0)], "#9fb0c8", 2.0)?;
                            p.txt(&nm.to_string(), x, ry - 44.0, 20.0, C_DIM, "center")?;
                        }
                        p.txt("wavelength (nm)", (xs0 + xs1) / 2.0, ry - 76.0, 20.0, "#e8eaed", "center")?;
                    }
                }
                if els2 == ["H"] {
                    p.math("\\frac{1}{\\lambda}=R_H\\left(\\frac{1}{n_1^{2}}-\\frac{1}{n_2^{2}}\\right)", w / 2.0, 110.0, 30.0, "#ffd166", "center")?;
                }
                Ok(())
            })?;
            summary = format!("Emission `{id}`: {}", els.join(", "));
        }
        "ir" => {
            let m = sp::ir(&mol).ok_or_else(|| ToolError(format!("unknown molecule `{mol}` for ir (ethanol, ethanoic acid, propanone or ethylamine)")))?;
            data["molecule"] = json!(m.key);
            data["bands"] = json!(m.bands.iter().map(|b| json!({"bond": b.bond, "range_cm1": [b.lo, b.hi], "centre_cm1": b.centre, "broad": b.broad, "transmittance_min": sp::transmittance(m, b.centre)})).collect::<Vec<_>>());
            if let Some(b) = m.bands.iter().find(|b| b.bond == "C=O") {
                data["carbonyl_band_cm1"] = json!(b.centre);
            }
            data["x_axis"] = json!("4000 to 400 per cm, reversed");
            let mut lines: Vec<(String, &str)> = vec![(m.tex.to_string(), TXT)];
            for b in m.bands {
                lines.push((format!("{} {} to {} /cm{}", b.bond, b.lo, b.hi, if b.broad { ", broad" } else { "" }), bond_col(b.bond)));
            }
            lines.push(("a dip in transmittance = absorbed light".into(), C_DIM));
            created = draw2(s, 0.30, &cm, &id, &wid, &format!("\\text{{Infrared spectrum: }}{}", m.tex), &lines, fade, &mut data, |c, d, l, t, look| {
                let mut p = Pen { c, d, cd: *l, t, k: 0, look };
                let (w, h) = (l.w(), l.h());
                let pl = Plot { x0: 90.0, y0: 100.0, x1: w - 36.0, y1: h - 90.0, xr: (4000.0, 400.0), yr: (-15.0, 105.0) };
                let xt: Vec<(f64, String)> = (0..=7).map(|k| (4000.0 - 500.0 * k as f64, (4000 - 500 * k).to_string())).collect();
                let yt: Vec<(f64, String)> = (0..=5).map(|k| (20.0 * k as f64, (20 * k).to_string())).collect();
                let t_ = p.t;
                axes(&mut *p.c, &mut *p.d, &p.cd, "ax", &pl, "wavenumber (per cm)", "transmittance (%)", &xt, &yt, t_)?;
                for b in m.bands {
                    let (xa, xb) = (pl.px(b.lo, 0.0).0, pl.px(b.hi, 0.0).0);
                    bar(&mut p, xa, pl.y0, xb, pl.y1, bond_col(b.bond), 0.12)?;
                }
                let pts: Vec<(f64, f64)> = (0..=480).map(|i| 4000.0 - 3600.0 * i as f64 / 480.0).map(|nu| pl.px(nu, sp::transmittance(m, nu))).collect();
                p.line(&pts, "#e8eaed", 3.0)?;
                for (bi, b) in m.bands.iter().enumerate() {
                    if m.bands[..bi].iter().any(|o| o.bond == b.bond && (o.centre - b.centre).abs() < 300.0) {
                        continue;
                    }
                    let tmin = sp::transmittance(m, b.centre);
                    let q = pl.px(b.centre, tmin);
                    p.txt(b.bond, q.0, q.1 - 24.0, 22.0, bond_col(b.bond), "center")?;
                }
                Ok(())
            })?;
            summary = format!("IR `{id}`: {} with {} bands", m.name, m.bands.len());
        }
        "mass" => {
            let m = sp::ms(&mol).ok_or_else(|| ToolError(format!("unknown molecule `{mol}` for mass (ethanol, propanone or chloromethane)")))?;
            let peaks = m.all_peaks();
            let base = peaks.iter().cloned().fold((0u32, 0.0, String::new()), |b, p| if p.1 > b.1 { p } else { b });
            let m_h = peaks.iter().find(|p| p.0 == m.m).unwrap().1;
            let m1_h = peaks.iter().find(|p| p.0 == m.m + 1).unwrap().1;
            let cl = m.key == "chloromethane";
            data["molecule"] = json!(m.key);
            data["molecular_ion_mz"] = json!(m.m);
            data["base_peak_mz"] = json!(base.0);
            data["m_plus_1_relative"] = json!(m1_h);
            data["m_plus_1_percent_of_m"] = json!(m.m1_percent());
            data["peaks"] = json!(peaks.iter().map(|p| json!({"mz": p.0, "relative": (p.1 * 100.0).round() / 100.0, "assignment": p.2})).collect::<Vec<_>>());
            if cl {
                let m2 = peaks.iter().find(|p| p.0 == m.m + 2).unwrap().1;
                data["isotope_pattern"] = json!({"m_mz": m.m, "m_plus_2_mz": m.m + 2, "m_relative": m_h, "m_plus_2_relative": m2, "ratio_m_to_m_plus_2": m_h / m2, "abundance_35cl_percent": sp::CL35, "abundance_37cl_percent": sp::CL37});
            }
            let mut lines: Vec<(String, &str)> = vec![(m.tex.to_string(), TXT), (format!("M = {}: molecular ion", m.m), "#4dd0e1"), (format!("base peak m/z {} (100 %)", base.0), GREEN), (format!("M+1 = {}: {} % of M (13C)", m.m + 1, num(m.m1_percent(), 1)), "#ff7eb6")];
            if cl {
                lines.push(("M and M+2: 35Cl : 37Cl = 3 : 1".into(), C_DOWN));
            }
            for p_ in peaks.iter().filter(|p| p.1 >= 5.0 && p.2 != "M+1 (13C)") {
                lines.push((format!("{}: {}", p_.0, p_.2), C_DIM));
            }
            let pk2 = peaks.clone();
            let (mz_m, mz_base) = (m.m, base.0);
            created = draw2(s, 0.30, &cm, &id, &wid, &format!("\\text{{Mass spectrum: }}{}", m.tex), &lines, fade, &mut data, |c, d, l, t, look| {
                let mut p = Pen { c, d, cd: *l, t, k: 0, look };
                let (w, h) = (l.w(), l.h());
                let xmax = (mz_m as f64 + 8.0).ceil();
                let pl = Plot { x0: 90.0, y0: 100.0, x1: w - 36.0, y1: h - 90.0, xr: (0.0, xmax), yr: (0.0, 130.0) };
                let xt: Vec<(f64, String)> = ticks_range(0.0, xmax, 8.0);
                let yt: Vec<(f64, String)> = (0..=5).map(|k| (20.0 * k as f64, (20 * k).to_string())).collect();
                let t_ = p.t;
                axes(&mut *p.c, &mut *p.d, &p.cd, "ax", &pl, "m/z", "relative abundance (%)", &xt, &yt, t_)?;
                for (mz, rel, _) in &pk2 {
                    let col = if *mz == mz_m {
                        "#4dd0e1"
                    } else if *mz == mz_m + 1 {
                        "#ff7eb6"
                    } else if cl && *mz == mz_m + 2 {
                        "#ffd166"
                    } else if *mz == mz_base {
                        "#66bb6a"
                    } else {
                        "#9fb0c8"
                    };
                    let (a0, a1) = (pl.px(*mz as f64, 0.0), pl.px(*mz as f64, *rel));
                    p.line(&[a0, (a1.0, a1.1.max(a0.1 + 4.0))], col, 5.0)?;
                    if *rel >= 4.0 {
                        p.txt(&mz.to_string(), a1.0, a1.1 + 20.0, 20.0, "#e8eaed", "center")?;
                    }
                }
                // legend
                let lx = pl.x0 + 24.0;
                let mut ly = pl.y1 - 6.0;
                for (nm, col) in [("M: molecular ion", "#4dd0e1"), ("M+1 (13C)", "#ff7eb6"), ("base peak", "#66bb6a")] {
                    p.line(&[(lx, ly), (lx + 28.0, ly)], col, 5.0)?;
                    p.txt(nm, lx + 40.0, ly, 20.0, "#e8eaed", "left")?;
                    ly -= 28.0;
                }
                if cl {
                    p.line(&[(lx, ly), (lx + 28.0, ly)], "#ffd166", 5.0)?;
                    p.txt("M+2 (37Cl): 3 : 1", lx + 40.0, ly, 20.0, "#e8eaed", "left")?;
                }
                Ok(())
            })?;
            summary = format!("Mass spectrum `{id}`: {} (M = {})", m.name, m.m);
        }
        _ => {
            let m = sp::nmr(&mol).ok_or_else(|| ToolError(format!("unknown molecule `{mol}` for nmr (ethanol, ethyl ethanoate or propanone)")))?;
            let total: u32 = m.signals.iter().map(|x| x.protons).sum();
            let g = m.signals.iter().map(|x| x.protons).fold(0, gcd);
            data["molecule"] = json!(m.key);
            data["signals"] = json!(m.signals.iter().map(|x| json!({"shift_ppm": x.shift, "group": x.group, "protons": x.protons, "integration": x.protons / g.max(1), "neighbouring_h": x.neighbours, "multiplicity": sp::multiplicity(x.neighbours), "line_intensities": sp::pascal(x.neighbours)})).collect::<Vec<_>>());
            data["signal_count"] = json!(m.signals.len());
            data["integration_ratio"] = json!(m.signals.iter().map(|x| x.protons / g.max(1)).collect::<Vec<_>>());
            data["total_protons"] = json!(total);
            data["tms_ppm"] = json!(0);
            data["scale_ppm"] = json!([12, 0]);
            let mut lines: Vec<(String, &str)> = vec![(m.tex.to_string(), TXT), (format!("{} signals, {} protons", m.signals.len(), total), C_UP)];
            for x in m.signals {
                lines.push((format!("{} ppm {}: {} H, {}", x.shift, x.group, x.protons, sp::multiplicity(x.neighbours)), C_DOWN));
            }
            lines.push(("n + 1 rule: n neighbouring H split a signal into n + 1 lines".into(), C_DIM));
            lines.push(("TMS is the zero".into(), C_DIM));
            created = draw2(s, 0.30, &cm, &id, &wid, &format!("\\ce{{^1H}}\\text{{ NMR spectrum: }}{}", m.tex), &lines, fade, &mut data, |c, d, l, t, look| {
                let mut p = Pen { c, d, cd: *l, t, k: 0, look };
                let (w, h) = (l.w(), l.h());
                let pl = Plot { x0: 50.0, y0: 100.0, x1: w - 36.0, y1: h - 80.0, xr: (12.0, -0.6), yr: (0.0, 100.0) };
                let xt: Vec<(f64, String)> = (0..=12).map(|k| (12.0 - k as f64, (12 - k).to_string())).collect();
                let t_ = p.t;
                axes(&mut *p.c, &mut *p.d, &p.cd, "ax", &pl, "chemical shift (ppm)", "", &xt, &[], t_)?;
                // tallest line sets the scale
                let tallest = m.signals.iter().map(|x| {
                    let row = sp::pascal(x.neighbours);
                    let n = x.neighbours;
                    x.protons as f64 * *row.iter().max().unwrap() as f64 / 2f64.powi(n as i32)
                }).fold(0.0f64, f64::max);
                let scale = 0.50 * (pl.y1 - pl.y0) / tallest.max(1.0);
                let tms = 1.2 * scale.min(60.0 / 1.2);
                p.line(&[pl.px(0.0, 0.0), (pl.px(0.0, 0.0).0, pl.y0 + tms)], "#9fb0c8", 4.0)?;
                p.txt("TMS", pl.px(0.0, 0.0).0, pl.y0 + tms + 22.0, 20.0, C_DIM, "center")?;
                let mut order: Vec<usize> = (0..m.signals.len()).collect();
                order.sort_by(|&a_, &b_| m.signals[b_].shift.partial_cmp(&m.signals[a_].shift).unwrap());
                let mut cum = 0.0;
                let mut trace: Vec<(f64, f64)> = vec![(pl.x0, pl.y0 + 0.74 * (pl.y1 - pl.y0))];
                for (rank, &i) in order.iter().enumerate() {
                    let x = &m.signals[i];
                    let col = PAL[rank % 4];
                    let row = sp::pascal(x.neighbours);
                    let nn = x.neighbours as usize;
                    let sep = 0.11;
                    let mut top = 0.0f64;
                    for (k, c_) in row.iter().enumerate() {
                        let off = (k as f64 - nn as f64 / 2.0) * sep;
                        let hgt = x.protons as f64 * *c_ as f64 / 2f64.powi(nn as i32) * scale;
                        let q = pl.px(x.shift + off, 0.0);
                        p.line(&[q, (q.0, q.1 + hgt)], col, 4.0)?;
                        top = top.max(hgt);
                    }
                    let xm = pl.px(x.shift, 0.0).0;
                    let row_y = pl.y0 + top + 24.0 + if rank % 2 == 1 { 30.0 } else { 0.0 };
                    p.txt(&format!("{} H", x.protons), xm, row_y + 30.0, 22.0, col, "center")?;
                    p.txt(&format!("{} {}", x.group, sp::multiplicity(x.neighbours)), xm, row_y, 20.0, "#e8eaed", "center")?;
                    // integration trace: a step at each signal
                    let (xa, xb) = (xm - 14.0, xm + 14.0);
                    let y_prev = pl.y0 + 0.74 * (pl.y1 - pl.y0) + cum / total as f64 * 0.22 * (pl.y1 - pl.y0);
                    cum += x.protons as f64;
                    let y_now = pl.y0 + 0.74 * (pl.y1 - pl.y0) + cum / total as f64 * 0.22 * (pl.y1 - pl.y0);
                    trace.push((xa, y_prev));
                    trace.push((xb, y_now));
                }
                trace.push((pl.x1, trace[trace.len() - 1].1));
                p.line(&trace, "#7f8ba3", 2.0)?;
                p.txt("integration", pl.x0 + 70.0, pl.y1 - 6.0, 20.0, C_DIM, "left")?;
                Ok(())
            })?;
            summary = format!("NMR `{id}`: {} with {} signals", m.name, m.signals.len());
        }
    }
    Ok(Outcome::new(summary).created(created).data(data))
}

fn gcd(a: u32, b: u32) -> u32 {
    if b == 0 {
        a
    } else {
        gcd(b, a % b)
    }
}
