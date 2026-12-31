//! Shippo (七宝纹 / overlapping circles) exact circular-arc tessellation.
//!
//! Supports three exact-arc styles with constant rib width `web`:
//! - `Classic`: centered-square overlapping circles (`2r × r`, stagger `0.5`) with
//!   1 four-pointed concave star and 2 diagonal vesica-piscis lenses per unit cell.
//! - `Double`: full square-grid overlapping circles (`r × r`) with 1 diamond,
//!   4 corner shields, and 2 edge spindles per unit cell.
//! - `Interlocking`: triangular-lattice (`a × a√3/2`, stagger `0.5`) woven overlapping
//!   circles (`R = 0.72a`) with 1 three-arm concave star and 2 curved Reuleaux triangles
//!   per unit cell.
use super::*;

const INTERLOCKING_R: f64 = 0.72;

fn circle_intersections(c1: Vec2, r1: f64, c2: Vec2, r2: f64) -> Option<(Vec2, Vec2)> {
    let diff = sub2(c2, c1);
    let d = len2(diff);
    if d <= 1e-9 || d >= r1 + r2 - 1e-9 || d <= (r1 - r2).abs() + 1e-9 {
        return None;
    }
    let a = (r1 * r1 - r2 * r2 + d * d) / (2. * d);
    let h_sq = r1 * r1 - a * a;
    if h_sq <= 0. {
        return None;
    }
    let h = h_sq.sqrt();
    let ux = diff[0] / d;
    let uy = diff[1] / d;
    let mx = c1[0] + a * ux;
    let my = c1[1] + a * uy;
    let nx = -uy * h;
    let ny = ux * h;
    Some(([mx + nx, my + ny], [mx - nx, my - ny]))
}

fn angle_from(center: Vec2, p: Vec2) -> f64 {
    (p[1] - center[1]).atan2(p[0] - center[0])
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

fn sample_arc_segments(segs: &[(Vec2, Vec2, f64, f64)], rad: f64) -> (Vec<(Vec2, f64)>, Vec<Vec2>) {
    let map = |p: Vec2| rot2(p, rad);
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

fn make_lens(c1: Vec2, c2: Vec2, r_in: f64, rad: f64) -> Option<CellCandidate> {
    let diff = sub2(c2, c1);
    let d = len2(diff);
    let a = d * 0.5;
    if d <= 1e-9 || r_in <= a + 0.05 {
        return None;
    }
    let u = [diff[0] / d, diff[1] / d]; // c1 -> c2
    let v = [-u[1], u[0]]; // left normal (along lens chord)
    let mid = [(c1[0] + c2[0]) * 0.5, (c1[1] + c2[1]) * 0.5];
    let h = (r_in * r_in - a * a).max(0.).sqrt();
    let half_w = r_in - a;
    let beta = h.atan2(a);

    // Tips along `v`, belly midpoints along `u` -> 4 symmetric exact CCW arcs.
    let p0 = [mid[0] - h * v[0], mid[1] - h * v[1]];
    let p1 = [mid[0] + h * v[0], mid[1] + h * v[1]];
    let q_right = [mid[0] - half_w * u[0], mid[1] - half_w * u[1]];
    let q_left = [mid[0] + half_w * u[0], mid[1] + half_w * u[1]];

    // CCW traversal: p0 -> q_left -> p1 (centered at c1), then p1 -> q_right -> p0 (centered at c2).
    let segs = [
        (p0, c1, r_in, beta),
        (q_left, c1, r_in, beta),
        (p1, c2, r_in, beta),
        (q_right, c2, r_in, beta),
    ];
    let (arc_outline, vertices) = sample_arc_segments(&segs, rad);
    let center = rot2(mid, rad);
    Some(CellCandidate {
        kind: CellKind::FreePoly,
        center,
        diameter: 2. * half_w,
        outer_radius: radius_sq(&vertices, center).sqrt(),
        vertices,
        arc_outline,
        ..Default::default()
    })
}

pub(super) fn make_star(c_star: Vec2, r: f64, r_out: f64, rad: f64) -> Option<CellCandidate> {
    let t_sq = r_out * r_out - r * r;
    if t_sq < 0. {
        return None;
    }
    let t = t_sq.sqrt();
    let d_star = r - t;
    let clear_half = r * SQRT_2 - r_out;
    if d_star <= 0.05 || clear_half <= 0.05 {
        return None;
    }
    let alpha = t.atan2(r);
    let sweep = -(PI * 0.5 - 2. * alpha);
    if sweep >= -1e-4 {
        return None;
    }
    let tips = [
        add2(c_star, [d_star, 0.]),
        add2(c_star, [0., d_star]),
        add2(c_star, [-d_star, 0.]),
        add2(c_star, [0., -d_star]),
    ];
    let neighbors = [
        add2(c_star, [r, r]),
        add2(c_star, [-r, r]),
        add2(c_star, [-r, -r]),
        add2(c_star, [r, -r]),
    ];
    let segs = [
        (tips[0], neighbors[0], r_out, sweep),
        (tips[1], neighbors[1], r_out, sweep),
        (tips[2], neighbors[2], r_out, sweep),
        (tips[3], neighbors[3], r_out, sweep),
    ];
    let (arc_outline, vertices) = sample_arc_segments(&segs, rad);
    let center = rot2(c_star, rad);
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

/// Three-pointed concave curvilinear star in the gap between 3 hexagonal-grid circles
/// spaced by `p`, inset to concentric radius `r_out` around each surrounding circle.
pub(super) fn make_tri_star(
    c_star: Vec2,
    p: f64,
    r_out: f64,
    flip: bool,
    rad: f64,
) -> Option<CellCandidate> {
    let half_p = 0.5 * p;
    let r_tri = p / 3_f64.sqrt();
    let clear_half = r_tri - r_out;
    let t_sq = r_out * r_out - half_p * half_p;
    if clear_half <= 0.1 || t_sq < 0. {
        return None;
    }
    let t = t_sq.sqrt();
    let d_tip = 0.5 * r_tri - t;
    if d_tip <= 0.05 {
        return None;
    }
    let alpha = t.atan2(half_p);
    let sweep = -(PI / 3. - 2. * alpha);
    if sweep >= -1e-4 {
        return None;
    }
    let base_tip = if flip { PI * 0.5 } else { -PI * 0.5 };
    let mut segs = Vec::with_capacity(3);
    for k in 0..3 {
        let a_tip = base_tip + k as f64 * (TAU / 3.);
        let (st, ct) = a_tip.sin_cos();
        let tip = add2(c_star, [d_tip * ct, d_tip * st]);
        let (sn, cn) = (a_tip + PI / 3.).sin_cos();
        let nb = add2(c_star, [r_tri * cn, r_tri * sn]);
        segs.push((tip, nb, r_out, sweep));
    }
    let (arc_outline, vertices) = sample_arc_segments(&segs, rad);
    let center = rot2(c_star, rad);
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

/// Centerline circle radius `R` (`Classic`/`Double`) or triangular lattice spacing `a` (`Interlocking`).
#[inline]
pub(super) fn radius(size: f64, web: f64, style: ShippoStyle) -> f64 {
    match style {
        ShippoStyle::Classic => (size + web) / (2. - SQRT_2),
        // Keeps spindle minor openings safely open even at high web-to-size ratios
        // (spindle vanishes only when web >= (sqrt(5)-2)*R, i.e. R <= 4.236*web).
        ShippoStyle::Double => size / (3_f64.sqrt() - 1.) + 4.5 * web,
        // Sets the 3-arm star waist (0.56*a - web) directly to `size` while keeping
        // the Reuleaux triangles (0.285*a - web) cleanly open at high web-to-size ratios
        // and under seamless cylinder scaling.
        ShippoStyle::Interlocking => ((size + web) / 0.56).max(4.6 * web),
    }
}

/// Build openings owned by one Shippo unit cell.
pub(super) fn cells(r: f64, web: f64, style: ShippoStyle, angle_deg: f64) -> Vec<CellCandidate> {
    match style {
        ShippoStyle::Classic => classic_cells(r, web, angle_deg),
        ShippoStyle::Double => double_cells(r, web, angle_deg),
        ShippoStyle::Interlocking => interlocking_cells(r, web, angle_deg),
    }
}

fn classic_cells(r: f64, web: f64, angle_deg: f64) -> Vec<CellCandidate> {
    let r_in = r - 0.5 * web;
    let r_out = r + 0.5 * web;
    if r_in <= r * FRAC_1_SQRT_2 + 0.05 {
        return vec![];
    }
    let rad = radians(angle_deg);
    let c_star = [r, 0.];
    let mut out = Vec::with_capacity(3);
    if let Some(star) = make_star(c_star, r, r_out, rad) {
        out.push(star);
    }
    // Upper-left lens: intersection of circles at (r, 0) and (0, r), chord at 45 deg.
    if let Some(lens_ne) = make_lens(c_star, [0., r], r_in, rad) {
        out.push(lens_ne);
    }
    // Upper-right lens: intersection of circles at (r, 0) and (2r, r), chord at 135 deg.
    if let Some(lens_nw) = make_lens(c_star, [2. * r, r], r_in, rad) {
        out.push(lens_nw);
    }
    out
}

fn make_double_diamond(h: f64, r_in: f64, rad: f64) -> Option<CellCandidate> {
    let sq = r_in * r_in - h * h;
    if sq <= 0. {
        return None;
    }
    let root = sq.sqrt();
    let d_dia = root - h;
    if d_dia <= 0.05 {
        return None;
    }
    let phi = h.atan2(root);
    let sweep = PI * 0.5 - 2. * phi;
    if sweep <= 1e-4 {
        return None;
    }
    let segs = [
        ([d_dia, 0.], [-h, -h], r_in, sweep),
        ([0., d_dia], [h, -h], r_in, sweep),
        ([-d_dia, 0.], [h, h], r_in, sweep),
        ([0., -d_dia], [-h, h], r_in, sweep),
    ];
    let (arc_outline, vertices) = sample_arc_segments(&segs, rad);
    Some(CellCandidate {
        kind: CellKind::FreePoly,
        center: [0., 0.],
        diameter: 2. * d_dia,
        outer_radius: radius_sq(&vertices, [0., 0.]).sqrt(),
        vertices,
        arc_outline,
        ..Default::default()
    })
}

fn make_double_spindle(r: f64, r_out: f64, rad: f64) -> Option<CellCandidate> {
    let h = 0.5 * r;
    let t_sq = r_out * r_out - r * r;
    let v_sq = r_out * r_out - h * h;
    if t_sq < 0. || v_sq <= 0. {
        return None;
    }
    let t_out = t_sq.sqrt();
    let v_root = v_sq.sqrt();
    let sx = h - t_out;
    let sy = r - v_root;
    if sx <= 0.05 || sy <= 0.05 {
        return None;
    }
    let sweep = -(h.atan2(v_root) - t_out.atan2(r));
    if sweep >= -1e-4 {
        return None;
    }
    let segs = [
        ([sx, h], [h, 3. * h], r_out, sweep),
        ([0., h + sy], [-h, 3. * h], r_out, sweep),
        ([-sx, h], [-h, -h], r_out, sweep),
        ([0., h - sy], [h, -h], r_out, sweep),
    ];
    let (arc_outline, vertices) = sample_arc_segments(&segs, rad);
    let center = rot2([0., h], rad);
    Some(CellCandidate {
        kind: CellKind::FreePoly,
        center,
        diameter: 2. * sy,
        outer_radius: radius_sq(&vertices, center).sqrt(),
        vertices,
        arc_outline,
        ..Default::default()
    })
}

fn make_double_shield(h: f64, web: f64, r_in: f64, r_out: f64, rad: f64) -> Option<CellCandidate> {
    let sc_sq = 0.5 * r_in * r_in - h * h;
    let pr_sq = r_in * r_in - (h - web) * (h - web);
    if sc_sq <= 0. || pr_sq <= 0. {
        return None;
    }
    let s_c = sc_sq.sqrt();
    let diag_mid = h - r_out * FRAC_1_SQRT_2;
    if diag_mid <= -s_c + 0.05 {
        return None;
    }
    let p_corner = [-s_c, -s_c];
    let y_pr = h - pr_sq.sqrt();
    let p_right = [-web, y_pr];
    let p_top = [y_pr, -web];

    let c_nw = [-h, h];
    let c_ne = [h, h];
    let c_se = [h, -h];
    let s1 = ccw_sweep(angle_from(c_nw, p_corner), angle_from(c_nw, p_right));
    let s2 = cw_sweep(angle_from(c_ne, p_right), angle_from(c_ne, p_top));
    let s3 = ccw_sweep(angle_from(c_se, p_top), angle_from(c_se, p_corner));
    if s1 <= 1e-4 || s2 >= -1e-4 || s3 <= 1e-4 {
        return None;
    }
    let segs = [
        (p_corner, c_nw, r_in, s1),
        (p_right, c_ne, r_out, s2),
        (p_top, c_se, r_in, s3),
    ];
    let (arc_outline, vertices) = sample_arc_segments(&segs, rad);
    let mid = 0.5 * (-s_c + diag_mid);
    let center = rot2([mid, mid], rad);
    Some(CellCandidate {
        kind: CellKind::FreePoly,
        center,
        diameter: (diag_mid + s_c) * SQRT_2,
        outer_radius: radius_sq(&vertices, center).sqrt(),
        vertices,
        arc_outline,
        ..Default::default()
    })
}

/// Full-grid overlapping circles (spacing `r`, radius `r`): 1 central convex diamond,
/// 4 corner shields around the `+` junctions, and 2 edge spindles per square unit cell.
fn double_cells(r: f64, web: f64, angle_deg: f64) -> Vec<CellCandidate> {
    let h = 0.5 * r;
    let r_in = r - 0.5 * web;
    let r_out = r + 0.5 * web;
    if r_in <= r * FRAC_1_SQRT_2 + 0.05 {
        return vec![];
    }
    let rad = radians(angle_deg);
    let mut out = Vec::with_capacity(7);
    if let Some(dia) = make_double_diamond(h, r_in, rad) {
        out.push(dia);
    }
    for k in 0..4 {
        if let Some(shield) = make_double_shield(h, web, r_in, r_out, rad + k as f64 * (PI * 0.5)) {
            out.push(shield);
        }
    }
    // Top horizontal spindle at (0, h) and right vertical spindle at (h, 0).
    if let Some(sp_h) = make_double_spindle(r, r_out, rad) {
        out.push(sp_h);
    }
    if let Some(sp_v) = make_double_spindle(r, r_out, rad - PI * 0.5) {
        out.push(sp_v);
    }
    out
}

fn make_interlocking_star(
    a: f64,
    r_in: f64,
    r_out: f64,
    nbr: &[Vec2; 6],
    rad: f64,
) -> Option<CellCandidate> {
    let clear_half = a - r_out;
    if r_in <= 0.05 || clear_half <= 0.05 {
        return None;
    }
    let origin = [0., 0.];
    let mut pairs = Vec::with_capacity(3);
    for k in [0, 2, 4] {
        let nb = nbr[k];
        let (p_plus, p_minus) = circle_intersections(origin, r_in, nb, r_out)?;
        pairs.push((p_minus, p_plus, nb));
    }
    let mut segs = Vec::with_capacity(6);
    for i in 0..3 {
        let (p_minus, p_plus, nb) = pairs[i];
        let next_minus = pairs[(i + 1) % 3].0;
        let s_concave = cw_sweep(angle_from(nb, p_minus), angle_from(nb, p_plus));
        let s_convex = ccw_sweep(angle_from(origin, p_plus), angle_from(origin, next_minus));
        if s_concave >= -1e-4 || s_concave <= -PI || s_convex <= 1e-4 || s_convex >= TAU / 3. {
            return None;
        }
        segs.push((p_minus, nb, r_out, s_concave));
        segs.push((p_plus, origin, r_in, s_convex));
    }
    let (arc_outline, vertices) = sample_arc_segments(&segs, rad);
    Some(CellCandidate {
        kind: CellKind::FreePoly,
        center: origin,
        diameter: 2. * clear_half,
        outer_radius: radius_sq(&vertices, origin).sqrt(),
        vertices,
        arc_outline,
        ..Default::default()
    })
}

fn make_interlocking_triangle(
    c_a: Vec2,
    c_b: Vec2,
    c_c: Vec2,
    a: f64,
    r_in: f64,
    rad: f64,
) -> Option<CellCandidate> {
    let r_tri = a / 3_f64.sqrt();
    let r_in_tri = r_in - r_tri;
    let h_sq = r_in * r_in - 0.25 * a * a;
    if r_in_tri <= 0.05 || h_sq <= 0. {
        return None;
    }
    let mid = [
        (c_a[0] + c_b[0] + c_c[0]) / 3.,
        (c_a[1] + c_b[1] + c_c[1]) / 3.,
    ];
    let d_v = h_sq.sqrt() - 0.5 * r_tri;
    if d_v <= 0.05 {
        return None;
    }
    let scale = d_v / r_tri;
    let lerp = |p: Vec2| [mid[0] + (p[0] - mid[0]) * scale, mid[1] + (p[1] - mid[1]) * scale];
    let v_a = lerp(c_a);
    let v_b = lerp(c_b);
    let v_c = lerp(c_c);
    let sweep = ccw_sweep(angle_from(c_c, v_a), angle_from(c_c, v_b));
    if sweep <= 1e-4 || sweep >= PI / 3. {
        return None;
    }
    let segs = [
        (v_a, c_c, r_in, sweep),
        (v_b, c_a, r_in, sweep),
        (v_c, c_b, r_in, sweep),
    ];
    let (arc_outline, vertices) = sample_arc_segments(&segs, rad);
    let center = rot2(mid, rad);
    Some(CellCandidate {
        kind: CellKind::FreePoly,
        center,
        diameter: 2. * r_in_tri,
        outer_radius: radius_sq(&vertices, center).sqrt(),
        vertices,
        arc_outline,
        ..Default::default()
    })
}

/// Triangular-lattice woven overlapping circles (spacing `a`, `R = 0.72a`):
/// 1 central 3-arm concave star and 2 curved Reuleaux triangles per unit cell,
/// with exact constant radial rib width `web` across every shared rib.
fn interlocking_cells(a: f64, web: f64, angle_deg: f64) -> Vec<CellCandidate> {
    let r_in = a * INTERLOCKING_R - 0.5 * web;
    let r_out = a * INTERLOCKING_R + 0.5 * web;
    let nbr: [Vec2; 6] = core::array::from_fn(|k| {
        let (s, c) = (k as f64 * (PI / 3.)).sin_cos();
        [a * c, a * s]
    });
    let rad = radians(angle_deg);
    let mut out = Vec::with_capacity(3);
    if let Some(star) = make_interlocking_star(a, r_in, r_out, &nbr, rad) {
        out.push(star);
    }
    let origin = [0., 0.];
    for (c_b, c_c) in [(nbr[0], nbr[1]), (nbr[5], nbr[0])] {
        if let Some(tri) = make_interlocking_triangle(origin, c_b, c_c, a, r_in, rad) {
            out.push(tri);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_cell_has_exact_arcs_constant_web_and_target_lens_width() {
        let size = 6.0;
        let web = 1.5;
        let r = radius(size, web, ShippoStyle::Classic);
        let unit = cells(r, web, ShippoStyle::Classic, 0.);
        assert_eq!(unit.len(), 3);

        let star = &unit[0];
        let lens1 = &unit[1];
        let lens2 = &unit[2];

        // Exact 4-arc outlines, strictly positive CCW area, and exact lens width = `size`.
        for c in &unit {
            assert_eq!(c.arc_outline.len(), 4);
            assert!(poly_area2(&c.vertices) > 0.);
            assert!(cell_area(c) > 0.);
        }
        assert!((lens1.diameter - size).abs() < 1e-9);
        assert!((lens2.diameter - size).abs() < 1e-9);
        assert!(star.arc_outline.iter().all(|&(_, b)| b < 0.));
        assert!(lens1.arc_outline.iter().all(|&(_, b)| b > 0.));

        // Exact concentric radial web between the star and its neighboring lens around (2r, r).
        let center_n0 = [2. * r, r];
        let star_r = len2(sub2(star.arc_outline[0].0, center_n0));
        let lens_r = len2(sub2(lens2.arc_outline[0].0, center_n0));
        assert!(
            ((star_r - lens_r) - web).abs() < 1e-9,
            "radial rib width {} vs {web}",
            star_r - lens_r
        );
    }

    #[test]
    fn double_shippo_unit_cell_has_exact_arcs_and_uniform_web_across_all_three_opening_types() {
        let size = 6.0;
        let web = 1.5;
        let r = radius(size, web, ShippoStyle::Double);
        let h = 0.5 * r;
        let unit = cells(r, web, ShippoStyle::Double, 0.);
        assert_eq!(unit.len(), 7);

        let diamond = &unit[0];
        let sw_shield = &unit[1];
        let sp_h = &unit[5];
        let sp_v = &unit[6];

        assert_eq!(diamond.arc_outline.len(), 4);
        assert_eq!(sw_shield.arc_outline.len(), 3);
        assert_eq!(sp_h.arc_outline.len(), 4);
        assert_eq!(sp_v.arc_outline.len(), 4);
        for c in &unit {
            assert!(poly_area2(&c.vertices) > 0.);
            assert!(cell_area(c) > 0.);
        }

        // Exact concentric radial rib width `web` between central diamond and SW shield around (h, h).
        let c_ne = [h, h];
        let dia_r = len2(sub2(diamond.arc_outline[2].0, c_ne));
        let shield_r = len2(sub2(sw_shield.arc_outline[1].0, c_ne));
        assert!(
            ((shield_r - dia_r) - web).abs() < 1e-9,
            "diamond-shield rib {} vs {web}",
            shield_r - dia_r
        );

        // Exact concentric radial rib width `web` between horizontal spindle and central diamond around (-h, -h).
        let c_sw = [-h, -h];
        let sp_r = len2(sub2(sp_h.arc_outline[2].0, c_sw));
        let dia_r2 = len2(sub2(diamond.arc_outline[0].0, c_sw));
        assert!(
            ((sp_r - dia_r2) - web).abs() < 1e-9,
            "spindle-diamond rib {} vs {web}",
            sp_r - dia_r2
        );
    }

    #[test]
    fn interlocking_shippo_unit_cell_has_exact_arcs_constant_web_and_exact_partition() {
        let size = 6.0;
        let web = 1.5;
        let a = radius(size, web, ShippoStyle::Interlocking);
        let unit = cells(a, web, ShippoStyle::Interlocking, 0.);
        assert_eq!(unit.len(), 3);

        let star = &unit[0];
        let tri_up = &unit[1];
        let tri_dn = &unit[2];

        assert_eq!(star.arc_outline.len(), 6);
        assert_eq!(tri_up.arc_outline.len(), 3);
        assert_eq!(tri_dn.arc_outline.len(), 3);
        for c in &unit {
            assert!(poly_area2(&c.vertices) > 0.);
            assert!(cell_area(c) > 0.);
        }

        // Exact concentric radial rib `web` between star concave arc and triangle around N0=(a, 0).
        let n0 = [a, 0.];
        let r_star_concave = len2(sub2(star.arc_outline[0].0, n0));
        let r_tri_edge = len2(sub2(tri_up.arc_outline[2].0, n0));
        assert!(
            ((r_star_concave - r_tri_edge) - web).abs() < 1e-9,
            "star-tri R rib {} vs {web}",
            r_star_concave - r_tri_edge
        );

        // Exact concentric radial rib `web` between star convex cap and neighboring star concave arc.
        let r_star_cap = len2(star.arc_outline[1].0);
        assert!(
            ((r_star_concave - r_star_cap) - web).abs() < 1e-9,
            "star-star R rib {} vs {web}",
            r_star_concave - r_star_cap
        );

        // Zero-web limit partitions 100% of the triangular unit cell area a^2 * sqrt(3) / 2.
        let zero = cells(a, 0., ShippoStyle::Interlocking, 0.);
        assert_eq!(zero.len(), 3);
        let sum_area: f64 = zero.iter().map(cell_area).sum();
        let unit_area = a * a * 3_f64.sqrt() * 0.5;
        assert!(
            ((sum_area / unit_area) - 1.).abs() < 5e-3,
            "zero-web partition ratio {} ({} vs {})",
            sum_area / unit_area,
            sum_area,
            unit_area
        );
    }
}
