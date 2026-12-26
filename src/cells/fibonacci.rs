use super::*;

// Minimum normalized pairwise distance sqrt(m + n + 1 - 2*sqrt((m+0.5)(n+0.5))*cos((n-m)*gamma))
// across Vogel's phyllotaxis spiral r_n = c * sqrt(n + 0.5), reached at pair (0, 3).
pub(crate) const MIN_SPACING: f64 = 1.546034309;
const MAX_CANDIDATES: usize = 4096;

pub(super) fn generate(domain: Domain2D, spec: &GridSpec, margin: f64) -> Vec<CellCandidate> {
    let width = domain.u_max - domain.u_min;
    let height = domain.v_max - domain.v_min;
    if width <= 0. || height <= 0. {
        return vec![];
    }
    let center = spec.anchor_uv.unwrap_or([
        (domain.u_min + domain.u_max) * 0.5,
        (domain.v_min + domain.v_max) * 0.5,
    ]);
    let proto = build_single_cell([0.; 2], spec, false);
    let r_cell = proto.outer_radius;
    let c = (2. * r_cell + spec.web) / MIN_SPACING;
    let wrap = spec.wrap_width.filter(|&w| w > 1e-3);
    let partial = spec.clip != CellClip::Whole && spec.shape != CellShape::Quatrefoil;
    let pad = if partial { -r_cell } else { r_cell };
    let u_lo = if let Some(w) = wrap {
        -w * 0.5 + r_cell + spec.web * 0.5
    } else {
        domain.u_min + margin + pad - 0.5
    };
    let u_hi = if let Some(w) = wrap {
        w * 0.5 - r_cell - spec.web * 0.5
    } else {
        domain.u_max - margin - pad + 0.5
    };
    let v_lo = domain.v_min + margin + pad - 0.5;
    let v_hi = domain.v_max - margin - pad + 0.5;
    if u_lo > u_hi || v_lo > v_hi {
        return vec![];
    }
    let reach_u = (u_hi - center[0]).abs().max((center[0] - u_lo).abs());
    let reach_v = (v_hi - center[1]).abs().max((center[1] - v_lo).abs());
    let r_max = reach_u.hypot(reach_v);
    let raw_count = ((r_max / c).powi(2) - 0.5).floor();
    if raw_count < 0. {
        return vec![];
    }
    let count = ((raw_count as usize) + 1).min(MAX_CANDIDATES);
    let golden = PI * (3. - 5_f64.sqrt());
    let base = radians(spec.angle_deg);
    let mut cells = Vec::with_capacity(count.min(256));
    for n in 0..count {
        let r = c * (n as f64 + 0.5).sqrt();
        let (sin, cos) = (base + n as f64 * golden).sin_cos();
        let pos = [center[0] + r * cos, center[1] + r * sin];
        if pos[0] < u_lo || pos[0] > u_hi || pos[1] < v_lo || pos[1] > v_hi {
            continue;
        }
        cells.push(build_single_cell(pos, spec, false));
    }
    cells
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maintains_minimum_web_between_all_neighbor_circles() {
        let domain = Domain2D {
            u_min: -50.,
            u_max: 50.,
            v_min: -50.,
            v_max: 50.,
        };
        let spec = GridSpec {
            shape: CellShape::Circle,
            dot_grid: DotGrid::Fibonacci,
            size: 6.,
            web: 1.5,
            angle_deg: 25.,
            ..Default::default()
        };
        let cells = generate(domain, &spec, 1.5);
        assert!(cells.len() > 80);
        let mut min_gap = f64::INFINITY;
        for (i, a) in cells.iter().enumerate() {
            assert_eq!(a.kind, CellKind::Circle);
            for b in &cells[i + 1..] {
                min_gap = min_gap.min(len2(sub2(a.center, b.center)) - spec.size);
            }
        }
        assert!(
            min_gap >= spec.web - 1e-6,
            "expected wall >= {}, got {min_gap}",
            spec.web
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
            dot_grid: DotGrid::Fibonacci,
            size: 6.,
            web: 1.5,
            wrap_width: Some(w),
            ..Default::default()
        };
        let cells = generate(domain, &spec, 1.5);
        assert!(!cells.is_empty());
        for a in &cells {
            assert!(a.center[0] >= -w * 0.5 + 3. + 0.75 - 1e-9);
            assert!(a.center[0] <= w * 0.5 - 3. - 0.75 + 1e-9);
        }
    }
}
