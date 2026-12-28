//! Quatrefoil Lattice (十字海棠格): square cross grid bars passing through the
//! centers of checkerboard quatrefoils with exact circular-arc outlines and
//! uniform rib width `web`.
//!
//! Each centered-square lattice point `(0, 0)` (spacing `2S` along X, `S` along Y,
//! half-pitch stagger `0.5`) owns 6 openings covering two `S × S` grid squares:
//! - 4 quarter-quatrefoil openings around `(0, 0)`
//! - 2 diagonal channel openings in `[0, S] × [0, S]` and `[-S, 0] × [0, S]`
use super::*;

type Seg = (Vec2, Option<(Vec2, f64, f64)>);

/// Square grid pitch `S` for a Lattice quatrefoil of inner diameter `size` and rib width `web`.
/// Sets the diagonal waist between opposite quatrefoil outer cusps to `r_in = size / 4`.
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

/// Build the 6 openings owned by one Quatrefoil Lattice unit cell of grid spacing `s`.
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

            // Exact concentric radial rib width `web` between quarter-quatrefoil inner arc
            // and diagonal opening outer arc around lobe center `(r_in, 0)`.
            let lobe = [r_in, 0.];
            let inner_r = len2(sub2(q0.arc_outline[1].0, lobe));
            let outer_r = len2(sub2(d0.arc_outline[6].0, lobe));
            assert!(
                ((outer_r - inner_r) - web).abs() < 1e-9,
                "radial rib {} vs {web}",
                outer_r - inner_r
            );

            // Exact cross-bar rib width `web` between NE and SE quarter-quatrefoils across y = 0.
            let q3 = &unit[3];
            assert!(((q0.arc_outline[0].0[1] - q3.arc_outline[0].0[1]) - web).abs() < 1e-9);
        }
    }
}
