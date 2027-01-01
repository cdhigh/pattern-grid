//! Slot Weave & Slot Lattice (four-arc oval tessellations):
//! - Weave: alternating ±45° C¹-tangent four-arc ovals arranged in a `pgg` herringbone
//!   checkerboard (`2S × 2S` unit cell) with exact constant rib width `web` and
//!   exact concentric concave-arc interstitial diamond pockets.
//! - Lattice: orthogonal 0°/90° C¹-tangent four-arc ovals on the edges of an `L × L`
//!   square grid (`p4m` / D₄ symmetry) framing large concave cushion squares and
//!   small 4-pointed concave node stars with exact concentric rib width `web`.
use super::*;

type ArcSeg = (Vec2, Vec2, f64, f64); // (start, center, radius, sweep)

/// Half unit-cell pitch `S` for Slot Weave of oval width `size`, aspect `ratio`, and rib `web`.
/// Sets the center-to-center distance `S√2` between adjacent ±45° ovals to `A_in + B_in + web`,
/// so every end-to-flank junction and every oval-to-pocket wall has exact uniform width `web`.
#[inline]
pub(super) fn spacing(size: f64, ratio: f64, web: f64) -> f64 {
    let r = ratio.max(1.0);
    (0.5 * size * (1. + r) + web) * FRAC_1_SQRT_2
}

/// Invert `spacing(size, ratio, web) = s` so seamless 360° wraps preserve exact rib width `web`.
#[inline]
fn invert_size(s: f64, ratio: f64, web: f64) -> f64 {
    let r = ratio.max(1.0);
    2. * (s * SQRT_2 - web) / (1. + r)
}

/// Equal-slope C¹-tangent four-center oval parameters `(c_e, r_e, c_f, r_f, theta)`
/// for semi-major axis `a >= b > 0`:
/// - End-cap circles at `(±c_e, 0)` with radius `r_e = a - c_e`
/// - Flank circles at `(0, ∓c_f)` with radius `r_f = b + c_f`
/// - Internal tangency along angle `±theta = ±atan2(a, b)` where `r_f - r_e = hypot(c_e, c_f)`.
fn four_arc_params(a: f64, b: f64) -> (f64, f64, f64, f64, f64) {
    if a <= b + 1e-6 {
        return (0., b, 0., b, PI * 0.25);
    }
    let d = a.hypot(b);
    let t = (a - b) / (a + b - d);
    let c_e = b * t;
    let c_f = a * t;
    let r_e = a - c_e;
    let r_f = b + c_f;
    let theta = a.atan2(b);
    (c_e, r_e, c_f, r_f, theta)
}

fn circle_intersect(c1: Vec2, r1: f64, c2: Vec2, r2: f64) -> Option<(Vec2, Vec2)> {
    let dx = c2[0] - c1[0];
    let dy = c2[1] - c1[1];
    let d = dx.hypot(dy);
    if d <= 1e-9 || d >= r1 + r2 - 1e-9 || d <= (r1 - r2).abs() + 1e-9 {
        return None;
    }
    let a = (r1 * r1 - r2 * r2 + d * d) / (2. * d);
    let h = (r1 * r1 - a * a).max(0.).sqrt();
    let xm = c1[0] + a * dx / d;
    let ym = c1[1] + a * dy / d;
    let rx = -dy * h / d;
    let ry = dx * h / d;
    Some(([xm + rx, ym + ry], [xm - rx, ym - ry]))
}

fn arc_sweep(c: Vec2, p0: Vec2, p1: Vec2, ccw: bool) -> f64 {
    let a0 = (p0[1] - c[1]).atan2(p0[0] - c[0]);
    let a1 = (p1[1] - c[1]).atan2(p1[0] - c[0]);
    let mut sw = (a1 - a0).rem_euclid(TAU);
    if !ccw {
        sw -= TAU;
    }
    sw
}

fn sample_arcs(segs: &[ArcSeg], offset: Vec2, grid_rad: f64) -> (Vec<(Vec2, f64)>, Vec<Vec2>) {
    let map = |p: Vec2| rot2(add2(offset, p), grid_rad);
    let mut arc_outline = Vec::with_capacity(segs.len());
    let mut vertices = Vec::with_capacity(segs.len() * 6);
    for &(start, center, radius, sweep) in segs {
        arc_outline.push((map(start), (sweep * 0.25).tan()));
        let a0 = (start[1] - center[1]).atan2(start[0] - center[0]);
        let steps = ((sweep.abs() / (PI / 10.)).ceil() as usize).clamp(2, 16);
        for i in 0..steps {
            let (s, c) = (a0 + sweep * i as f64 / steps as f64).sin_cos();
            vertices.push(map([center[0] + radius * c, center[1] + radius * s]));
        }
    }
    (arc_outline, vertices)
}

#[allow(clippy::too_many_arguments)]
fn make_oval(
    center_local: Vec2,
    oval_rad: f64,
    a_in: f64,
    b_in: f64,
    c_e: f64,
    r_e: f64,
    c_f: f64,
    r_f: f64,
    theta: f64,
    grid_rad: f64,
) -> Option<CellCandidate> {
    if b_in < 0.08 {
        return None;
    }
    let center = rot2(center_local, grid_rad);
    if a_in <= b_in + 1e-4 {
        return Some(CellCandidate {
            kind: CellKind::Circle,
            center,
            diameter: 2. * b_in,
            outer_radius: b_in,
            check_points: circle_check_points(center, b_in, 16),
            ..Default::default()
        });
    }
    let (st, ct) = theta.sin_cos();
    let p_ne = [c_e + r_e * ct, r_e * st];
    let p_nw = [-p_ne[0], p_ne[1]];
    let p_sw = [-p_ne[0], -p_ne[1]];
    let p_se = [p_ne[0], -p_ne[1]];
    let sw_end = 2. * theta;
    let sw_flank = PI - 2. * theta;
    if sw_end <= 1e-4 || sw_flank <= 1e-4 {
        return None;
    }
    let xf = |p: Vec2| rot2(p, oval_rad);
    let segs: [ArcSeg; 4] = [
        (xf(p_se), xf([c_e, 0.]), r_e, sw_end),
        (xf(p_ne), xf([0., -c_f]), r_f, sw_flank),
        (xf(p_nw), xf([-c_e, 0.]), r_e, sw_end),
        (xf(p_sw), xf([0., c_f]), r_f, sw_flank),
    ];
    let (arc_outline, vertices) = sample_arcs(&segs, center_local, grid_rad);
    if poly_area2(&vertices) < 0.04 {
        return None;
    }
    Some(CellCandidate {
        kind: CellKind::FreePoly,
        center,
        diameter: 2. * b_in,
        outer_radius: a_in,
        vertices,
        arc_outline,
        ..Default::default()
    })
}

/// Build the C₄-symmetric concave interstitial diamond pocket `P1` at `(0, 0)` and
/// its mirrored partner `P2` at `(s, s)`.
#[allow(clippy::too_many_arguments)]
fn make_pockets(
    s: f64,
    c_e: f64,
    r_e_out: f64,
    c_f: f64,
    r_f_out: f64,
    theta: f64,
    grid_rad: f64,
) -> Vec<CellCandidate> {
    let ang_w = -PI * 0.25;
    let ang_n = PI * 0.25;
    let w_ctr = [-s, 0.];
    let n_ctr = [0., s];
    let w_flank_c = add2(w_ctr, rot2([0., -c_f], ang_w));
    let w_end_c = add2(w_ctr, rot2([c_e, 0.], ang_w));
    let n_lend_c = add2(n_ctr, rot2([-c_e, 0.], ang_n));

    let (st, ct) = theta.sin_cos();
    let t_w_loc = [c_e + r_e_out * ct, r_e_out * st];
    let t_w = add2(w_ctr, rot2(t_w_loc, ang_w));

    // Check clearance at the pocket center `(0, 0)` against the West outer oval.
    let u0 = s * FRAC_1_SQRT_2;
    let clear_half = if u0 <= t_w_loc[0] {
        len2(w_flank_c) - r_f_out
    } else {
        len2(w_end_c) - r_e_out
    };
    if clear_half <= 0.1 {
        return vec![];
    }

    let Some((h0, h1)) = circle_intersect(w_flank_c, r_f_out, n_lend_c, r_e_out) else {
        return vec![];
    };
    let q_nw = if dist_sq2(h0, [0., 0.]) <= dist_sq2(h1, [0., 0.]) {
        h0
    } else {
        h1
    };
    if q_nw[0] >= -1e-4 || q_nw[1] <= 1e-4 {
        return vec![];
    }
    // Exact C₄ partner on the SW corner of the pocket.
    let q_sw = [-q_nw[1], q_nw[0]];

    let q_nw_loc = rot2(sub2(q_nw, w_ctr), -ang_w);
    let q_sw_loc = rot2(sub2(q_sw, w_ctr), -ang_w);
    if q_nw_loc[0] >= q_sw_loc[0] - 1e-4 {
        return vec![];
    }

    let mut side: Vec<ArcSeg> = Vec::with_capacity(2);
    let has_flank = q_nw_loc[0] < t_w_loc[0] - 1e-3;
    let has_end = q_sw_loc[0] > t_w_loc[0] + 1e-3;
    if has_flank && has_end {
        let s_f = arc_sweep(w_flank_c, q_nw, t_w, false);
        let s_e = arc_sweep(w_end_c, t_w, q_sw, false);
        if s_f < -1e-4 && s_e < -1e-4 {
            side.push((q_nw, w_flank_c, r_f_out, s_f));
            side.push((t_w, w_end_c, r_e_out, s_e));
        } else if s_f < -1e-4 {
            let sw = arc_sweep(w_flank_c, q_nw, q_sw, false);
            if sw >= -1e-4 {
                return vec![];
            }
            side.push((q_nw, w_flank_c, r_f_out, sw));
        } else if s_e < -1e-4 {
            let sw = arc_sweep(w_end_c, q_nw, q_sw, false);
            if sw >= -1e-4 {
                return vec![];
            }
            side.push((q_nw, w_end_c, r_e_out, sw));
        } else {
            return vec![];
        }
    } else if has_flank {
        let sw = arc_sweep(w_flank_c, q_nw, q_sw, false);
        if sw >= -1e-4 {
            return vec![];
        }
        side.push((q_nw, w_flank_c, r_f_out, sw));
    } else {
        let sw = arc_sweep(w_end_c, q_nw, q_sw, false);
        if sw >= -1e-4 {
            return vec![];
        }
        side.push((q_nw, w_end_c, r_e_out, sw));
    }

    let rot90 = |[x, y]: Vec2, k: usize| match k & 3 {
        0 => [x, y],
        1 => [-y, x],
        2 => [-x, -y],
        _ => [y, -x],
    };
    let mut segs_p1 = Vec::with_capacity(side.len() * 4);
    for k in 0..4 {
        for &(start, ctr, rad, sw) in &side {
            segs_p1.push((rot90(start, k), rot90(ctr, k), rad, sw));
        }
    }

    let (arc_p1, verts_p1) = sample_arcs(&segs_p1, [0., 0.], grid_rad);
    if poly_area2(&verts_p1) < 0.05 {
        return vec![];
    }

    // Mirror across `x = 0` and reverse loop order to keep CCW orientation and CW concave arcs.
    let mirror = |[x, y]: Vec2| [-x, y];
    let n = segs_p1.len();
    let mut segs_p2 = Vec::with_capacity(n);
    for i in (0..n).rev() {
        let (_, ctr, rad, sw) = segs_p1[i];
        let end_pt = segs_p1[(i + 1) % n].0;
        segs_p2.push((mirror(end_pt), mirror(ctr), rad, sw));
    }
    let (arc_p2, verts_p2) = sample_arcs(&segs_p2, [s, s], grid_rad);

    let c_p1 = [0., 0.];
    let c_p2 = rot2([s, s], grid_rad);
    vec![
        CellCandidate {
            kind: CellKind::FreePoly,
            center: c_p1,
            diameter: 2. * clear_half,
            outer_radius: radius_sq(&verts_p1, c_p1).sqrt(),
            vertices: verts_p1,
            arc_outline: arc_p1,
            ..Default::default()
        },
        CellCandidate {
            kind: CellKind::FreePoly,
            center: c_p2,
            diameter: 2. * clear_half,
            outer_radius: radius_sq(&verts_p2, c_p2).sqrt(),
            vertices: verts_p2,
            arc_outline: arc_p2,
            ..Default::default()
        },
    ]
}

/// Build the openings owned by one Slot Weave `2S × 2S` unit cell:
/// - 1 `-45°` (`\`) four-arc oval at `(S, 0)`
/// - 1 `+45°` (`/`) four-arc oval at `(0, S)`
/// - up to 2 C₄-symmetric concave interstitial diamond pockets at `(0, 0)` and `(S, S)`.
pub(super) fn cells(s: f64, ratio: f64, web: f64, angle_deg: f64) -> Vec<CellCandidate> {
    let r = ratio.max(1.0);
    let eff_size = invert_size(s, r, web);
    if eff_size < 0.2 {
        return vec![];
    }
    let b_in = 0.5 * eff_size;
    let a_in = b_in * r;
    let (c_e, r_e_in, c_f, r_f_in, theta) = four_arc_params(a_in, b_in);
    let r_e_out = r_e_in + web;
    let r_f_out = r_f_in + web;
    let grid_rad = radians(angle_deg);

    let mut out = Vec::with_capacity(4);
    if let Some(ov_bs) = make_oval(
        [s, 0.],
        -PI * 0.25,
        a_in,
        b_in,
        c_e,
        r_e_in,
        c_f,
        r_f_in,
        theta,
        grid_rad,
    ) {
        out.push(ov_bs);
    }
    if let Some(ov_fs) = make_oval(
        [0., s],
        PI * 0.25,
        a_in,
        b_in,
        c_e,
        r_e_in,
        c_f,
        r_f_in,
        theta,
        grid_rad,
    ) {
        out.push(ov_fs);
    }
    out.extend(make_pockets(s, c_e, r_e_out, c_f, r_f_out, theta, grid_rad));
    out
}

const LATTICE_K_W: f64 = 1.45;

/// Square grid pitch `L` for Slot Lattice of oval width `size`, aspect `ratio`, and rib `web`.
/// Sets the diagonal end-cap shoulder spacing to `2 * r_e_in + 1.45 * web` so the node star
/// stays cleanly open across all aspect ratios with finite-angle corners and exact `web` ribs.
#[inline]
pub(super) fn lattice_spacing(size: f64, ratio: f64, web: f64) -> f64 {
    let r = ratio.max(1.0);
    let (c_e_hat, r_e_hat, _, _, _) = four_arc_params(r, 1.0);
    size * (c_e_hat + SQRT_2 * r_e_hat) + SQRT_2 * LATTICE_K_W * web
}

/// Invert `lattice_spacing(size, ratio, web) = l` so seamless 360° wraps preserve exact `web`.
#[inline]
fn invert_lattice_size(l: f64, ratio: f64, web: f64) -> f64 {
    let r = ratio.max(1.0);
    let (c_e_hat, r_e_hat, _, _, _) = four_arc_params(r, 1.0);
    (l - SQRT_2 * LATTICE_K_W * web) / (c_e_hat + SQRT_2 * r_e_hat)
}

#[allow(clippy::too_many_arguments)]
fn make_lattice_cushion(
    half_l: f64,
    b_in: f64,
    web: f64,
    c_e: f64,
    r_e_out: f64,
    c_f: f64,
    r_f_out: f64,
    theta: f64,
    grid_rad: f64,
) -> Option<CellCandidate> {
    let clear_half = half_l - b_in - web;
    if clear_half <= 0.1 {
        return None;
    }
    let (st, ct) = theta.sin_cos();
    let t_se = [c_e + r_e_out * ct, half_l - r_e_out * st];
    let t_sw = [-t_se[0], t_se[1]];
    let flank_c = [0., half_l + c_f];
    let end_r_c = [c_e, half_l];
    let end_l_c = [-c_e, half_l];

    let mut side: Vec<ArcSeg> = Vec::with_capacity(3);
    if t_se[1] > t_se[0] + 1e-3 {
        let d = half_l - c_e;
        let disc = 2. * r_e_out * r_e_out - d * d;
        if disc <= 1e-9 {
            return None;
        }
        let k_ne = 0.5 * (c_e + half_l - disc.sqrt());
        if k_ne <= 0.05 {
            return None;
        }
        let q_ne = [k_ne, k_ne];
        let q_nw = [-k_ne, k_ne];
        let s_r = arc_sweep(end_r_c, q_ne, t_se, false);
        let s_f = arc_sweep(flank_c, t_se, t_sw, false);
        let s_l = arc_sweep(end_l_c, t_sw, q_nw, false);
        if s_r >= -1e-4 || s_f >= -1e-4 || s_l >= -1e-4 {
            return None;
        }
        side.push((q_ne, end_r_c, r_e_out, s_r));
        side.push((t_se, flank_c, r_f_out, s_f));
        side.push((t_sw, end_l_c, r_e_out, s_l));
    } else {
        let yc = half_l + c_f;
        let disc = 2. * r_f_out * r_f_out - yc * yc;
        if disc <= 1e-9 {
            return None;
        }
        let k_ne = 0.5 * (yc - disc.sqrt());
        if k_ne <= 0.05 {
            return None;
        }
        let q_ne = [k_ne, k_ne];
        let q_nw = [-k_ne, k_ne];
        let s_f = arc_sweep(flank_c, q_ne, q_nw, false);
        if s_f >= -1e-4 {
            return None;
        }
        side.push((q_ne, flank_c, r_f_out, s_f));
    }

    let rot90 = |[x, y]: Vec2, k: usize| match k & 3 {
        0 => [x, y],
        1 => [-y, x],
        2 => [-x, -y],
        _ => [y, -x],
    };
    let mut segs = Vec::with_capacity(side.len() * 4);
    for k in 0..4 {
        for &(start, ctr, rad, sw) in &side {
            segs.push((rot90(start, k), rot90(ctr, k), rad, sw));
        }
    }
    let (arc_outline, vertices) = sample_arcs(&segs, [0., 0.], grid_rad);
    if poly_area2(&vertices) < 0.05 {
        return None;
    }
    Some(CellCandidate {
        kind: CellKind::FreePoly,
        center: [0., 0.],
        diameter: 2. * clear_half,
        outer_radius: radius_sq(&vertices, [0., 0.]).sqrt(),
        vertices,
        arc_outline,
        ..Default::default()
    })
}

fn make_lattice_star(half_l: f64, c_e: f64, r_e_out: f64, grid_rad: f64) -> Option<CellCandidate> {
    let d = half_l - c_e;
    let clear_half = d - r_e_out;
    let disc = 2. * r_e_out * r_e_out - d * d;
    if clear_half <= 0.1 || disc <= 1e-9 {
        return None;
    }
    let k_s = 0.5 * (d - disc.sqrt());
    if k_s <= 0.05 {
        return None;
    }
    let sw = arc_sweep([d, 0.], [k_s, -k_s], [k_s, k_s], false);
    if sw >= -1e-4 {
        return None;
    }
    let rot90 = |[x, y]: Vec2, k: usize| match k & 3 {
        0 => [x, y],
        1 => [-y, x],
        2 => [-x, -y],
        _ => [y, -x],
    };
    let mut segs = Vec::with_capacity(4);
    for k in 0..4 {
        segs.push((rot90([k_s, -k_s], k), rot90([d, 0.], k), r_e_out, sw));
    }
    let offset = [half_l, half_l];
    let (arc_outline, vertices) = sample_arcs(&segs, offset, grid_rad);
    if poly_area2(&vertices) < 0.04 {
        return None;
    }
    let center = rot2(offset, grid_rad);
    Some(CellCandidate {
        kind: CellKind::FreePoly,
        center,
        diameter: 2. * clear_half,
        outer_radius: radius_sq(&vertices, center).sqrt(),
        vertices,
        arc_outline,
        ..Default::default()
    })
}

/// Build the openings owned by one Slot Lattice `L × L` square unit cell:
/// - 1 horizontal (`0°`) four-arc oval at `(0, L/2)`
/// - 1 vertical (`90°`) four-arc oval at `(L/2, 0)`
/// - 1 large D₄ concave cushion square at `(0, 0)`
/// - up to 1 small D₄ 4-pointed concave node star at `(L/2, L/2)`.
pub(super) fn lattice_cells(l: f64, ratio: f64, web: f64, angle_deg: f64) -> Vec<CellCandidate> {
    let r = ratio.max(1.0);
    let eff_size = invert_lattice_size(l, r, web);
    if eff_size < 0.2 {
        return vec![];
    }
    let half_l = 0.5 * l;
    let b_in = 0.5 * eff_size;
    let a_in = b_in * r;
    let (c_e, r_e_in, c_f, r_f_in, theta) = four_arc_params(a_in, b_in);
    let r_e_out = r_e_in + web;
    let r_f_out = r_f_in + web;
    let grid_rad = radians(angle_deg);

    let mut out = Vec::with_capacity(4);
    if let Some(ov_h) = make_oval(
        [0., half_l],
        0.,
        a_in,
        b_in,
        c_e,
        r_e_in,
        c_f,
        r_f_in,
        theta,
        grid_rad,
    ) {
        out.push(ov_h);
    }
    if let Some(ov_v) = make_oval(
        [half_l, 0.],
        PI * 0.5,
        a_in,
        b_in,
        c_e,
        r_e_in,
        c_f,
        r_f_in,
        theta,
        grid_rad,
    ) {
        out.push(ov_v);
    }
    if let Some(cushion) = make_lattice_cushion(
        half_l, b_in, web, c_e, r_e_out, c_f, r_f_out, theta, grid_rad,
    ) {
        out.push(cushion);
    }
    if let Some(star) = make_lattice_star(half_l, c_e, r_e_out, grid_rad) {
        out.push(star);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_cell_has_exact_arcs_constant_web_and_invertible_spacing() {
        for (size, ratio, web) in [
            (6.0, 2.0, 1.5),
            (6.0, 2.5, 1.5),
            (6.0, 1.5, 1.0),
            (6.0, 4.0, 1.5),
            (6.0, 8.0, 1.5),
            (6.0, 1.0, 1.0),
        ] {
            let s = spacing(size, ratio, web);
            assert!((invert_size(s, ratio, web) - size).abs() < 1e-12);

            let unit = cells(s, ratio, web, 0.);
            assert_eq!(unit.len(), 4, "size={size}, ratio={ratio}, web={web}");
            for c in &unit {
                assert!(cell_area(c) > 0.);
                if c.kind != CellKind::Circle {
                    assert!(poly_area2(&c.vertices) > 0.);
                    assert!(point_in_poly2(&c.vertices, c.center));
                    assert!(!c.arc_outline.is_empty());
                }
            }
            // Concave pockets have all-negative bulges.
            for p in &unit[2..] {
                assert!(
                    p.arc_outline.iter().all(|&(_, b)| b < 0.),
                    "expected concave arcs for ratio={ratio}"
                );
            }
            // Exact radial rib width `web` between oval end-cap and pocket arc around West end-cap center.
            let b_in = 0.5 * size;
            let a_in = b_in * ratio;
            let (c_e, r_e_in, _, _, _) = four_arc_params(a_in, b_in);
            let w_end_c = add2([-s, 0.], rot2([c_e, 0.], -PI * 0.25));
            let p1 = &unit[2];
            let p_end_pt = if p1.arc_outline.len() == 8 {
                p1.arc_outline[1].0
            } else {
                p1.arc_outline[0].0
            };
            let r_p = len2(sub2(p_end_pt, w_end_c));
            assert!(
                ((r_p - r_e_in) - web).abs() < 1e-9,
                "ratio={ratio}: radial rib {} vs {web}",
                r_p - r_e_in
            );
            // Exact rib width `web` between adjacent `\` tip and `/` flank along the -45 deg axis.
            let gap = s * SQRT_2 - (a_in + b_in);
            assert!((gap - web).abs() < 1e-9);
        }

        // Large web relative to circle size (`ratio = 1.0`) collapses pockets cleanly -> 2 circles only.
        let tight = cells(spacing(1.5, 1.0, 2.0), 1.0, 2.0, 0.);
        assert_eq!(tight.len(), 2);
        assert!(tight.iter().all(|c| c.kind == CellKind::Circle));
    }

    #[test]
    fn lattice_unit_cell_has_exact_arcs_constant_web_and_invertible_spacing() {
        for (size, ratio, web) in [
            (6.0, 2.0, 1.5),
            (6.0, 2.5, 1.5),
            (6.0, 1.5, 1.0),
            (6.0, 4.0, 1.5),
            (6.0, 8.0, 1.5),
            (6.0, 1.0, 1.5),
        ] {
            let l = lattice_spacing(size, ratio, web);
            assert!((invert_lattice_size(l, ratio, web) - size).abs() < 1e-12);

            let unit = lattice_cells(l, ratio, web, 0.);
            assert_eq!(unit.len(), 4, "size={size}, ratio={ratio}, web={web}");
            for c in &unit {
                assert!(cell_area(c) > 0.);
                if c.kind != CellKind::Circle {
                    assert!(poly_area2(&c.vertices) > 0.);
                    assert!(point_in_poly2(&c.vertices, c.center));
                    assert!(!c.arc_outline.is_empty());
                }
            }
            let cushion = &unit[2];
            let star = &unit[3];
            assert!(cushion.arc_outline.len() == 4 || cushion.arc_outline.len() == 12);
            assert_eq!(star.arc_outline.len(), 4);
            assert!(cushion.arc_outline.iter().all(|&(_, b)| b < 0.));
            assert!(star.arc_outline.iter().all(|&(_, b)| b < 0.));

            // Exact radial rib width `web` between top oval flank and cushion top midpoint.
            let b_in = 0.5 * size;
            let a_in = b_in * ratio;
            let (c_e, r_e_in, c_f, r_f_in, _) = four_arc_params(a_in, b_in);
            let flank_c = [0., 0.5 * l + c_f];
            let cushion_flank_pt = if cushion.arc_outline.len() == 12 {
                cushion.arc_outline[1].0
            } else {
                cushion.arc_outline[0].0
            };
            let r_cush = len2(sub2(cushion_flank_pt, flank_c));
            assert!(
                ((r_cush - r_f_in) - web).abs() < 1e-9,
                "ratio={ratio}: cushion rib {} vs {web}",
                r_cush - r_f_in
            );
            // Exact radial rib width `web` between end cap and node star around `(half_l + d, half_l)`.
            let d = 0.5 * l - c_e;
            let r_star = len2(sub2(star.arc_outline[0].0, [0.5 * l + d, 0.5 * l]));
            assert!(
                ((r_star - r_e_in) - web).abs() < 1e-9,
                "ratio={ratio}: star rib {} vs {web}",
                r_star - r_e_in
            );
        }
    }
}
