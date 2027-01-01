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

fn ccw_sweep(start: f64, end: f64) -> f64 {
    (end - start).rem_euclid(TAU)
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
            vertices,
            arc_outline,
            ..Default::default()
        });
    }
    out
}

fn fan_key(cell: &CellCandidate) -> Option<(bool, i32, i32)> {
    cell.lattice.map(|l| (l.parity, l.row, l.col))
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

/// Column spacing `W` for Seigaiha Flame (`2W × 2W` periodic square cell owning
/// 2 mirrored S-arc flame tiles; full clear width is `(√5 - 1)*W - web`).
#[inline]
pub(super) fn flame_spacing(size: f64, web: f64) -> f64 {
    (size + 2.5 * web) / (5_f64.sqrt() - 1.)
}

/// Build the 2 mirrored exact-arc flame tiles owned by one `2W × 2W` Seigaiha Flame
/// unit cell (all skeleton arcs share radius `R = (√5/2)·W`, keeping all 4 convex↔concave
/// transitions strictly C¹ tangent and every shared rib strictly equal to `web`).
pub(super) fn flame_cells(w: f64, web: f64, angle_deg: f64) -> Vec<CellCandidate> {
    let s5 = 5_f64.sqrt();
    let r = 0.5 * s5 * w;
    let hw = 0.5 * web;
    let r_in = r - hw;
    let r_out = r + hw;
    let clear_w = (s5 - 1.) * w - web;
    if r_in <= 0.08 || clear_w <= 0.1 {
        return vec![];
    }

    let c_r = [-0.5 * w, 0.];
    let c_l = [0.5 * w, 0.];

    // Segments: (start, end, center, radius, sweep) in CCW order around (0, 0).
    let segs: Vec<(Vec2, Vec2, Vec2, f64, f64)> = if 4. * hw < r - 1e-6 {
        let c_up = [0.5 * w, 2. * w];
        let c_dn = [-0.5 * w, -2. * w];
        let c_ul = [-1.5 * w, w];
        let c_lr = [1.5 * w, -w];
        let t = r_in / (2. * r);
        let e_top = [
            c_r[0] + t * (c_up[0] - c_r[0]),
            c_r[1] + t * (c_up[1] - c_r[1]),
        ];
        let e_bot = [-e_top[0], -e_top[1]];
        let e_ul = [
            c_l[0] + t * (c_ul[0] - c_l[0]),
            c_l[1] + t * (c_ul[1] - c_l[1]),
        ];
        let e_lr = [-e_ul[0], -e_ul[1]];
        let h_tip = (r_out * r_out - r * r).max(0.).sqrt();
        let p_top = [-0.5 * w + h_tip / s5, 1.5 * w - 2. * h_tip / s5];
        let p_bot = [-p_top[0], -p_top[1]];

        let raw = [
            (e_lr, e_top, c_r, r_in, true),
            (e_top, p_top, c_up, r_out, false),
            (p_top, e_ul, c_ul, r_out, false),
            (e_ul, e_bot, c_l, r_in, true),
            (e_bot, p_bot, c_dn, r_out, false),
            (p_bot, e_lr, c_lr, r_out, false),
        ];
        let mut built = Vec::with_capacity(6);
        for (p0, p1, c, rad, is_ccw) in raw {
            let sw = if is_ccw {
                ccw_sweep(angle_from(c, p0), angle_from(c, p1))
            } else {
                cw_sweep(angle_from(c, p0), angle_from(c, p1))
            };
            if sw.abs() <= 1e-5 {
                return vec![];
            }
            built.push((p0, p1, c, rad, sw));
        }
        built
    } else {
        // Ultra-thick-web fallback: smooth 2-arc convex lens between c_r(r_in) and c_l(r_in).
        let h_sq = r_in * r_in - 0.25 * w * w;
        if h_sq <= 1e-6 {
            return vec![];
        }
        let h = h_sq.sqrt();
        let p_top = [0., h];
        let p_bot = [0., -h];
        let sw_r = ccw_sweep(angle_from(c_r, p_bot), angle_from(c_r, p_top));
        let sw_l = ccw_sweep(angle_from(c_l, p_top), angle_from(c_l, p_bot));
        if sw_r <= 1e-4 || sw_l <= 1e-4 {
            return vec![];
        }
        vec![
            (p_bot, p_top, c_r, r_in, sw_r),
            (p_top, p_bot, c_l, r_in, sw_l),
        ]
    };

    let rad = radians(angle_deg);
    let mut out = Vec::with_capacity(2);
    for mirrored in [false, true] {
        let offset = if mirrored { [w, w] } else { [0., 0.] };
        let map = |p: Vec2| rot2([offset[0] + p[0], offset[1] + p[1]], rad);
        let mut arc_outline = Vec::with_capacity(segs.len());
        let mut vertices = Vec::with_capacity(segs.len() * 8);
        let iter_len = segs.len();
        for idx in 0..iter_len {
            let (p0, _p1, c, arc_r, sw) = if mirrored {
                let (a, b, ctr, ar, s) = segs[iter_len - 1 - idx];
                (mirror_x(b), mirror_x(a), mirror_x(ctr), ar, s)
            } else {
                segs[idx]
            };
            arc_outline.push((map(p0), (sw * 0.25).tan()));
            let a0 = angle_from(c, p0);
            let steps = ((sw.abs() / (PI / 10.)).ceil() as usize).clamp(2, 16);
            for i in 0..steps {
                let (s, co) = (a0 + sw * i as f64 / steps as f64).sin_cos();
                vertices.push(map([c[0] + arc_r * co, c[1] + arc_r * s]));
            }
        }
        let center = rot2(offset, rad);
        out.push(CellCandidate {
            kind: CellKind::FreePoly,
            center,
            diameter: clear_w,
            outer_radius: radius_sq(&vertices, center).sqrt(),
            vertices,
            arc_outline,
            ..Default::default()
        });
    }
    out
}

/// Aspect ratio `py / W` of the staggered Art Deco Fountain fan lattice
/// (`pitch_x = 2*W`, `pitch_y = FOUNTAIN_RATIO * W`, `stagger = 0.5`).
pub(super) const FOUNTAIN_RATIO: f64 = 1.12;

/// Half-width `W` of one Seigaiha Fountain fan (`2*rings + 1` teardrop fronds).
#[inline]
pub(super) fn fountain_half_width(size: f64, web: f64, rings: usize) -> f64 {
    let n = rings.clamp(2, 6) as f64;
    let py = (n + 0.95) * (0.28 * size + 1.48 * web);
    py / FOUNTAIN_RATIO
}

fn build_arc_cell(
    segs: &[(Vec2, Vec2, f64, f64)],
    center_local: Vec2,
    diameter: f64,
    rad: f64,
    mirrored: bool,
) -> Option<CellCandidate> {
    let map = |p: Vec2| rot2(p, rad);
    let len = segs.len();
    let mut arc_outline = Vec::with_capacity(len);
    let mut vertices = Vec::with_capacity(len * 8);
    for idx in 0..len {
        let (p0, c, r, sw) = if mirrored {
            // Reversing a mirrored loop restores CCW winding while keeping each arc's sweep sign.
            let (_, ctr, ar, s) = segs[len - 1 - idx];
            let (b, _, _, _) = segs[(len - idx) % len];
            (mirror_x(b), mirror_x(ctr), ar, s)
        } else {
            segs[idx]
        };
        if sw.abs() <= 1e-5 {
            return None;
        }
        arc_outline.push((map(p0), (sw * 0.25).tan()));
        let a0 = angle_from(c, p0);
        let steps = ((sw.abs() / (PI / 10.)).ceil() as usize).clamp(2, 16);
        for i in 0..steps {
            let (s, co) = (a0 + sw * i as f64 / steps as f64).sin_cos();
            vertices.push(map([c[0] + r * co, c[1] + r * s]));
        }
    }
    if poly_area2(&vertices) <= 1e-4 {
        return None;
    }
    let center = map(if mirrored {
        mirror_x(center_local)
    } else {
        center_local
    });
    Some(CellCandidate {
        kind: CellKind::FreePoly,
        center,
        diameter,
        outer_radius: radius_sq(&vertices, center).sqrt(),
        vertices,
        arc_outline,
        ..Default::default()
    })
}

fn make_fountain_center_droplet(
    y_tip: f64,
    r_tip: f64,
    y_base: f64,
    rad: f64,
) -> Option<CellCandidate> {
    let h = y_tip - y_base;
    if r_tip <= 0.08 || h <= r_tip + 0.1 {
        return None;
    }
    let rho = (r_tip * r_tip + h * h) / (2. * r_tip);
    let o_r = [r_tip - rho, y_tip];
    let o_l = [-r_tip + rho, y_tip];
    let p_b = [0., y_base];
    let p_r = [r_tip, y_tip];
    let p_l = [-r_tip, y_tip];
    let sw_r = ccw_sweep(angle_from(o_r, p_b), angle_from(o_r, p_r));
    let sw_l = ccw_sweep(angle_from(o_l, p_l), angle_from(o_l, p_b));
    let segs = [
        (p_b, o_r, rho, sw_r),
        (p_r, [0., y_tip], r_tip, PI),
        (p_l, o_l, rho, sw_l),
    ];
    build_arc_cell(&segs, [0., y_tip - 0.35 * h], 2. * r_tip, rad, false)
}

fn make_fountain_side_pair(
    c_tip: Vec2,
    r_tip: f64,
    tip_ang: f64,
    p_base: Vec2,
    rad: f64,
) -> Option<[CellCandidate; 2]> {
    let (ty, tx) = tip_ang.sin_cos();
    let (nx, ny) = (ty, -tx);
    let p_up = [c_tip[0] - r_tip * nx, c_tip[1] - r_tip * ny];
    let p_lo = [c_tip[0] + r_tip * nx, c_tip[1] + r_tip * ny];
    let [vx_u, vy_u] = sub2(p_base, p_up);
    let dot_u = vx_u * nx + vy_u * ny;
    let [vx_l, vy_l] = sub2(p_base, p_lo);
    let dot_l = vx_l * nx + vy_l * ny;
    if dot_u <= 1e-6 || dot_l <= 1e-6 {
        return None;
    }
    let rho_u = (vx_u * vx_u + vy_u * vy_u) / (2. * dot_u);
    let rho_l = (vx_l * vx_l + vy_l * vy_l) / (2. * dot_l);
    if rho_u <= r_tip + 0.05 || rho_l <= 0.05 {
        return None;
    }
    let o_up = [p_up[0] + rho_u * nx, p_up[1] + rho_u * ny];
    let o_lo = [p_lo[0] + rho_l * nx, p_lo[1] + rho_l * ny];
    let sw_lo = cw_sweep(angle_from(o_lo, p_base), angle_from(o_lo, p_lo));
    let sw_up = ccw_sweep(angle_from(o_up, p_up), angle_from(o_up, p_base));
    if sw_lo >= -1e-4 || sw_up <= 1e-4 {
        return None;
    }
    let segs = [
        (p_base, o_lo, rho_l, sw_lo),
        (p_lo, c_tip, r_tip, PI),
        (p_up, o_up, rho_u, sw_up),
    ];
    // Interior point strictly between the upper and lower circular flanks near the midpoint.
    let mid_up = {
        let (s, c) = (angle_from(o_up, p_up) + 0.5 * sw_up).sin_cos();
        [o_up[0] + rho_u * c, o_up[1] + rho_u * s]
    };
    let mid_lo = {
        let (s, c) = (angle_from(o_lo, p_base) + 0.5 * sw_lo).sin_cos();
        [o_lo[0] + rho_l * c, o_lo[1] + rho_l * s]
    };
    let center_local = [0.5 * (mid_up[0] + mid_lo[0]), 0.5 * (mid_up[1] + mid_lo[1])];
    let right = build_arc_cell(&segs, center_local, 2. * r_tip, rad, false)?;
    let left = build_arc_cell(&segs, center_local, 2. * r_tip, rad, true)?;
    Some([right, left])
}

/// Build the `2*rings + 1` exact 3-arc teardrop fronds of one Seigaiha Fountain fan
/// (1 vertical center droplet + `rings` symmetric arched side pairs).
pub(super) fn fountain_cells(w: f64, web: f64, rings: usize, angle_deg: f64) -> Vec<CellCandidate> {
    let n = rings.clamp(2, 6);
    let nf = n as f64;
    let py = w * FOUNTAIN_RATIO;
    let eff_size = (py / (nf + 0.95) - 1.48 * web) / 0.28;
    if eff_size < 0.2 {
        return vec![];
    }
    let r_side = (0.145 * eff_size).min((py / (nf + 0.95) - 1.25 * web) * 0.44);
    if r_side < 0.08 {
        return vec![];
    }
    let r_center = (r_side * 1.42).min(0.105 * w);
    let y_c_tip = 0.49 * py;
    let y_c_base = y_c_tip - (0.28 * py).min((3.4 * r_center).max(0.80 * py / nf));

    let rad = radians(angle_deg);
    let mut out = Vec::with_capacity(2 * n + 1);
    if let Some(center_drop) = make_fountain_center_droplet(y_c_tip, r_center, y_c_base, rad) {
        out.push(center_drop);
    }
    for k in 1..=n {
        let u = k as f64 / nf;
        let x_tip = (w * (0.81 * u.powf(0.78))).min(w - 0.56 * web - r_side);
        let y_tip = py * (0.48 - 0.72 * u);
        let x_base = 0.54 * web + 0.03 * w * u;
        let y_base = py * (0.18 - 1.16 * u);
        let tip_ang = radians(54. - 30. * u);
        let r_k = r_side * (0.94 + 0.12 * (1. - (2. * u - 1.).abs()));
        if x_tip <= x_base + r_k + 0.05 {
            continue;
        }
        if let Some([right, left]) =
            make_fountain_side_pair([x_tip, y_tip], r_k, tip_ang, [x_base, y_base], rad)
        {
            out.push(right);
            out.push(left);
        }
    }
    out
}

/// Aspect ratio `H / W` of the staggered mirrored Seigaiha Plume ogee lattice
/// (`pitch_x = 2*W`, `pitch_y = PLUME_RATIO * W`, `stagger = 0.5`).
pub(super) const PLUME_RATIO: f64 = 1.85;
const PLUME_THETA_DEG: f64 = 35.0;
const PLUME_R_MULT: f64 = 0.88;
const PLUME_Y_TILT: f64 = 0.10;

/// Half-width `W` of one Seigaiha Plume ogee motif (`rings` parallel S-curved wisps).
#[inline]
pub(super) fn plume_half_width(size: f64, web: f64, rings: usize) -> f64 {
    let n = rings.clamp(2, 6) as f64;
    let th = radians(PLUME_THETA_DEG);
    let slope_t = -PLUME_Y_TILT * th.tan();
    let inv_t = 1.0 / 1.0_f64.hypot(slope_t);
    let proj_u = (th.cos() - slope_t * th.sin()) * inv_t;
    let slit_w = 0.38 * size.max(0.4);
    (n * slit_w + (n - 1.0) * web) / (2.0 * 0.965 * proj_u) + 0.5 * web
}

/// Signed distance to the exact C¹ 2-arc Ogee tile on `[-W, W] × [-H, H]` inset by `hw = 0.5*web`.
/// Positive inside the inset Ogee; neighboring tiles in the staggered `2W × 2H` lattice share
/// concentric arc centers so inter-plume rib width is strictly `>= web` everywhere.
fn plume_ogee_sdf(p: Vec2, w: f64, h: f64, hw: f64) -> f64 {
    let x = p[0].abs();
    let y = p[1].abs();
    if y > h {
        return -(y - h);
    }
    let ro = (w * w + h * h) / (4.0 * w);
    if (x - (w - ro)) * h - y * (2.0 * ro - w) >= 0.0 {
        (ro - hw) - (x - (w - ro)).hypot(y)
    } else {
        (x - ro).hypot(y - h) - (ro + hw)
    }
}

/// Exact circle passing through `m` (with normal `u_dir`) and `p`.
/// Returns `(center, radius, start_angle, signed_sweep)` from `m` to `p`.
fn plume_arc_from_tangent(m: Vec2, u_dir: Vec2, p: Vec2) -> Option<(Vec2, f64, f64, f64)> {
    let [dx, dy] = sub2(p, m);
    let du = dx * u_dir[0] + dy * u_dir[1];
    if du.abs() < 1e-9 {
        return None;
    }
    let t = (dx * dx + dy * dy) / (2.0 * du);
    let c = [m[0] + t * u_dir[0], m[1] + t * u_dir[1]];
    let r = t.abs();
    let a0 = angle_from(c, m);
    let a1 = angle_from(c, p);
    let sw = (a1 - a0 + PI).rem_euclid(TAU) - PI;
    Some((c, r, a0, sw))
}

/// Build the `rings` (2..=6) exact 4-arc C¹-smooth pointed S-curved flame wisps of one
/// Seigaiha Plume motif, bounded inside the inset staggered Ogee tile (`mirrored` flips
/// chirality on odd staggered rows).
pub(super) fn plume_cells(
    w: f64,
    web: f64,
    rings: usize,
    angle_deg: f64,
    mirrored: bool,
) -> Vec<CellCandidate> {
    let n = rings.clamp(2, 6);
    let nf = n as f64;
    let h = w * PLUME_RATIO;
    let hw = 0.5 * web;
    if w <= hw + 0.15 {
        return vec![];
    }

    let th = radians(PLUME_THETA_DEG);
    let (sin_th, cos_th) = th.sin_cos();
    let u_dir = [cos_th, -sin_th];
    let v_dir = [sin_th, cos_th];

    let slope_t = -PLUME_Y_TILT * th.tan();
    let inv_t = 1.0 / 1.0_f64.hypot(slope_t);
    let t_dir = [inv_t, slope_t * inv_t];
    let proj_u = dot2(t_dir, u_dir);

    let mut lo = 0.0_f64;
    let mut hi = w * 1.5;
    for _ in 0..28 {
        let mid = 0.5 * (lo + hi);
        if plume_ogee_sdf([mid * t_dir[0], mid * t_dir[1]], w, h, hw) >= 0.0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let half_t = lo * 0.965;
    let slit_w = (2.0 * half_t * proj_u - (nf - 1.0) * web) / nf;
    if slit_w <= 0.12 {
        return vec![];
    }
    let pitch_u = slit_w + web;
    let dt = pitch_u / proj_u;
    let a_base = 0.5 * slit_w;

    let r_s = (h / (2.0 * sin_th)) * PLUME_R_MULT;
    let a0_u = -th;
    let a0_l = PI - th;

    type HalfArcs = ((Vec2, f64, f64, f64), (Vec2, f64, f64, f64), Vec2);
    let make_half = |ml: Vec2,
                     mr: Vec2,
                     o: Vec2,
                     a0: f64,
                     phi: f64,
                     is_top: bool,
                     a_k: f64|
     -> Option<HalfArcs> {
        let (sa, ca) = (a0 + phi).sin_cos();
        let p = [o[0] + r_s * ca, o[1] + r_s * sa];
        if plume_ogee_sdf(p, w, h, hw) < 0.0 {
            return None;
        }
        let arc1 = plume_arc_from_tangent(mr, u_dir, p)?;
        let arc2 = plume_arc_from_tangent(ml, u_dir, p)?;
        for &(c, r, aa, sw) in &[arc1, arc2] {
            if sw.abs() > PI * 0.85 || r < a_k * 0.65 {
                return None;
            }
            let sgn = if sw > 0.0 { 1.0 } else { -1.0 };
            let (s_aa, c_aa) = aa.sin_cos();
            let dot_v = (-sgn * s_aa) * v_dir[0] + (sgn * c_aa) * v_dir[1];
            if (is_top && dot_v <= 0.1) || (!is_top && dot_v >= -0.1) {
                return None;
            }
            for i in 1..14 {
                let (si, ci) = (aa + sw * i as f64 / 14.0).sin_cos();
                let pt = [c[0] + r * ci, c[1] + r * si];
                if plume_ogee_sdf(pt, w, h, hw) < -1e-4 {
                    return None;
                }
            }
        }
        Some((arc1, arc2, p))
    };

    let rad = radians(angle_deg);
    let mut out = Vec::with_capacity(n);
    let half_idx = 0.5 * (nf - 1.0);
    for k in 0..n {
        let kf = k as f64;
        let frac = if n > 1 {
            (kf - half_idx) / half_idx
        } else {
            0.0
        };
        let a_k = a_base * (1.0 - 0.18 * frac * frac);
        let tk = (kf - half_idx) * dt;
        let mut xk = tk * t_dir[0];
        let mut yk = tk * t_dir[1];
        let mut ml = [xk - a_k * u_dir[0], yk - a_k * u_dir[1]];
        let mut mr = [xk + a_k * u_dir[0], yk + a_k * u_dir[1]];
        if plume_ogee_sdf(ml, w, h, hw).min(plume_ogee_sdf(mr, w, h, hw)) < 0.0 {
            let mut best_s = f64::NEG_INFINITY;
            let mut best_v = 0.0;
            for iv in -24..=24 {
                let dv = iv as f64 * (0.28 * h / 24.0);
                let s_val =
                    plume_ogee_sdf([ml[0] + dv * v_dir[0], ml[1] + dv * v_dir[1]], w, h, hw).min(
                        plume_ogee_sdf([mr[0] + dv * v_dir[0], mr[1] + dv * v_dir[1]], w, h, hw),
                    );
                if s_val > best_s {
                    best_s = s_val;
                    best_v = dv;
                }
            }
            if best_s < -1e-3 {
                continue;
            }
            xk += best_v * v_dir[0];
            yk += best_v * v_dir[1];
            ml = [xk - a_k * u_dir[0], yk - a_k * u_dir[1]];
            mr = [xk + a_k * u_dir[0], yk + a_k * u_dir[1]];
        }

        let o_hi = [xk - r_s * u_dir[0], yk - r_s * u_dir[1]];
        let o_lo = [xk + r_s * u_dir[0], yk + r_s * u_dir[1]];

        let find_phi = |o: Vec2, a0: f64, is_top: bool| -> f64 {
            let max_phi = 1.55_f64.min(1.9 * h / r_s);
            let mut best = 0.0_f64;
            let mut hi_p = max_phi;
            for step in 1..=56 {
                let ph = max_phi * step as f64 / 56.0;
                if make_half(ml, mr, o, a0, ph, is_top, a_k).is_some() {
                    best = ph;
                } else if best > 0.0 {
                    hi_p = ph;
                    break;
                }
            }
            if best <= 0.0 {
                return 0.0;
            }
            let mut lo_p = best;
            for _ in 0..16 {
                let mid = 0.5 * (lo_p + hi_p);
                if make_half(ml, mr, o, a0, mid, is_top, a_k).is_some() {
                    lo_p = mid;
                } else {
                    hi_p = mid;
                }
            }
            lo_p
        };

        let phi_top = find_phi(o_hi, a0_u, true);
        let phi_bot = find_phi(o_lo, a0_l, false);
        if phi_top < 1e-3 || phi_bot < 1e-3 {
            continue;
        }
        let Some(((c1, r1, _, sw1), (c2, r2, _, sw2), p_top)) =
            make_half(ml, mr, o_hi, a0_u, phi_top, true, a_k)
        else {
            continue;
        };
        let Some(((c4, r4, _, sw4), (c3, r3, _, sw3), p_bot)) =
            make_half(ml, mr, o_lo, a0_l, phi_bot, false, a_k)
        else {
            continue;
        };
        let segs = [
            (mr, c1, r1, sw1),
            (p_top, c2, r2, -sw2),
            (ml, c3, r3, sw3),
            (p_bot, c4, r4, -sw4),
        ];
        if let Some(cell) = build_arc_cell(&segs, [xk, yk], 2.0 * a_k, rad, mirrored) {
            out.push(cell);
        }
    }
    out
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

    #[test]
    fn flame_seigaiha_unit_cell_has_exact_arcs_constant_web_and_exact_partition() {
        let size = 6.0;
        let web = 1.5;
        let w = flame_spacing(size, web);
        let unit = flame_cells(w, web, 0.);
        assert_eq!(unit.len(), 2);

        let left = &unit[0];
        let right = &unit[1];
        assert_eq!(left.arc_outline.len(), 6);
        assert_eq!(right.arc_outline.len(), 6);
        for c in &unit {
            assert!(poly_area2(&c.vertices) > 1.0);
            assert!(cell_area(c) > 1.0);
        }

        // Exact concentric radial rib `web` across diagonal S-wave (between left tile at (0,0) and (0, 2W)).
        let c_up = [0.5 * w, 2. * w];
        let r_left_neck = len2(sub2(left.arc_outline[1].0, c_up));
        let left_above_belly = [left.arc_outline[3].0[0], left.arc_outline[3].0[1] + 2. * w];
        let r_above_belly = len2(sub2(left_above_belly, c_up));
        assert!(
            ((r_left_neck - r_above_belly) - web).abs() < 1e-9,
            "flame vertical-neighbor radial rib {} vs {web}",
            r_left_neck - r_above_belly
        );

        // Exact concentric radial rib `web` across wavy column boundary (between left tile and mirrored right tile at (W, W)).
        // Left tile's right belly center is c_r = (-0.5W, 0); mirrored right tile's left-lower concave neck shares c_r!
        let c_r = [-0.5 * w, 0.];
        let r_left_belly = len2(sub2(left.arc_outline[0].0, c_r));
        let r_right_neck = len2(sub2(right.arc_outline[0].0, c_r));
        assert!(
            ((r_right_neck - r_left_belly) - web).abs() < 1e-9,
            "flame column-neighbor radial rib {} vs {web}",
            r_right_neck - r_left_belly
        );

        // Zero-web limit partitions 100% of the 2W x 2W periodic square (area = 4*W^2).
        let zero = flame_cells(w, 0., 0.);
        assert_eq!(zero.len(), 2);
        let sum_area: f64 = zero.iter().map(cell_area).sum();
        let unit_area = 4. * w * w;
        assert!(
            ((sum_area / unit_area) - 1.).abs() < 5e-3,
            "flame zero-web partition ratio {} ({sum_area} vs {unit_area})",
            sum_area / unit_area
        );
    }

    #[test]
    fn fountain_seigaiha_unit_cell_has_exact_arcs_mirror_symmetry_and_web_clearance() {
        let size = 6.0;
        let web = 1.5;
        for rings in 2..=6 {
            let w = fountain_half_width(size, web, rings);
            let py = w * FOUNTAIN_RATIO;
            let fan = fountain_cells(w, web, rings, 0.);
            assert_eq!(fan.len(), 2 * rings + 1, "rings={rings}");
            for c in &fan {
                assert_eq!(c.arc_outline.len(), 3);
                assert!(poly_area2(&c.vertices) > 0.2);
                assert!(cell_area(c) > 0.2);
            }
            // Center droplet lies on x = 0; each side pair is exact X-mirror.
            assert!(fan[0].center[0].abs() < 1e-9);
            for k in 0..rings {
                let r = &fan[1 + 2 * k];
                let l = &fan[2 + 2 * k];
                assert!((r.center[0] + l.center[0]).abs() < 1e-9);
                assert!((r.center[1] - l.center[1]).abs() < 1e-9);
                assert!((cell_area(r) - cell_area(l)).abs() < 1e-6);
            }
            // Verify minimum rib clearance >= web across the 3x3 staggered fan neighborhood.
            let mut all = Vec::new();
            for row in -1..=1 {
                let sh = if row & 1 != 0 { w } else { 0. };
                for col in -1..=1 {
                    let ox = col as f64 * 2. * w + sh;
                    let oy = row as f64 * py;
                    for c in &fan {
                        let pts: Vec<Vec2> =
                            c.vertices.iter().map(|&[x, y]| [ox + x, oy + y]).collect();
                        all.push((bounds(&pts), pts));
                    }
                }
            }
            let mut min_gap = f64::INFINITY;
            for i in 0..fan.len() {
                for j in (i + 1)..all.len() {
                    let (bi, pi) = &all[i];
                    let (bj, pj) = &all[j];
                    let dx = (bi.u_min - bj.u_max).max(bj.u_min - bi.u_max).max(0.);
                    let dy = (bi.v_min - bj.v_max).max(bj.v_min - bi.v_max).max(0.);
                    if dx * dx + dy * dy >= min_gap * min_gap {
                        continue;
                    }
                    for &p in pi {
                        min_gap = min_gap.min(dist_to_poly_edges2(pj, p));
                    }
                    for &p in pj {
                        min_gap = min_gap.min(dist_to_poly_edges2(pi, p));
                    }
                }
            }
            assert!(
                min_gap >= web - 0.05,
                "fountain rings={rings}: min_gap={min_gap:.3} < web={web}"
            );
        }
    }

    #[test]
    fn plume_seigaiha_unit_cell_has_exact_arcs_symmetry_and_web_clearance() {
        let size = 6.0;
        let web = 1.5;
        for rings in 2..=6 {
            let w = plume_half_width(size, web, rings);
            let h = w * PLUME_RATIO;
            let even = plume_cells(w, web, rings, 0., false);
            let odd = plume_cells(w, web, rings, 0., true);
            assert_eq!(even.len(), rings, "rings={rings}");
            assert_eq!(odd.len(), rings, "rings={rings}");
            for c in even.iter().chain(&odd) {
                assert_eq!(c.arc_outline.len(), 4);
                assert!(poly_area2(&c.vertices) > 0.2);
                assert!(cell_area(c) > 0.2);
                assert!(
                    c.arc_outline.iter().all(|(_, b)| b.abs() <= 1. + 1e-6),
                    "bulges stay within 180 deg"
                );
            }
            // Exact 180-degree rotational symmetry inside each plume (`k` <-> `rings - 1 - k`).
            for k in 0..rings {
                let a = &even[k];
                let b = &even[rings - 1 - k];
                assert!(
                    (cell_area(a) - cell_area(b)).abs() < 1e-4,
                    "rings={rings} k={k}: area {} vs {}",
                    cell_area(a),
                    cell_area(b)
                );
                assert!((a.center[0] + b.center[0]).abs() < 1e-4);
                assert!((a.center[1] + b.center[1]).abs() < 1e-4);
            }
            // Exact X-mirror between even and odd rows.
            for k in 0..rings {
                assert!((even[k].center[0] + odd[k].center[0]).abs() < 1e-6);
                assert!((even[k].center[1] - odd[k].center[1]).abs() < 1e-6);
                assert!((cell_area(&even[k]) - cell_area(&odd[k])).abs() < 1e-6);
            }
            // Verify minimum rib clearance >= web across the 3x3 staggered mirrored neighborhood.
            let mut all = Vec::new();
            for row in -1..=1 {
                let is_odd = row & 1 != 0;
                let sh = if is_odd { w } else { 0. };
                let src = if is_odd { &odd } else { &even };
                for col in -1..=1 {
                    let ox = col as f64 * 2. * w + sh;
                    let oy = row as f64 * h;
                    for c in src {
                        let pts: Vec<Vec2> =
                            c.vertices.iter().map(|&[x, y]| [ox + x, oy + y]).collect();
                        all.push((bounds(&pts), pts));
                    }
                }
            }
            let c0 = 4 * rings;
            let mut min_gap = f64::INFINITY;
            for i in c0..(c0 + rings) {
                for j in 0..all.len() {
                    if i == j {
                        continue;
                    }
                    let (bi, pi) = &all[i];
                    let (bj, pj) = &all[j];
                    let dx = (bi.u_min - bj.u_max).max(bj.u_min - bi.u_max).max(0.);
                    let dy = (bi.v_min - bj.v_max).max(bj.v_min - bi.v_max).max(0.);
                    if dx * dx + dy * dy >= min_gap * min_gap {
                        continue;
                    }
                    for &p in pi {
                        min_gap = min_gap.min(dist_to_poly_edges2(pj, p));
                    }
                    for &p in pj {
                        min_gap = min_gap.min(dist_to_poly_edges2(pi, p));
                    }
                }
            }
            assert!(
                min_gap >= web - 0.05,
                "plume rings={rings}: min_gap={min_gap:.3} < web={web}"
            );
        }
    }
}
