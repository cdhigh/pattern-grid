use super::*;

fn circle_intersections(c1: Vec2, r1: f64, c2: Vec2, r2: f64) -> Option<[Vec2; 2]> {
    let [dx, dy] = sub2(c2, c1);
    let d = dx.hypot(dy);
    if d < 1e-9 || d >= r1 + r2 - 1e-9 || d <= (r1 - r2).abs() + 1e-9 {
        return None;
    }
    let a = (r1 * r1 - r2 * r2 + d * d) / (2. * d);
    let h = (r1 * r1 - a * a).max(0.).sqrt();
    let mx = c1[0] + a * dx / d;
    let my = c1[1] + a * dy / d;
    let rx = -dy * h / d;
    let ry = dx * h / d;
    Some([[mx + rx, my + ry], [mx - rx, my - ry]])
}

fn cw_sweep(start: f64, end: f64) -> f64 {
    let mut d = (end - start).rem_euclid(TAU);
    if d > 0. {
        d -= TAU;
    }
    d
}

fn mirror_x([x, y]: Vec2) -> Vec2 {
    [-x, y]
}

fn angle_from(center: Vec2, p: Vec2) -> f64 {
    (p[1] - center[1]).atan2(p[0] - center[0])
}

/// Build the concentric circular-arc bands of one Seigaiha (青海波) fan centered
/// at the local origin, clipped cleanly against the overlapping front-row fans.
pub(super) fn bands(radius: f64, web: f64, rings: usize, angle_deg: f64) -> Vec<CellCandidate> {
    let rings = rings.clamp(2, 6);
    let r_occ = radius + web * 0.5;
    let o_b = [0., -radius];
    let o_r = [radius, -0.5 * radius];
    let o_l = [-radius, -0.5 * radius];
    let Some(q_pts) = circle_intersections(o_b, r_occ, o_r, r_occ) else {
        return vec![];
    };
    let q_r = if q_pts[0][1] >= q_pts[1][1] {
        q_pts[0]
    } else {
        q_pts[1]
    };
    let q_l = mirror_x(q_r);
    let r_q = len2(q_r);

    // Along the right occluder envelope (O_B then O_R), radius from the origin
    // increases strictly, so each concentric circle meets it at one unique point.
    let hit_right = |r: f64| -> Option<(Vec2, bool)> {
        if r <= web * 0.5 + 1e-9 {
            return Some(([0., web * 0.5], false));
        }
        if r < r_q - 1e-9 {
            let pts = circle_intersections([0.; 2], r, o_b, r_occ)?;
            let p = if pts[0][0] >= pts[1][0] {
                pts[0]
            } else {
                pts[1]
            };
            Some((p, false))
        } else {
            let pts = circle_intersections([0.; 2], r, o_r, r_occ)?;
            let p = if pts[0][1] >= pts[1][1] {
                pts[0]
            } else {
                pts[1]
            };
            Some((p, true))
        }
    };

    let rad = radians(angle_deg);
    let dy = -0.5 * radius;
    let map = |p: Vec2| rot2([p[0], p[1] + dy], rad);
    let ring_pitch = radius / rings as f64;
    let mut out = Vec::with_capacity(rings);

    for k in 0..rings {
        let r_lo = if k == 0 {
            0.
        } else {
            k as f64 * ring_pitch + web * 0.5
        };
        let r_hi = (k + 1) as f64 * ring_pitch - web * 0.5;
        let r_bot = r_lo.max(web * 0.5);
        if r_hi <= r_bot + 0.1 {
            continue;
        }
        let Some((p_hi_r, hi_on_r)) = hit_right(r_hi) else {
            continue;
        };
        if p_hi_r[0] <= 1e-4 {
            continue;
        }
        let p_hi_l = mirror_x(p_hi_r);
        let has_inner = r_lo > web * 0.5 + 1e-6;

        // Segments: (start_point, arc_center, arc_radius, sweep).
        let mut segs: Vec<(Vec2, Vec2, f64, f64)> = Vec::with_capacity(6);
        let a_hi_r = angle_from([0.; 2], p_hi_r);
        let a_hi_l = angle_from([0.; 2], p_hi_l);
        segs.push((p_hi_r, [0.; 2], r_hi, (a_hi_l - a_hi_r).rem_euclid(TAU)));

        let push_cw =
            |segs: &mut Vec<(Vec2, Vec2, f64, f64)>, from: Vec2, to: Vec2, c: Vec2, r: f64| {
                let sw = cw_sweep(angle_from(c, from), angle_from(c, to));
                if sw.abs() > 1e-6 {
                    segs.push((from, c, r, sw));
                }
            };

        if has_inner {
            let Some((p_lo_r, lo_on_r)) = hit_right(r_lo) else {
                continue;
            };
            if p_lo_r[0] <= 1e-4 {
                continue;
            }
            let p_lo_l = mirror_x(p_lo_r);
            if hi_on_r && !lo_on_r {
                push_cw(&mut segs, p_hi_l, q_l, o_l, r_occ);
                push_cw(&mut segs, q_l, p_lo_l, o_b, r_occ);
            } else if hi_on_r {
                push_cw(&mut segs, p_hi_l, p_lo_l, o_l, r_occ);
            } else {
                push_cw(&mut segs, p_hi_l, p_lo_l, o_b, r_occ);
            }
            push_cw(&mut segs, p_lo_l, p_lo_r, [0.; 2], r_lo);
            if hi_on_r && !lo_on_r {
                push_cw(&mut segs, p_lo_r, q_r, o_b, r_occ);
                push_cw(&mut segs, q_r, p_hi_r, o_r, r_occ);
            } else if hi_on_r {
                push_cw(&mut segs, p_lo_r, p_hi_r, o_r, r_occ);
            } else {
                push_cw(&mut segs, p_lo_r, p_hi_r, o_b, r_occ);
            }
        } else if hi_on_r {
            push_cw(&mut segs, p_hi_l, q_l, o_l, r_occ);
            push_cw(&mut segs, q_l, q_r, o_b, r_occ);
            push_cw(&mut segs, q_r, p_hi_r, o_r, r_occ);
        } else {
            push_cw(&mut segs, p_hi_l, p_hi_r, o_b, r_occ);
        }

        let mut arc_outline = Vec::with_capacity(segs.len());
        let mut vertices = Vec::with_capacity(24);
        for (start, c, r, sweep) in segs {
            arc_outline.push((map(start), (sweep * 0.25).tan()));
            let a0 = angle_from(c, start);
            let steps = ((sweep.abs() / (PI / 10.)).ceil() as usize).clamp(2, 16);
            for i in 0..steps {
                let (s, co) = (a0 + sweep * i as f64 / steps as f64).sin_cos();
                vertices.push(map([c[0] + r * co, c[1] + r * s]));
            }
        }
        let center = map([0., 0.5 * (r_bot + r_hi)]);
        out.push(CellCandidate {
            kind: CellKind::FreePoly,
            center,
            diameter: r_hi - r_bot,
            angle_deg,
            outer_radius: radius_sq(&vertices, center).sqrt(),
            check_points: vertices.clone(),
            vertices,
            arc_outline,
            ..Default::default()
        });
    }
    out
}

fn fan_key(cell: &CellCandidate) -> Option<(bool, i32, i32)> {
    cell.lattice
        .as_ref()
        .map(|l| (l.group_key.ends_with("_1"), l.row, l.col))
}

pub(crate) fn fan_band_count(cells: &[CellCandidate]) -> usize {
    let mut counts = std::collections::BTreeMap::new();
    for c in cells {
        if let Some(k) = fan_key(c) {
            *counts.entry(k).or_insert(0usize) += 1;
        }
    }
    counts.values().copied().max().unwrap_or(0)
}

/// Drop any partial Seigaiha fan so `Whole` clipping keeps all concentric arcs
/// of a fan together or omits the whole fan.
pub(crate) fn retain_whole_fans(cells: &mut Vec<CellCandidate>, expected: usize) {
    if expected <= 1 || cells.is_empty() {
        return;
    }
    let mut counts = std::collections::BTreeMap::new();
    for c in cells.iter() {
        if let Some(k) = fan_key(c) {
            *counts.entry(k).or_insert(0usize) += 1;
        }
    }
    cells.retain(|c| fan_key(c).is_none_or(|k| counts.get(&k).copied().unwrap_or(0) >= expected));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn concentric_fan_bands_have_exact_arcs_and_uniform_web() {
        for rings in 2..=6 {
            let web = 1.5;
            let size = 6.;
            let radius = size + rings as f64 * web;
            let cells = bands(radius, web, rings, 0.);
            assert_eq!(cells.len(), rings, "rings={rings}");
            for (k, cell) in cells.iter().enumerate() {
                assert!(
                    (2..=6).contains(&cell.arc_outline.len()),
                    "rings={rings} k={k}"
                );
                assert!(poly_area2(&cell.vertices) > 0., "rings={rings} k={k}");
                assert!(
                    cell.arc_outline.iter().all(|(_, b)| b.abs() <= 1. + 1e-6),
                    "bulges stay within 180 deg"
                );
            }
            // Radial web between adjacent concentric bands equals `web` exactly.
            let origin = [0., -0.5 * radius];
            for pair in cells.windows(2) {
                let outer_r = len2(sub2(pair[0].arc_outline[0].0, origin));
                let inner_r = pair[1]
                    .arc_outline
                    .iter()
                    .map(|&(p, _)| len2(sub2(p, origin)))
                    .fold(f64::INFINITY, f64::min);
                let gap = inner_r - outer_r;
                assert!(
                    (gap - web).abs() < 1e-9,
                    "rings={rings}: radial gap={gap}, expected {web}"
                );
            }
        }
    }
}
