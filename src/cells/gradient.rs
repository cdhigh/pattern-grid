use super::*;

const MAX_CANDIDATES: usize = 4096;

fn make_circle(center: Vec2, diameter: f64) -> CellCandidate {
    let radius = diameter * 0.5;
    CellCandidate {
        kind: CellKind::Circle,
        center,
        diameter,
        outer_radius: radius,
        check_points: circle_check_points(center, radius, 8),
        ..Default::default()
    }
}

fn make_cell(center: Vec2, size: f64, spec: &GridSpec) -> CellCandidate {
    if spec.shape == CellShape::Circle {
        make_circle(center, size)
    } else {
        build_single_cell(center, &GridSpec { size, ..*spec }, false)
    }
}

/// Circumdiameter / `size` multiplier so non-circle shapes keep exact `web` clearance in radial rings.
fn radial_diameter_factor(spec: &GridSpec) -> f64 {
    match spec.shape {
        CellShape::Polygon => 1.0 / (PI / spec.sides.clamp(3, 16) as f64).cos(),
        CellShape::Slot => {
            let r = spec.slot_ratio.max(1.0);
            if spec.stripe_end == StripeEnd::Square {
                r.hypot(1.0)
            } else {
                r
            }
        }
        _ => 1.0,
    }
}

/// Extent (along `angle_deg`, across `angle_deg`) for a cell of size `d` in linear gradient mode.
fn linear_extents(spec: &GridSpec, d: f64) -> (f64, f64) {
    match spec.shape {
        CellShape::Circle | CellShape::Quatrefoil => (d, d),
        CellShape::Slot => (d * spec.slot_ratio.max(1.0), d),
        CellShape::Polygon => {
            let probe = build_single_cell(
                [0., 0.],
                &GridSpec {
                    size: d,
                    angle_deg: 0.,
                    ..*spec
                },
                false,
            );
            let b = bounds(probe.check_points());
            ((b.u_max - b.u_min).max(d), (b.v_max - b.v_min).max(d))
        }
        _ => (d, d),
    }
}

fn generate_linear(domain: Domain2D, spec: &GridSpec, margin: f64) -> Vec<CellCandidate> {
    let width = domain.u_max - domain.u_min;
    let height = domain.v_max - domain.v_min;
    if width <= 0. || height <= 0. {
        return vec![];
    }
    let wrap = spec.wrap_width.filter(|&w| w > 1e-3);
    let partial = spec.clip != CellClip::Whole && spec.shape != CellShape::Quatrefoil;
    let d_max = spec.size;
    let d_min = spec.min_size.clamp(0.4, d_max);

    let theta = radians(spec.angle_deg);
    let (sin, cos) = theta.sin_cos();
    let along = [cos, sin];
    let across = [-sin, cos];

    let u0 = if let Some(w) = wrap {
        -w * 0.5 + spec.web * 0.5
    } else {
        domain.u_min + margin
    };
    let u1 = if let Some(w) = wrap {
        w * 0.5 - spec.web * 0.5
    } else {
        domain.u_max - margin
    };
    let v0 = domain.v_min + margin;
    let v1 = domain.v_max - margin;
    if u1 <= u0 || v1 <= v0 {
        return vec![];
    }

    let corners = [[u0, v0], [u1, v0], [u1, v1], [u0, v1]];
    let (mut a_min, mut a_max) = (f64::INFINITY, f64::NEG_INFINITY);
    let (mut c_min, mut c_max) = (f64::INFINITY, f64::NEG_INFINITY);
    for p in corners {
        let a = dot2(p, along);
        let c = dot2(p, across);
        a_min = a_min.min(a);
        a_max = a_max.max(a);
        c_min = c_min.min(c);
        c_max = c_max.max(c);
    }
    let span_a = (a_max - a_min).max(1e-3);
    let anchor_c = spec
        .anchor_uv
        .map(|a| dot2(a, across))
        .unwrap_or((c_min + c_max) * 0.5);

    let in_bounds = |pos: Vec2, outer_r: f64| -> bool {
        let x_ok = if let Some(w) = wrap {
            pos[0].abs() + outer_r + spec.web * 0.5 <= w * 0.5 + 1e-9
        } else {
            let pad = if partial { -outer_r } else { outer_r };
            pos[0] >= domain.u_min + margin + pad - 0.5
                && pos[0] <= domain.u_max - margin - pad + 0.5
        };
        let pad_v = if partial { -outer_r } else { outer_r };
        let y_ok = pos[1] >= domain.v_min + margin + pad_v - 0.5
            && pos[1] <= domain.v_max - margin - pad_v + 0.5;
        x_ok && y_ok
    };

    let (ext_a0, _) = linear_extents(spec, d_max);
    let (ext_a_end, _) = linear_extents(spec, d_min);
    let mut a = if partial { a_min } else { a_min + ext_a0 * 0.5 };
    let a_limit = if partial {
        a_max + ext_a_end * 0.5
    } else {
        a_max - ext_a_end * 0.5 + 1e-6
    };

    let mut cells = Vec::with_capacity(128);
    let mut strip = 0usize;
    while a <= a_limit && cells.len() < MAX_CANDIDATES {
        let t = ((a - a_min) / span_a).clamp(0., 1.);
        let d = d_max + (d_min - d_max) * t;
        let (ext_a, ext_c) = linear_extents(spec, d);
        let step_c = (ext_c + spec.web).max(0.2);
        let stagger = if strip % 2 == 1 { step_c * 0.5 } else { 0. };
        let origin_c = anchor_c + stagger;
        let pad_c = if partial { ext_c * 0.5 } else { -ext_c * 0.5 };
        let k_start = ((c_min - pad_c - origin_c) / step_c).floor() as i64;
        let k_end = ((c_max + pad_c - origin_c) / step_c).ceil() as i64;
        for k in k_start..=k_end {
            if cells.len() >= MAX_CANDIDATES {
                break;
            }
            let c = origin_c + k as f64 * step_c;
            let pos = [a * along[0] + c * across[0], a * along[1] + c * across[1]];
            let candidate = make_cell(pos, d, spec);
            if in_bounds(pos, candidate.outer_radius) {
                cells.push(candidate);
            }
        }
        // Estimate next strip position and refine once so consecutive strips keep >= spec.web.
        let mut a_next = a + ext_a + spec.web;
        for _ in 0..2 {
            let t_next = ((a_next - a_min) / span_a).clamp(0., 1.);
            let d_next = d_max + (d_min - d_max) * t_next;
            let (ext_a_next, _) = linear_extents(spec, d_next);
            a_next = a + 0.5 * (ext_a + ext_a_next) + spec.web;
        }
        if a_next <= a + 1e-6 {
            break;
        }
        a = a_next;
        strip += 1;
    }
    cells
}

fn boundary_sdf(
    p: Vec2,
    domain: Domain2D,
    outer: Option<&[Vec2]>,
    holes: &[Vec<Vec2>],
    wrap: Option<f64>,
    margin: f64,
) -> f64 {
    let mut d = if let Some(poly) = outer.filter(|o| wrap.is_none() && o.len() >= 3) {
        let dist = dist_to_poly_edges2(poly, p);
        if point_in_poly2(poly, p) {
            dist - margin
        } else {
            -dist - margin
        }
    } else {
        let d_v = (p[1] - (domain.v_min + margin)).min((domain.v_max - margin) - p[1]);
        if wrap.is_some() {
            d_v
        } else {
            let d_u = (p[0] - (domain.u_min + margin)).min((domain.u_max - margin) - p[0]);
            d_u.min(d_v)
        }
    };
    for h in holes {
        if h.len() < 3 {
            continue;
        }
        let dh = dist_to_poly_edges2(h, p);
        let signed = if point_in_poly2(h, p) { -dh } else { dh };
        d = d.min(signed - margin);
    }
    d
}

fn generate_edge_fade(
    domain: Domain2D,
    outer: Option<&[Vec2]>,
    holes: &[Vec<Vec2>],
    spec: &GridSpec,
    margin: f64,
) -> Vec<CellCandidate> {
    let width = domain.u_max - domain.u_min;
    let height = domain.v_max - domain.v_min;
    if width <= 0. || height <= 0. {
        return vec![];
    }
    let wrap = spec.wrap_width.filter(|&w| w > 1e-3);
    let d_max = spec.size.max(0.4);
    let d_min = spec.min_size.clamp(0.4, d_max);
    let factor = radial_diameter_factor(spec);

    let eff_domain = if let Some(poly) = outer.filter(|o| wrap.is_none() && o.len() >= 3) {
        bounds(poly)
    } else if let Some(w) = wrap {
        Domain2D {
            u_min: -0.5 * w,
            u_max: 0.5 * w,
            v_min: domain.v_min,
            v_max: domain.v_max,
        }
    } else {
        domain
    };

    let fade_ref = if spec.edge_fade > 1e-4 {
        spec.edge_fade
    } else {
        let du = (eff_domain.u_max - eff_domain.u_min).max(1e-3);
        let dv = (eff_domain.v_max - eff_domain.v_min).max(1e-3);
        let mut max_sdf = 0.0_f64;
        for iy in 1..=9 {
            for ix in 1..=9 {
                let p = [
                    eff_domain.u_min + du * (ix as f64 / 10.0),
                    eff_domain.v_min + dv * (iy as f64 / 10.0),
                ];
                max_sdf = max_sdf.max(boundary_sdf(p, eff_domain, outer, holes, wrap, margin));
            }
        }
        (max_sdf - 0.5 * d_max * factor).max(d_max * 1.5).max(1e-3)
    };

    // Use hexagonal pitch at d_max so every neighbor pair strictly keeps >= spec.web clearance
    // even as cells smoothly shrink toward the face edges and holes.
    let hex_spec = GridSpec {
        dot_grid: DotGrid::Hexagonal,
        ..*spec
    };
    let lp = lattice_pitch(&hex_spec);
    let mut pitch_x = lp.pitch_x.max(0.4);
    let mut pitch_y = lp.pitch_y.max(0.4);
    let aligned = (spec.angle_deg % 180. + 180.) % 180. < 0.5;
    let seamless = wrap.is_some() && spec.seamless_wrap && aligned;
    if seamless {
        let w = wrap.unwrap();
        let cols = (w / pitch_x).round().max(3.) as i32;
        pitch_x = w / cols as f64;
        if matches!(spec.shape, CellShape::Circle | CellShape::Polygon) {
            pitch_y = pitch_x * (3_f64.sqrt() * 0.5);
        }
    }

    let center = spec.anchor_uv.unwrap_or([
        0.5 * (eff_domain.u_min + eff_domain.u_max),
        0.5 * (eff_domain.v_min + eff_domain.v_max),
    ]);
    let theta = radians(spec.angle_deg);
    let (sin, cos) = theta.sin_cos();
    let corners = [
        [eff_domain.u_min, eff_domain.v_min],
        [eff_domain.u_max, eff_domain.v_min],
        [eff_domain.u_max, eff_domain.v_max],
        [eff_domain.u_min, eff_domain.v_max],
    ];
    let (mut lx_min, mut lx_max) = (f64::INFINITY, f64::NEG_INFINITY);
    let (mut ly_min, mut ly_max) = (f64::INFINITY, f64::NEG_INFINITY);
    for c in corners {
        let rel = sub2(c, center);
        let lx = rel[0] * cos + rel[1] * sin;
        let ly = -rel[0] * sin + rel[1] * cos;
        lx_min = lx_min.min(lx);
        lx_max = lx_max.max(lx);
        ly_min = ly_min.min(ly);
        ly_max = ly_max.max(ly);
    }

    let row_min = ((ly_min - d_max) / pitch_y).floor() as i64;
    let row_max = ((ly_max + d_max) / pitch_y).ceil() as i64;
    let mut cells = Vec::with_capacity(128);
    for row in row_min..=row_max {
        if cells.len() >= MAX_CANDIDATES {
            break;
        }
        let ly = row as f64 * pitch_y;
        let stagger = if row.rem_euclid(2) == 1 {
            pitch_x * lp.stagger
        } else {
            0.0
        };
        let (col_min, col_max) = if seamless {
            let w = wrap.unwrap();
            let cols = (w / pitch_x).round().max(3.) as i64;
            let start = ((-0.5 * w - center[0] - stagger) / pitch_x).ceil() as i64;
            (start, start + cols - 1)
        } else {
            (
                ((lx_min - d_max - stagger) / pitch_x).floor() as i64,
                ((lx_max + d_max - stagger) / pitch_x).ceil() as i64,
            )
        };
        for col in col_min..=col_max {
            if cells.len() >= MAX_CANDIDATES {
                break;
            }
            let lx = col as f64 * pitch_x + stagger;
            let mut pos = [
                center[0] + lx * cos - ly * sin,
                center[1] + lx * sin + ly * cos,
            ];
            if let Some(w) = wrap {
                let half = 0.5 * w;
                pos[0] = (pos[0] + half).rem_euclid(w) - half;
            }
            let sdf = boundary_sdf(pos, eff_domain, outer, holes, wrap, margin);
            if sdf <= 0.0 {
                continue;
            }
            let t = (sdf / fade_ref).clamp(0.0, 1.0);
            let d_target = d_min + (d_max - d_min) * t;
            // Shrink smoothly so boundary cells stay cleanly inside margin without harsh clipping.
            let d_fit = (2.0 * sdf / factor).min(d_target);
            if d_fit < d_min - 1e-6 {
                continue;
            }
            let d = d_fit.clamp(d_min, d_max);
            cells.push(make_cell(pos, d, spec));
        }
    }
    cells
}

pub fn generate_bounded(
    domain: Domain2D,
    outer: Option<&[Vec2]>,
    holes: &[Vec<Vec2>],
    spec: &GridSpec,
    margin: f64,
) -> Vec<CellCandidate> {
    if spec.gradient_dir == GradientDir::EdgeFade {
        return generate_edge_fade(domain, outer, holes, spec, margin);
    }
    generate(domain, spec, margin)
}

pub(super) fn generate(domain: Domain2D, spec: &GridSpec, margin: f64) -> Vec<CellCandidate> {
    if spec.gradient_dir == GradientDir::Linear {
        return generate_linear(domain, spec, margin);
    }
    if spec.gradient_dir == GradientDir::EdgeFade {
        return generate_edge_fade(domain, None, &[], spec, margin);
    }

    let width = domain.u_max - domain.u_min;
    let height = domain.v_max - domain.v_min;
    if width <= 0. || height <= 0. {
        return vec![];
    }
    let wrap = spec.wrap_width.filter(|&w| w > 1e-3);
    let half_u = if let Some(w) = wrap {
        w * 0.5 - spec.web * 0.5
    } else {
        width * 0.5 - margin
    };
    let half_v = height * 0.5 - margin;
    if half_u <= 0. || half_v <= 0. {
        return vec![];
    }

    let center = spec.anchor_uv.unwrap_or([
        (domain.u_min + domain.u_max) * 0.5,
        (domain.v_min + domain.v_max) * 0.5,
    ]);
    let reach_u = if let Some(w) = wrap {
        (w * 0.5 - spec.web * 0.5).max(0.)
    } else {
        (domain.u_max - margin - center[0])
            .abs()
            .max((center[0] - (domain.u_min + margin)).abs())
    };
    let reach_v = (domain.v_max - margin - center[1])
        .abs()
        .max((center[1] - (domain.v_min + margin)).abs());
    let d_max = spec.size;
    let d_min = spec.min_size.clamp(0.4, d_max);
    let factor = radial_diameter_factor(spec);
    let (d_start, d_end) = match spec.gradient_dir {
        GradientDir::RadialIn => (d_min, d_max),
        _ => (d_max, d_min),
    };
    let r_ref = (reach_u.max(reach_v) - d_end * factor * 0.5).max(1e-3);
    // Signed size change per unit radius: negative for Radial (center->edge), positive for RadialIn.
    let slope = (d_end - d_start) / r_ref;
    let partial = spec.clip != CellClip::Whole && spec.shape != CellShape::Quatrefoil;
    let extra = if partial {
        d_end * factor * 0.5 + 0.5
    } else {
        0.5
    };
    let r_max = (reach_u + extra).hypot(reach_v + extra);

    let in_bounds = |pos: Vec2, outer_r: f64| -> bool {
        let x_ok = if let Some(w) = wrap {
            pos[0].abs() + outer_r + spec.web * 0.5 <= w * 0.5 + 1e-9
        } else {
            let pad = if partial { -outer_r } else { outer_r };
            pos[0] >= domain.u_min + margin + pad - 0.5
                && pos[0] <= domain.u_max - margin - pad + 0.5
        };
        let pad_v = if partial { -outer_r } else { outer_r };
        let y_ok = pos[1] >= domain.v_min + margin + pad_v - 0.5
            && pos[1] <= domain.v_max - margin - pad_v + 0.5;
        x_ok && y_ok
    };

    let base = radians(spec.angle_deg);
    let mut cells = Vec::with_capacity(128);
    let center_cell = make_cell(center, d_start, spec);
    if in_bounds(center, center_cell.outer_radius) {
        cells.push(center_cell);
    }

    let mut prev_r = 0.0_f64;
    let mut prev_d = d_start;
    let mut ring = 1usize;
    while cells.len() < MAX_CANDIDATES {
        let denom = (1. - slope * factor * 0.5).max(0.25);
        let mut r = (prev_r + (prev_d + d_start) * factor * 0.5 + spec.web) / denom;
        let d = if r <= r_ref {
            (d_start + slope * r).clamp(d_min, d_max)
        } else {
            r = prev_r + (prev_d + d_end) * factor * 0.5 + spec.web;
            d_end
        };
        // Guarantee strict radial clearance when denom was clamped in steep RadialIn gradients.
        let min_r = prev_r + (prev_d + d) * factor * 0.5 + spec.web;
        if r < min_r {
            r = min_r;
        }
        let eff_d = d * factor;
        let radius = eff_d * 0.5;
        if r - radius > r_max {
            break;
        }
        let q = (eff_d + spec.web) / (2. * r);
        let mut n = if q >= 1. - 1e-12 {
            1
        } else {
            ((PI / q.asin()) + 1e-9).floor().max(1.) as usize
        };
        while n > 1 && 2. * r * (PI / n as f64).sin() < eff_d + spec.web - 1e-9 {
            n -= 1;
        }
        let step = TAU / n as f64;
        let stagger = if ring % 2 == 1 { step * 0.5 } else { 0. };
        let start = base + stagger;
        for j in 0..n {
            if cells.len() >= MAX_CANDIDATES {
                break;
            }
            let (sin, cos) = (start + j as f64 * step).sin_cos();
            let pos = [center[0] + r * cos, center[1] + r * sin];
            if !in_bounds(pos, radius) {
                continue;
            }
            cells.push(make_cell(pos, d, spec));
        }
        prev_r = r;
        prev_d = d;
        ring += 1;
    }
    cells
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shrinks_radially_from_center_and_maintains_minimum_web() {
        let domain = Domain2D {
            u_min: -30.,
            u_max: 30.,
            v_min: -30.,
            v_max: 30.,
        };
        let spec = GridSpec {
            shape: CellShape::Circle,
            dot_grid: DotGrid::Gradient,
            size: 6.,
            min_size: 1.5,
            web: 1.5,
            angle_deg: 15.,
            clip: CellClip::Whole,
            ..Default::default()
        };
        let cells = generate(domain, &spec, 1.5);
        assert!(cells.len() > 80);
        assert_eq!(cells[0].center, [0., 0.]);
        assert!((cells[0].diameter - 6.).abs() < 1e-9);

        let mut min_gap = f64::INFINITY;
        let mut min_d = f64::INFINITY;
        for (i, a) in cells.iter().enumerate() {
            assert_eq!(a.kind, CellKind::Circle);
            assert!(a.diameter >= spec.min_size - 1e-9);
            assert!(a.diameter <= spec.size + 1e-9);
            min_d = min_d.min(a.diameter);
            for b in &cells[i + 1..] {
                let gap = len2(sub2(a.center, b.center)) - (a.diameter + b.diameter) * 0.5;
                min_gap = min_gap.min(gap);
                // Strictly smaller diameter further from center (within tolerance for same ring).
                let ra = len2(a.center);
                let rb = len2(b.center);
                if rb > ra + 1e-6 {
                    assert!(
                        b.diameter <= a.diameter + 1e-9,
                        "expected outer circle ({rb}: {}) <= inner ({ra}: {})",
                        b.diameter,
                        a.diameter
                    );
                }
            }
        }
        assert!(
            min_gap >= spec.web - 1e-6,
            "expected wall >= {}, got {min_gap}",
            spec.web
        );
        assert!(
            min_d < spec.size * 0.5,
            "expected outer circles to shrink significantly, min_d={min_d}"
        );
    }

    #[test]
    fn cylinder_wrap_keeps_web_clearance_across_seam() {
        let w = TAU * 20.;
        let domain = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: -25.,
            v_max: 25.,
        };
        let spec = GridSpec {
            shape: CellShape::Circle,
            dot_grid: DotGrid::Gradient,
            size: 6.,
            min_size: 1.5,
            web: 1.5,
            wrap_width: Some(w),
            ..Default::default()
        };
        let cells = generate(domain, &spec, 1.5);
        assert!(!cells.is_empty());
        for a in &cells {
            let r = a.diameter * 0.5;
            assert!(a.center[0] >= -w * 0.5 + r + 0.75 - 1e-9);
            assert!(a.center[0] <= w * 0.5 - r - 0.75 - 1e-9);
        }
    }

    #[test]
    fn equal_min_size_produces_uniform_concentric_rings() {
        let domain = Domain2D {
            u_min: -25.,
            u_max: 25.,
            v_min: -25.,
            v_max: 25.,
        };
        let spec = GridSpec {
            shape: CellShape::Circle,
            dot_grid: DotGrid::Gradient,
            size: 5.,
            min_size: 5.,
            web: 1.5,
            clip: CellClip::Whole,
            ..Default::default()
        };
        let cells = generate(domain, &spec, 1.5);
        assert!(cells.len() > 10);
        for c in &cells {
            assert!((c.diameter - 5.).abs() < 1e-9);
        }
        // First ring around center should have exactly 6 circles at radius = size + web.
        let ring1: Vec<_> = cells
            .iter()
            .filter(|c| (len2(c.center) - 6.5).abs() < 1e-6)
            .collect();
        assert_eq!(ring1.len(), 6);
    }

    #[test]
    fn generalizes_gradient_to_polygon_slot_quatrefoil_and_radial_in() {
        let domain = Domain2D {
            u_min: -30.,
            u_max: 30.,
            v_min: -30.,
            v_max: 30.,
        };
        for shape in [CellShape::Polygon, CellShape::Slot, CellShape::Quatrefoil] {
            let spec = GridSpec {
                shape,
                dot_grid: DotGrid::Gradient,
                gradient_dir: GradientDir::Radial,
                size: 6.,
                min_size: 2.,
                web: 1.5,
                sides: 6,
                slot_ratio: 2.0,
                clip: CellClip::Whole,
                ..Default::default()
            };
            let cells = generate(domain, &spec, 1.5);
            assert!(cells.len() >= 15, "{shape:?}: only {} cells", cells.len());
            for (i, a) in cells.iter().enumerate() {
                for b in &cells[i + 1..] {
                    let gap = len2(sub2(a.center, b.center)) - (a.outer_radius + b.outer_radius);
                    assert!(
                        gap >= spec.web - 1e-5,
                        "{shape:?}: gap {gap} < web {}",
                        spec.web
                    );
                }
            }
        }

        // RadialIn grows outward from d_min at center toward d_max at edge.
        let inward = generate(
            domain,
            &GridSpec {
                shape: CellShape::Polygon,
                dot_grid: DotGrid::Gradient,
                gradient_dir: GradientDir::RadialIn,
                size: 6.,
                min_size: 2.,
                web: 1.5,
                clip: CellClip::Whole,
                ..Default::default()
            },
            1.5,
        );
        assert!(inward.len() > 20);
        assert!((inward[0].diameter - 2.0).abs() < 1e-9);
        assert!(
            inward.last().unwrap().diameter > 4.5,
            "expected outer cells near d_max, got {}",
            inward.last().unwrap().diameter
        );
    }

    #[test]
    fn linear_gradient_shrinks_along_angle_and_keeps_web() {
        let domain = Domain2D {
            u_min: 0.,
            u_max: 60.,
            v_min: 0.,
            v_max: 30.,
        };
        let spec = GridSpec {
            shape: CellShape::Circle,
            dot_grid: DotGrid::Gradient,
            gradient_dir: GradientDir::Linear,
            size: 6.,
            min_size: 1.5,
            web: 1.5,
            angle_deg: 0.,
            clip: CellClip::Whole,
            ..Default::default()
        };
        let cells = generate(domain, &spec, 1.5);
        assert!(cells.len() > 20);
        let left = cells
            .iter()
            .min_by(|a, b| a.center[0].total_cmp(&b.center[0]))
            .unwrap();
        let right = cells
            .iter()
            .max_by(|a, b| a.center[0].total_cmp(&b.center[0]))
            .unwrap();
        assert!(left.diameter > 5.0 && right.diameter < 2.5);
        for (i, a) in cells.iter().enumerate() {
            for b in &cells[i + 1..] {
                let gap = len2(sub2(a.center, b.center)) - (a.diameter + b.diameter) * 0.5;
                assert!(
                    gap >= spec.web - 1e-5,
                    "linear gap {gap} < web {}",
                    spec.web
                );
            }
        }
    }

    #[test]
    fn edge_fade_gradient_shrinks_toward_outer_border_and_holes_while_keeping_web() {
        let outer = vec![[-35., -25.], [35., -25.], [35., 25.], [-35., 25.]];
        let hole = vec![[-5., -5.], [5., -5.], [5., 5.], [-5., 5.]];
        let domain = bounds(&outer);
        let spec = GridSpec {
            shape: CellShape::Circle,
            dot_grid: DotGrid::Gradient,
            gradient_dir: GradientDir::EdgeFade,
            size: 6.0,
            min_size: 1.5,
            web: 1.5,
            ..Default::default()
        };
        let cells = generate_bounded(
            domain,
            Some(&outer),
            std::slice::from_ref(&hole),
            &spec,
            1.5,
        );
        assert!(cells.len() >= 25, "only {} cells", cells.len());
        let mut min_d = f64::INFINITY;
        let mut max_d = 0.0_f64;
        for (i, a) in cells.iter().enumerate() {
            min_d = min_d.min(a.diameter);
            max_d = max_d.max(a.diameter);
            assert!(
                !point_in_poly2(&hole, a.center),
                "cell center inside hole: {:?}",
                a.center
            );
            for b in &cells[i + 1..] {
                let gap = len2(sub2(a.center, b.center)) - (a.diameter + b.diameter) * 0.5;
                assert!(
                    gap >= spec.web - 1e-5,
                    "edge_fade gap {gap} < web {}",
                    spec.web
                );
            }
        }
        assert!(
            max_d > 5.0 && min_d < 3.5,
            "expected smooth shrink near boundary: min_d={min_d}, max_d={max_d}"
        );
    }
}
