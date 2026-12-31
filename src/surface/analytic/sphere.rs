use super::*;

mod globe;

pub(in crate::surface) fn sphere(ctx: &mut Context, i: &FaceInput, p: &Params) -> Result<Plan> {
    let sphere = i.face.sphere.unwrap();
    let SphereInfo { center, radius: r } = sphere;
    let boundary = boundary(i);
    let edges = if boundary.is_empty() {
        i.edges
    } else {
        &boundary
    };
    let full = edges.is_empty() || i.face.area >= 4. * PI * r * r * 0.9;
    let mut pole = [0., 0., 1.];
    if !full {
        pole = edges
            .iter()
            .filter(|e| dist3(e.start, e.end) <= 0.02 && dist3(e.start, e.mid) > 0.01)
            .find_map(|e| norm3(sub3(scale3(add3(e.start, e.mid), 0.5), center)))
            .or_else(|| {
                chain_edge_loops_3d(edges, None, 0.02)
                    .iter()
                    .find_map(|lp| newell_normal(lp))
            })
            .or_else(|| {
                norm3(
                    edge_sample_points(edges)
                        .into_iter()
                        .fold([0.; 3], |a, pt| add3(a, sub3(pt, center))),
                )
            })
            .or_else(|| norm3(sub3(i.pick_point, center)))
            .unwrap_or(pole);
        let rel = sub3(i.face.centroid, center);
        if if len3(rel) > 0.25 {
            dot3(pole, rel) < 0.
        } else {
            pole[2] < -0.5
        } {
            pole = scale3(pole, -1.)
        }
    }
    let procedural = procedural(&p.grid);
    let spherical_cut = procedural && !p.raised;
    let partial_rings = !full && !p.straight && !procedural;
    let lat = |k: usize| -FRAC_PI_2 + (k as f64 + 0.5) * PI / 31.;
    let b_pole = ortho_basis(pole);
    let ring_dir = |u: f64, v: f64| {
        add3(
            add3(
                scale3(b_pole.x, v.cos() * u.cos()),
                scale3(b_pole.y, v.cos() * u.sin()),
            ),
            scale3(pole, v.sin()),
        )
    };
    let ring_point = |u, v| add3(center, scale3(ring_dir(u, v), r));
    let ring_ext = partial_rings.then(|| cell_extents(&p.grid, false));
    let pole_pt = add3(center, scale3(pole, r));
    let mut initial_probes = Vec::with_capacity(if partial_rings { 136 } else { 2 });
    initial_probes.push(pole_pt);
    initial_probes.push(i.pick_point);
    if let Some(e) = ring_ext {
        let pad = (PI * 0.45).min((e.outer_radius + p.margin) / r);
        for k in 0..31 {
            for j in 0..4 {
                initial_probes.push(ring_point(j as f64 * FRAC_PI_2, lat(k)));
            }
        }
        for sign in [1., -1.] {
            initial_probes.push(add3(center, scale3(pole, sign * r)));
            for j in 0..4 {
                initial_probes.push(ring_point(j as f64 * FRAC_PI_2, sign * (FRAC_PI_2 - pad)));
            }
        }
    }
    let initial_hits = ctx.classify(i.body, &initial_probes, Some(&i.face.name))?;
    let (pt, hit) = if initial_hits[0].class == "on" {
        (pole_pt, &initial_hits[0])
    } else {
        (i.pick_point, &initial_hits[1])
    };
    let convex = outward(hit, norm3(sub3(pt, center)).unwrap_or(pole));
    let radius_limit = if spherical_cut && convex {
        if p.depth >= r {
            return Err(invalid(
                "depth",
                "Cut depth must be less than the sphere radius.",
            ));
        }
        // The projected outline has to reach the smaller termination sphere.
        r - p.depth - 0.001
    } else {
        r
    };
    let b = ortho_basis(if spherical_cut {
        oriented(pole, convex)
    } else {
        pole
    });
    let safe = (r * 55_f64.to_radians().sin()).min(radius_limit.max(0.));
    let origin = |dir, off: f64| {
        add3(
            center,
            scale3(dir, if convex { r + off } else { (r - off).max(0.2) }),
        )
    };
    let clearance = |span: f64| {
        if spherical_cut && !convex {
            // Place the whole sketch in the cavity, including over its farthest opening.
            sag(r, span) + 2_f64.min(r * 0.1)
        } else {
            2.
        }
    };
    let plane = Plane::rounded(origin(pole, clearance(safe)), b.x, b.y);
    let spec = p.spec(&plane, None, false);
    let domain = centered(safe, safe);
    let mut plan = Plan {
        kind: Kind::Sphere,
        plane,
        domain,
        extrude_sweep_distance: r * 1.2,
        plane_clearance: 2.,
        face_pick_point: round3(if procedural { i.pick_point } else { pt }),
        ..Default::default()
    };
    let map = |x, y, d, limit: f64, pt: Vec2| {
        let rr = dot2(pt, pt);
        if rr >= limit {
            return None;
        }
        Some(add3(
            center,
            add3(
                add3(scale3(x, pt[0]), scale3(y, pt[1])),
                scale3(d, (r * r - rr).max(0.).sqrt()),
            ),
        ))
    };
    if p.straight {
        let mut raw = generate_cells(domain, &spec, p.margin);
        raw.retain(|c| {
            if spherical_cut || spec.shape == CellShape::Stripe {
                c.check_points()
                    .iter()
                    .all(|&q| len2(q) + p.margin <= safe + 1e-8)
            } else {
                len2(c.center) + c.outer_radius + p.margin <= safe
            }
        });
        let mut cells = filter_cells_by_classify(
            ctx,
            i,
            domain,
            &spec,
            p.max_cells,
            raw,
            |pt| {
                map(
                    b.x,
                    b.y,
                    pole,
                    if spherical_cut { r * r } else { safe * safe },
                    pt,
                )
            },
            p.margin,
        )?;
        let fast_sphere_cut =
            spec.shape == CellShape::LeafVein || spec.is_gradient() || spec.is_packed();
        if spec.shape == CellShape::LeafVein {
            simplify_leaf_vein_for_sphere(&mut cells, spec.size, spec.web);
        }
        if fast_sphere_cut {
            if spherical_cut {
                let max_rho = cells
                    .iter()
                    .flat_map(|c| c.check_points().iter().copied())
                    .map(len2)
                    .fold(0.0_f64, f64::max)
                    .min(r * 0.95);
                let patch_clearance = clearance(safe);
                plan.extrude_sweep_distance = if convex {
                    (r * 0.85).min(patch_clearance + p.depth + sag(r, max_rho) + 0.3)
                } else {
                    patch_clearance + p.depth + 0.3
                };
            }
        } else if spherical_cut {
            plan.cut_to = cells
                .first()
                .and_then(|cell| map(b.x, b.y, pole, r * r, cell.center))
                .map(round3);
        }
        plan.cells = cells;
        return Ok(plan);
    }
    let closed =
        edges.is_empty() || (boundary.is_empty() && i.face.area >= 4. * PI * r * r * 0.999999);
    if closed
        && ((spec.shape == CellShape::Circle && spec.dot_grid == DotGrid::Fibonacci)
            || (spec.shape == CellShape::IceRay
                && spec.ice_style == IceStyle::Classic
                && !spec.is_striped_ice_ray())
            || (spec.shape == CellShape::Voronoi && spec.voronoi_style == VoronoiStyle::Classic)
            || matches!(spec.shape, CellShape::Kumiko | CellShape::Kagome))
    {
        plan.ops = Some(globe::layout(ctx, sphere, convex, p, &spec)?);
        return Ok(plan);
    }
    let ops = plan.ops.insert(vec![]);
    let margin = if full { 0. } else { p.margin };
    let cap = p.multi_cap();
    if procedural {
        let half = (r * 0.62).min(radius_limit.max(0.));
        let sag = r
            * (1.
                - ((half * std::f64::consts::SQRT_2 / r).min(0.95))
                    .asin()
                    .cos());
        for (k, d) in [
            [0., 0., 1.],
            [0., 0., -1.],
            [1., 0., 0.],
            [-1., 0., 0.],
            [0., 1., 0.],
            [0., -1., 0.],
        ]
        .into_iter()
        .enumerate()
        {
            let b = ortho_basis(oriented(d, convex));
            let s = GridSpec {
                seed: spec.seed.wrapping_add(k as i32 * 31),
                ..spec
            };
            let patch_margin = margin.max(s.web * 0.5);
            let mut cells = if s.shape == CellShape::Stripe {
                rectangular(centered(half, half), &s, patch_margin, false)
            } else {
                generate_cells(centered(half, half), &s, patch_margin)
            };
            let whole_seigaiha = s.shape == CellShape::Seigaiha && s.clip == CellClip::Whole;
            let seigaiha_expected = if whole_seigaiha {
                seigaiha_fan_count(&cells)
            } else {
                0
            };
            if s.is_gradient() || s.is_packed() {
                // Keep each cube face as a circular rosette inside the inscribed
                // disk so corners never collide across 45° cube edges or flood the
                // sphere boolean with hundreds of extra outer-corner holes.
                let limit = (half - patch_margin).max(0.) + 1e-6;
                cells.retain(|c| len2(c.center) + c.outer_radius <= limit);
            }
            if full {
                // Concentric, Stripe, LeafVein, Gradient, and Packed already fit inside the patch.
                // A bounding circle around one sector, stripe, or curved leaf cell can extend past it.
                if !s.is_gradient()
                    && !s.is_packed()
                    && !matches!(
                        s.shape,
                        CellShape::Concentric | CellShape::Stripe | CellShape::LeafVein
                    )
                {
                    cells.retain(|c| within(c, half, half));
                }
            } else {
                cells = filter_probes(
                    ctx,
                    i.body,
                    &i.face.name,
                    cells,
                    |pt| map(b.x, b.y, d, r * r * 0.85, pt),
                    margin,
                    256,
                )?
            }
            if spherical_cut && convex {
                cells.retain(|cell| cell.check_points().iter().all(|&q| len2(q) <= radius_limit));
            }
            if whole_seigaiha {
                retain_whole_seigaiha_fans(&mut cells, seigaiha_expected);
            }
            if cells.is_empty() {
                continue;
            }
            cells.truncate((cap / 6).max(1));
            if whole_seigaiha {
                retain_whole_seigaiha_fans(&mut cells, seigaiha_expected);
            }
            let fast_sphere_cut =
                s.shape == CellShape::LeafVein || s.is_gradient() || s.is_packed();
            if s.shape == CellShape::LeafVein {
                simplify_leaf_vein_for_sphere(&mut cells, s.size, s.web);
            }
            let (cut_to, cut_distance, raised_distance, plane_clearance) = if fast_sphere_cut {
                // Avoid SolidCraft's per-extrude `offset_surface` + `split_at_facing_side`
                // on holed spheres; use the exact patch radial sag so every cell reaches
                // full depth without colliding across adjacent cube faces.
                let max_rho = cells
                    .iter()
                    .flat_map(|c| c.check_points().iter().copied())
                    .map(len2)
                    .fold(0.0_f64, f64::max)
                    .min(r * 0.95);
                let patch_sag = super::sag(r, max_rho);
                let c = clearance(max_rho);
                let cut_d = if convex {
                    (r * 0.85).min(c + p.depth + patch_sag + 0.3)
                } else {
                    c + p.depth + 0.3
                };
                (None, cut_d, p.depth + patch_sag + 1.8, c)
            } else {
                let cut_to = if spherical_cut {
                    // A classified opening on this patch identifies the original near-side sphere.
                    map(b.x, b.y, d, r * r, cells[0].center).map(round3)
                } else {
                    None
                };
                (
                    cut_to,
                    (r * 0.85).min(2. + p.depth + sag + 0.5),
                    p.depth + sag + 1.8,
                    clearance(half),
                )
            };
            ops.push(RingOp {
                plane: Plane::rounded(origin(d, plane_clearance), b.x, b.y),
                cells,
                cut_to,
                cut_distance,
                raised_start_offset: (2. - p.depth).max(0.),
                raised_distance,
                ..Default::default()
            });
        }
        return Ok(plan);
    }
    let e = ring_ext.unwrap_or_else(|| cell_extents(&spec, false));
    let cell_sag = sag(r, e.outer_radius);
    let depth = if convex != p.raised { p.depth } else { 0. };
    let inward = if depth > 0. { depth + cell_sag } else { 0. };
    let h = e.ext_up + e.ext_down;
    let clearance =
        (h + spec.web).max((h + spec.web.min(0.45)) * rings::convergence(r, inward)) / r;
    let dir = ring_dir;
    let point = ring_point;
    let mut max = FRAC_PI_2 - clearance * 0.65;
    let mut min = -max;
    let (mut north, mut south) = (full, full);
    if !full {
        let hits = &initial_hits[2..];
        let (lo, hi) = bounds(
            hits[..124]
                .as_chunks::<4>()
                .0
                .iter()
                .enumerate()
                .filter(|(_, c)| c.iter().any(|h| h.class == "on"))
                .map(|(k, _)| lat(k))
                .chain(
                    edge_sample_points(edges)
                        .into_iter()
                        .map(|q| (dot3(sub3(q, center), pole) / r).clamp(-1., 1.).asin()),
                ),
        );
        north = hits[124..129].iter().all(|h| h.class == "on");
        south = hits[129..].iter().all(|h| h.class == "on");
        if !south {
            min = lo + (e.half_v + margin) / r
        }
        if !north {
            max = hi - (e.half_v + margin) / r
        }
        if !min.is_finite() || !max.is_finite() {
            return Ok(plan);
        }
    }
    let start = if min <= 0. && max >= 0. {
        0.
    } else {
        (min + max) * 0.5
    };
    let radius = |v: f64| r * v.cos();
    let layout = Layout {
        spec: &spec,
        min,
        max,
        arc_unit: r,
        curvature: r,
        depth,
        full: true,
        seam: false,
        boost: 1.,
    };
    let rows = if max >= min - 1e-6 {
        layout.plan(start, radius, |_| cell_sag)
    } else {
        vec![]
    };
    let trim = Latitudes {
        spec: &spec,
        half_u: e.half_u,
        half_v: e.half_v,
        r,
        margin,
        depth: inward,
        full,
        cap,
    };
    let off = if p.raised {
        (p.depth + 0.5).max(2.)
    } else {
        2.
    };
    let op = |plane, cell, sag: f64, pat| RingOp {
        plane,
        cells: vec![cell],
        cut_distance: (r * 0.85).min(off + p.depth + sag + 0.08),
        raised_start_offset: (off - p.depth).max(0.),
        raised_distance: p.depth + sag + 1.5,
        circular_pattern: pat,
        ..Default::default()
    };
    let (mut used, mut low, mut high) = (0, PI, -PI);
    for Placement {
        v,
        u,
        count,
        scale,
        angle,
    } in trim.trim(ctx, i, &rows, point, radius)?
    {
        let d = norm3(dir(u, v)).unwrap_or(pole);
        let x = norm3(add3(scale3(b.x, -u.sin()), scale3(b.y, u.cos()))).unwrap_or(b.y);
        let y = norm3(cross3(oriented(d, convex), x)).unwrap_or(pole);
        ops.push(op(
            Plane::rounded(origin(d, off), x, y),
            scaled_cell(&spec, scale),
            sag(r, e.outer_radius * scale),
            pattern(center, pole, count, angle),
        ));
        used += count;
        low = low.min(v);
        high = high.max(v);
    }
    for (sign, on, gap) in [(1., north, FRAC_PI_2 - high), (-1., south, low + FRAC_PI_2)] {
        if !on || used >= cap || (gap < clearance * 0.92 && high >= low) {
            continue;
        }
        let d = scale3(pole, sign);
        let b = ortho_basis(oriented(d, convex));
        ops.push(op(
            Plane::rounded(origin(d, off), b.x, b.y),
            build_single_cell([0.; 2], &spec, sign < 0.),
            cell_sag,
            None,
        ));
        used += 1;
    }
    Ok(plan)
}
