use super::*;

pub(in crate::surface) fn torus(ctx: &mut Context, i: &FaceInput, p: &Params) -> Result<Plan> {
    let TorusInfo {
        center,
        axis,
        major,
        minor: r,
    } = i.face.torus.unwrap();
    let axis = norm3(axis).unwrap_or([0., 0., 1.]);
    let b = ortho_basis(axis);
    let plane = Plane::rounded(add3(center, scale3(axis, r + 2.)), b.x, b.y);
    let spec = p.spec(&plane, None, false);
    let domain = centered(major + r, major + r);
    let mut plan = Plan {
        kind: Kind::Torus,
        plane,
        domain,
        face_pick_point: round3(i.pick_point),
        extrude_sweep_distance: r * 2.5 + 2.,
        plane_clearance: 2.,
        ..Default::default()
    };
    if p.straight {
        plan.cells = generate_cells(domain, &spec, p.margin);
        plan.cells.retain(|c| {
            if spec.shape == CellShape::Stripe {
                c.check_points().iter().all(|&q| {
                    let d = len2(q);
                    d >= major - r + p.margin && d <= major + r - p.margin
                })
            } else {
                let d = len2(c.center);
                d - c.outer_radius >= major - r + p.margin
                    && d + c.outer_radius <= major + r - p.margin
            }
        });
        return Ok(plan);
    }
    let boundary = boundary(i);
    let mut full = major > r && (boundary.is_empty() || i.face.area >= TAU * TAU * major * r * 0.9);
    let maj = norm3(axial(sub3(i.face.point, center), axis)).unwrap_or(b.x);
    let radial = norm3(sub3(i.face.point, add3(center, scale3(maj, major)))).unwrap_or(maj);
    let radius = |v: f64| major + r * v.cos();
    let point = |u, v: f64| {
        add3(
            add3(center, scale3(turn(b.x, b.y, u), radius(v))),
            scale3(axis, r * v.sin()),
        )
    };
    let is_procedural = procedural(&spec);
    let strips = if is_procedural {
        (TAU * r / ((spec.size + spec.web) * 2.5).max(2.))
            .round()
            .clamp(4., 8.) as usize
    } else {
        0
    };
    let angles: Vec<_> = (0..strips)
        .map(|k| k as f64 * TAU / strips as f64)
        .collect();
    let mut probes = Vec::with_capacity(if full {
        4
    } else if is_procedural {
        1 + strips
    } else {
        129
    });
    probes.push(i.face.point);
    if full {
        probes.extend([point(0., PI), point(0., FRAC_PI_2), point(0., -FRAC_PI_2)])
    } else if is_procedural {
        probes.extend(angles.iter().map(|&v| point(0., v)));
    } else {
        for k in 0..32 {
            let v = -PI + (k as f64 + 0.5) * TAU / 32.;
            for j in 0..4 {
                probes.push(point(j as f64 * FRAC_PI_2, v));
            }
        }
    }
    let hits = ctx.classify(i.body, &probes, Some(&i.face.name))?;
    let convex = outward(&hits[0], radial);
    let pre_probed_partial = !full;
    if full {
        full = hits[1..].iter().all(|h| h.class == "on");
    }
    let margin = if full { 0. } else { p.margin };
    let ops = plan.ops.insert(vec![]);
    let cap = p.multi_cap();
    let frame = |u, v, off| {
        let dir = turn(b.x, b.y, u);
        let n = oriented(norm3(turn(dir, axis, v)).unwrap_or(dir), convex);
        let x = norm3(cross3(axis, dir)).unwrap_or(b.y);
        let y = norm3(cross3(n, x)).unwrap_or(axis);
        Plane::rounded(add3(point(u, v), scale3(n, off)), x, y)
    };
    let offset = |v: f64, patch: bool| {
        if !convex {
            (r * 0.35).min(1.5)
        } else if v.cos() < 0. && (major > r || patch) {
            ((major - r) * 0.35).clamp(0.35, 2.)
        } else {
            (r * 0.35).clamp(0.4, 2.)
        }
    };
    if is_procedural {
        let sectors = (TAU * major / ((spec.size + spec.web) * 3.5).max(4.))
            .round()
            .clamp(4., 12.) as usize;
        let half_v = (PI / strips as f64 * 0.9).min(38_f64.to_radians());
        let half_u = (PI / sectors as f64 * 0.9).min(35_f64.to_radians());
        let h = r * half_v.sin();
        let sag = r * (1. - half_v.cos());
        let strip_hits_owned;
        let strip_hits: &[ClassifyItem] = if full {
            &[]
        } else if pre_probed_partial {
            &hits[1..]
        } else {
            let pts: Vec<_> = angles.iter().map(|&v| point(0., v)).collect();
            strip_hits_owned = ctx.classify(i.body, &pts, Some(&i.face.name))?;
            &strip_hits_owned
        };
        for (k, v) in angles.into_iter().enumerate() {
            let w = radius(v).max(0.5) * half_u.sin();
            if w < spec.size * 0.7 || h < spec.size * 0.7 || (!full && strip_hits[k].class != "on")
            {
                continue;
            }
            let off = offset(v, true);
            let s = GridSpec {
                seed: spec.seed.wrapping_add(k as i32 * 29),
                ..spec
            };
            let patch_margin = margin.max(spec.web * 0.4);
            let mut cells = if s.shape == CellShape::Stripe {
                rectangular(centered(w, h), &s, patch_margin, false)
            } else {
                let mut cells = generate_cells(centered(w, h), &s, patch_margin);
                cells.retain(|c| within(c, w, h));
                cells
            };
            if cells.is_empty() {
                continue;
            }
            cells.truncate((cap / (strips * sectors)).max(1));
            ops.push(RingOp {
                plane: frame(0., v, off),
                cells,
                cut_distance: (r * 1.35).min(off + p.depth + sag + 0.3),
                raised_start_offset: (off - p.depth).max(0.),
                raised_distance: p.depth + sag + (r * 0.45).min(1.8),
                circular_pattern: pattern(center, axis, sectors, 360.),
                ..Default::default()
            });
        }
        return Ok(plan);
    }
    let e = cell_extents(&spec, false);
    let cell_sag = sag(r, e.outer_radius);
    let depth = if convex != p.raised { p.depth } else { 0. };
    let mut layout = Layout {
        spec: &spec,
        min: -PI + 1e-4,
        max: PI - 1e-4,
        arc_unit: r,
        curvature: r,
        depth,
        full: true,
        seam: true,
        boost: 1.,
    };
    let mut start = 0.;
    if !full {
        let lat_hits_owned;
        let lat_hits: &[ClassifyItem] = if pre_probed_partial {
            &hits[1..]
        } else {
            let mut probes = Vec::with_capacity(128);
            for k in 0..32 {
                let v = -PI + (k as f64 + 0.5) * TAU / 32.;
                for j in 0..4 {
                    probes.push(point(j as f64 * FRAC_PI_2, v))
                }
            }
            lat_hits_owned = ctx.classify(i.body, &probes, Some(&i.face.name))?;
            &lat_hits_owned
        };
        let mask: Vec<_> = lat_hits
            .as_chunks::<4>()
            .0
            .iter()
            .map(|s| s.iter().any(|h| h.class == "on"))
            .collect();
        let n = mask.iter().filter(|&&on| on).count();
        if n == 0 {
            return Ok(plan);
        }
        if n < 31 {
            layout.seam = false;
            let (first, len) = longest(&mask);
            let half = len as f64 * 0.5;
            let mid = wrap_angle(-PI + ((first as f64 + half) % 32.) * TAU / 32.);
            let mut hi = half / 32. * TAU;
            let mut lo = -hi;
            let edges = if boundary.is_empty() {
                i.edges
            } else {
                &boundary
            };
            let (a, b) = bounds(
                edge_sample_points(edges)
                    .into_iter()
                    .map(|pt| {
                        let w = sub3(pt, center);
                        wrap_angle(dot3(w, axis).atan2(len3(axial(w, axis)) - major) - mid)
                    })
                    .filter(|d| d.abs() <= PI * 0.95),
            );
            if b > a + 0.05 {
                lo = lo.min(a);
                hi = hi.max(b)
            }
            let pad = (e.half_v + margin) / r;
            layout.min = mid + lo + pad;
            layout.max = mid + hi - pad;
            if layout.max < layout.min - 1e-6 {
                return Ok(plan);
            }
            if layout.min > 0. || layout.max < 0. {
                start = (layout.min + layout.max) * 0.5
            }
        }
    }
    let mut rows = layout.plan(start, radius, |_| cell_sag);
    if full {
        let estimate: usize = rows.iter().map(|r| r.count).sum();
        if estimate > cap {
            layout.boost = (estimate as f64 / cap as f64).sqrt();
            rows = layout.plan(start, radius, |_| cell_sag)
        }
    }
    let trim = Latitudes {
        spec: &spec,
        half_u: e.half_u,
        half_v: e.half_v,
        r,
        margin,
        depth: if depth > 0. { depth + cell_sag } else { 0. },
        full,
        cap,
    };
    for Placement {
        v,
        u,
        count,
        scale,
        angle,
    } in trim.trim(ctx, i, &rows, point, radius)?
    {
        let mut off = offset(v, false);
        if p.raised {
            off = off.max(p.depth + 0.5)
        }
        let sag = sag(r, e.outer_radius * scale);
        ops.push(RingOp {
            plane: frame(u, v, off),
            cells: vec![scaled_cell(&spec, scale)],
            cut_distance: (r * 1.15)
                .min(radius(v) * 0.95)
                .min(off + p.depth + sag + 0.08),
            raised_start_offset: (off - p.depth).max(0.),
            raised_distance: p.depth + sag + (r * 0.45).min(1.5),
            circular_pattern: pattern(center, axis, count, angle),
            ..Default::default()
        });
    }
    Ok(plan)
}
