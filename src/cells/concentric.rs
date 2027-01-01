use super::*;

const MIN_OPENING: f64 = 0.2;
// Keep candidate memory bounded before the surface planner applies its cell cap.
const MAX_CANDIDATES: usize = 4096;

pub(super) fn generate(domain: Domain2D, spec: &GridSpec, margin: f64) -> Vec<CellCandidate> {
    match spec.concentric_style {
        ConcentricStyle::SpiderWeb => return generate_spider_web(domain, spec, margin),
        ConcentricStyle::Wormhole => return generate_wormhole(domain, spec, margin),
        ConcentricStyle::Twisted => return generate_twisted(domain, spec, margin),
        ConcentricStyle::Classic => {}
    }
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

/// Spider-web concentric pattern: straight radial spokes (`spokes >= 3`) joined
/// by inward-bowing scalloped circular arcs offset concentrically by `web / 2`
/// so every curved strand and spoke has exact constant width `web`, exported
/// with exact DXF circular-arc bulges.
fn generate_spider_web(domain: Domain2D, spec: &GridSpec, margin: f64) -> Vec<CellCandidate> {
    if spec.spokes < 3 {
        return vec![];
    }
    let center = spec.anchor_uv.unwrap_or([
        (domain.u_min + domain.u_max) * 0.5,
        (domain.v_min + domain.v_max) * 0.5,
    ]);
    let bounded_circle = spec.anchor_uv.is_none() || spec.clip == CellClip::Whole;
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
    if radius <= MIN_OPENING {
        return vec![];
    }

    let half_web = spec.web * 0.5;
    let step = TAU / spec.spokes as f64;
    let alpha = step * 0.5;
    let (sa, ca) = alpha.sin_cos();
    let tip = half_web / sa;
    let t_tip = half_web * ca / sa;
    // Midpoint inward-sag factor c = R_mid / R_spoke (< cos(alpha)).
    let c_val = (ca - 0.34 * sa).max(0.82 * ca);
    let denom = 2. * (ca - c_val);
    if denom <= 1e-6 {
        return vec![];
    }
    let arc_params = |mid: f64| -> (f64, f64) {
        let r_spoke = mid / c_val;
        let xc = r_spoke * (1. - c_val * c_val) / denom;
        let rho = xc - mid;
        (xc, rho)
    };
    let intersect_top = |xc: f64, r_arc: f64| -> Option<Vec2> {
        let d_perp = xc * sa - half_web;
        let disc = r_arc * r_arc - d_perp * d_perp;
        if disc <= 1e-12 {
            return None;
        }
        let t = xc * ca - disc.sqrt();
        if t <= t_tip + 1e-4 {
            return None;
        }
        Some([half_web * sa + t * ca, -half_web * ca + t * sa])
    };

    let hub = spec.hub_diameter * 0.5;
    let gap = spec.ring_spacing - spec.web;
    if gap < MIN_OPENING - 1e-9 {
        return vec![];
    }
    let max_bands = (MAX_CANDIDATES / spec.spokes).max(1);
    let first = (((tip + MIN_OPENING + half_web) - (hub + spec.ring_spacing)) / spec.ring_spacing)
        .ceil()
        .max(0.) as usize;
    let max_mid = if bounded_circle {
        radius * c_val + spec.ring_spacing
    } else {
        radius + spec.ring_spacing
    };
    let end = (((max_mid - hub) / spec.ring_spacing).floor().max(0.) as usize)
        .min(first.saturating_add(max_bands));

    let mut cells = Vec::with_capacity(end.saturating_sub(first) * spec.spokes);
    for band in first..end {
        let mid_in = hub + band as f64 * spec.ring_spacing;
        let mid_out = mid_in + spec.ring_spacing;
        if !bounded_circle && mid_in + half_web >= radius {
            break;
        }
        let (xc_out, rho_out) = arc_params(mid_out);
        let r_out = rho_out + half_web;
        let Some([x_out, y_out]) = intersect_top(xc_out, r_out) else {
            continue;
        };
        if bounded_circle && x_out.hypot(y_out) > radius + 1e-6 {
            break;
        }
        let x_out_mid = mid_out - half_web;
        let (xc_in, rho_in) = arc_params(mid_in);
        let r_in = rho_in - half_web;
        let inner_arc = if r_in > 1e-4 && mid_in + half_web > tip + 1e-3 {
            intersect_top(xc_in, r_in)
        } else {
            None
        };
        let x_in_mid = if inner_arc.is_some() {
            mid_in + half_web
        } else {
            tip
        };
        if x_out_mid - x_in_mid < MIN_OPENING - 1e-6 {
            continue;
        }
        let phi_out = y_out.atan2(xc_out - x_out);
        let out_bulge = (-0.5 * phi_out).tan();
        let out_step = (2. * (1. - 0.02 / r_out).clamp(-1., 1.).acos()).min(PI / 18.);
        let out_samples = (((2. * phi_out / out_step).ceil() as usize).clamp(4, 64) + 1) & !1;

        let inner_info = inner_arc.map(|[x_in, y_in]| {
            let phi_in = y_in.atan2(xc_in - x_in);
            let in_bulge = (0.5 * phi_in).tan();
            let in_step = (2. * (1. - 0.02 / r_in).clamp(-1., 1.).acos()).min(PI / 18.);
            let in_samples = (((2. * phi_in / in_step).ceil() as usize).clamp(4, 64) + 1) & !1;
            (x_in, y_in, phi_in, in_bulge, in_samples)
        });

        let local_mid_x = 0.5 * (x_in_mid + x_out_mid);
        for spoke in 0..spec.spokes {
            let bisector = radians(spec.angle_deg) + spoke as f64 * step + alpha;
            let (sb, cb) = bisector.sin_cos();
            let to_world = |[lx, ly]: Vec2| add2(center, [lx * cb - ly * sb, lx * sb + ly * cb]);

            let mut vertices =
                Vec::with_capacity(out_samples + 2 + inner_info.map_or(1, |(_, _, _, _, s)| s + 1));
            for n in 0..=out_samples {
                let a = PI + phi_out - (2. * phi_out) * (n as f64 / out_samples as f64);
                let (s, c) = a.sin_cos();
                vertices.push(to_world([xc_out + r_out * c, r_out * s]));
            }
            let mut arc_outline = Vec::with_capacity(4);
            arc_outline.push((to_world([x_out, -y_out]), out_bulge));
            arc_outline.push((to_world([x_out, y_out]), 0.));

            if let Some((x_in, y_in, phi_in, in_bulge, in_samples)) = inner_info {
                for n in 0..=in_samples {
                    let a = PI - phi_in + (2. * phi_in) * (n as f64 / in_samples as f64);
                    let (s, c) = a.sin_cos();
                    vertices.push(to_world([xc_in + r_in * c, r_in * s]));
                }
                arc_outline.push((to_world([x_in, y_in]), in_bulge));
                arc_outline.push((to_world([x_in, -y_in]), 0.));
            } else {
                let pt = to_world([tip, 0.]);
                vertices.push(pt);
                arc_outline.push((pt, 0.));
            }

            let cell_center = to_world([local_mid_x, 0.]);
            cells.push(CellCandidate {
                center: cell_center,
                diameter: gap,
                outer_radius: radius_sq(&vertices, cell_center).sqrt(),
                vertices,
                arc_outline,
                ..Default::default()
            });
        }
    }
    cells
}

/// Exact DXF bulge for the circular arc starting at `a`, passing through `m`,
/// and ending at `b` via the inscribed-angle identity `tan(beta / 2)`.
fn three_point_bulge(a: Vec2, m: Vec2, b: Vec2) -> f64 {
    let w1 = sub2(m, a);
    let w2 = sub2(b, m);
    let l1 = len2(w1);
    let l2 = len2(w2);
    if l1 < 1e-6 || l2 < 1e-6 {
        return 0.;
    }
    let denom = l1 * l2 + dot2(w1, w2);
    if denom <= 1e-12 {
        return 0.;
    }
    let cross = w1[0] * w2[1] - w1[1] * w2[0];
    let bulge = cross / denom;
    if bulge.abs() < 1e-4 {
        0.
    } else {
        bulge.clamp(-0.95, 0.95)
    }
}

/// Push `a` followed by interior sample points along the circular arc from `a`
/// to `b` with DXF bulge `bulge` (excluding `b`, which starts the next edge).
fn push_bulge_arc_samples(a: Vec2, b: Vec2, bulge: f64, out: &mut Vec<Vec2>) {
    out.push(a);
    if bulge.abs() <= 1e-4 {
        return;
    }
    let d = sub2(b, a);
    let chord = len2(d);
    if chord <= 1e-6 {
        return;
    }
    let sweep = 4. * bulge.atan();
    let half_sin = (0.5 * sweep).sin().abs();
    if half_sin <= 1e-6 {
        return;
    }
    let radius = (0.5 * chord) / half_sin;
    let mid = [0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1])];
    let n = [-d[1] / chord, d[0] / chord];
    let off = chord * (1. - bulge * bulge) / (4. * bulge);
    let center = [mid[0] + n[0] * off, mid[1] + n[1] * off];
    let a0 = (a[1] - center[1]).atan2(a[0] - center[0]);
    let segs = ((sweep.abs() / (PI / 24.)).ceil() as usize).clamp(3, 12);
    for k in 1..segs {
        let ang = a0 + sweep * (k as f64 / segs as f64);
        let (s, c) = ang.sin_cos();
        out.push([center[0] + radius * c, center[1] + radius * s]);
    }
}

/// Offset curve (straight line or concentric circle) obtained by shifting a
/// 3-point centerline arc inward by exact perpendicular distance `half_web`.
#[derive(Clone, Copy)]
enum OffsetCurve {
    Line {
        p: Vec2,
        n_left: Vec2,
    },
    Circle {
        center: Vec2,
        radius: f64,
        ccw: bool,
    },
}

fn offset_arc_side(a: Vec2, m: Vec2, b: Vec2, half_web: f64) -> Option<OffsetCurve> {
    let d = sub2(b, a);
    let chord = len2(d);
    if chord <= 1e-6 {
        return None;
    }
    let n_left = [-d[1] / chord, d[0] / chord];
    let bulge = three_point_bulge(a, m, b);
    if bulge.abs() <= 1e-4 {
        return Some(OffsetCurve::Line {
            p: [a[0] + n_left[0] * half_web, a[1] + n_left[1] * half_web],
            n_left,
        });
    }
    let sweep = 4. * bulge.atan();
    let half_sin = (0.5 * sweep).sin().abs();
    if half_sin <= 1e-6 {
        return None;
    }
    let r = (0.5 * chord) / half_sin;
    let mid = [0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1])];
    let off = chord * (1. - bulge * bulge) / (4. * bulge);
    let center = [mid[0] + n_left[0] * off, mid[1] + n_left[1] * off];
    if bulge > 0. {
        let radius = r - half_web;
        (radius > 1e-4).then_some(OffsetCurve::Circle {
            center,
            radius,
            ccw: true,
        })
    } else {
        Some(OffsetCurve::Circle {
            center,
            radius: r + half_web,
            ccw: false,
        })
    }
}

fn intersect_offset_curves(c1: OffsetCurve, c2: OffsetCurve, hint: Vec2) -> Option<Vec2> {
    let mut cands = [None; 2];
    match (c1, c2) {
        (OffsetCurve::Line { p: p1, n_left: n1 }, OffsetCurve::Line { p: p2, n_left: n2 }) => {
            let det = n1[0] * n2[1] - n1[1] * n2[0];
            if det.abs() <= 1e-9 {
                return None;
            }
            let r1 = dot2(p1, n1);
            let r2 = dot2(p2, n2);
            cands[0] = Some([
                (r1 * n2[1] - n1[1] * r2) / det,
                (n1[0] * r2 - r1 * n2[0]) / det,
            ]);
        }
        (
            OffsetCurve::Circle {
                center: p1,
                radius: r1,
                ..
            },
            OffsetCurve::Circle {
                center: p2,
                radius: r2,
                ..
            },
        ) => {
            let d_vec = sub2(p2, p1);
            let d = len2(d_vec);
            if d <= 1e-9 || d > r1 + r2 + 1e-9 || d < (r1 - r2).abs() - 1e-9 {
                return None;
            }
            let a = (r1 * r1 - r2 * r2 + d * d) / (2. * d);
            let hh = (r1 * r1 - a * a).max(0.).sqrt();
            let mx = p1[0] + a * d_vec[0] / d;
            let my = p1[1] + a * d_vec[1] / d;
            let rx = -d_vec[1] * hh / d;
            let ry = d_vec[0] * hh / d;
            cands[0] = Some([mx + rx, my + ry]);
            cands[1] = Some([mx - rx, my - ry]);
        }
        (OffsetCurve::Circle { center, radius, .. }, OffsetCurve::Line { p, n_left })
        | (OffsetCurve::Line { p, n_left }, OffsetCurve::Circle { center, radius, .. }) => {
            let s = dot2(sub2(p, center), n_left);
            if s.abs() > radius + 1e-9 {
                return None;
            }
            let hh = (radius * radius - s * s).max(0.).sqrt();
            let t = [-n_left[1], n_left[0]];
            let bx = center[0] + n_left[0] * s;
            let by = center[1] + n_left[1] * s;
            cands[0] = Some([bx + t[0] * hh, by + t[1] * hh]);
            cands[1] = Some([bx - t[0] * hh, by - t[1] * hh]);
        }
    }
    cands
        .into_iter()
        .flatten()
        .min_by(|&a, &b| dist_sq2(a, hint).total_cmp(&dist_sq2(b, hint)))
}

fn offset_curve_bulge(curve: OffsetCurve, a: Vec2, b: Vec2) -> Option<f64> {
    match curve {
        OffsetCurve::Line { .. } => Some(0.),
        OffsetCurve::Circle { center, ccw, .. } => {
            let a0 = (a[1] - center[1]).atan2(a[0] - center[0]);
            let a1 = (b[1] - center[1]).atan2(b[0] - center[0]);
            let da = if ccw {
                (a1 - a0).rem_euclid(TAU)
            } else {
                -((a0 - a1).rem_euclid(TAU))
            };
            if da.abs() >= PI - 1e-4 {
                return None;
            }
            let bulge = (0.25 * da).tan();
            Some(if bulge.abs() < 1e-4 { 0. } else { bulge })
        }
    }
}

/// 3D perspective Wormhole (toroidal-bowl gravity well) concentric pattern.
/// Projects a C1 toroidal funnel + concave dish onto 2D with exact front-lip
/// silhouette occlusion, then offsets every projected curve inward by exact
/// `web / 2` in 2D screen space so every rib has exact uniform printable width
/// `web`, exporting each opening as a lightweight 4-arc DXF LWPOLYLINE.
fn generate_wormhole(domain: Domain2D, spec: &GridSpec, margin: f64) -> Vec<CellCandidate> {
    if spec.spokes < 6 {
        return vec![];
    }
    let gap = spec.ring_spacing - spec.web;
    if gap < MIN_OPENING - 1e-9 {
        return vec![];
    }
    let center = spec.anchor_uv.unwrap_or([
        (domain.u_min + domain.u_max) * 0.5,
        (domain.v_min + domain.v_max) * 0.5,
    ]);
    let w_span = (domain.u_max - domain.u_min - 2. * margin).max(0.);
    let h_span = (domain.v_max - domain.v_min - 2. * margin).max(0.);
    let dim = w_span.min(h_span);
    if dim < spec.web * 2. + MIN_OPENING {
        return vec![];
    }

    let rad = radians(spec.angle_deg);
    let (sa_rot, ca_rot) = rad.sin_cos();
    let local_domain = bounds(
        &[
            [domain.u_min, domain.v_min],
            [domain.u_max, domain.v_min],
            [domain.u_max, domain.v_max],
            [domain.u_min, domain.v_max],
        ]
        .map(|p| rot2(sub2(p, center), -rad)),
    );
    let lo_u = local_domain.u_min + margin;
    let hi_u = local_domain.u_max - margin;
    let lo_v = local_domain.v_min + margin;
    let hi_v = local_domain.v_max - margin;
    let max_reach = lo_u.abs().max(hi_u.abs()).hypot(lo_v.abs().max(hi_v.abs()));

    // C1 toroidal-bowl wormhole surface (unit arc-length along phi):
    //   phi < 0         : vertical throat cylinder of radius r0
    //   0 <= phi <= pi/2: quarter-circle toroidal lip of bend radius rb
    //   phi > pi/2      : concave circular dish curving upward (prevents top horizon squish)
    let rb = dim * 0.44;
    let r0 = (spec.hub_diameter * 0.5).clamp(dim * 0.035, dim * 0.35);
    let r_dish = rb * 2.2;
    let half_pi = PI * 0.5;
    let psi_max = 0.82_f64;
    let s_turn = r_dish * psi_max;
    let (sp_max, cp_max) = psi_max.sin_cos();

    let surf = |phi: f64, th: f64| -> (Vec3, Vec3) {
        let (st, ct) = th.sin_cos();
        if phi < 0. {
            let r = r0;
            let z = -rb + rb * phi;
            ([r * ct, r * st, z], [-ct, -st, 0.])
        } else if phi <= half_pi {
            let (sp, cp) = phi.sin_cos();
            let r = r0 + rb * (1. - cp);
            let z = -rb * (1. - sp);
            ([r * ct, r * st, z], [-cp * ct, -cp * st, sp])
        } else {
            let s = rb * (phi - half_pi);
            if s <= s_turn {
                let psi = s / r_dish;
                let (sp, cp) = psi.sin_cos();
                let r = r0 + rb + r_dish * sp;
                let z = r_dish * (1. - cp);
                ([r * ct, r * st, z], [-sp * ct, -sp * st, cp])
            } else {
                let extra = s - s_turn;
                let r = r0 + rb + r_dish * sp_max + extra * cp_max;
                let z = r_dish * (1. - cp_max) + extra * sp_max;
                ([r * ct, r * st, z], [-sp_max * ct, -sp_max * st, cp_max])
            }
        }
    };

    // Tilted pinhole camera looking from front-above (-Y, +Z) down into the throat.
    let cam_dist = rb * 3.6;
    let cam_pitch = 50_f64.to_radians();
    let eye = [0., -cam_dist * cam_pitch.cos(), cam_dist * cam_pitch.sin()];
    let target = [0., 0., -rb * 0.25];
    let fwd = norm3(sub3(target, eye)).unwrap_or([0., 1., 0.]);
    let right = [1., 0., 0.];
    let up = cross3(right, fwd);
    let focal = dim * 1.45;

    let project = |p: Vec3| -> Option<(Vec2, f64)> {
        let v = sub3(p, eye);
        let w = dot3(v, fwd);
        if w <= 1e-3 {
            return None;
        }
        let sc = focal / w;
        Some(([dot3(v, right) * sc, dot3(v, up) * sc], w))
    };

    let front_dot = |phi: f64, th: f64| -> f64 {
        let (p, n) = surf(phi, th);
        let to_eye = sub3(eye, p);
        let d = len3(to_eye);
        if d <= 1e-9 {
            return 0.;
        }
        dot3(n, to_eye) / d
    };

    // Precompute exact front-lip fold silhouette (sx -> (sy_lip, w_lip)) for theta in [-pi, 0].
    let mut fold: Vec<(f64, f64, f64)> = Vec::with_capacity(181);
    for k in 0..=180 {
        let th = -PI + PI * (k as f64 / 180.);
        let phi_f = if front_dot(0., th) >= 0. {
            0.
        } else {
            let (mut lo, mut hi) = (0., half_pi);
            for _ in 0..24 {
                let mid = 0.5 * (lo + hi);
                if front_dot(mid, th) < 0. {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            hi
        };
        let (p, _) = surf(phi_f, th);
        if let Some(([sx, sy], w)) = project(p) {
            fold.push((sx, sy, w));
        }
    }
    fold.sort_by(|a, b| a.0.total_cmp(&b.0));

    let lip_at = |sx: f64| -> Option<(f64, f64)> {
        if fold.len() < 2 || sx < fold[0].0 || sx > fold[fold.len() - 1].0 {
            return None;
        }
        let mut lo = 0;
        let mut hi = fold.len() - 1;
        while hi - lo > 1 {
            let mid = (lo + hi) / 2;
            if fold[mid].0 <= sx {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let (x0, y0, w0) = fold[lo];
        let (x1, y1, w1) = fold[hi];
        let t = (sx - x0) / (x1 - x0).max(1e-9);
        Some((y0 + t * (y1 - y0), w0 + t * (w1 - w0)))
    };

    let half_web = spec.web * 0.5;
    let dphi = (spec.ring_spacing / rb).max(0.03);
    let dth = TAU / spec.spokes as f64;
    let min_open = (gap * 0.12).clamp(0.30, 0.60);
    let min_area = (min_open * min_open * 0.5).max(0.12);

    // Determine phi range covering deep throat out to the farthest corner of the face.
    let phi_start = -2.2_f64;
    let phi_end = (half_pi + (max_reach * 2.4 / rb).max(3.5)).min(half_pi + 12.);
    let max_bands = (MAX_CANDIDATES / spec.spokes).max(1);
    let n_bands = (((phi_end - phi_start) / dphi).ceil().max(1.) as usize).min(max_bands);

    let to_world = |[lx, ly]: Vec2| {
        add2(
            center,
            [lx * ca_rot - ly * sa_rot, lx * sa_rot + ly * ca_rot],
        )
    };
    let mut cells = Vec::new();

    for bi in 0..n_bands {
        let p0 = phi_start + bi as f64 * dphi;
        let p1 = p0 + dphi;
        let pm = 0.5 * (p0 + p1);
        for sj in 0..spec.spokes {
            // Center a radial spoke at bottom-center (-pi/2) to match classic wormhole symmetry.
            let t0 = -half_pi + (sj as f64 + 0.5) * dth;
            let t1 = t0 + dth;
            let tm = 0.5 * (t0 + t1);

            let eval_centerline = |phi: f64, th: f64| -> Option<Vec2> {
                if front_dot(phi, th) <= 0.04 {
                    return None;
                }
                let (p3, _) = surf(phi, th);
                let (pt2, w) = project(p3)?;
                // Keep back-wall centerline cells strictly above the front lip fold by half_web
                // so after inward half_web offset the front lip rib is at least `web` wide.
                if let Some((ly, lw)) = lip_at(pt2[0])
                    && w > lw + 1e-2
                    && pt2[1] < ly + half_web
                {
                    return None;
                }
                Some(pt2)
            };

            let Some(c0) = eval_centerline(p0, t0) else {
                continue;
            };
            let Some(m01) = eval_centerline(p0, tm) else {
                continue;
            };
            let Some(c1) = eval_centerline(p0, t1) else {
                continue;
            };
            let Some(m12) = eval_centerline(pm, t1) else {
                continue;
            };
            let Some(c2) = eval_centerline(p1, t1) else {
                continue;
            };
            let Some(m23) = eval_centerline(p1, tm) else {
                continue;
            };
            let Some(c3) = eval_centerline(p1, t0) else {
                continue;
            };
            let Some(m30) = eval_centerline(pm, t0) else {
                continue;
            };
            let Some(mid_pt) = eval_centerline(pm, tm) else {
                continue;
            };

            // Quick domain bounding and minimum-span rejection before arc offsetting.
            let b8 = bounds(&[c0, m01, c1, m12, c2, m23, c3, m30]);
            if b8.u_max < lo_u - 0.5
                || b8.u_min > hi_u + 0.5
                || b8.v_max < lo_v - 0.5
                || b8.v_min > hi_v + 0.5
            {
                continue;
            }
            if len2(sub2(m01, m23)) < spec.web + min_open
                || len2(sub2(m12, m30)) < spec.web + min_open
            {
                continue;
            }

            let mut corners = [c0, c1, c2, c3];
            let mut mids = [m01, m12, m23, m30];
            if poly_area2(&[c0, m01, c1, m12, c2, m23, c3, m30]) < 0. {
                corners = [c0, c3, c2, c1];
                mids = [m30, m23, m12, m01];
            }

            // Offset each centerline circular arc / line inward by exact 2D `half_web`.
            let Some(k0) = offset_arc_side(corners[0], mids[0], corners[1], half_web) else {
                continue;
            };
            let Some(k1) = offset_arc_side(corners[1], mids[1], corners[2], half_web) else {
                continue;
            };
            let Some(k2) = offset_arc_side(corners[2], mids[2], corners[3], half_web) else {
                continue;
            };
            let Some(k3) = offset_arc_side(corners[3], mids[3], corners[0], half_web) else {
                continue;
            };
            let curves = [k0, k1, k2, k3];

            let Some(ic0) = intersect_offset_curves(curves[3], curves[0], corners[0]) else {
                continue;
            };
            let Some(ic1) = intersect_offset_curves(curves[0], curves[1], corners[1]) else {
                continue;
            };
            let Some(ic2) = intersect_offset_curves(curves[1], curves[2], corners[2]) else {
                continue;
            };
            let Some(ic3) = intersect_offset_curves(curves[2], curves[3], corners[3]) else {
                continue;
            };
            let inset_corners = [ic0, ic1, ic2, ic3];

            // Reject pinched/inverted cells where inward offset collapsed or flipped an edge.
            let mut valid = true;
            let mut bulges = [0.; 4];
            for k in 0..4 {
                let next = (k + 1) % 4;
                let orig_d = sub2(corners[next], corners[k]);
                let new_d = sub2(inset_corners[next], inset_corners[k]);
                if dot2(orig_d, new_d) <= 1e-4 || len2(new_d) < min_open * 0.5 {
                    valid = false;
                    break;
                }
                let max_jump = (spec.web * 2.5).max(len2(orig_d));
                if len2(sub2(inset_corners[k], corners[k])) > max_jump {
                    valid = false;
                    break;
                }
                let Some(b) = offset_curve_bulge(curves[k], inset_corners[k], inset_corners[next])
                else {
                    valid = false;
                    break;
                };
                bulges[k] = b;
            }
            if !valid {
                continue;
            }

            let mut arc_outline = Vec::with_capacity(4);
            let mut vertices = Vec::with_capacity(20);
            for k in 0..4 {
                let a = to_world(inset_corners[k]);
                let b = to_world(inset_corners[(k + 1) % 4]);
                let bulge = bulges[k];
                arc_outline.push((a, bulge));
                push_bulge_arc_samples(a, b, bulge, &mut vertices);
            }
            if poly_area2(&vertices) * 0.5 < min_area {
                continue;
            }
            let cell_center = to_world(mid_pt);
            if !point_in_poly2(&vertices, cell_center) {
                continue;
            }
            let span_a = len2(sub2(
                [
                    0.5 * (inset_corners[0][0] + inset_corners[1][0]),
                    0.5 * (inset_corners[0][1] + inset_corners[1][1]),
                ],
                [
                    0.5 * (inset_corners[2][0] + inset_corners[3][0]),
                    0.5 * (inset_corners[2][1] + inset_corners[3][1]),
                ],
            ));
            let span_b = len2(sub2(
                [
                    0.5 * (inset_corners[1][0] + inset_corners[2][0]),
                    0.5 * (inset_corners[1][1] + inset_corners[2][1]),
                ],
                [
                    0.5 * (inset_corners[3][0] + inset_corners[0][0]),
                    0.5 * (inset_corners[3][1] + inset_corners[0][1]),
                ],
            ));
            cells.push(CellCandidate {
                center: cell_center,
                diameter: span_a.min(span_b),
                outer_radius: radius_sq(&vertices, cell_center).sqrt(),
                vertices,
                arc_outline,
                ..Default::default()
            });
        }
    }
    cells
}

/// Exact inward offset of a CCW triangle `(p0, p1, p2)` by perpendicular distance `half_web`
/// on all three edges. Because every triangle's inset is homothetic around its incenter, the
/// resulting rib thickness across every shared polygon edge is exact `web`.
fn inset_triangle(p0: Vec2, p1: Vec2, p2: Vec2, half_web: f64) -> Option<([Vec2; 3], Vec2, f64)> {
    let a = len2(sub2(p2, p1));
    let b = len2(sub2(p0, p2));
    let c = len2(sub2(p1, p0));
    let perim = a + b + c;
    if perim <= 1e-9 {
        return None;
    }
    let area2 = (p1[0] - p0[0]) * (p2[1] - p0[1]) - (p1[1] - p0[1]) * (p2[0] - p0[0]);
    if area2 <= 1e-9 {
        return None;
    }
    let r_in = area2 / perim;
    let clear_r = r_in - half_web;
    if 2. * clear_r < MIN_OPENING - 1e-6 {
        return None;
    }
    let incenter = [
        (a * p0[0] + b * p1[0] + c * p2[0]) / perim,
        (a * p0[1] + b * p1[1] + c * p2[1]) / perim,
    ];
    let scale = clear_r / r_in;
    let shift = |p: Vec2| {
        [
            incenter[0] + (p[0] - incenter[0]) * scale,
            incenter[1] + (p[1] - incenter[1]) * scale,
        ]
    };
    Some(([shift(p0), shift(p1), shift(p2)], incenter, 2. * clear_r))
}

/// Twisted concentric pursuit polygons (`ConcentricStyle::Twisted`, default 4 spokes =
/// Twisted Concentric Squares). Nested N-gons spiral inward with constant pursuit twist
/// `delta` derived from `ring_spacing`, carving N congruent triangular openings per layer
/// separated by exact constant `web` ribs down to `hub_diameter`.
fn generate_twisted(domain: Domain2D, spec: &GridSpec, margin: f64) -> Vec<CellCandidate> {
    let n = spec.spokes;
    if n < 3 {
        return vec![];
    }
    let gap = spec.ring_spacing - spec.web;
    if gap < MIN_OPENING - 1e-9 {
        return vec![];
    }
    let center = spec.anchor_uv.unwrap_or([
        (domain.u_min + domain.u_max) * 0.5,
        (domain.v_min + domain.v_max) * 0.5,
    ]);
    let step = TAU / n as f64;
    let alpha = PI / n as f64;
    let ca = alpha.cos();
    let half_web = spec.web * 0.5;
    // Offset by `alpha` so N=4 at `angle_deg = 0` has axis-aligned horizontal/vertical edges.
    let ang0 = radians(spec.angle_deg) + alpha;

    let r_inset_outer = if spec.anchor_uv.is_some() && spec.clip != CellClip::Whole {
        let du = (domain.u_max - center[0])
            .abs()
            .max((center[0] - domain.u_min).abs());
        let dv = (domain.v_max - center[1])
            .abs()
            .max((center[1] - domain.v_min).abs());
        du.hypot(dv) / ca
    } else {
        let left = (center[0] - domain.u_min - margin).max(0.);
        let right = (domain.u_max - center[0] - margin).max(0.);
        let bot = (center[1] - domain.v_min - margin).max(0.);
        let top = (domain.v_max - center[1] - margin).max(0.);
        let mut r_fit = f64::INFINITY;
        for k in 0..n {
            let (s, c) = (ang0 + k as f64 * step).sin_cos();
            if c > 1e-9 {
                r_fit = r_fit.min(right / c);
            } else if c < -1e-9 {
                r_fit = r_fit.min(left / -c);
            }
            if s > 1e-9 {
                r_fit = r_fit.min(top / s);
            } else if s < -1e-9 {
                r_fit = r_fit.min(bot / -s);
            }
        }
        r_fit
    };
    if !r_inset_outer.is_finite() || r_inset_outer * ca <= MIN_OPENING {
        return vec![];
    }

    let r0 = r_inset_outer + half_web / ca;
    let apothem0 = r0 * ca;
    let hub_r = spec.hub_diameter * 0.5;
    if apothem0 - half_web <= hub_r + MIN_OPENING {
        return vec![];
    }

    // Derive self-similar pursuit twist `delta` from `ring_spacing / apothem0`,
    // bounded to keep every spiral layer crisp and chiral.
    let delta_min = (0.14 * alpha).min(radians(7.0));
    let delta_max = 0.55 * alpha;
    let ratio_target = ((apothem0 - spec.ring_spacing) / apothem0).clamp(ca + 1e-4, 0.995);
    let delta = (alpha - (ca / ratio_target).clamp(-1., 1.).acos()).clamp(delta_min, delta_max);
    let shrink = ca / (alpha - delta).cos();

    let max_bands = (MAX_CANDIDATES / n).max(1);
    let mut cells = Vec::with_capacity(n * 16);
    let mut r_cur = r0;
    let mut ang = ang0;
    let mut outer_v = Vec::with_capacity(n);
    let mut inner_v = Vec::with_capacity(n);

    for _ in 0..max_bands {
        let r_next = r_cur * shrink;
        if r_next * ca < hub_r - 1e-6 {
            break;
        }
        outer_v.clear();
        inner_v.clear();
        for k in 0..n {
            outer_v.push(polar(center, r_cur, ang + k as f64 * step));
            inner_v.push(polar(center, r_next, ang + delta + k as f64 * step));
        }
        let mut added = 0usize;
        for k in 0..n {
            let Some((tri, tri_center, clear_d)) =
                inset_triangle(outer_v[k], inner_v[k], inner_v[(k + n - 1) % n], half_web)
            else {
                continue;
            };
            let vertices = tri.to_vec();
            cells.push(CellCandidate {
                center: tri_center,
                diameter: clear_d,
                outer_radius: radius_sq(&vertices, tri_center).sqrt(),
                sides: 3,
                vertices,
                ..Default::default()
            });
            added += 1;
        }
        if added == 0 {
            break;
        }
        r_cur = r_next;
        ang += delta;
    }
    cells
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
                for (p, radius) in [(outer.0, 7.5), (inner.0, 3.)] {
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

    #[test]
    fn spider_web_preserves_exact_concentric_web_arcs_tip_wedges_and_anchor_clipping() {
        let domain = Domain2D {
            u_min: -45.,
            u_max: 45.,
            v_min: -45.,
            v_max: 45.,
        };
        let outer = [[-45., -45.], [45., -45.], [45., 45.], [-45., 45.]];
        for spokes in [3, 6, 8, 12, 24] {
            let spec = GridSpec {
                shape: CellShape::Concentric,
                concentric_style: ConcentricStyle::SpiderWeb,
                spokes,
                ring_spacing: 6.0,
                hub_diameter: if spokes == 8 { 0.0 } else { 5.0 },
                web: 1.5,
                angle_deg: 15.,
                ..Default::default()
            };
            let cells = generate(domain, &spec, 2.0);
            assert!(
                cells.len() >= spokes * 2,
                "spokes={spokes}: expected >=2 bands, got {}",
                cells.len()
            );
            for cell in &cells {
                assert!(poly_area2(&cell.vertices) > 0., "strictly CCW");
                assert!(point_in_poly2(&cell.vertices, cell.center));
                assert!(cell.arc_outline.len() == 3 || cell.arc_outline.len() == 4);
                // Outer scalloped arc curves inward (negative bulge), inner curves outward (positive bulge).
                assert!(cell.arc_outline[0].1 < 0., "outer arc must curve inward");
                if cell.arc_outline.len() == 4 {
                    assert!(cell.arc_outline[2].1 > 0., "inner arc must curve outward");
                }
                assert!(cell.arc_outline.iter().all(|(_, b)| b.abs() < 1.0));
            }
            // Verify exact radial rib thickness `web` at the sector midpoint between band 0 and band 1.
            let b0 = &cells[0];
            let b1 = &cells[spokes];
            let bisector = radians(spec.angle_deg) + PI / spokes as f64;
            let dir = [bisector.cos(), bisector.sin()];
            let proj_mid = |c: &CellCandidate, is_outer: bool| {
                // Midpoint vertex along the bisector ray lies at y_local == 0.
                c.vertices
                    .iter()
                    .filter(|&&p| {
                        let cross = p[0] * dir[1] - p[1] * dir[0];
                        cross.abs() < 0.05
                    })
                    .map(|&p| dot2(p, dir))
                    .fold(
                        if is_outer {
                            f64::NEG_INFINITY
                        } else {
                            f64::INFINITY
                        },
                        if is_outer { f64::max } else { f64::min },
                    )
            };
            let r_outer_b0 = proj_mid(b0, true);
            let r_inner_b1 = proj_mid(b1, false);
            assert!(
                ((r_inner_b1 - r_outer_b0) - spec.web).abs() < 0.05,
                "spokes={spokes}: midpoint rib {} vs {}",
                r_inner_b1 - r_outer_b0,
                spec.web
            );
        }

        // Corner-anchored Spider Web expands across the full face and exact-arc clips cleanly.
        let corner_spec = GridSpec {
            shape: CellShape::Concentric,
            concentric_style: ConcentricStyle::SpiderWeb,
            spokes: 8,
            ring_spacing: 7.0,
            hub_diameter: 4.0,
            web: 1.5,
            clip: CellClip::Free,
            anchor_uv: Some([-45., -45.]),
            ..Default::default()
        };
        let raw = generate(domain, &corner_spec, 2.0);
        let clipped = clip_cells_to_boundary(raw, &outer, &[], &corner_spec, 2.0, false);
        assert!(clipped.len() > 8);
        assert!(
            clipped
                .iter()
                .all(|c| !c.arc_outline.is_empty() && cell_area(c) > 0.)
        );
    }

    #[test]
    fn wormhole_emits_4_arc_non_overlapping_cells_with_exact_bulge_and_clipping() {
        // Exact 3-point bulge verification on quarter-circle CCW/CW and straight line.
        let q_ccw = three_point_bulge([1., 0.], [FRAC_1_SQRT_2, FRAC_1_SQRT_2], [0., 1.]);
        assert!((q_ccw - (SQRT_2 - 1.)).abs() < 1e-9);
        let q_cw = three_point_bulge([0., 1.], [FRAC_1_SQRT_2, FRAC_1_SQRT_2], [1., 0.]);
        assert!((q_cw + (SQRT_2 - 1.)).abs() < 1e-9);
        assert_eq!(three_point_bulge([0., 0.], [1., 0.], [2., 0.]), 0.);

        let domain = Domain2D {
            u_min: -30.,
            u_max: 30.,
            v_min: -50.,
            v_max: 50.,
        };
        let outer = [[-30., -50.], [30., -50.], [30., 50.], [-30., 50.]];
        let spec = GridSpec {
            shape: CellShape::Concentric,
            concentric_style: ConcentricStyle::Wormhole,
            spokes: 20,
            ring_spacing: 5.5,
            hub_diameter: 5.0,
            web: 1.5,
            ..Default::default()
        };
        let raw = generate(domain, &spec, 2.0);
        assert!(
            raw.len() > 100,
            "expected >100 wormhole cells, got {}",
            raw.len()
        );
        for c in &raw {
            assert_eq!(
                c.arc_outline.len(),
                4,
                "each wormhole opening uses 4 exact arcs"
            );
            assert!(poly_area2(&c.vertices) > 0., "strictly CCW");
            assert!(point_in_poly2(&c.vertices, c.center));
            assert!(c.arc_outline.iter().all(|(_, b)| b.abs() < 1.0));
        }

        // Verify zero cell-to-cell overlap and uniform printable rib clearance >= web.
        let mut min_gap = f64::INFINITY;
        for i in 0..raw.len() {
            for j in (i + 1)..raw.len() {
                let a = &raw[i];
                let b = &raw[j];
                if dist_sq2(a.center, b.center)
                    > (a.outer_radius + b.outer_radius + spec.web * 2.0).powi(2)
                {
                    continue;
                }
                assert!(
                    !point_in_poly2(&b.vertices, a.center)
                        && !point_in_poly2(&a.vertices, b.center),
                    "overlapping wormhole cells {i} and {j}"
                );
                for &p in &a.vertices {
                    min_gap = min_gap.min(dist_to_poly_edges2(&b.vertices, p));
                }
                for &p in &b.vertices {
                    min_gap = min_gap.min(dist_to_poly_edges2(&a.vertices, p));
                }
            }
        }
        assert!(
            min_gap >= spec.web - 0.05,
            "Wormhole uniform rib clearance {min_gap} < web {}",
            spec.web
        );

        // Exact-arc boundary clipping across tall panel + 90-degree rotation.
        let clipped = clip_cells_to_boundary(raw, &outer, &[], &spec, 2.0, false);
        assert!(clipped.len() > 80);
        assert!(
            clipped
                .iter()
                .all(|c| !c.arc_outline.is_empty() && cell_area(c) > 0.)
        );

        let rot90 = GridSpec {
            angle_deg: 90.,
            ..spec
        };
        let rot_clipped = clip_cells_to_boundary(
            generate(domain, &rot90, 2.0),
            &outer,
            &[],
            &rot90,
            2.0,
            false,
        );
        assert!(rot_clipped.len() > 80);
    }

    #[test]
    fn twisted_emits_exact_web_pursuit_polygons_with_cn_symmetry_fillet_and_bounds() {
        let domain = Domain2D {
            u_min: -30.,
            u_max: 30.,
            v_min: -30.,
            v_max: 30.,
        };
        let outer = [[-30., -30.], [30., -30.], [30., 30.], [-30., 30.]];
        for &spokes in &[3usize, 4, 6, 8] {
            let web = 1.5;
            let margin = 1.5;
            let spec = GridSpec {
                shape: CellShape::Concentric,
                concentric_style: ConcentricStyle::Twisted,
                spokes,
                ring_spacing: 5.0,
                hub_diameter: 6.0,
                web,
                corner_radius: 0.3,
                ..Default::default()
            };
            assert!(spec.supports_corner_radius());
            assert!(spec.supports_corner_style());
            let raw = generate(domain, &spec, margin);
            assert!(
                raw.len() >= spokes * 3 && raw.len().is_multiple_of(spokes),
                "spokes={spokes}: got {} cells",
                raw.len()
            );

            // Every triangle fits strictly inside `[u_min+margin, u_max-margin] x [v_min+margin, v_max-margin]`.
            let limit = 30.0 - margin + 1e-5;
            let mut min_gap = f64::INFINITY;
            for i in 0..raw.len() {
                assert_eq!(raw[i].vertices.len(), 3);
                assert!(poly_area2(&raw[i].vertices) > 0.05);
                assert!(point_in_poly2(&raw[i].vertices, raw[i].center));
                for &[x, y] in &raw[i].vertices {
                    assert!(
                        x.abs() <= limit && y.abs() <= limit,
                        "spokes={spokes}: vertex ({x}, {y}) exceeded limit {limit}"
                    );
                }
                for j in (i + 1)..raw.len() {
                    for &p in &raw[i].vertices {
                        min_gap = min_gap.min(dist_to_poly_edges2(&raw[j].vertices, p));
                    }
                    for &p in &raw[j].vertices {
                        min_gap = min_gap.min(dist_to_poly_edges2(&raw[i].vertices, p));
                    }
                }
            }
            assert!(
                (min_gap - web).abs() < 1e-5,
                "twisted spokes={spokes}: min_gap={min_gap} vs web={web}"
            );

            // Exact CN rotational symmetry around (0, 0).
            let (sn, cn) = (TAU / spokes as f64).sin_cos();
            for c in &raw {
                let target = [
                    c.center[0] * cn - c.center[1] * sn,
                    c.center[0] * sn + c.center[1] * cn,
                ];
                assert!(
                    raw.iter().any(|o| dist_sq2(o.center, target) < 1e-4),
                    "spokes={spokes}: missing CN partner for {:?}",
                    c.center
                );
            }

            // Boundary clip + Fillet/Chamfer produce valid positive-area contours.
            for corner_style in [CornerStyle::Fillet, CornerStyle::Chamfer] {
                let cs = GridSpec {
                    corner_style,
                    ..spec
                };
                let mut clipped =
                    clip_cells_to_boundary(raw.clone(), &outer, &[], &cs, margin, false);
                assert_eq!(clipped.len(), raw.len());
                apply_corner_radius(&mut clipped, &cs);
                for c in &clipped {
                    assert!(cell_area(c) > 0.05);
                }
            }
        }
    }
}
