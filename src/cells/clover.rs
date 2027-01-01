//! Clover Lattice (十字海棠格), Clover Petal, Clover Blossom, Clover Moroccan & Clover Rosette:
//! - Lattice: square cross grid bars passing through the centers of checkerboard
//!   clovers with exact circular-arc outlines and uniform rib width `web`.
//! - Petal: 2×2 four-petal teardrop clovers around a `+` cross with interstitial
//!   four-pointed concave stars and uniform rib width `web`.
//! - Blossom: checkerboard alternating 0° (`+`) and 45° (`×`) four-leaf clovers
//!   with 2-corner-rounded exact circular-arc leaves and exact uniform `web`.
//! - Moroccan: pointed four-lobe ogee clovers alternating with circular ring hubs
//!   and concentric concave diamond/star openings on a checkerboard lattice.
//! - Rosette: square-framed breeze-block rosette with a central circular oculus,
//!   four pointed edge arches crossing the grid bars perpendicularly, and four
//!   concave-sided corner pockets with exact uniform rib width `web`.
use super::*;

type Seg = (Vec2, Option<(Vec2, f64, f64)>);

/// Square grid pitch `S` for a Lattice clover of inner diameter `size` and rib width `web`.
/// Sets the diagonal waist between opposite clover outer cusps to `r_in = size / 4`.
#[inline]
pub(super) fn spacing(size: f64, web: f64) -> f64 {
    let r_in = size * 0.25;
    let r_out = r_in + web;
    let k_out = 0.5 * (r_in + (2. * r_out * r_out - r_in * r_in).max(0.).sqrt());
    2. * k_out + r_in * FRAC_1_SQRT_2
}

/// Invert `spacing(4 * r_in, web) = s` so seamless 360° wraps preserve exact rib width `web`.
fn solve_r_in(s: f64, web: f64) -> Option<f64> {
    let a = 1. + FRAC_1_SQRT_2;
    let q = a * a - 1.;
    let b = a * s + 2. * web;
    let c = s * s - 2. * web * web;
    let disc = b * b - q * c;
    if disc < 0. {
        return None;
    }
    let r_in = (b - disc.sqrt()) / q;
    (r_in.is_finite() && r_in > 0.).then_some(r_in)
}

fn sample_segments(segs: &[Seg], rad: f64) -> (Vec<(Vec2, f64)>, Vec<Vec2>) {
    let map = |p: Vec2| rot2(p, rad);
    let mut arc_outline = Vec::with_capacity(segs.len());
    let mut vertices = Vec::with_capacity(segs.len() * 6);
    for &(start, arc) in segs {
        if let Some((center, radius, sweep)) = arc {
            arc_outline.push((map(start), (sweep * 0.25).tan()));
            let a0 = (start[1] - center[1]).atan2(start[0] - center[0]);
            let steps = ((sweep.abs() / (PI / 10.)).ceil() as usize).clamp(2, 16);
            for i in 0..steps {
                let (s, c) = (a0 + sweep * i as f64 / steps as f64).sin_cos();
                vertices.push(map([center[0] + radius * c, center[1] + radius * s]));
            }
        } else {
            arc_outline.push((map(start), 0.0));
            vertices.push(map(start));
        }
    }
    (arc_outline, vertices)
}

fn make_quarter(r_in: f64, hw: f64, rad: f64) -> Option<CellCandidate> {
    if r_in <= hw + 0.05 {
        return None;
    }
    let dx_in = (r_in * r_in - hw * hw).sqrt();
    let sweep = PI * 0.5 - hw.atan2(dx_in);
    if sweep <= 1e-4 {
        return None;
    }
    let segs: [Seg; 4] = [
        ([hw, hw], None),
        ([r_in + dx_in, hw], Some(([r_in, 0.], r_in, sweep))),
        ([r_in, r_in], Some(([0., r_in], r_in, sweep))),
        ([hw, r_in + dx_in], None),
    ];
    let (arc_outline, vertices) = sample_segments(&segs, rad);
    let mid = 0.5 * (hw + r_in);
    let center = rot2([mid, mid], rad);
    Some(CellCandidate {
        kind: CellKind::FreePoly,
        center,
        diameter: 2. * (r_in - hw),
        outer_radius: radius_sq(&vertices, center).sqrt(),
        vertices,
        arc_outline,
        ..Default::default()
    })
}

fn make_diagonal(s: f64, r_in: f64, web: f64, rad: f64) -> Option<CellCandidate> {
    let hw = 0.5 * web;
    let r_out = r_in + web;
    let dx_out_sq = r_out * r_out - hw * hw;
    let k_sq = 2. * r_out * r_out - r_in * r_in;
    if dx_out_sq <= 0. || k_sq <= 0. {
        return None;
    }
    let dx_out = dx_out_sq.sqrt();
    let x_out = r_in + dx_out;
    let k_out = 0.5 * (r_in + k_sq.sqrt());
    let gap_bar = (s - hw) - x_out;
    let gap_diag = (s - 2. * k_out) * SQRT_2;
    if gap_bar <= 0.05 || gap_diag <= 0.05 {
        return None;
    }
    let sweep = -(k_out.atan2(k_out - r_in) - hw.atan2(dx_out));
    if sweep >= -1e-4 {
        return None;
    }
    let segs: [Seg; 8] = [
        ([s - hw, hw], None),
        ([s - hw, s - x_out], Some(([s, s - r_in], r_out, sweep))),
        ([s - k_out, s - k_out], Some(([s - r_in, s], r_out, sweep))),
        ([s - x_out, s - hw], None),
        ([hw, s - hw], None),
        ([hw, x_out], Some(([0., r_in], r_out, sweep))),
        ([k_out, k_out], Some(([r_in, 0.], r_out, sweep))),
        ([x_out, hw], None),
    ];
    let (arc_outline, vertices) = sample_segments(&segs, rad);
    let center = rot2([0.5 * s, 0.5 * s], rad);
    Some(CellCandidate {
        kind: CellKind::FreePoly,
        center,
        diameter: gap_diag,
        outer_radius: radius_sq(&vertices, center).sqrt(),
        vertices,
        arc_outline,
        ..Default::default()
    })
}

/// Build the 6 openings owned by one Clover Lattice unit cell of grid spacing `s`.
pub(super) fn cells(s: f64, web: f64, angle_deg: f64) -> Vec<CellCandidate> {
    let Some(r_in) = solve_r_in(s, web) else {
        return vec![];
    };
    let hw = 0.5 * web;
    if r_in <= hw + 0.05 {
        return vec![];
    }
    let rad = radians(angle_deg);
    let mut out = Vec::with_capacity(6);
    for k in 0..4 {
        if let Some(q) = make_quarter(r_in, hw, rad + k as f64 * (PI * 0.5)) {
            out.push(q);
        }
    }
    for k in 0..2 {
        if let Some(d) = make_diagonal(s, r_in, web, rad + k as f64 * (PI * 0.5)) {
            out.push(d);
        }
    }
    out
}

fn make_petal(p: f64, hw: f64, rad: f64) -> Option<CellCandidate> {
    let half_p = 0.5 * p;
    let r = half_p - hw;
    if r < 0.1 {
        return None;
    }
    let segs: [Seg; 5] = [
        ([hw, hw], None),
        ([half_p, hw], Some(([half_p, half_p], r, PI * 0.5))),
        ([p - hw, half_p], Some(([half_p, half_p], r, PI * 0.5))),
        ([half_p, p - hw], Some(([half_p, half_p], r, PI * 0.5))),
        ([hw, half_p], None),
    ];
    let (arc_outline, vertices) = sample_segments(&segs, rad);
    let center = rot2([half_p, half_p], rad);
    Some(CellCandidate {
        kind: CellKind::FreePoly,
        center,
        diameter: 2. * r,
        outer_radius: radius_sq(&vertices, center).sqrt(),
        vertices,
        arc_outline,
        ..Default::default()
    })
}

fn make_petal_star(p: f64, hw: f64, offset: Vec2, rad: f64) -> Option<CellCandidate> {
    let half_p = 0.5 * p;
    let r_out = half_p + hw;
    let star_diam = p * SQRT_2 - 2. * r_out;
    let dy_sq = r_out * r_out - half_p * half_p;
    if star_diam < 0.25 || dy_sq <= 0. {
        return None;
    }
    let dy = dy_sq.sqrt();
    let tip = half_p - dy;
    if tip < 0.15 {
        return None;
    }
    let sweep = -(PI * 0.5 - 2. * dy.atan2(half_p));
    if sweep >= -1e-4 {
        return None;
    }
    let [ox, oy] = offset;
    let segs: [Seg; 4] = [
        (
            [ox + tip, oy],
            Some(([ox + half_p, oy + half_p], r_out, sweep)),
        ),
        (
            [ox, oy + tip],
            Some(([ox - half_p, oy + half_p], r_out, sweep)),
        ),
        (
            [ox - tip, oy],
            Some(([ox - half_p, oy - half_p], r_out, sweep)),
        ),
        (
            [ox, oy - tip],
            Some(([ox + half_p, oy - half_p], r_out, sweep)),
        ),
    ];
    let (arc_outline, vertices) = sample_segments(&segs, rad);
    let center = rot2(offset, rad);
    Some(CellCandidate {
        kind: CellKind::FreePoly,
        center,
        diameter: star_diam,
        outer_radius: radius_sq(&vertices, center).sqrt(),
        vertices,
        arc_outline,
        ..Default::default()
    })
}

/// Build the openings owned by one Clover Petal `2p x 2p` unit cell:
/// - 4 teardrop petals around `(0, 0)` (90° inner corner + 270° circular arc)
/// - up to 3 interstitial 4-pointed concave stars at `(p, 0)`, `(0, p)`, `(p, p)`.
pub(super) fn petal_cells(p: f64, web: f64, angle_deg: f64) -> Vec<CellCandidate> {
    let hw = 0.5 * web;
    if p - web < 0.2 {
        return vec![];
    }
    let rad = radians(angle_deg);
    let mut out = Vec::with_capacity(7);
    for k in 0..4 {
        if let Some(petal) = make_petal(p, hw, rad + k as f64 * (PI * 0.5)) {
            out.push(petal);
        }
    }
    for offset in [[p, 0.], [0., p], [p, p]] {
        if let Some(star) = make_petal_star(p, hw, offset, rad) {
            out.push(star);
        }
    }
    out
}

const BLOSSOM_K_A: f64 = 0.58;
const BLOSSOM_K_B: f64 = 0.78;
const BLOSSOM_C_A: f64 = 2.04;
const BLOSSOM_C_W: f64 = 1.85;

/// Checkerboard pitch `S` for Clover Blossom of leaf size `size` and rib width `web`.
#[inline]
pub(super) fn blossom_spacing(size: f64, web: f64) -> f64 {
    BLOSSOM_C_A * size + BLOSSOM_C_W * web
}

fn make_blossom_leaf(
    l: f64,
    hw: f64,
    k_arc: f64,
    origin_local: Vec2,
    leaf_rad: f64,
    grid_rad: f64,
) -> Option<CellCandidate> {
    if l < 0.15 {
        return None;
    }
    let r = k_arc * l;
    let x0 = hw;
    let x1 = hw + l;
    let xform = |p: Vec2| add2(origin_local, rot2(p, leaf_rad));
    let segs: [Seg; 6] = [
        (xform([x0, x0]), None),
        (
            xform([x1 - r, x0]),
            Some((xform([x1 - r, x0 + r]), r, PI * 0.5)),
        ),
        (xform([x1, x0 + r]), None),
        (xform([x1, x1]), None),
        (
            xform([x0 + r, x1]),
            Some((xform([x0 + r, x1 - r]), r, PI * 0.5)),
        ),
        (xform([x0, x1 - r]), None),
    ];
    let (arc_outline, vertices) = sample_segments(&segs, grid_rad);
    let mid = x0 + 0.5 * l;
    let center = rot2(xform([mid, mid]), grid_rad);
    Some(CellCandidate {
        kind: CellKind::FreePoly,
        center,
        diameter: l,
        outer_radius: radius_sq(&vertices, center).sqrt(),
        vertices,
        arc_outline,
        ..Default::default()
    })
}

/// Build the 8 leaf openings owned by one Clover Blossom `(2S, S, stagger=0.5)` unit cell:
/// - 4 axis-aligned (`+`) leaves around `(0, 0)`
/// - 4 diagonal (`×`, 45°-rotated) leaves around `(S, 0)`.
pub(super) fn blossom_cells(s: f64, web: f64, angle_deg: f64) -> Vec<CellCandidate> {
    let hw = 0.5 * web;
    let l_a = (s - BLOSSOM_C_W * web) / BLOSSOM_C_A;
    if l_a < 0.15 {
        return vec![];
    }
    let x_tip = l_a * (1. + (SQRT_2 - 2.) * BLOSSOM_K_A) + SQRT_2 * web;
    let l_b = (s - x_tip) * FRAC_1_SQRT_2 - hw;
    if l_b < 0.15 {
        return vec![];
    }
    let grid_rad = radians(angle_deg);
    let mut out = Vec::with_capacity(8);
    for k in 0..4 {
        if let Some(leaf) = make_blossom_leaf(
            l_a,
            hw,
            BLOSSOM_K_A,
            [0., 0.],
            k as f64 * (PI * 0.5),
            grid_rad,
        ) {
            out.push(leaf);
        }
    }
    for k in 0..4 {
        if let Some(leaf) = make_blossom_leaf(
            l_b,
            hw,
            BLOSSOM_K_B,
            [s, 0.],
            (k as f64 + 0.5) * (PI * 0.5),
            grid_rad,
        ) {
            out.push(leaf);
        }
    }
    out
}

const MOROCCAN_C_S: f64 = 1.02;
const MOROCCAN_C_W: f64 = 1.45;

/// Checkerboard pitch `S` for Clover Moroccan of nominal size `size` and rib width `web`.
#[inline]
pub(super) fn moroccan_spacing(size: f64, web: f64) -> f64 {
    MOROCCAN_C_S * size + MOROCCAN_C_W * web
}

fn circle_intersect(c1: Vec2, r1: f64, c2: Vec2, r2: f64) -> Option<(Vec2, Vec2)> {
    let dx = c2[0] - c1[0];
    let dy = c2[1] - c1[1];
    let d = dx.hypot(dy);
    if d <= 1e-9 || d >= r1 + r2 || d <= (r1 - r2).abs() {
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

fn make_moroccan_clover(
    tip_x: f64,
    cx: f64,
    cy: f64,
    r_in: f64,
    k_in: f64,
    grid_rad: f64,
) -> Option<CellCandidate> {
    if k_in < 0.08 || tip_x <= k_in + 0.08 {
        return None;
    }
    let c1 = [cx, -cy];
    let c2 = [-cy, cx];
    let sw1 = arc_sweep(c1, [tip_x, 0.], [k_in, k_in], true);
    let sw2 = arc_sweep(c2, [k_in, k_in], [0., tip_x], true);
    if sw1 <= 1e-4 || sw2 <= 1e-4 {
        return None;
    }
    let mut segs: Vec<Seg> = Vec::with_capacity(8);
    let rot90 = |[x, y]: Vec2, k: usize| match k & 3 {
        0 => [x, y],
        1 => [-y, x],
        2 => [-x, -y],
        _ => [y, -x],
    };
    for q in 0..4 {
        segs.push((rot90([tip_x, 0.], q), Some((rot90(c1, q), r_in, sw1))));
        segs.push((rot90([k_in, k_in], q), Some((rot90(c2, q), r_in, sw2))));
    }
    let (arc_outline, vertices) = sample_segments(&segs, grid_rad);
    Some(CellCandidate {
        kind: CellKind::FreePoly,
        center: [0., 0.],
        diameter: 2. * k_in * SQRT_2,
        outer_radius: tip_x,
        vertices,
        arc_outline,
        ..Default::default()
    })
}

#[allow(clippy::too_many_arguments)]
fn make_moroccan_star(
    s: f64,
    cx: f64,
    cy: f64,
    r_out: f64,
    r_c: f64,
    k_out: f64,
    rad: f64,
) -> Option<CellCandidate> {
    let diag_clear = (0.5 * s - k_out) * 2. * SQRT_2;
    if diag_clear < 0.25 {
        return None;
    }
    let c1 = [cx, -cy];
    let c2 = [-cy, cx];
    let c3 = [s - cx, s + cy];
    let c4 = [s + cy, s - cx];
    let sw = [k_out, k_out];
    let ne = [s - k_out, s - k_out];
    let (h0, h1) = circle_intersect(c2, r_out, [0., s], r_c)?;
    let mid = [0.5 * s, 0.5 * s];
    let p_nw_bot = if dist_sq2(h0, mid) <= dist_sq2(h1, mid) {
        h0
    } else {
        h1
    };
    let p_nw_top = [s - p_nw_bot[1], s - p_nw_bot[0]];
    let p_se_left = [p_nw_bot[1], p_nw_bot[0]];
    let p_se_right = [p_nw_top[1], p_nw_top[0]];

    let a_top = (p_nw_top[1] - s).atan2(p_nw_top[0]);
    let a_bot = (p_nw_bot[1] - s).atan2(p_nw_bot[0]);
    let ring_sweep = a_bot - a_top; // negative (CW) when p_nw_top is CCW from p_nw_bot

    let segs: Vec<Seg> = if -ring_sweep > radians(0.5) {
        let s_a = arc_sweep(c1, sw, p_se_left, false);
        let s_r1 = arc_sweep([s, 0.], p_se_left, p_se_right, false);
        let s_b = arc_sweep(c4, p_se_right, ne, false);
        let s_c = arc_sweep(c3, ne, p_nw_top, false);
        let s_r2 = arc_sweep([0., s], p_nw_top, p_nw_bot, false);
        let s_d = arc_sweep(c2, p_nw_bot, sw, false);
        if [s_a, s_r1, s_b, s_c, s_r2, s_d].iter().any(|&v| v >= -1e-4) {
            return None;
        }
        vec![
            (sw, Some((c1, r_out, s_a))),
            (p_se_left, Some(([s, 0.], r_c, s_r1))),
            (p_se_right, Some((c4, r_out, s_b))),
            (ne, Some((c3, r_out, s_c))),
            (p_nw_top, Some(([0., s], r_c, s_r2))),
            (p_nw_bot, Some((c2, r_out, s_d))),
        ]
    } else {
        let m = s - cx;
        let disc = 2. * r_out * r_out - (m + cy) * (m + cy);
        if disc <= 1e-6 {
            return None;
        }
        let u_nw = 0.5 * ((m - cy) + disc.sqrt());
        let nw_tip = [u_nw, s - u_nw];
        let se_tip = [s - u_nw, u_nw];
        let s_a = arc_sweep(c1, sw, se_tip, false);
        let s_b = arc_sweep(c4, se_tip, ne, false);
        let s_c = arc_sweep(c3, ne, nw_tip, false);
        let s_d = arc_sweep(c2, nw_tip, sw, false);
        if [s_a, s_b, s_c, s_d].iter().any(|&v| v >= -1e-4) {
            return None;
        }
        vec![
            (sw, Some((c1, r_out, s_a))),
            (se_tip, Some((c4, r_out, s_b))),
            (ne, Some((c3, r_out, s_c))),
            (nw_tip, Some((c2, r_out, s_d))),
        ]
    };

    let (arc_outline, vertices) = sample_segments(&segs, rad);
    if poly_area2(&vertices) < 0.05 {
        return None;
    }
    let center = rot2(mid, rad);
    Some(CellCandidate {
        kind: CellKind::FreePoly,
        center,
        diameter: diag_clear,
        outer_radius: radius_sq(&vertices, center).sqrt(),
        vertices,
        arc_outline,
        ..Default::default()
    })
}

/// Build the openings owned by one Clover Moroccan `(2S, S, stagger=0.5)` unit cell:
/// - 1 pointed 4-lobe ogee clover at `(0, 0)` (8 exact convex arcs)
/// - 1 small circle hub at `(S, 0)` (exact `CellKind::Circle`)
/// - up to 2 concentric concave 4-pointed diamond/stars at `(S/2, S/2)` and `(-S/2, S/2)`.
pub(super) fn moroccan_cells(s: f64, web: f64, angle_deg: f64) -> Vec<CellCandidate> {
    let eff_size = (s - MOROCCAN_C_W * web) / MOROCCAN_C_S;
    if eff_size < 0.4 {
        return vec![];
    }
    let r_c_inner = 0.24 * eff_size;
    let r_c_outer = r_c_inner + web;
    let tip_x = s - r_c_outer;
    let r_in = 0.72 * tip_x;
    let (sb, cb) = radians(52.).sin_cos();
    let cx = tip_x - r_in * sb;
    let cy = r_in * cb;
    let r_out = r_in + web;
    let disc_in = 2. * r_in * r_in - (cx + cy) * (cx + cy);
    let disc_out = 2. * r_out * r_out - (cx + cy) * (cx + cy);
    if disc_in <= 1e-6 || disc_out <= 1e-6 {
        return vec![];
    }
    let k_in = 0.5 * ((cx - cy) + disc_in.sqrt());
    let k_out = 0.5 * ((cx - cy) + disc_out.sqrt());

    let grid_rad = radians(angle_deg);
    let mut out = Vec::with_capacity(4);
    if let Some(clover) = make_moroccan_clover(tip_x, cx, cy, r_in, k_in, grid_rad) {
        out.push(clover);
    }
    if r_c_inner >= 0.15 {
        let center = rot2([s, 0.], grid_rad);
        out.push(CellCandidate {
            kind: CellKind::Circle,
            center,
            diameter: 2. * r_c_inner,
            outer_radius: r_c_inner,
            check_points: circle_check_points(center, r_c_inner, 16),
            ..Default::default()
        });
    }
    for k in 0..2 {
        if let Some(star) = make_moroccan_star(
            s,
            cx,
            cy,
            r_out,
            r_c_outer,
            k_out,
            grid_rad + k as f64 * (PI * 0.5),
        ) {
            out.push(star);
        }
    }
    out
}

const ROSETTE_K_C: f64 = 0.26;
const ROSETTE_K_ARCH: f64 = 0.92;
const ROSETTE_C_S: f64 = 2.0 * (ROSETTE_K_ARCH + ROSETTE_K_C);
const ROSETTE_C_W: f64 = 3.0;
const ROSETTE_ARCH_FRAC: f64 = 0.48;
const ROSETTE_RING_TARGET: f64 = 0.20;

/// Square grid pitch `S` for Clover Rosette of nominal opening size `size` and rib width `web`.
#[inline]
pub(super) fn rosette_spacing(size: f64, web: f64) -> f64 {
    ROSETTE_C_S * size + ROSETTE_C_W * web
}

fn make_rosette_arch(
    half_s: f64,
    hw: f64,
    a: f64,
    r_in: f64,
    r_c_out: f64,
    rad: f64,
) -> Option<CellCandidate> {
    let h = half_s - hw;
    let x_base_sq = r_in * r_in - hw * hw;
    if x_base_sq <= 0. {
        return None;
    }
    let x_base = x_base_sq.sqrt() - a;
    if x_base < 0.05 || x_base >= h {
        return None;
    }
    let c1 = [a, half_s];
    let c1m = [-a, half_s];
    let p_tr = [x_base, h];
    let p_tl = [-x_base, h];

    let mut ring_branch = None;
    if let Some((h0, h1)) = circle_intersect(c1, r_in, [0., 0.], r_c_out) {
        let p_l = if dist_sq2(h0, [0., r_c_out]) <= dist_sq2(h1, [0., r_c_out]) {
            h0
        } else {
            h1
        };
        if p_l[0] < 0. && p_l[1] > 0. && p_l[1] < h - 0.02 {
            let p_r = [-p_l[0], p_l[1]];
            let ring_sweep = arc_sweep([0., 0.], p_l, p_r, false);
            if -ring_sweep > radians(0.5) {
                let s_l = arc_sweep(c1, p_tl, p_l, true);
                let s_r = arc_sweep(c1m, p_r, p_tr, true);
                if s_l > 1e-4 && s_r > 1e-4 {
                    ring_branch = Some((
                        vec![
                            (p_tr, None),
                            (p_tl, Some((c1, r_in, s_l))),
                            (p_l, Some(([0., 0.], r_c_out, ring_sweep))),
                            (p_r, Some((c1m, r_in, s_r))),
                        ],
                        r_c_out,
                    ));
                }
            }
        }
    }

    let (segs, y_bot) = if let Some(rb) = ring_branch {
        rb
    } else {
        let dy_sq = r_in * r_in - a * a;
        if dy_sq <= 0. {
            return None;
        }
        let y_apex = half_s - dy_sq.sqrt();
        if y_apex >= h - 0.05 || y_apex < r_c_out - 0.05 {
            return None;
        }
        let apex = [0., y_apex];
        let s_l = arc_sweep(c1, p_tl, apex, true);
        let s_r = arc_sweep(c1m, apex, p_tr, true);
        if s_l <= 1e-4 || s_r <= 1e-4 {
            return None;
        }
        (
            vec![
                (p_tr, None),
                (p_tl, Some((c1, r_in, s_l))),
                (apex, Some((c1m, r_in, s_r))),
            ],
            y_apex,
        )
    };

    let (arc_outline, vertices) = sample_segments(&segs, rad);
    if poly_area2(&vertices) < 0.05 {
        return None;
    }
    let center = rot2([0., 0.5 * (y_bot + h)], rad);
    Some(CellCandidate {
        kind: CellKind::FreePoly,
        center,
        diameter: (2. * x_base).min(h - y_bot),
        outer_radius: radius_sq(&vertices, center).sqrt(),
        vertices,
        arc_outline,
        ..Default::default()
    })
}

fn make_rosette_corner(
    half_s: f64,
    hw: f64,
    a: f64,
    r_out: f64,
    r_c_out: f64,
    rad: f64,
) -> Option<CellCandidate> {
    let h = half_s - hw;
    let x_top_sq = r_out * r_out - hw * hw;
    if x_top_sq <= 0. {
        return None;
    }
    let x_top = a - x_top_sq.sqrt();
    let corner_len = h + x_top;
    if corner_len < 0.05 || x_top >= 0. {
        return None;
    }
    let y_left = -x_top;
    let c1 = [a, half_s];
    let c2 = [-half_s, -a];
    let p_nw = [-h, h];
    let p_l = [-h, y_left];
    let p_t = [x_top, h];

    let mut ring_branch = None;
    if let Some((h0, h1)) = circle_intersect(c1, r_out, [0., 0.], r_c_out) {
        let nw_ref = [-r_c_out * FRAC_1_SQRT_2, r_c_out * FRAC_1_SQRT_2];
        let q_top = if dist_sq2(h0, nw_ref) <= dist_sq2(h1, nw_ref) {
            h0
        } else {
            h1
        };
        if q_top[0] + q_top[1] > 0. && q_top[0] < 0. && q_top[1] > 0. && q_top[1] < h - 0.02 {
            let q_bot = [-q_top[1], -q_top[0]];
            let ring_sweep = arc_sweep([0., 0.], q_bot, q_top, false);
            if -ring_sweep > radians(0.5) {
                let s_l = arc_sweep(c2, p_l, q_bot, false);
                let s_t = arc_sweep(c1, q_top, p_t, false);
                if s_l < -1e-4 && s_t < -1e-4 {
                    ring_branch = Some((
                        vec![
                            (p_nw, None),
                            (p_l, Some((c2, r_out, s_l))),
                            (q_bot, Some(([0., 0.], r_c_out, ring_sweep))),
                            (q_top, Some((c1, r_out, s_t))),
                            (p_t, None),
                        ],
                        r_c_out,
                    ));
                }
            }
        }
    }

    let (segs, t_tip) = if let Some(rb) = ring_branch {
        rb
    } else {
        let d_diag = (a + half_s) * FRAC_1_SQRT_2;
        let disc = r_out * r_out - d_diag * d_diag;
        if disc <= 1e-9 {
            return None;
        }
        let t_proj = (half_s - a) * FRAC_1_SQRT_2;
        let t_cusp = t_proj + disc.sqrt();
        let p_cusp = [-t_cusp * FRAC_1_SQRT_2, t_cusp * FRAC_1_SQRT_2];
        if p_cusp[0] <= -h + 0.02 || p_cusp[1] >= h - 0.02 || t_cusp <= 0. {
            return None;
        }
        let s_l = arc_sweep(c2, p_l, p_cusp, false);
        let s_t = arc_sweep(c1, p_cusp, p_t, false);
        if s_l >= -1e-4 || s_t >= -1e-4 {
            return None;
        }
        (
            vec![
                (p_nw, None),
                (p_l, Some((c2, r_out, s_l))),
                (p_cusp, Some((c1, r_out, s_t))),
                (p_t, None),
            ],
            t_cusp,
        )
    };

    let (arc_outline, vertices) = sample_segments(&segs, rad);
    if poly_area2(&vertices) < 0.05 {
        return None;
    }
    let diag_clear = h * SQRT_2 - t_tip;
    if diag_clear < 0.05 {
        return None;
    }
    let t_mid = 0.5 * (t_tip + h * SQRT_2);
    let center = rot2([-t_mid * FRAC_1_SQRT_2, t_mid * FRAC_1_SQRT_2], rad);
    Some(CellCandidate {
        kind: CellKind::FreePoly,
        center,
        diameter: corner_len.min(diag_clear),
        outer_radius: radius_sq(&vertices, center).sqrt(),
        vertices,
        arc_outline,
        ..Default::default()
    })
}

/// Build the openings owned by one Clover Rosette `S × S` square unit cell:
/// - 1 central circular oculus at `(0, 0)` (exact `CellKind::Circle`)
/// - 4 pointed edge arches resting on the square frame (N, E, S, W)
/// - 4 concave-sided corner pockets in the square corners (NW, SW, SE, NE)
///
/// All openings are separated by exact constant rib width `web`.
pub(super) fn rosette_cells(s: f64, web: f64, angle_deg: f64) -> Vec<CellCandidate> {
    let eff_size = (s - ROSETTE_C_W * web) / ROSETTE_C_S;
    if eff_size < 0.25 {
        return vec![];
    }
    let half_s = 0.5 * s;
    let hw = 0.5 * web;
    let h = half_s - hw;
    let r_c = ROSETTE_K_C * eff_size;
    let r_c_out = r_c + web;
    let clear_span = h - web;
    if clear_span <= 0.1 {
        return vec![];
    }
    let x_mid = ROSETTE_ARCH_FRAC * clear_span + hw;
    let dy_t = half_s - (r_c + ROSETTE_RING_TARGET * web);
    if dy_t <= x_mid {
        return vec![];
    }
    let a = (dy_t * dy_t - x_mid * x_mid) / (2. * x_mid);
    let r_center = a + x_mid;
    let r_in = r_center - hw;
    let r_out = r_center + hw;

    let grid_rad = radians(angle_deg);
    let mut out = Vec::with_capacity(9);
    if r_c >= 0.12 {
        out.push(CellCandidate {
            kind: CellKind::Circle,
            center: [0., 0.],
            diameter: 2. * r_c,
            outer_radius: r_c,
            check_points: circle_check_points([0., 0.], r_c, 16),
            ..Default::default()
        });
    }
    for k in 0..4 {
        let rad = grid_rad + k as f64 * (PI * 0.5);
        if let Some(arch) = make_rosette_arch(half_s, hw, a, r_in, r_c_out, rad) {
            out.push(arch);
        }
    }
    for k in 0..4 {
        let rad = grid_rad + k as f64 * (PI * 0.5);
        if let Some(corner) = make_rosette_corner(half_s, hw, a, r_out, r_c_out, rad) {
            out.push(corner);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_cell_has_exact_arcs_constant_web_and_invertible_spacing() {
        for (size, web) in [(6.0, 1.5), (9.6, 1.0), (12.0, 1.2)] {
            let s = spacing(size, web);
            let r_in = solve_r_in(s, web).unwrap();
            assert!((r_in - size * 0.25).abs() < 1e-12);

            let unit = cells(s, web, 0.);
            assert_eq!(unit.len(), 6);
            for c in &unit {
                assert!(poly_area2(&c.vertices) > 0.);
                assert!(cell_area(c) > 0.);
                assert!(point_in_poly2(&c.vertices, c.center));
            }
            let q0 = &unit[0];
            let d0 = &unit[4];
            assert_eq!(q0.arc_outline.len(), 4);
            assert_eq!(d0.arc_outline.len(), 8);
            assert!((d0.diameter - size * 0.25).abs() < 1e-9);

            // Exact concentric radial rib width `web` between quarter-clover inner arc
            // and diagonal opening outer arc around lobe center `(r_in, 0)`.
            let lobe = [r_in, 0.];
            let inner_r = len2(sub2(q0.arc_outline[1].0, lobe));
            let outer_r = len2(sub2(d0.arc_outline[6].0, lobe));
            assert!(
                ((outer_r - inner_r) - web).abs() < 1e-9,
                "radial rib {} vs {web}",
                outer_r - inner_r
            );

            // Exact cross-bar rib width `web` between NE and SE quarter-clovers across y = 0.
            let q3 = &unit[3];
            assert!(((q0.arc_outline[0].0[1] - q3.arc_outline[0].0[1]) - web).abs() < 1e-9);
        }
    }

    #[test]
    fn petal_unit_cell_has_exact_arcs_constant_web_and_optional_stars() {
        // Default size=6, web=1.5 -> 4 petals + 3 concave 4-pointed stars with exact web ribs.
        let p = 7.5;
        let web = 1.5;
        let unit = petal_cells(p, web, 0.);
        assert_eq!(unit.len(), 7);
        for c in &unit {
            assert!(poly_area2(&c.vertices) > 0.);
            assert!(cell_area(c) > 0.);
            assert!(point_in_poly2(&c.vertices, c.center));
            assert!(!c.arc_outline.is_empty());
        }
        let petal_ne = &unit[0];
        let petal_se = &unit[3];
        let star_e = &unit[4];
        assert_eq!(petal_ne.arc_outline.len(), 5);
        assert_eq!(star_e.arc_outline.len(), 4);
        // Exact cross-bar rib width `web` across y = 0.
        assert!(((petal_ne.arc_outline[0].0[1] - petal_se.arc_outline[0].0[1]) - web).abs() < 1e-9);
        // Exact concentric radial rib width `web` between NE petal circle and (p, 0) star arc.
        let c_ne = [0.5 * p, 0.5 * p];
        let r_petal = len2(sub2(petal_ne.arc_outline[1].0, c_ne));
        let r_star = len2(sub2(star_e.arc_outline[1].0, c_ne));
        assert!(((r_star - r_petal) - web).abs() < 1e-9);

        // Small size where interstitial stars collapse cleanly -> 4 petals only, no slivers.
        let tight = petal_cells(2.5, 1.5, 0.);
        assert_eq!(tight.len(), 4);
    }

    #[test]
    fn blossom_unit_cell_has_exact_arcs_constant_web_and_invertible_spacing() {
        for (size, web) in [(6.0, 1.5), (6.0, 0.8), (10.0, 1.5)] {
            let s = blossom_spacing(size, web);
            let unit = blossom_cells(s, web, 0.);
            assert_eq!(unit.len(), 8);
            for c in &unit {
                assert!(poly_area2(&c.vertices) > 0.);
                assert!(cell_area(c) > 0.);
                assert!(point_in_poly2(&c.vertices, c.center));
                assert_eq!(c.arc_outline.len(), 6);
                assert!(c.arc_outline.iter().any(|&(_, b)| b.abs() > 0.4));
            }
            // Exact `+` cross rib width `web` between NE and SE leaves of Type A.
            assert!(
                ((unit[0].arc_outline[0].0[1] - unit[3].arc_outline[0].0[1]) - web).abs() < 1e-9
            );
            // Exact `×` cross rib width `web` between two adjacent leaves of Type B.
            let b0 = unit[4].arc_outline[0].0;
            let b1 = unit[5].arc_outline[0].0;
            let cross_b = (b0[0] - b1[0]).hypot(b0[1] - b1[1]);
            assert!((cross_b - web).abs() < 1e-9, "cross_b={cross_b} vs {web}");
        }
    }

    #[test]
    fn moroccan_unit_cell_has_exact_arcs_constant_web_and_optional_stars() {
        for (size, web) in [(6.0, 1.5), (10.0, 1.5), (3.0, 1.5)] {
            let s = moroccan_spacing(size, web);
            let unit = moroccan_cells(s, web, 0.);
            assert_eq!(unit.len(), 4, "size={size}, web={web}");
            assert_eq!(unit[0].arc_outline.len(), 8);
            assert_eq!(unit[1].kind, CellKind::Circle);
            assert!(unit[2].arc_outline.len() == 6 || unit[2].arc_outline.len() == 4);
            for c in &unit {
                assert!(cell_area(c) > 0.);
            }
            // Exact tip-to-circle ring thickness `web`.
            let tip_x = unit[0].arc_outline[0].0[0];
            let ring_gap = (s - unit[1].diameter * 0.5) - tip_x;
            assert!(
                (ring_gap - web).abs() < 1e-9,
                "size={size}: ring_gap={ring_gap} vs {web}"
            );
        }
        // Intermediate size where ring arc vanishes -> clean 4-arc sharp concave stars.
        let mid_small = moroccan_cells(moroccan_spacing(2.0, 1.5), 1.5, 0.);
        assert_eq!(mid_small.len(), 4);
        assert_eq!(mid_small[2].arc_outline.len(), 4);
        // Tiny size where interstitial stars collapse cleanly -> clover + circle only.
        let tiny = moroccan_cells(moroccan_spacing(1.0, 1.5), 1.5, 0.);
        assert_eq!(tiny.len(), 2);
    }

    #[test]
    fn rosette_unit_cell_has_exact_arcs_constant_web_and_graceful_degradation() {
        for (size, web) in [
            (6.0, 1.5),
            (10.0, 1.5),
            (12.0, 0.5),
            (3.0, 1.5),
            (1.5, 1.5),
            (6.0, 3.0),
        ] {
            let s = rosette_spacing(size, web);
            let unit = rosette_cells(s, web, 0.);
            assert_eq!(unit.len(), 9, "size={size}, web={web}");
            assert_eq!(unit[0].kind, CellKind::Circle);
            for c in &unit {
                assert!(cell_area(c) > 0.);
                if c.kind != CellKind::Circle {
                    assert!(poly_area2(&c.vertices) > 0.);
                    assert!(point_in_poly2(&c.vertices, c.center));
                    assert!(!c.arc_outline.is_empty());
                }
            }
            // Exact frame bar thickness `web` across y = S/2 between top arch and next tile's bottom arch.
            let top_arch = &unit[1];
            let y_top = top_arch.arc_outline[0].0[1];
            assert!(
                (((0.5 * s - y_top) * 2.) - web).abs() < 1e-9,
                "size={size}, web={web}: frame web {} vs {web}",
                (0.5 * s - y_top) * 2.
            );
            // Exact radial rib width `web` around the arch circle center `(a, S/2)` between top arch and NW corner.
            let half_s = 0.5 * s;
            let hw = 0.5 * web;
            let r_c = ROSETTE_K_C * size;
            let x_mid = ROSETTE_ARCH_FRAC * (half_s - 1.5 * web) + hw;
            let dy_t = half_s - (r_c + ROSETTE_RING_TARGET * web);
            let a = (dy_t * dy_t - x_mid * x_mid) / (2. * x_mid);
            let c1 = [a, half_s];
            let r_arch = len2(sub2(top_arch.arc_outline[1].0, c1));
            let nw_corner = &unit[5];
            let r_cor = len2(sub2(nw_corner.arc_outline.last().unwrap().0, c1));
            assert!(
                ((r_cor - r_arch) - web).abs() < 1e-9,
                "size={size}, web={web}: arch rib {} vs {web}",
                r_cor - r_arch
            );
            // Exact center ring thickness `web` when arch touches the center ring.
            if top_arch.arc_outline.len() == 4 {
                let r_ring = len2(top_arch.arc_outline[2].0);
                assert!(
                    ((r_ring - unit[0].outer_radius) - web).abs() < 1e-9,
                    "size={size}, web={web}: ring web {} vs {web}",
                    r_ring - unit[0].outer_radius
                );
            }
        }
        // Very small size still produces valid non-empty openings without self-intersection.
        let tiny = rosette_cells(rosette_spacing(0.6, 1.5), 1.5, 0.);
        assert_eq!(tiny.len(), 9);
    }
}
