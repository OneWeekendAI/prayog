//! Numeric geometry for the `field` object kind: slope-field segments, RK4 solution curves, marching-squares
//! contours and numeric gradients. Everything works in math coordinates; callers map to pixels.
use std::collections::HashMap;

/// A scalar function of (x, y); None where it is undefined.
pub type F2<'a> = &'a dyn Fn(f64, f64) -> Option<f64>;

/// Short segments of slope `f(x, y)`, centred on a grid of `n` columns (rows follow the aspect ratio).
/// `rect_px` = [w, h] of the axes box, `length_px` the segment length. Segments are [a, b] in math coordinates.
pub fn slope_segments(f: F2, xr: [f64; 2], yr: [f64; 2], rect_px: [f64; 2], n: usize, length_px: Option<f64>) -> Vec<Vec<[f64; 2]>> {
    let n = n.max(2);
    let (sx, sy) = (rect_px[0] / (xr[1] - xr[0]), rect_px[1] / (yr[1] - yr[0]));
    let rows = ((n as f64 * rect_px[1] / rect_px[0]).round() as usize).max(2);
    let (cw, ch) = (rect_px[0] / n as f64, rect_px[1] / rows as f64);
    let len = length_px.unwrap_or(0.7 * cw.min(ch));
    let mut out = vec![];
    for j in 0..rows {
        for i in 0..n {
            let x = xr[0] + (i as f64 + 0.5) * (xr[1] - xr[0]) / n as f64;
            let y = yr[0] + (j as f64 + 0.5) * (yr[1] - yr[0]) / rows as f64;
            let Some(m) = f(x, y).filter(|m| m.is_finite()) else { continue };
            // direction in px (y down): (sx, -m*sy), normalised
            let (dx, dy) = (sx, m * sy);
            let k = (dx * dx + dy * dy).sqrt();
            let (hx, hy) = (dx / k * len / 2.0 / sx, dy / k * len / 2.0 / sy);
            out.push(vec![[x - hx, y - hy], [x + hx, y + hy]]);
        }
    }
    out
}

/// The solution of y' = f(x, y) through (x0, y0) over the x range, by RK4 in both directions.
pub fn solution_curve(f: F2, xr: [f64; 2], yr: [f64; 2], x0: f64, y0: f64) -> Vec<[f64; 2]> {
    let steps = 600;
    let h = (xr[1] - xr[0]) / steps as f64;
    let ylim = (yr[1] - yr[0]).abs() * 20.0 + yr[0].abs().max(yr[1].abs());
    let march = |dir: f64| -> Vec<[f64; 2]> {
        let (mut x, mut y) = (x0, y0);
        let mut pts = vec![];
        let hh = h * dir;
        for _ in 0..steps * 2 {
            if (dir > 0.0 && x > xr[1]) || (dir < 0.0 && x < xr[0]) {
                break;
            }
            let k1 = f(x, y);
            let k2 = k1.and_then(|k1| f(x + hh / 2.0, y + hh / 2.0 * k1));
            let k3 = k2.and_then(|k2| f(x + hh / 2.0, y + hh / 2.0 * k2));
            let k4 = k3.and_then(|k3| f(x + hh, y + hh * k3));
            let (Some(k1), Some(k2), Some(k3), Some(k4)) = (k1, k2, k3, k4) else { break };
            let ny = y + hh / 6.0 * (k1 + 2.0 * k2 + 2.0 * k3 + k4);
            if !ny.is_finite() || ny.abs() > ylim {
                break;
            }
            x += hh;
            y = ny;
            pts.push([x, y]);
        }
        pts
    };
    let mut back = march(-1.0);
    back.reverse();
    back.push([x0, y0]);
    back.extend(march(1.0));
    back
}

/// Values of `f` on an (n+1) x (n+1) grid, row-major from the bottom-left. NaN where undefined.
pub fn grid(f: F2, xr: [f64; 2], yr: [f64; 2], n: usize) -> Vec<f64> {
    let mut v = Vec::with_capacity((n + 1) * (n + 1));
    for j in 0..=n {
        for i in 0..=n {
            let x = xr[0] + (xr[1] - xr[0]) * i as f64 / n as f64;
            let y = yr[0] + (yr[1] - yr[0]) * j as f64 / n as f64;
            v.push(f(x, y).filter(|v| v.is_finite()).unwrap_or(f64::NAN));
        }
    }
    v
}

/// Contour polylines of `values` (from `grid`) at `level`, stitched into long paths; math coordinates.
pub fn contour_lines(values: &[f64], xr: [f64; 2], yr: [f64; 2], n: usize, level: f64) -> Vec<Vec<[f64; 2]>> {
    let w = n + 1;
    let v = |i: usize, j: usize| values[j * w + i];
    // edge id: (i, j, 0) = horizontal edge from (i,j) to (i+1,j); (i, j, 1) = vertical edge from (i,j) to (i,j+1)
    type E = (usize, usize, u8);
    let at = |i: usize, j: usize| [xr[0] + (xr[1] - xr[0]) * i as f64 / n as f64, yr[0] + (yr[1] - yr[0]) * j as f64 / n as f64];
    let point = |e: E| -> [f64; 2] {
        let (i, j, d) = e;
        let (i2, j2) = if d == 0 { (i + 1, j) } else { (i, j + 1) };
        let (a, b) = (v(i, j), v(i2, j2));
        let t = ((level - a) / (b - a)).clamp(0.0, 1.0);
        let (p, q) = (at(i, j), at(i2, j2));
        [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t]
    };
    let mut segs: Vec<(E, E)> = vec![];
    for j in 0..n {
        for i in 0..n {
            let (a, b, c, d) = (v(i, j), v(i + 1, j), v(i + 1, j + 1), v(i, j + 1));
            if a.is_nan() || b.is_nan() || c.is_nan() || d.is_nan() {
                continue;
            }
            let (bo, ri, to, le): (E, E, E, E) = ((i, j, 0), (i + 1, j, 1), (i, j + 1, 0), (i, j, 1));
            let case = (a >= level) as u8 | ((b >= level) as u8) << 1 | ((c >= level) as u8) << 2 | ((d >= level) as u8) << 3;
            let centre_hi = (a + b + c + d) / 4.0 >= level;
            match case {
                0 | 15 => {}
                1 | 14 => segs.push((le, bo)),
                2 | 13 => segs.push((bo, ri)),
                3 | 12 => segs.push((le, ri)),
                4 | 11 => segs.push((ri, to)),
                6 | 9 => segs.push((bo, to)),
                7 | 8 => segs.push((le, to)),
                5 => {
                    if centre_hi {
                        segs.extend([(bo, ri), (le, to)]);
                    } else {
                        segs.extend([(le, bo), (ri, to)]);
                    }
                }
                _ => {
                    // 10
                    if centre_hi {
                        segs.extend([(le, bo), (ri, to)]);
                    } else {
                        segs.extend([(bo, ri), (le, to)]);
                    }
                }
            }
        }
    }
    // stitch segments that share an edge
    let mut by_edge: HashMap<E, Vec<usize>> = HashMap::new();
    for (k, (a, b)) in segs.iter().enumerate() {
        by_edge.entry(*a).or_default().push(k);
        by_edge.entry(*b).or_default().push(k);
    }
    let mut used = vec![false; segs.len()];
    let mut out = vec![];
    for k in 0..segs.len() {
        if used[k] {
            continue;
        }
        used[k] = true;
        let mut chain: std::collections::VecDeque<E> = std::collections::VecDeque::from([segs[k].0, segs[k].1]);
        for forward in [true, false] {
            loop {
                let end = if forward { *chain.back().unwrap() } else { *chain.front().unwrap() };
                let next = by_edge.get(&end).and_then(|l| l.iter().copied().find(|&m| !used[m]));
                let Some(m) = next else { break };
                used[m] = true;
                let other = if segs[m].0 == end { segs[m].1 } else { segs[m].0 };
                if forward { chain.push_back(other) } else { chain.push_front(other) }
            }
        }
        out.push(chain.into_iter().map(point).collect());
    }
    out
}

/// Central-difference gradient of `f` at (x, y), with a step relative to the axes size.
pub fn gradient(f: F2, x: f64, y: f64, xr: [f64; 2], yr: [f64; 2]) -> Option<[f64; 2]> {
    let (hx, hy) = ((xr[1] - xr[0]).abs() * 1e-5, (yr[1] - yr[0]).abs() * 1e-5);
    let gx = (f(x + hx, y)? - f(x - hx, y)?) / (2.0 * hx);
    let gy = (f(x, y + hy)? - f(x, y - hy)?) / (2.0 * hy);
    (gx.is_finite() && gy.is_finite()).then_some([gx, gy])
}
