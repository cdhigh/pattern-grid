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

pub(super) fn generate(domain: Domain2D, spec: &GridSpec, margin: f64) -> Vec<CellCandidate> {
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

    let center = [
        (domain.u_min + domain.u_max) * 0.5,
        (domain.v_min + domain.v_max) * 0.5,
    ];
    let d_max = spec.size;
    let d_min = spec.min_size.clamp(0.4, d_max);
    let r_ref = (half_u.max(half_v) - d_min * 0.5).max(1e-3);
    let slope = (d_max - d_min) / r_ref;
    let partial = spec.clip != CellClip::Whole;
    let extra = if partial { d_min * 0.5 + 0.5 } else { 0.5 };
    let r_max = (half_u + extra).hypot(half_v + extra);

    let in_bounds = |pos: Vec2, radius: f64| -> bool {
        let x_ok = if let Some(w) = wrap {
            pos[0].abs() + radius + spec.web * 0.5 <= w * 0.5 + 1e-9
        } else {
            let pad = if partial { -radius } else { radius };
            pos[0] >= domain.u_min + margin + pad - 0.5
                && pos[0] <= domain.u_max - margin - pad + 0.5
        };
        let pad_v = if partial { -radius } else { radius };
        let y_ok = pos[1] >= domain.v_min + margin + pad_v - 0.5
            && pos[1] <= domain.v_max - margin - pad_v + 0.5;
        x_ok && y_ok
    };

    let base = radians(spec.angle_deg);
    let mut cells = Vec::with_capacity(128);
    if in_bounds(center, d_max * 0.5) {
        cells.push(make_circle(center, d_max));
    }

    let mut prev_r = 0.0_f64;
    let mut prev_d = d_max;
    let mut ring = 1usize;
    while cells.len() < MAX_CANDIDATES {
        let mut r = (prev_r + (prev_d + d_max) * 0.5 + spec.web) / (1. + slope * 0.5);
        let d = if r <= r_ref {
            (d_max - slope * r).max(d_min)
        } else {
            r = prev_r + (prev_d + d_min) * 0.5 + spec.web;
            d_min
        };
        let radius = d * 0.5;
        if r - radius > r_max {
            break;
        }
        let q = (d + spec.web) / (2. * r);
        let mut n = if q >= 1. - 1e-12 {
            1
        } else {
            ((PI / q.asin()) + 1e-9).floor().max(1.) as usize
        };
        while n > 1 && 2. * r * (PI / n as f64).sin() < d + spec.web - 1e-9 {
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
            cells.push(make_circle(pos, d));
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
            assert!(a.center[0] <= w * 0.5 - r - 0.75 + 1e-9);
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
}
