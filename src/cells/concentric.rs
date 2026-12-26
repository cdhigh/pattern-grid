use super::*;

const MIN_OPENING: f64 = 0.2;
// Keep candidate memory bounded before the surface planner applies its cell cap.
const MAX_CANDIDATES: usize = 4096;

pub(super) fn generate(domain: Domain2D, spec: &GridSpec, margin: f64) -> Vec<CellCandidate> {
    let center = spec.anchor_uv.unwrap_or([
        (domain.u_min + domain.u_max) * 0.5,
        (domain.v_min + domain.v_max) * 0.5,
    ]);
    let radius = if spec.anchor_uv.is_some() {
        let du = (domain.u_max - center[0])
            .abs()
            .max((center[0] - domain.u_min).abs());
        let dv = (domain.v_max - center[1])
            .abs()
            .max((center[1] - domain.v_min).abs());
        if spec.clip == CellClip::Whole {
            ((domain.u_max - center[0])
                .min(center[0] - domain.u_min)
                .min(domain.v_max - center[1])
                .min(center[1] - domain.v_min))
            .max(0.)
                - margin
        } else {
            du.hypot(dv)
        }
    } else {
        ((domain.u_max - domain.u_min).min(domain.v_max - domain.v_min) * 0.5) - margin
    };
    let half_web = spec.web * 0.5;
    let step = TAU / spec.spokes as f64;
    // The parallel sides of adjacent spokes meet at this radius. Inside it
    // the spokes already fill the space between them, even with a smaller hub.
    let tip = if spec.spokes == 1 {
        half_web
    } else {
        half_web / (step * 0.5).sin()
    };
    let hub = spec.hub_diameter * 0.5;
    let gap = spec.ring_spacing - spec.web;
    let first_outer = hub + gap;
    let first = ((tip + MIN_OPENING - first_outer) / spec.ring_spacing)
        .ceil()
        .max(0.) as usize;
    let end = (((radius - first_outer + 1e-8) / spec.ring_spacing).floor() + 1.).max(0.) as usize;
    let end = end.min(first.saturating_add(MAX_CANDIDATES / spec.spokes));
    let mut cells = Vec::with_capacity(end.saturating_sub(first) * spec.spokes);
    for band in first..end {
        let inner = (hub + band as f64 * spec.ring_spacing).max(tip);
        let outer = first_outer + band as f64 * spec.ring_spacing;
        let inner_trim = (half_web / inner).clamp(0., 1.).asin();
        let outer_trim = (half_web / outer).asin();
        let inner_sweep = (step - 2. * inner_trim).max(0.);
        let outer_sweep = step - 2. * outer_trim;
        for spoke in 0..spec.spokes {
            let start = radians(spec.angle_deg) + spoke as f64 * step;
            let mut vertices = Vec::new();
            let mut arc_outline = Vec::new();
            let mut arc = |r: f64, angle: f64, sweep: f64| {
                // Tessellate only for clipping and surface probes.
                let sample_step = (2. * (1. - 0.02 / r).clamp(-1., 1.).acos()).min(PI / 18.);
                let samples = ((sweep.abs() / sample_step).ceil() as usize).clamp(1, 90);
                for n in 0..=samples {
                    vertices.push(polar(center, r, angle + sweep * n as f64 / samples as f64));
                }
                // Split large arcs into sweeps of 180 degrees or less for DXF.
                let arcs = ((sweep.abs() / PI).ceil() as usize).max(1);
                let span = sweep / arcs as f64;
                for n in 0..arcs {
                    arc_outline.push((
                        polar(center, r, angle + span * n as f64),
                        (span * 0.25).tan(),
                    ));
                }
                arc_outline.push((polar(center, r, angle + sweep), 0.));
            };
            arc(outer, start + outer_trim, outer_sweep);
            if inner * inner_sweep > 1e-4 {
                arc(inner, start + step - inner_trim, -inner_sweep);
            } else {
                let point = polar(center, tip, start + step * 0.5);
                vertices.push(point);
                arc_outline.push((point, 0.));
            }
            let center = polar(center, (inner + outer) * 0.5, start + step * 0.5);
            cells.push(CellCandidate {
                center,
                diameter: gap,
                outer_radius: radius_sq(&vertices, center).sqrt(),
                vertices,
                arc_outline,
                ..Default::default()
            });
        }
    }
    cells
}

fn polar(center: Vec2, radius: f64, angle: f64) -> Vec2 {
    let (sin, cos) = angle.sin_cos();
    add2(center, [radius * cos, radius * sin])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offsets_spokes_by_half_the_web_and_spaces_rings_radially() {
        let center = [23., 14.];
        let domain = Domain2D {
            u_min: 3.,
            u_max: 43.,
            v_min: -1.,
            v_max: 29.,
        };
        let spec = GridSpec {
            shape: CellShape::Concentric,
            angle_deg: 30.,
            ..Default::default()
        };
        let cells = generate(domain, &spec, 1.5);
        assert_eq!(cells.len(), 16);
        for (band, ring) in cells.as_chunks::<8>().0.iter().enumerate() {
            for (spoke, cell) in ring.iter().enumerate() {
                let angle = radians(30.) + TAU * spoke as f64 / 8.;
                let [outer, _, _, inner] = cell.arc_outline.as_slice() else {
                    panic!("expected two arcs and two straight edges");
                };
                for (p, radius) in [(outer.0, 6.5), (inner.0, 2.)] {
                    let local = rot2(sub2(p, center), -angle);
                    assert!((local[1] - 0.75).abs() < 1e-8);
                    assert!((len2(local) - (radius + 6. * band as f64)).abs() < 1e-8);
                }
            }
        }
    }

    #[test]
    fn spokes_can_meet_at_a_tip_or_leave_one_nearly_full_opening() {
        let domain = Domain2D {
            u_min: -20.,
            u_max: 20.,
            v_min: -20.,
            v_max: 20.,
        };
        for spokes in [1, 2, 32] {
            let cells = generate(
                domain,
                &GridSpec {
                    spokes,
                    hub_diameter: 0.,
                    ..Default::default()
                },
                1.5,
            );
            assert!(!cells.is_empty());
            for cell in cells {
                assert!(point_in_poly2(&cell.vertices, cell.center));
                assert!(poly_area2(&cell.vertices) > 0.);
                assert!(cell.arc_outline.iter().all(|(_, bulge)| bulge.abs() <= 1.));
            }
        }
    }
}
