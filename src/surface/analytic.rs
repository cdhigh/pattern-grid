use super::*;
use rings::{Layout, partial_count};
mod sphere;
mod torus;
pub(super) use sphere::sphere;
pub(super) use torus::torus;

pub(super) fn turn(x: Vec3, y: Vec3, a: f64) -> Vec3 {
    let (s, c) = a.sin_cos();
    add3(scale3(x, c), scale3(y, s))
}
fn oriented(v: Vec3, convex: bool) -> Vec3 {
    if convex { v } else { scale3(v, -1.) }
}
fn axial(v: Vec3, axis: Vec3) -> Vec3 {
    sub3(v, scale3(axis, dot3(v, axis)))
}
fn bounds(values: impl Iterator<Item = f64>) -> (f64, f64) {
    values.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), x| {
        (lo.min(x), hi.max(x))
    })
}
fn outward(hit: &ClassifyItem, rad: Vec3) -> bool {
    hit.class != "on" || hit.normal.is_none_or(|n| dot3(n, rad) >= 0.)
}
pub(super) fn sag(r: f64, w: f64) -> f64 {
    r - (r * r - (r * r * 0.95).min(w * w)).max(0.).sqrt()
}
pub(super) fn procedural(s: &GridSpec) -> bool {
    s.is_fibonacci()
        || s.is_gradient()
        || s.is_packed()
        || s.is_striped_square()
        || s.is_styled_square()
        || s.is_interlaced_diamond()
        || s.is_plaid_diamond()
        || s.is_pinwheel_diamond()
        || s.is_chevron_diamond()
        || s.is_bracketed_diamond()
        || s.is_weave_diamond()
        || s.is_styled_triangle()
        || s.is_styled_clover()
        || s.has_circle_gaps()
        || matches!(
            s.shape,
            CellShape::Seigaiha
                | CellShape::Shippo
                | CellShape::Kumiko
                | CellShape::Kagome
                | CellShape::IsometricCube
                | CellShape::YChevron
                | CellShape::Voronoi
                | CellShape::IceRay
                | CellShape::LeafVein
                | CellShape::Concentric
                | CellShape::Stripe
        )
}
pub(super) fn scaled_cell(s: &GridSpec, scale: f64) -> CellCandidate {
    build_single_cell(
        [0.; 2],
        &GridSpec {
            size: if scale < 0.999 {
                s.size * scale
            } else {
                s.size
            },
            ..*s
        },
        false,
    )
}
pub(super) fn pattern(
    origin: Vec3,
    axis: Vec3,
    count: usize,
    angle_deg: f64,
) -> Option<CircularPattern> {
    (count > 1).then_some(CircularPattern {
        origin,
        dir: axis,
        count,
        angle_deg,
    })
}
fn rectangular(d: Domain2D, s: &GridSpec, m: f64, wrap: bool) -> Vec<CellCandidate> {
    let Domain2D {
        u_min: a,
        u_max: b,
        v_min: c,
        v_max: e,
    } = d;
    clip_cells_to_boundary(
        generate_cells(d, s, m),
        &[[a, c], [b, c], [b, e], [a, e]],
        &[],
        s,
        m,
        wrap,
    )
}

struct ArcFrame {
    rad: Vec3,
    tan: Vec3,
    span: f64,
    full: bool,
    convex: bool,
    mid_on: bool,
}
struct Section {
    origin: Vec3,
    axis: Vec3,
    mid: f64,
    r: f64,
    height: Option<f64>,
}
impl Section {
    // The pick normal and all angle probes fit in the same classify_points batch.
    fn probe(&self, ctx: &mut Context, i: &FaceInput, pts: &[Vec3]) -> Result<ArcFrame> {
        let Self {
            origin,
            axis,
            mid,
            r,
            height,
        } = *self;
        let cylinder = height.is_some();
        let n = if cylinder { 32 } else { 24 };
        let b = ortho_basis(axis);
        let mut rad = norm3(axial(sub3(i.face.point, origin), axis)).unwrap_or(b.x);
        let mut tan = norm3(cross3(axis, rad)).unwrap_or(b.y);
        let center = add3(origin, scale3(axis, mid));
        let dirs: Vec<_> = (0..n)
            .map(|k| turn(b.x, b.y, k as f64 * TAU / n as f64))
            .collect();
        let mut probes: Vec<_> = dirs.iter().map(|&d| add3(center, scale3(d, r))).collect();
        if cylinder {
            probes.push(add3(center, scale3(rad, r)));
        }
        probes.push(i.face.point);
        let mut hits = ctx.classify(i.body, &probes, Some(&i.face.name))?;
        let convex = outward(&hits.pop().unwrap(), rad);
        let mid_on = cylinder && hits.pop().unwrap().class == "on";
        let full = hits.iter().filter(|h| h.class == "on").count() >= n - 2
            && height.is_none_or(|h| TAU * r * h > 1e-6 && i.face.area / (TAU * r * h) > 0.85);
        let mut span = TAU;
        if !full {
            let (mut start, mut gap) = (0, 0);
            for j in 0..n {
                let mut len = 0;
                while len < n && hits[(j + len) % n].class != "on" {
                    len += 1
                }
                if len > gap {
                    start = j;
                    gap = len
                }
            }
            if gap > 0 && gap < n {
                let a = ((start as f64 + gap as f64 / 2.) / n as f64 * TAU + PI) % TAU;
                rad = turn(b.x, b.y, a);
                tan = norm3(cross3(axis, rad)).unwrap_or(b.y);
            }
            let angles = pts
                .iter()
                .map(|&p| axial(sub3(p, origin), axis))
                .filter(|&p| len3(p) >= 1e-6)
                .chain(
                    dirs.into_iter()
                        .zip(hits)
                        .filter(|(_, h)| cylinder && h.class == "on")
                        .map(|(d, _)| d),
                )
                .map(|v| wrap_angle(dot3(v, tan).atan2(dot3(v, rad))));
            let (lo, hi) = bounds(angles);
            if (cylinder && hi - lo >= 1e-4) || (!cylinder && hi > lo + 0.05) {
                rad = norm3(turn(rad, tan, (lo + hi) * 0.5)).unwrap_or(rad);
                tan = norm3(cross3(axis, rad)).unwrap_or(tan);
                span = hi - lo
            } else {
                span = height.map_or(FRAC_PI_2, |h| {
                    (i.face.area / (r * h.max(1.))).clamp(0.1, TAU - 0.1)
                });
            }
        }
        Ok(ArcFrame {
            rad,
            tan,
            span,
            full,
            convex,
            mid_on,
        })
    }
}
fn pick(ctx: &mut Context, i: &FaceInput, pt: Vec3) -> Result<Vec3> {
    let on = ctx.classify(i.body, &[pt], Some(&i.face.name))?[0].class == "on";
    Ok(round3(if on { pt } else { i.pick_point }))
}

/// Project a closed 3D sketch loop onto a cylinder's unwrapped `(u, v)` plane continuously so
/// loops crossing the `±π` seam never tear across the circumference. On full cylinders, loops
/// straddling `±πr` emit both seam-shifted copies so cells on either side are clipped cleanly.
fn project_cyl_loop(
    pts_3d: &[Vec3],
    origin: Vec3,
    axis: Vec3,
    rad: Vec3,
    tan: Vec3,
    r: f64,
    full: bool,
) -> Vec<Vec<Vec2>> {
    if pts_3d.len() < 3 || r <= 1e-6 {
        return vec![];
    }
    let w = TAU * r;
    let mut prev_theta: Option<f64> = None;
    let mut poly = Vec::with_capacity(pts_3d.len());
    let (mut u_lo, mut u_hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for &pt in pts_3d {
        let rel = sub3(pt, origin);
        let v = dot3(rel, axis);
        let rv = axial(rel, axis);
        let raw = dot3(rv, tan).atan2(dot3(rv, rad));
        let theta = match prev_theta {
            None => raw,
            Some(prev) => prev + wrap_angle(raw - prev),
        };
        prev_theta = Some(theta);
        let u = theta * r;
        u_lo = u_lo.min(u);
        u_hi = u_hi.max(u);
        poly.push([u, v]);
    }
    if poly_area2(&poly).abs() <= 1e-4 {
        return vec![];
    }
    if poly_area2(&poly) < 0.0 {
        poly.reverse();
    }
    // Shift the unwrapped polygon by an integer number of turns so its midpoint lies in [-w/2, w/2).
    let u_mid = 0.5 * (u_lo + u_hi);
    let turns = (u_mid / w).round();
    if turns != 0.0 {
        let shift = -turns * w;
        for p in &mut poly {
            p[0] += shift;
        }
        u_lo += shift;
        u_hi += shift;
    }
    let mut out = vec![poly.clone()];
    if full {
        let half_w = 0.5 * w;
        if u_lo < -half_w - 1e-6 {
            out.push(poly.iter().map(|&[u, v]| [u + w, v]).collect());
        }
        if u_hi > half_w + 1e-6 {
            out.push(poly.iter().map(|&[u, v]| [u - w, v]).collect());
        }
    }
    out
}

pub(super) fn cylinder(ctx: &mut Context, i: &FaceInput, p: &Params) -> Result<Plan> {
    let CylinderInfo {
        origin: raw_o,
        axis: raw_axis,
        radius: r,
    } = i.face.cylinder.unwrap();
    let coaxial = match i.stitch {
        Some(StitchRef::Coaxial {
            origin,
            axis,
            rad,
            tan,
            v_mid,
        }) => Some((origin, axis, rad, tan, v_mid)),
        _ => None,
    };
    let (o, axis) = if let Some((co_o, co_axis, _, _, _)) = coaxial {
        (co_o, co_axis)
    } else {
        (raw_o, norm3(raw_axis).unwrap_or([0., 0., 1.]))
    };
    let pts = edge_sample_points(i.edges);
    let (mut lo, mut hi) = bounds(pts.iter().map(|&v| dot3(sub3(v, o), axis)));
    if hi - lo < 1e-4 {
        let h = (i.face.area / (TAU * r)).max(1.);
        let z = dot3(sub3(i.face.point, o), axis);
        lo = z - h / 2.;
        hi = z + h / 2.;
    }
    let mid = (lo + hi) * 0.5;
    let ArcFrame {
        rad,
        tan,
        span,
        full,
        convex,
        mid_on,
    } = Section {
        origin: o,
        axis,
        mid,
        r,
        height: Some(hi - lo),
    }
    .probe(ctx, i, &pts)?;
    let plane_r = if convex {
        r + (r * 0.1).clamp(0.5, 2.)
    } else {
        (r - (r * 0.25).min(1.)).max(0.2)
    };
    let mut plane = Plane::rounded(add3(o, scale3(rad, plane_r)), tan, axis);
    let seed_plane = if let Some((co_o, co_axis, co_rad, co_tan, _)) = coaxial {
        Plane::rounded(add3(co_o, scale3(co_rad, plane_r)), co_tan, co_axis)
    } else {
        plane
    };
    let wrap_width = full.then_some(TAU * r);
    let mut spec = p.spec(&seed_plane, wrap_width, false);
    let project_cyl = |pt: Vec3| -> Vec2 {
        let rel = sub3(pt, o);
        let v = dot3(rel, axis);
        let rv = axial(rel, axis);
        let u = wrap_angle(dot3(rv, tan).atan2(dot3(rv, rad))) * r;
        [u, v]
    };
    if let Some(dir) = ctx.refs.align_dir_3d {
        let du = dot3(dir, tan);
        let dv = dot3(dir, axis);
        if du.hypot(dv) > 1e-4 {
            spec.angle_deg += dv.atan2(du).to_degrees();
        }
    }
    if let Some(anchor_3d) = ctx.refs.anchor_3d {
        spec.anchor_uv = Some(project_cyl(anchor_3d));
    } else if let Some((_, _, co_rad, co_tan, v_mid)) = coaxial {
        let d_theta = wrap_angle(dot3(rad, co_tan).atan2(dot3(rad, co_rad)));
        spec.anchor_uv = Some([-d_theta * r, v_mid]);
    }
    let domain = Domain2D {
        u_min: -span * r / 2.,
        u_max: span * r / 2.,
        v_min: lo,
        v_max: hi,
    };
    let surface = |[u, v]: Vec2| add3(add3(o, scale3(axis, v)), scale3(turn(rad, tan, u / r), r));
    let face_pick_point = if full {
        round3(if mid_on {
            surface([0., mid])
        } else {
            i.pick_point
        })
    } else {
        pick(ctx, i, surface([0., mid]))?
    };
    let mut keepout_holes: Vec<Vec<Vec2>> = Vec::new();
    let mut hollow_keepouts: Vec<(Vec<Vec2>, Vec<Vec<Vec2>>)> = Vec::new();
    for k in &ctx.refs.keepouts {
        let outers = project_cyl_loop(&k.outer_3d, o, axis, rad, tan, r, full);
        if k.holes_3d.is_empty() {
            keepout_holes.extend(outers);
        } else {
            let inner_loops: Vec<Vec<Vec2>> = k
                .holes_3d
                .iter()
                .flat_map(|h| project_cyl_loop(h, o, axis, rad, tan, r, full))
                .collect();
            for ko_outer in outers {
                if inner_loops.is_empty() {
                    keepout_holes.push(ko_outer);
                } else {
                    hollow_keepouts.push((ko_outer, inner_loops.clone()));
                }
            }
        }
    }
    let aligned_h = {
        let d = (spec.angle_deg - 90.).rem_euclid(180.);
        d < 0.5 || 180. - d < 0.5
    };
    let full_turn_bands = full
        && !p.straight
        && spec.is_classic_stripe()
        && spec.seamless_wrap
        && aligned_h
        && keepout_holes.is_empty()
        && hollow_keepouts.is_empty()
        && ctx.refs.regions.is_empty();
    if full_turn_bands {
        // Place the sketch plane strictly tangent to the cylinder (unrounded origin) so
        // SolidCraft's `infer_cylinder_emboss` routes full-circumference horizontal stripes
        // into exact analytical annular rings/grooves (`emboss_full_bands`).
        plane = Plane {
            origin: add3(o, scale3(rad, r)),
            x_dir: tan,
            y_dir: axis,
        };
    }
    let Domain2D {
        u_min: a,
        u_max: b,
        v_min: c,
        v_max: e,
    } = domain;
    let rect_frame = [[a, c], [b, c], [b, e], [a, e]];
    let generated = if spec.is_gradient() && spec.gradient_dir == GradientDir::EdgeFade {
        generate_gradient_bounded(domain, None, &keepout_holes, &spec, p.margin)
    } else {
        generate_cells(domain, &spec, p.margin)
    };
    let mut raw = clip_cells_to_boundary(
        generated,
        &rect_frame,
        &keepout_holes,
        &spec,
        p.margin,
        full,
    );
    if !hollow_keepouts.is_empty() {
        raw = apply_hollow_keepouts(raw, &rect_frame, &hollow_keepouts, &spec, p.margin, full);
    }
    if !ctx.refs.regions.is_empty() {
        let mut region_polys: Vec<(Vec<Vec2>, Vec<Vec<Vec2>>)> = Vec::new();
        for reg in &ctx.refs.regions {
            let outers = project_cyl_loop(&reg.outer_3d, o, axis, rad, tan, r, full);
            let mut holes = keepout_holes.clone();
            for h in &reg.holes_3d {
                holes.extend(project_cyl_loop(h, o, axis, rad, tan, r, full));
            }
            for outer in outers {
                region_polys.push((outer, holes.clone()));
            }
        }
        raw = clip_to_regions(raw, &region_polys, &spec, p.margin, full);
    }
    let cells = filter_cells_by_classify(
        ctx,
        i,
        domain,
        &spec,
        p.max_cells,
        raw,
        |pt| Some(surface(pt)),
        0.,
    )?;
    let max_half_u = cells
        .iter()
        .map(|c| {
            let pts = c.check_points();
            if pts.is_empty() {
                c.outer_radius
            } else {
                let (lo_u, hi_u) = bounds(pts.iter().map(|p| p[0]));
                (c.center[0] - lo_u).max(hi_u - c.center[0])
            }
        })
        .fold(0_f64, f64::max);
    let mut max_emboss_depth = (r * 0.8 - 0.15).max(0.1);
    if !full_turn_bands && convex != p.raised && max_half_u > 0. {
        max_emboss_depth = max_emboss_depth.min((r - max_half_u - 0.25).max(0.1));
    }
    Ok(Plan {
        plane,
        kind: Kind::Cylinder,
        domain,
        wrap_width,
        full_turn_bands,
        max_emboss_depth: Some(max_emboss_depth),
        extrude_sweep_distance: r * 2.2,
        face_pick_point,
        cells,
        cyl_meta: Some(CylEmbossMeta {
            origin: o,
            axis,
            radial: rad,
            tangent: tan,
            radius: r,
            convex,
            full,
        }),
        ..Default::default()
    })
}

/// When any cylinder emboss cell spans too wide a circumferential arc for
/// SolidCraft's per-profile tangent-plane projection, split wide cells into
/// two disjoint emboss batches with exact `sin` pre-compensation and place
/// `face_pick_point` on an untouched part of the wall so both emboss passes
/// resolve cleanly.
pub(super) fn split_wide_cylinder_emboss(plan: &mut Plan, p: &Params) {
    let Some(meta) = plan.cyl_meta else {
        return;
    };
    let r = meta.radius;
    let Some((batch1, batch2)) = crate::cells::split_wide_for_cylinder(&plan.cells, r) else {
        // Moderately wide straight-edge profiles (`0.45 * r < span <= 1.15 * r`)
        // stay in a single emboss pass without overlapping batches; prewarp `u`
        // so SolidCraft's tangent-plane `arcsin` lands vertices at exact arc length.
        let mut warped_any = false;
        for c in &mut plan.cells {
            if !c.arc_outline.is_empty() || c.vertices.len() < 3 {
                continue;
            }
            let (lo_u, hi_u) = bounds(c.vertices.iter().map(|pt| pt[0]));
            if hi_u - lo_u > 0.45 * r {
                crate::cells::prewarp_cylinder_u(&mut c.vertices, r);
                let (lo_u2, hi_u2) = bounds(c.vertices.iter().map(|pt| pt[0]));
                let (lo_v2, hi_v2) = bounds(c.vertices.iter().map(|pt| pt[1]));
                c.center = [0.5 * (lo_u2 + hi_u2), 0.5 * (lo_v2 + hi_v2)];
                c.outer_radius = c
                    .vertices
                    .iter()
                    .map(|&pt| len2(sub2(pt, c.center)))
                    .fold(0_f64, f64::max);
                c.check_points.clear();
                warped_any = true;
            }
        }
        if warped_any {
            let max_half_u = plan
                .cells
                .iter()
                .map(|c| {
                    let pts = c.check_points();
                    if pts.is_empty() {
                        c.outer_radius
                    } else {
                        let (lo_u, hi_u) = bounds(pts.iter().map(|pt| pt[0]));
                        (c.center[0] - lo_u).max(hi_u - c.center[0])
                    }
                })
                .fold(0_f64, f64::max);
            let mut max_emboss_depth = (r * 0.8 - 0.15).max(0.1);
            if meta.convex != p.raised && max_half_u > 0. {
                max_emboss_depth = max_emboss_depth.min((r - max_half_u - 0.25).max(0.1));
            }
            plan.max_emboss_depth = Some(max_emboss_depth);
        }
        return;
    };
    let surface = |[u, v]: Vec2| {
        add3(
            add3(meta.origin, scale3(meta.axis, v)),
            scale3(turn(meta.radial, meta.tangent, u / r), r),
        )
    };
    let point_clearance = |pt: Vec2, batch: &[CellCandidate]| -> f64 {
        let mut best = f64::INFINITY;
        for c in batch {
            if !c.vertices.is_empty() {
                if point_in_poly2(&c.vertices, pt) {
                    return -1.;
                }
                best = best.min(dist_to_poly_edges2(&c.vertices, pt));
            } else {
                let d = len2(sub2(pt, c.center)) - c.outer_radius;
                if d <= 0. {
                    return -1.;
                }
                best = best.min(d);
            }
        }
        best
    };
    let near_seam = |u: f64| -> bool {
        if !meta.full {
            return false;
        }
        let half_turn = PI * r;
        u.abs() < 0.5 || (u.abs() - half_turn).abs() < 0.5
    };
    let d = plan.domain;
    let lo = d.v_min;
    let hi = d.v_max;
    let mut best_uv = None;
    let mut best_clear = 0.;
    if meta.full && p.margin >= 0.25 && hi - lo > 0.5 {
        let v_bot = lo + (p.margin * 0.5).min((hi - lo) * 0.15);
        // Probe 90 deg from the +rad / -rad axial seams so SolidCraft's cylinder
        // emboss never rejects the face pick point as lying on a seam.
        for u_cand in [0.5 * PI * r, -0.5 * PI * r, 0.25 * PI * r] {
            let c_bot = point_clearance([u_cand, v_bot], &batch1);
            if c_bot > 0.15 {
                best_uv = Some([u_cand, v_bot]);
                best_clear = c_bot;
                break;
            }
        }
    }
    if best_uv.is_none() {
        let u_pad = ((d.u_max - d.u_min) * 0.05).min(0.5);
        let v_pad = ((hi - lo) * 0.05).min(0.5);
        let u0 = d.u_min + u_pad;
        let u1 = d.u_max - u_pad;
        let v0 = lo + v_pad;
        let v1 = hi - v_pad;
        for iv in 0..=8 {
            let v = v0 + (v1 - v0) * (iv as f64 / 8.);
            for iu in 0..=8 {
                let u = u0 + (u1 - u0) * (iu as f64 / 8.);
                if near_seam(u) {
                    continue;
                }
                let c = point_clearance([u, v], &batch1);
                if c > best_clear {
                    best_clear = c;
                    best_uv = Some([u, v]);
                }
            }
        }
    }
    if let Some(uv) = best_uv {
        plan.face_pick_point = round3(surface(uv));
    }

    let max_half_u = batch1
        .iter()
        .chain(&batch2)
        .map(|c| {
            let pts = c.check_points();
            if pts.is_empty() {
                c.outer_radius
            } else {
                let (lo_u, hi_u) = bounds(pts.iter().map(|pt| pt[0]));
                (c.center[0] - lo_u).max(hi_u - c.center[0])
            }
        })
        .fold(0_f64, f64::max);
    let mut max_emboss_depth = (r * 0.8 - 0.15).max(0.1);
    if meta.convex != p.raised && max_half_u > 0. {
        max_emboss_depth = max_emboss_depth.min((r - max_half_u - 0.25).max(0.1));
    }
    plan.max_emboss_depth = Some(max_emboss_depth);
    plan.cells.clear();
    plan.ops = Some(vec![
        RingOp {
            plane: plan.plane,
            cells: batch1,
            emboss: true,
            ..Default::default()
        },
        RingOp {
            plane: plan.plane,
            cells: batch2,
            emboss: true,
            ..Default::default()
        },
    ]);
}

pub(super) fn cone(ctx: &mut Context, i: &FaceInput, p: &Params) -> Result<Plan> {
    let ConeInfo {
        apex,
        axis,
        half_angle_deg,
    } = i.face.cone.unwrap();
    let mut axis = norm3(axis).unwrap_or([0., 0., 1.]);
    if dot3(sub3(i.face.point, apex), axis) < 0. {
        axis = scale3(axis, -1.)
    }
    let alpha = half_angle_deg.to_radians();
    let (sin, cos) = alpha.sin_cos();
    let slope = alpha.tan();
    let pts = edge_sample_points(i.edges);
    let (mut lo, mut hi) = bounds(pts.iter().map(|&v| dot3(sub3(v, apex), axis)));
    if hi - lo < 1e-4 {
        let z = dot3(sub3(i.face.point, apex), axis).max(1e-3);
        if hi.is_finite() && hi > 1e-3 && z < hi - 1e-3 {
            lo = 0.
        } else if lo.is_finite() && lo > 1e-3 && z > lo + 1e-3 {
            hi = (z * 2. - lo).max(lo * 1.5)
        } else {
            lo = z * 0.5;
            hi = z * 1.5
        }
    }
    let mid = (lo + hi) * 0.5;
    let radius = |v: f64| ((mid + v * cos) * slope).max(0.5);
    let r = radius(0.);
    let r_max = (hi * slope).max(0.5);
    let ArcFrame {
        rad,
        tan,
        span,
        full,
        convex,
        ..
    } = Section {
        origin: apex,
        axis,
        mid,
        r,
        height: None,
    }
    .probe(ctx, i, &pts)?;
    let slant = |v| norm3(add3(scale3(axis, cos), scale3(v, sin))).unwrap_or(axis);
    let normal = |v| {
        oriented(
            norm3(sub3(scale3(v, cos), scale3(axis, sin))).unwrap_or(v),
            convex,
        )
    };
    let pt = add3(add3(apex, scale3(axis, mid)), scale3(rad, r));
    let half_h = (hi - lo) / cos.max(0.1) * 0.5;
    let sector = (span * 0.5).min(55_f64.to_radians());
    let w = r_max * sector.sin();
    let plane = Plane::rounded(add3(pt, scale3(normal(rad), 2.)), tan, slant(rad));
    let spec = p.spec(&plane, None, false);
    let domain = Domain2D {
        u_min: -w,
        u_max: w,
        v_min: -half_h,
        v_max: half_h,
    };
    let mut plan = Plan {
        kind: Kind::Cone,
        plane,
        domain,
        plane_clearance: 2.,
        extrude_sweep_distance: r_max * 1.5,
        face_pick_point: round3(i.pick_point),
        ..Default::default()
    };
    if p.straight || span <= 110_f64.to_radians() {
        if !p.straight {
            plan.face_pick_point = pick(ctx, i, pt)?
        }
        let ray = scale3(normal(rad), -1.);
        let dir = slant(rad);
        let da = dot3(ray, axis);
        let cos2 = cos * cos;
        let a = da * da - cos2;
        let map = |[u, v]: Vec2| {
            let start = add3(add3(plane.origin, scale3(tan, u)), scale3(dir, v));
            let w = sub3(start, apex);
            let wa = dot3(w, axis);
            let b = 2. * (da * wa - dot3(ray, w) * cos2);
            let c = wa * wa - dot3(w, w) * cos2;
            let t = if a.abs() < 1e-10 {
                if b.abs() < 1e-10 {
                    return None;
                }
                -c / b
            } else {
                let disc = b * b - 4. * a * c;
                if disc < 0. {
                    return None;
                }
                let root = disc.sqrt();
                let t1 = (-b - root) / (2. * a);
                let t2 = (-b + root) / (2. * a);
                [t1.min(t2), t1.max(t2)]
                    .into_iter()
                    .find(|&t| t > 0. && (lo - 0.5..=hi + 0.5).contains(&(wa + t * da)))?
            };
            if t <= 0. {
                return None;
            }
            let hit = add3(start, scale3(ray, t));
            let z = dot3(sub3(hit, apex), axis);
            if z < lo - 1e-3 || z > hi + 1e-3 {
                return None;
            }
            let rw = axial(sub3(hit, apex), axis);
            (wrap_angle(dot3(rw, tan).atan2(dot3(rw, rad))).abs() <= sector - 1e-4).then_some(hit)
        };
        let mut raw = rectangular(domain, &spec, p.margin, false);
        raw.retain(|c| {
            if spec.shape == CellShape::Stripe {
                c.check_points()
                    .iter()
                    .all(|&[u, v]| u.abs() <= radius(v) * sector.sin() + 1e-3)
            } else {
                c.center[0].abs() + c.outer_radius <= radius(c.center[1]) * sector.sin() + 1e-3
            }
        });
        plan.cells = filter_cells_by_classify(ctx, i, domain, &spec, p.max_cells, raw, map, 0.)?;
        return Ok(plan);
    }
    let ops = plan.ops.insert(vec![]);
    let offset = if p.raised {
        (p.depth + 0.5).max(2.)
    } else {
        2.
    };
    let depth = if convex != p.raised { p.depth } else { 0. };
    let cap = p.multi_cap();
    let aligned_h = {
        let d = (spec.angle_deg - 90.).rem_euclid(180.);
        d < 0.5 || 180. - d < 0.5
    };
    if full
        && spec.is_classic_stripe()
        && spec.seamless_wrap
        && aligned_h
        && ctx.refs.keepouts.is_empty()
        && ctx.refs.regions.is_empty()
    {
        // Full 360-degree circumferential rings/grooves on a complete cone via one meridian
        // sketch + `solid.revolve`: exact conical/planar geometry with uniform slant pitch
        // `size + web` and constant normal depth `p.depth`.
        let eff_margin = p.margin.max(0.05);
        let s_lo_wall = lo / cos.max(0.1);
        let s_hi_wall = hi / cos.max(0.1);
        let hw = spec.size * 0.5;
        let pitch = spec.size + spec.web;
        let overlap = (p.depth * 0.25).clamp(0.15, 1.5);
        // Right-handed meridian basis on `Plane { origin: apex, x_dir: rad, y_dir: axis }`:
        // `e1 = (+cos, -sin)` (normal pointing away from axis), `e2 = (+sin, +cos)` (slant).
        let (e1_lo, e1_hi) = if convex {
            if p.raised {
                (-overlap, p.depth)
            } else {
                (-p.depth, overlap)
            }
        } else if p.raised {
            (-p.depth, overlap)
        } else {
            (-overlap, p.depth)
        };
        // Keep every revolved vertex strictly clear of the revolve axis (x >= 0.25 mm).
        let s_min_axis = hw + (0.25 - e1_lo * cos).max(0.) / sin.max(1e-4);
        let s_lo = (s_lo_wall + eff_margin).max(s_min_axis - hw);
        let s_hi = s_hi_wall - eff_margin;
        let span_s = (s_hi - s_lo).max(0.);
        if span_s >= spec.size - 1e-6 && pitch > 1e-6 {
            let n_fit = (((span_s - 2. * hw) / pitch).floor().max(0.) as i32) + 1;
            let phase_s = if n_fit % 2 == 0 { 0.5 * pitch } else { 0. };
            let s_mid = 0.5 * (s_lo + s_hi);
            let a_lo = s_lo + hw - 1e-6;
            let a_hi = s_hi - hw + 1e-6;
            let row_min = ((a_lo - s_mid - phase_s) / pitch).floor() as i32 - 1;
            let row_max = ((a_hi - s_mid - phase_s) / pitch).ceil() as i32 + 1;
            let pt = |a: f64, b: f64| [a * cos + b * sin, -a * sin + b * cos];
            let mut ring_cells = Vec::new();
            let mut surface_area = 0.0;
            for row in row_min..=row_max {
                if ring_cells.len() >= cap {
                    break;
                }
                let s = s_mid + row as f64 * pitch + phase_s;
                if s < a_lo || s > a_hi {
                    continue;
                }
                let verts = vec![
                    pt(e1_lo, s - hw),
                    pt(e1_hi, s - hw),
                    pt(e1_hi, s + hw),
                    pt(e1_lo, s + hw),
                ];
                if verts.iter().any(|&[x, _]| x < 0.2) {
                    continue;
                }
                let center = pt(0.5 * (e1_lo + e1_hi), s);
                ring_cells.push(CellCandidate {
                    kind: CellKind::FreePoly,
                    center,
                    diameter: spec.size,
                    sides: 4,
                    outer_radius: (0.5 * (e1_hi - e1_lo)).hypot(hw),
                    vertices: verts,
                    ..Default::default()
                });
                surface_area += TAU * (s * sin) * spec.size;
            }
            if !ring_cells.is_empty() {
                ops.push(RingOp {
                    plane: Plane {
                        origin: apex,
                        x_dir: rad,
                        y_dir: axis,
                    },
                    cells: ring_cells,
                    revolve: Some(RevolveOp {
                        origin: apex,
                        dir: axis,
                        angle_deg: 360.,
                        surface_area,
                    }),
                    ..Default::default()
                });
            }
        }
        return Ok(plan);
    }
    if spec.is_classic_stripe() && (spec.angle_deg % 180. + 180.) % 180. < 0.5 {
        let v_lo_margin = -half_h + p.margin;
        let v_hi = half_h - p.margin;
        let min_len = if spec.stripe_end == StripeEnd::Rounded {
            spec.size - 1e-6
        } else {
            0.1
        };
        if v_hi - v_lo_margin < min_len {
            return Ok(plan);
        }
        let r_narrow = radius(v_lo_margin);
        let r_wide = radius(v_hi);
        let pitch = spec.size + spec.web;
        let conv_depth = depth * cos;
        let (count, scale, start_u, pattern_angle, v_lo) = if full {
            let fit_at = |rr: f64| {
                rings::Spacing::new(&spec, spec.size * 0.5, pitch, rr, conv_depth, 1.).fit(
                    TAU * rr,
                    spec.seamless_wrap,
                    None,
                )
            };
            if let Some((cnt, sc)) = fit_at(r_narrow) {
                (cnt.min(cap), sc, 0., 360., v_lo_margin)
            } else if let Some((cnt, sc)) =
                fit_at((r_wide * 0.5).max(r_narrow)).or_else(|| fit_at(r_wide))
            {
                let cnt = cnt.min(cap);
                let w_eff = (spec.size * sc).max(0.4);
                let r_need = (cnt as f64 * (w_eff + spec.web) / TAU).max(if depth > 0. {
                    conv_depth + 0.5
                } else {
                    0.5
                });
                let v_lo = v_lo_margin.max((r_need / slope.max(1e-6) - mid) / cos.max(0.1));
                (cnt, sc, 0., 360., v_lo)
            } else {
                return Ok(plan);
            }
        } else {
            let mut r_use = r_narrow;
            let mut v_lo = v_lo_margin;
            let mut arc = (span - 2. * (p.margin + spec.size * 0.5) / r_use).max(0.);
            if arc < pitch / r_use {
                r_use = (r_wide * 0.5).max(r_narrow);
                v_lo = v_lo_margin.max((r_use / slope.max(1e-6) - mid) / cos.max(0.1));
                arc = (span - 2. * (p.margin + spec.size * 0.5) / r_use).max(0.);
            }
            if arc <= 1e-4 {
                return Ok(plan);
            }
            let cnt = partial_count(&spec, spec.size * 0.5, r_use, arc, conv_depth).min(cap);
            let start_u = if cnt > 1 { -arc * 0.5 } else { 0. };
            let angle = if cnt > 1 { arc.to_degrees() } else { 0. };
            (cnt, 1., start_u, angle, v_lo)
        };
        let rib_width = (spec.size * scale).max(0.4);
        let rib_len = v_hi - v_lo;
        let Some(cell) = make_stripe(
            [0., (v_lo + v_hi) * 0.5],
            rib_width,
            rib_len,
            0.,
            spec.stripe_end,
        ) else {
            return Ok(plan);
        };
        let r_min_used = radius(v_lo).max(0.5);
        let rib_sag = sag(r_min_used, rib_width * 0.5) * cos;
        let v_dir = norm3(turn(rad, tan, start_u)).unwrap_or(rad);
        let t_dir = norm3(cross3(axis, v_dir)).unwrap_or(tan);
        let pt_rib = add3(add3(apex, scale3(axis, mid)), scale3(v_dir, r));
        ops.push(RingOp {
            plane: Plane::rounded(
                add3(pt_rib, scale3(normal(v_dir), offset)),
                oriented(t_dir, convex),
                slant(v_dir),
            ),
            cells: vec![cell],
            cut_distance: (offset + r_min_used / cos.max(0.25) * 0.92)
                .min(offset + p.depth + rib_sag + 0.15),
            raised_start_offset: (offset - p.depth).max(0.),
            raised_distance: (p.depth + rib_sag + 1.5)
                .min(p.depth + r_min_used / cos.max(0.25) * 0.85),
            circular_pattern: pattern(apex, axis, count, pattern_angle),
            ..Default::default()
        });
        return Ok(plan);
    }
    if procedural(&spec) {
        let count = if full {
            (TAU * r_max / ((spec.size + spec.web) * 3.2).max(12.))
                .round()
                .clamp(4., 8.)
        } else {
            (span.to_degrees() / 80.).ceil().max(2.)
        } as usize;
        let angle = span / count as f64;
        let half = (angle * 0.5).min(43_f64.to_radians());
        let inset = (spec.web * 0.5).max(0.5) + (depth * cos * 0.55).min(r_max * 0.15);
        let max_sag = r_max * (1. - half.cos()) * cos;
        let safe = (lo * slope)
            .max(0.5)
            .max((inset + 0.5) / half.sin().max(0.2))
            .max(if depth > 0. {
                (depth + max_sag.min(depth)) * cos + 0.8
            } else {
                1.
            });
        let min_z = if slope > 1e-6 { safe / slope } else { lo };
        let top = (-half_h + p.margin).max((min_z - mid) / cos.max(0.1));
        let bot = half_h - p.margin;
        if bot - top < spec.size * 0.35 {
            return Ok(plan);
        }
        let width = |v| (radius(v) * half.sin() - inset).max(0.25);
        let (wt, wb) = (width(top), width(bot));
        let mut poly = vec![[-wt, top], [wt, top], [wb, bot], [-wb, bot]];
        let r_bot = radius(bot);
        let bot_at = |u: f64| {
            let sag_u = r_bot
                - (r_bot * r_bot - (r_bot * r_bot * 0.99).min(u * u))
                    .max(0.)
                    .sqrt();
            bot - sag_u * sin
        };
        const ARC_STEPS: usize = 8;
        let mut scratch = Vec::with_capacity(12);
        let mut prev = [-wb, bot_at(-wb)];
        for k in 1..=ARC_STEPS {
            let u = -wb + 2. * wb * k as f64 / ARC_STEPS as f64;
            let next = [u, bot_at(u)];
            let [dx, dy] = sub2(next, prev);
            let len = len2([dx, dy]);
            if len > 1e-9 {
                let normal = [-dy / len, dx / len];
                clip_in_place(&mut poly, &mut scratch, normal, dot2(prev, normal));
            }
            prev = next;
        }
        if poly.len() < 3 {
            return Ok(plan);
        }
        let d = crate::cells::bounds(&poly);
        if d.v_max - d.v_min < spec.size * 0.35 {
            return Ok(plan);
        }
        let patch_spec = GridSpec {
            clip: CellClip::Free,
            ..spec
        };
        let mut cells = clip_cells_to_boundary(
            generate_cells(d, &patch_spec, 0.),
            &poly,
            &[],
            &patch_spec,
            0.,
            false,
        );
        if cells.is_empty() {
            return Ok(plan);
        }
        let (mut min_r, mut sag) = (f64::INFINITY, 0_f64);
        for c in &cells {
            for &[u, v] in c.check_points() {
                let r = radius(v);
                min_r = min_r.min(r);
                sag = sag.max((r - (r * r - (r * r * 0.99).min(u * u)).max(0.).sqrt()) * cos);
            }
        }
        cells.truncate((cap / count).max(1));
        ops.push(RingOp {
            plane: Plane::rounded(
                add3(pt, scale3(normal(rad), offset)),
                oriented(tan, convex),
                slant(rad),
            ),
            cells,
            cut_distance: (offset + min_r / cos.max(0.25) * 0.92).min(offset + p.depth + sag + 0.3),
            raised_start_offset: (offset - p.depth).max(0.),
            raised_distance: p.depth + sag + 2.,
            circular_pattern: pattern(
                apex,
                axis,
                count,
                if full {
                    360.
                } else {
                    (span - angle).to_degrees()
                },
            ),
            ..Default::default()
        });
        return Ok(plan);
    }
    let ext = cell_extents(&spec, false);
    let min = -half_h + p.margin + ext.ext_down;
    let max = half_h - p.margin - ext.ext_up;
    if half_h - p.margin < ext.half_v || max < min - 1e-6 {
        return Ok(plan);
    }
    let layout = Layout {
        spec: &spec,
        min,
        max,
        arc_unit: 1.,
        curvature: f64::INFINITY,
        depth,
        full,
        seam: false,
        boost: 1.,
    };
    let sag_at = |r| sag(r, ext.outer_radius);
    let base = layout.plan(max, radius, sag_at);
    let centered = layout.plan((min + max) * 0.5, radius, sag_at);
    let rows = if base.len() > centered.len()
        || (lo * slope < ext.half_u + spec.web && base.len() == centered.len())
    {
        base
    } else {
        centered
    };
    let mut used = 0;
    for row in rows {
        let z = mid + row.param * cos;
        let rr = radius(row.param);
        let (count, start, angle) = if full {
            (row.count, row.phase * (TAU / row.count as f64), 360.)
        } else {
            let arc = (span - 2. * (p.margin + ext.half_u) / rr).max(0.);
            (
                partial_count(
                    &spec,
                    ext.half_u,
                    rr,
                    arc,
                    if depth > 0. { depth + sag_at(r) } else { 0. },
                ),
                -arc / 2.,
                arc.to_degrees(),
            )
        };
        if used > 0 && used + count > cap {
            break;
        }
        let v = norm3(turn(rad, tan, start)).unwrap_or(rad);
        let t = norm3(cross3(axis, v)).unwrap_or(tan);
        let pt = add3(add3(apex, scale3(axis, z)), scale3(v, rr));
        let sag = sag(rr, ext.outer_radius * row.scale);
        ops.push(RingOp {
            plane: Plane::rounded(
                add3(pt, scale3(normal(v), offset)),
                oriented(t, convex),
                slant(v),
            ),
            cells: vec![scaled_cell(&spec, row.scale)],
            cut_distance: (rr * 1.15).min(offset + p.depth + sag + 0.08),
            raised_start_offset: (offset - p.depth).max(0.),
            raised_distance: p.depth + sag + 1.5,
            circular_pattern: pattern(apex, axis, count, angle),
            ..Default::default()
        });
        used += count;
    }
    Ok(plan)
}

fn boundary(i: &FaceInput) -> Vec<ModelEdge> {
    i.edges
        .iter()
        .filter(|e| e.name.contains('|') && incident(&e.name).any(|n| n != i.face.name))
        .cloned()
        .collect()
}
fn centered(w: f64, h: f64) -> Domain2D {
    Domain2D {
        u_min: -w,
        u_max: w,
        v_min: -h,
        v_max: h,
    }
}
fn within(c: &CellCandidate, w: f64, h: f64) -> bool {
    c.center[0].abs() + c.outer_radius <= w && c.center[1].abs() + c.outer_radius <= h
}
fn longest(mask: &[bool]) -> (usize, usize) {
    let n = mask.len();
    let mut best = (0, 0);
    for j in 0..n {
        let mut len = 0;
        while len < n && mask[(j + len) % n] {
            len += 1
        }
        if len > best.1 {
            best = (j, len)
        }
    }
    best
}
struct Latitudes<'a> {
    spec: &'a GridSpec,
    half_u: f64,
    half_v: f64,
    r: f64,
    margin: f64,
    depth: f64,
    full: bool,
    cap: usize,
}
struct Placement {
    v: f64,
    u: f64,
    count: usize,
    scale: f64,
    angle: f64,
}
impl Latitudes<'_> {
    // Probe center and both edges of each latitude in one contiguous buffer.
    fn trim(
        &self,
        ctx: &mut Context,
        i: &FaceInput,
        rows: &[rings::Ring],
        point: impl Fn(f64, f64) -> Vec3,
        radius: impl Fn(f64) -> f64,
    ) -> Result<Vec<Placement>> {
        let sphere = i.face.sphere.is_some();
        let mut probes = vec![];
        if !self.full {
            probes.reserve(rows.len() * 36);
            for row in rows {
                let pad = (self.half_v * row.scale + self.margin) / self.r;
                let limit = if sphere {
                    FRAC_PI_2 - 1e-4
                } else {
                    f64::INFINITY
                };
                let v = row.param;
                for j in 0..12 {
                    let u = j as f64 * TAU / 12.;
                    probes.extend([
                        point(u, v),
                        point(u, (v + pad).min(limit)),
                        point(u, (v - pad).max(-limit)),
                    ]);
                }
            }
        }
        let hits = ctx.classify(i.body, &probes, Some(&i.face.name))?;
        let mut used = 0;
        let mut result = vec![];
        for (k, row) in rows.iter().enumerate() {
            let v = row.param;
            let r = radius(v);
            if r < self.half_u * row.scale + self.spec.web * 0.4 {
                continue;
            }
            let mut count = row.count;
            let mut scale = row.scale;
            let mut u = row.phase * (TAU / count as f64);
            let mut angle = 360.;
            if !self.full {
                let mask: [bool; 12] = std::array::from_fn(|j| {
                    let b = (k * 12 + j) * 3;
                    hits[b..b + 3].iter().all(|h| h.class == "on")
                });
                let on = mask.iter().filter(|&&v| v).count();
                if on == 0 {
                    continue;
                }
                if on < 11 {
                    let (start, n) = longest(&mask);
                    let arc = n as f64 / 12. * TAU - 2. * ((self.half_u + self.margin) / r);
                    if arc < 2. * self.half_u / r {
                        continue;
                    }
                    count = partial_count(self.spec, self.half_u, r, arc, self.depth);
                    scale = 1.;
                    let mid = ((start as f64 + n as f64 * 0.5) / 12. * TAU) % TAU;
                    let span = if count > 1 { arc } else { 0. };
                    u = mid - span * 0.5;
                    angle = span.to_degrees();
                }
            }
            if (sphere || !self.full) && used > 0 && used + count > self.cap {
                continue;
            }
            result.push(Placement {
                v,
                u,
                count,
                scale,
                angle,
            });
            used += count;
        }
        Ok(result)
    }
}

#[cfg(test)]
mod seam_tests {
    use super::*;

    #[test]
    fn project_cyl_loop_unwraps_seam_crossing_without_tearing() {
        let r = 20.0;
        let w = TAU * r;
        let origin = [0., 0., 0.];
        let axis = [0., 0., 1.];
        let rad = [1., 0., 0.];
        let tan = [0., 1., 0.];
        // A narrow 20-degree rectangle centered directly on theta = PI (the ±π seam!).
        let angles = [PI - 0.17, PI + 0.17, PI + 0.17, PI - 0.17];
        let zs = [0.0, 0.0, 15.0, 15.0];
        let pts_3d: Vec<Vec3> = angles
            .iter()
            .zip(zs)
            .map(|(&a, z)| [r * a.cos(), r * a.sin(), z])
            .collect();

        let loops = project_cyl_loop(&pts_3d, origin, axis, rad, tan, r, true);
        assert_eq!(
            loops.len(),
            2,
            "seam-crossing loop on full cylinder must emit two shifted copies"
        );
        let expected_w = 0.34 * r;
        for lp in &loops {
            let (u_min, u_max) = bounds(lp.iter().map(|p| p[0]));
            let span = u_max - u_min;
            assert!(
                (span - expected_w).abs() < 1e-4,
                "unwrapped span must be {expected_w:.3}, not torn across {w:.1}: got {span:.3}"
            );
            assert!(
                (poly_area2(lp) - expected_w * 15.0).abs() < 1e-2,
                "loop must stay CCW with exact area"
            );
        }
        // One copy covers the +w/2 side and the other covers the -w/2 side.
        let mids: Vec<f64> = loops
            .iter()
            .map(|lp| {
                let (u_min, u_max) = bounds(lp.iter().map(|p| p[0]));
                0.5 * (u_min + u_max)
            })
            .collect();
        assert!((mids[0] - mids[1]).abs() > w - 1e-3);
    }
}

#[cfg(test)]
mod tests;
