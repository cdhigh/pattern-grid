//! Developable bend-chain unwrapping: flattens adjacent flat, chamfered, and filleted
//! faces sharing parallel straight edges into one continuous 2D sheet `(t, s)` with zero
//! border seam between adjacent faces, then maps each face's cells back to its local sketch.
use super::*;
use std::collections::BTreeSet;

pub(super) struct ChainEntry<'a> {
    pub body: &'a str,
    pub face: &'a ModelFace,
    pub pick_point: Vec3,
    pub edges: &'a [ModelEdge],
}

enum StripKind {
    Plane {
        origin_s0: Vec3,
        t_dir: Vec3,
        normal: Vec3,
        original_holes: Vec<Vec<Vec2>>,
    },
    Cylinder {
        origin_s0: Vec3,
        cyl_axis: Vec3,
        rad_start: Vec3,
        tan_start: Vec3,
        radius: f64,
        convex: bool,
    },
}

struct Strip {
    entry_idx: usize,
    t_start: f64,
    t_end: f64,
    s_min: f64,
    s_max: f64,
    outer: Vec<Vec2>,
    holes: Vec<Vec<Vec2>>,
    plane: Plane,
    dt: f64,
    y_sign: f64,
    face_pick_point: Vec3,
    kind: StripKind,
}

fn axial(v: Vec3, axis: Vec3) -> Vec3 {
    sub3(v, scale3(axis, dot3(v, axis)))
}

fn turn(x: Vec3, y: Vec3, a: f64) -> Vec3 {
    let (s, c) = a.sin_cos();
    add3(scale3(x, c), scale3(y, s))
}

fn face_compatible_with_hinge(face: &ModelFace, hinge: Vec3) -> bool {
    match face.surface_type.as_str() {
        "plane" => face
            .plane_normal
            .and_then(norm3)
            .is_some_and(|n| dot3(n, hinge).abs() < 0.015),
        "cylinder" => face
            .cylinder
            .and_then(|c| norm3(c.axis))
            .is_some_and(|ax| dot3(ax, hinge).abs() > 0.999),
        _ => false,
    }
}

/// Find the longest straight edge shared by faces `a` and `b` that is ruled-compatible with both.
fn shared_straight_edge<'a>(
    a: &ModelFace,
    b: &ModelFace,
    edges_a: &'a [ModelEdge],
) -> Option<(&'a ModelEdge, Vec3)> {
    let mut best: Option<(&ModelEdge, Vec3, f64)> = None;
    for e in edges_a {
        let mut has_a = false;
        let mut has_b = false;
        for name in incident(&e.name) {
            if name == a.name {
                has_a = true;
            }
            if name == b.name {
                has_b = true;
            }
        }
        if !(has_a && has_b) {
            continue;
        }
        let chord = dist3(e.start, e.end);
        if chord <= 0.5 || (e.length > 0.0 && e.length > chord * 1.015) {
            continue;
        }
        let Some(dir) = norm3(sub3(e.end, e.start)) else {
            continue;
        };
        if !face_compatible_with_hinge(a, dir) || !face_compatible_with_hinge(b, dir) {
            continue;
        }
        if best.is_none_or(|(_, _, l)| chord > l) {
            best = Some((e, dir, chord));
        }
    }
    best.map(|(e, d, _)| (e, d))
}

fn map_cell_to_local(mut cell: CellCandidate, dt: f64, y_sign: f64) -> CellCandidate {
    let xform = |p: Vec2| [p[0] + dt, p[1] * y_sign];
    cell.center = xform(cell.center);
    for p in &mut cell.vertices {
        *p = xform(*p);
    }
    for p in &mut cell.check_points {
        *p = xform(*p);
    }
    if y_sign < 0.0 {
        cell.angle_deg = -cell.angle_deg;
        cell.vertices.reverse();
        if !cell.arc_outline.is_empty() {
            let n = cell.arc_outline.len();
            let mut rev = Vec::with_capacity(n);
            for i in (0..n).rev() {
                let p = xform(cell.arc_outline[i].0);
                // Reversed edge starts at old vertex i and ends at old vertex (i + n - 1) % n,
                // so it traverses old edge (i + n - 1) % n backward with negated bulge.
                let prev_bulge = cell.arc_outline[(i + n - 1) % n].1;
                rev.push((p, -prev_bulge));
            }
            cell.arc_outline = rev;
        }
    } else {
        for (p, _) in &mut cell.arc_outline {
            *p = xform(*p);
        }
    }
    cell
}

fn ccw_poly(mut pts: Vec<Vec2>) -> Vec<Vec2> {
    if poly_area2(&pts) < 0.0 {
        pts.reverse();
    }
    pts
}

/// Detect developable bend chains among `entries` and generate seamlessly unwrapped `Plan`s
/// for all entries belonging to a valid chain of length >= 2. Returns a map `entry_idx -> Option<Plan>`,
/// where `None` means the strip belongs to a non-empty chain whose cells already cover it (e.g. via
/// an adjacent G1 fillet emboss) or did not reach this strip, so no separate sketch/extrude is needed.
pub(super) fn plan_chains(
    ctx: &mut Context,
    entries: &[ChainEntry<'_>],
    params: &Params,
) -> Result<BTreeMap<usize, Option<Plan>>> {
    let mut plans = BTreeMap::new();
    if !params.unwrap_bends || params.straight || entries.len() < 2 {
        return Ok(plans);
    }

    // Collect candidate seam links between pairs on the same body.
    struct Link<'a> {
        a: usize,
        b: usize,
        edge: &'a ModelEdge,
        dir: Vec3,
    }
    let mut links: Vec<Link<'_>> = Vec::new();
    for i in 0..entries.len() {
        for j in (i + 1)..entries.len() {
            if entries[i].body != entries[j].body {
                continue;
            }
            if let Some((edge, dir)) =
                shared_straight_edge(entries[i].face, entries[j].face, entries[i].edges)
            {
                links.push(Link {
                    a: i,
                    b: j,
                    edge,
                    dir,
                });
            }
        }
    }
    if links.is_empty() {
        return Ok(plans);
    }

    let mut claimed = BTreeSet::new();
    for seed_idx in 0..links.len() {
        let seed_a = links[seed_idx].a;
        let seed_b = links[seed_idx].b;
        if claimed.contains(&seed_a) || claimed.contains(&seed_b) {
            continue;
        }
        let body = entries[seed_a].body;
        let base_dir = links[seed_idx].dir;

        // Build adjacency list restricted to this body and parallel hinge direction.
        let mut adj: BTreeMap<usize, Vec<(usize, &ModelEdge)>> = BTreeMap::new();
        for l in &links {
            if entries[l.a].body != body
                || claimed.contains(&l.a)
                || claimed.contains(&l.b)
                || dot3(l.dir, base_dir).abs() <= 0.999
            {
                continue;
            }
            adj.entry(l.a).or_default().push((l.b, l.edge));
            adj.entry(l.b).or_default().push((l.a, l.edge));
        }

        // BFS component containing seed_a.
        let mut comp = Vec::new();
        let mut stack = vec![seed_a];
        let mut seen = BTreeSet::new();
        seen.insert(seed_a);
        while let Some(u) = stack.pop() {
            comp.push(u);
            if let Some(nbrs) = adj.get(&u) {
                for &(v, _) in nbrs {
                    if seen.insert(v) {
                        stack.push(v);
                    }
                }
            }
        }
        if comp.len() < 2 {
            continue;
        }
        // Only unwrap non-branching chains (every face touches at most 2 parallel seam edges).
        if comp.iter().any(|u| adj.get(u).is_none_or(|n| n.len() > 2)) {
            continue;
        }
        // Start from an endpoint (degree 1), or smallest index if it's a closed loop.
        let start = comp
            .iter()
            .copied()
            .filter(|u| adj[u].len() == 1)
            .min()
            .unwrap_or_else(|| *comp.iter().min().unwrap());

        let mut order = vec![start];
        let mut seams: Vec<&ModelEdge> = Vec::new();
        let mut prev = None;
        let mut cur = start;
        while order.len() < comp.len() {
            let next = adj[&cur]
                .iter()
                .copied()
                .find(|(v, _)| Some(*v) != prev && !order.contains(v));
            let Some((v, edge)) = next else {
                break;
            };
            order.push(v);
            seams.push(edge);
            prev = Some(cur);
            cur = v;
        }
        if order.len() < 2 || seams.len() + 1 != order.len() {
            continue;
        }
        if let Some(chain_plans) = build_chain(ctx, entries, &order, &seams, base_dir, params)? {
            for idx in order {
                claimed.insert(idx);
            }
            plans.extend(chain_plans);
        }
    }
    Ok(plans)
}

fn probe_cylinder_convex(
    ctx: &mut Context,
    body: &str,
    face: &ModelFace,
    cyl: CylinderInfo,
    axis: Vec3,
) -> Result<bool> {
    let rad =
        norm3(axial(sub3(face.point, cyl.origin), axis)).unwrap_or_else(|| ortho_basis(axis).x);
    let hit = ctx
        .classify(body, &[face.point], Some(&face.name))?
        .pop()
        .unwrap();
    Ok(hit.class != "on" || hit.normal.is_none_or(|n| dot3(n, rad) >= 0.0))
}

type ChainPlans = Vec<(usize, Option<Plan>)>;

fn build_chain(
    ctx: &mut Context,
    entries: &[ChainEntry<'_>],
    order: &[usize],
    seams: &[&ModelEdge],
    initial_hinge: Vec3,
    params: &Params,
) -> Result<Option<ChainPlans>> {
    let m = order.len();
    let body = entries[order[0]].body;

    // Orient hinge `h` so moving from order[0] toward seams[0] advances in `+T = cross(h, N)`.
    let mut h = initial_hinge;
    let f0 = entries[order[0]].face;
    if f0.surface_type == "plane"
        && let Some(n0) = f0.plane_normal.and_then(norm3)
    {
        let t0 = cross3(h, n0);
        if dot3(sub3(seams[0].mid, f0.centroid), t0) < 0.0 {
            h = scale3(h, -1.0);
        }
    } else if f0.surface_type == "cylinder"
        && let Some(cyl) = f0.cylinder
    {
        let convex = probe_cylinder_convex(ctx, body, f0, cyl, h)?;
        let cyl_ax = if convex { h } else { scale3(h, -1.0) };
        let rad_p = norm3(axial(sub3(f0.point, cyl.origin), h)).unwrap_or_else(|| ortho_basis(h).x);
        let rad_e =
            norm3(axial(sub3(seams[0].mid, cyl.origin), h)).unwrap_or_else(|| ortho_basis(h).x);
        let tan_p = cross3(cyl_ax, rad_p);
        if dot3(sub3(rad_e, rad_p), tan_p) < 0.0 {
            h = scale3(h, -1.0);
        }
    } else {
        return Ok(None);
    }

    let s_origin_pt = seams[0].mid;
    let s_of = |p: Vec3| dot3(sub3(p, s_origin_pt), h);
    let mut strips: Vec<Strip> = Vec::with_capacity(m);
    let mut t_cursor = 0.0_f64;

    for (pos, &idx) in order.iter().enumerate() {
        let entry = &entries[idx];
        let face = entry.face;
        let entry_seam = pos.checked_sub(1).map(|k| seams[k]);
        let exit_seam = seams.get(pos).copied();

        match face.surface_type.as_str() {
            "plane" => {
                let Some(normal) = face.plane_normal.and_then(norm3) else {
                    return Ok(None);
                };
                let Some(t_dir) = norm3(cross3(h, normal)) else {
                    return Ok(None);
                };
                let mut loops: Vec<(Vec<Vec3>, f64)> =
                    chain_edge_loops_3d(entry.edges, Some(normal), 0.02)
                        .into_iter()
                        .map(|lp| {
                            let perim: f64 = lp
                                .iter()
                                .zip(lp.iter().cycle().skip(1))
                                .map(|(&p, &q)| dist3(p, q))
                                .sum();
                            (lp, perim)
                        })
                        .collect();
                loops.sort_by(|a, b| b.1.total_cmp(&a.1));
                let edge_pts = edge_sample_points(entry.edges);
                let ref_pts: Vec<Vec3> = if let Some((lp, _)) = loops.first() {
                    lp.clone()
                } else if !edge_pts.is_empty() {
                    edge_pts.clone()
                } else {
                    return Ok(None);
                };

                let (origin_s0, t_start, t_end) = if let Some(en) = entry_seam {
                    let o0 = sub3(en.mid, scale3(h, s_of(en.mid)));
                    let t_span = if let Some(ex) = exit_seam {
                        dot3(sub3(ex.mid, o0), t_dir)
                    } else {
                        ref_pts
                            .iter()
                            .map(|&p| dot3(sub3(p, o0), t_dir))
                            .fold(0.0_f64, f64::max)
                    };
                    if t_span <= 0.1 {
                        return Ok(None);
                    }
                    (o0, t_cursor, t_cursor + t_span)
                } else if let Some(ex) = exit_seam {
                    let ex0 = sub3(ex.mid, scale3(h, s_of(ex.mid)));
                    let min_t = ref_pts
                        .iter()
                        .map(|&p| dot3(sub3(p, ex0), t_dir))
                        .fold(f64::INFINITY, f64::min);
                    if !min_t.is_finite() || min_t >= -0.1 {
                        return Ok(None);
                    }
                    let o0 = add3(ex0, scale3(t_dir, min_t));
                    (o0, 0.0, -min_t)
                } else {
                    return Ok(None);
                };

                let project =
                    |p: Vec3| -> Vec2 { [t_start + dot3(sub3(p, origin_s0), t_dir), s_of(p)] };
                let outer = if let Some((lp, _)) = loops.first() {
                    ccw_poly(lp.iter().map(|&p| project(p)).collect())
                } else {
                    ccw_poly(convex_hull2(
                        &ref_pts.iter().map(|&p| project(p)).collect::<Vec<_>>(),
                    ))
                };
                if outer.len() < 3 || poly_area2(&outer).abs() <= 1e-3 {
                    return Ok(None);
                }
                let original_holes: Vec<Vec<Vec2>> = loops
                    .iter()
                    .skip(1)
                    .map(|(lp, _)| ccw_poly(lp.iter().map(|&p| project(p)).collect()))
                    .filter(|h_poly| h_poly.len() >= 3 && poly_area2(h_poly).abs() > 1e-4)
                    .collect();
                let mut holes = original_holes.clone();
                for ko in &ctx.refs.keepouts {
                    let poly = ccw_poly(ko.outer_3d.iter().map(|&p| project(p)).collect());
                    if poly.len() >= 3 && poly_area2(&poly).abs() > 1e-4 {
                        holes.push(poly);
                    }
                }
                let ob = bounds(&outer);
                let clearance = 0.5;
                let plane = Plane {
                    origin: add3(origin_s0, scale3(normal, clearance)),
                    x_dir: t_dir,
                    y_dir: h,
                };
                t_cursor = t_end;
                strips.push(Strip {
                    entry_idx: idx,
                    t_start,
                    t_end,
                    s_min: ob.v_min,
                    s_max: ob.v_max,
                    outer,
                    holes,
                    plane,
                    dt: -t_start,
                    y_sign: 1.0,
                    face_pick_point: round3(entry.pick_point),
                    kind: StripKind::Plane {
                        origin_s0,
                        t_dir,
                        normal,
                        original_holes,
                    },
                });
            }
            "cylinder" => {
                let Some(cyl) = face.cylinder else {
                    return Ok(None);
                };
                let r = cyl.radius;
                if r <= 0.2 {
                    return Ok(None);
                }
                let convex = probe_cylinder_convex(ctx, body, face, cyl, h)?;
                let cyl_axis = if convex { h } else { scale3(h, -1.0) };
                let origin_s0 = sub3(cyl.origin, scale3(h, s_of(cyl.origin)));
                let rad_of = |p: Vec3| norm3(axial(sub3(p, origin_s0), h));
                let edge_pts = edge_sample_points(entry.edges);
                let (mut s_min, mut s_max) = (f64::INFINITY, f64::NEG_INFINITY);
                for &p in &edge_pts {
                    let s = s_of(p);
                    s_min = s_min.min(s);
                    s_max = s_max.max(s);
                }
                if !s_min.is_finite() || s_max - s_min <= 0.1 {
                    return Ok(None);
                }

                let (rad_start, span) = match (entry_seam, exit_seam) {
                    (Some(en), Some(ex)) => {
                        let (Some(rs), Some(re)) = (rad_of(en.mid), rad_of(ex.mid)) else {
                            return Ok(None);
                        };
                        let Some(ts) = norm3(cross3(cyl_axis, rs)) else {
                            return Ok(None);
                        };
                        let ang = dot3(re, ts).atan2(dot3(re, rs)).rem_euclid(TAU);
                        if ang <= 0.01 || ang >= TAU - 0.01 {
                            return Ok(None);
                        }
                        (rs, ang)
                    }
                    (Some(en), None) => {
                        let Some(rs) = rad_of(en.mid) else {
                            return Ok(None);
                        };
                        let Some(ts) = norm3(cross3(cyl_axis, rs)) else {
                            return Ok(None);
                        };
                        let max_ang = edge_pts
                            .iter()
                            .filter_map(|&p| rad_of(p))
                            .map(|rv| dot3(rv, ts).atan2(dot3(rv, rs)).rem_euclid(TAU))
                            .filter(|&a| a < TAU - 0.01)
                            .fold(0.0_f64, f64::max);
                        if max_ang <= 0.01 {
                            return Ok(None);
                        }
                        (rs, max_ang)
                    }
                    (None, Some(ex)) => {
                        let Some(re) = rad_of(ex.mid) else {
                            return Ok(None);
                        };
                        let Some(te) = norm3(cross3(cyl_axis, re)) else {
                            return Ok(None);
                        };
                        // Walk backward from `re` along `-te` to find the start angle.
                        let back = edge_pts
                            .iter()
                            .filter_map(|&p| rad_of(p))
                            .map(|rv| (-dot3(rv, te)).atan2(dot3(rv, re)).rem_euclid(TAU))
                            .filter(|&a| a < TAU - 0.01)
                            .fold(0.0_f64, f64::max);
                        if back <= 0.01 {
                            return Ok(None);
                        }
                        let rs = norm3(turn(re, te, -back)).unwrap_or(re);
                        (rs, back)
                    }
                    (None, None) => return Ok(None),
                };

                let Some(tan_start) = norm3(cross3(cyl_axis, rad_start)) else {
                    return Ok(None);
                };
                let rad_mid = norm3(turn(rad_start, tan_start, span * 0.5)).unwrap_or(rad_start);
                let Some(tan_mid) = norm3(cross3(cyl_axis, rad_mid)) else {
                    return Ok(None);
                };
                let s_mid = 0.5 * (s_min + s_max);
                let mid_pt = add3(add3(origin_s0, scale3(h, s_mid)), scale3(rad_mid, r));
                let mid_hit = ctx
                    .classify(body, &[mid_pt], Some(&face.name))?
                    .pop()
                    .unwrap();
                if mid_hit.class != "on" {
                    // The swept arc does not lie on this cylinder face (e.g. opposite reflex side).
                    return Ok(None);
                }

                let arc_len = span * r;
                let t_start = t_cursor;
                let t_end = t_cursor + arc_len;
                let t_mid = 0.5 * (t_start + t_end);
                // Place the sketch plane strictly tangent to the cylinder (`plane_r = r`) so
                // SolidCraft uses its exact analytical cylinder + tangent-flat wrap engine.
                let plane = Plane {
                    origin: add3(origin_s0, scale3(rad_mid, r)),
                    x_dir: tan_mid,
                    y_dir: cyl_axis,
                };
                let outer = vec![
                    [t_start, s_min],
                    [t_end, s_min],
                    [t_end, s_max],
                    [t_start, s_max],
                ];
                let project_cyl = |p: Vec3| -> Vec2 {
                    let s = s_of(p);
                    let rv = rad_of(p).unwrap_or(rad_start);
                    let ang = dot3(rv, tan_start)
                        .atan2(dot3(rv, rad_start))
                        .rem_euclid(TAU);
                    [t_start + ang * r, s]
                };
                let holes: Vec<Vec<Vec2>> = ctx
                    .refs
                    .keepouts
                    .iter()
                    .map(|ko| ccw_poly(ko.outer_3d.iter().map(|&p| project_cyl(p)).collect()))
                    .filter(|poly| poly.len() >= 3 && poly_area2(poly).abs() > 1e-4)
                    .collect();

                t_cursor = t_end;
                strips.push(Strip {
                    entry_idx: idx,
                    t_start,
                    t_end,
                    s_min,
                    s_max,
                    outer,
                    holes,
                    plane,
                    dt: -t_mid,
                    y_sign: if convex { 1.0 } else { -1.0 },
                    face_pick_point: round3(mid_pt),
                    kind: StripKind::Cylinder {
                        origin_s0,
                        cyl_axis,
                        rad_start,
                        tan_start,
                        radius: r,
                        convex,
                    },
                });
            }
            _ => return Ok(None),
        }
    }

    if strips.len() < 2 {
        return Ok(None);
    }

    // Unified unwrapped sheet domain across the entire bend chain.
    let sheet_domain = Domain2D {
        u_min: strips.first().unwrap().t_start,
        u_max: strips.last().unwrap().t_end,
        v_min: strips.iter().map(|s| s.s_min).fold(f64::INFINITY, f64::min),
        v_max: strips
            .iter()
            .map(|s| s.s_max)
            .fold(f64::NEG_INFINITY, f64::max),
    };
    let mut spec = params.spec(&strips[0].plane, None, false);
    if let Some(anchor_3d) = ctx.refs.anchor_3d {
        // Project anchor onto the closest strip in the chain so the unified grid locks to it.
        if let Some(uv) = project_anchor_to_chain(&strips, anchor_3d, s_of) {
            spec.anchor_uv = Some(uv);
        }
    }

    let sheet_rect = [
        [sheet_domain.u_min, sheet_domain.v_min],
        [sheet_domain.u_max, sheet_domain.v_min],
        [sheet_domain.u_max, sheet_domain.v_max],
        [sheet_domain.u_min, sheet_domain.v_max],
    ];
    let mut candidates = if spec.shape == CellShape::LeafVein {
        generate_leaf_vein_bounded(sheet_domain, &sheet_rect, &[], &spec, params.margin)
    } else {
        generate_cells(sheet_domain, &spec, params.margin)
    };
    // Round polygon corners BEFORE splitting at bend seams so straddling cells keep flush
    // straight edges along the seam with zero corner-notch teeth.
    apply_corner_radius(&mut candidates, &spec);

    // Check which internal seams are G1-tangent transitions between a convex cylindrical fillet
    // and an adjacent planar face. On those seams, SolidCraft's `solid.emboss` natively wraps
    // whole unsplit cells continuously across the round onto the tangent flats — avoiding any
    // split seam or near-coincident Boolean overlap on the tangent edge.
    // On sharp G0 bends (chamfers, 90° steps, non-tangent seams), keep a clean `web * 0.5`
    // inset on each side of the crease edge: the unwrapped lattice stays phase-aligned across
    // the bend while forming a crisp `web`-wide bevel rib without colliding extrusions or
    // corrupted chamfer boundary loops.
    let m = strips.len();
    let mut tangent_seam = vec![false; m.saturating_sub(1)];
    let mut sharp_seam = vec![false; m.saturating_sub(1)];
    for k in 0..m.saturating_sub(1) {
        if !params.invert {
            let is_g1 = match (&strips[k].kind, &strips[k + 1].kind) {
                (
                    StripKind::Plane { normal, .. },
                    StripKind::Cylinder {
                        rad_start,
                        convex: true,
                        ..
                    },
                ) => dot3(*normal, *rad_start) > 0.999,
                (
                    StripKind::Cylinder {
                        rad_start,
                        tan_start,
                        radius,
                        convex: true,
                        ..
                    },
                    StripKind::Plane { normal, .. },
                ) => {
                    let span = (strips[k].t_end - strips[k].t_start) / *radius;
                    let rad_end = turn(*rad_start, *tan_start, span);
                    dot3(rad_end, *normal) > 0.999
                }
                _ => false,
            };
            tangent_seam[k] = is_g1;
        }
        let is_coplanar = matches!(
            (&strips[k].kind, &strips[k + 1].kind),
            (
                StripKind::Plane { normal: n0, .. },
                StripKind::Plane { normal: n1, .. }
            ) if dot3(*n0, *n1) > 0.999
        );
        sharp_seam[k] = !tangent_seam[k] && !is_coplanar;
    }

    // Precompute unified sheet cells clipped to the chain's outer perimeter + holes once
    // for any G1-tangent fillet cluster, so whole straddling cells belong cleanly to the fillet
    // while strictly-interior flat cells stay on fast planar extrudes.
    let mut sheet_cells_outer_clipped: Option<Vec<CellCandidate>> = None;
    if tangent_seam.iter().any(|&t| t) {
        let mut all_holes: Vec<Vec<Vec2>> = Vec::new();
        for s in &strips {
            all_holes.extend(s.holes.iter().cloned());
        }
        sheet_cells_outer_clipped = Some(clip_cells_to_boundary(
            candidates.clone(),
            &sheet_rect,
            &all_holes,
            &spec,
            params.margin,
            false,
        ));
    }

    let seam_margin = if params.invert {
        params.margin.max(0.15)
    } else {
        0.0
    };
    let mut out = Vec::with_capacity(m);
    for (pos, strip) in strips.iter().enumerate() {
        let entry = &entries[strip.entry_idx];
        let has_prev = pos > 0;
        let has_next = pos + 1 < m;
        let prev_tangent = has_prev && tangent_seam[pos - 1];
        let next_tangent = has_next && tangent_seam[pos];
        let prev_sharp = has_prev && sharp_seam[pos - 1];
        let next_sharp = has_next && sharp_seam[pos];
        let sharp_inset = (spec.web * 0.5).max(0.3);
        let is_cyl = matches!(strip.kind, StripKind::Cylinder { .. });

        let mut kept = if let Some(whole_sheet) = &sheet_cells_outer_clipped
            && (prev_tangent || next_tangent)
        {
            let cell_t_bounds = |c: &CellCandidate| -> (f64, f64) {
                if c.kind == CellKind::Circle || c.check_points().is_empty() {
                    (c.center[0] - c.outer_radius, c.center[0] + c.outer_radius)
                } else {
                    let b = bounds(c.check_points());
                    (b.u_min, b.u_max)
                }
            };
            if is_cyl {
                // Keep all cells overlapping this fillet (including whole cells straddling G1
                // tangent seams onto adjacent flats), still trimmed on any non-tangent seam.
                let min_allowed = if prev_tangent {
                    strips[pos - 1].t_start + params.margin - 1e-4
                } else {
                    strip.t_start
                };
                let max_allowed = if next_tangent {
                    strips[pos + 1].t_end - params.margin + 1e-4
                } else {
                    strip.t_end
                };
                let mut picked: Vec<CellCandidate> = whole_sheet
                    .iter()
                    .filter(|c| {
                        let (lo, hi) = cell_t_bounds(c);
                        hi >= strip.t_start - 1e-4
                            && lo <= strip.t_end + 1e-4
                            && lo >= min_allowed
                            && hi <= max_allowed
                    })
                    .cloned()
                    .collect();
                if !prev_tangent && has_prev || !next_tangent && has_next {
                    let t0 = if has_prev && !prev_tangent {
                        strip.t_start + if prev_sharp { sharp_inset } else { 0.0 }
                    } else {
                        sheet_domain.u_min - 10.0
                    };
                    let t1 = if has_next && !next_tangent {
                        strip.t_end - if next_sharp { sharp_inset } else { 0.0 }
                    } else {
                        sheet_domain.u_max + 10.0
                    };
                    let rect = [
                        [t0, sheet_domain.v_min - 10.0],
                        [t1, sheet_domain.v_min - 10.0],
                        [t1, sheet_domain.v_max + 10.0],
                        [t0, sheet_domain.v_max + 10.0],
                    ];
                    picked = clip_cells_to_boundary(
                        picked,
                        &rect,
                        &[],
                        &GridSpec {
                            clip: CellClip::Free,
                            edge_fade: 0.0,
                            ..spec
                        },
                        0.0,
                        false,
                    );
                }
                picked
            } else {
                // Planar strip adjacent to a G1 fillet: keep cells that do NOT touch the fillet
                // (those straddling cells are wrapped whole by the fillet's tangent emboss),
                // while still clipping cleanly against outer face boundaries and non-tangent seams.
                let pad = params.margin + spec.size.max(2.0) + 2.0;
                let outer_ext: Vec<Vec2> = strip
                    .outer
                    .iter()
                    .map(|&[t, s]| {
                        let mut t_adj = t;
                        if has_prev && (t - strip.t_start).abs() <= 0.05 {
                            t_adj = strip.t_start - pad;
                        } else if has_next && (t - strip.t_end).abs() <= 0.05 {
                            t_adj = strip.t_end + pad;
                        }
                        [t_adj, s]
                    })
                    .collect();
                let mut picked: Vec<CellCandidate> = whole_sheet
                    .iter()
                    .filter(|c| {
                        let (lo, hi) = cell_t_bounds(c);
                        let clear_prev = !prev_tangent || lo > strip.t_start + 1e-4;
                        let clear_next = !next_tangent || hi < strip.t_end - 1e-4;
                        clear_prev && clear_next && hi >= strip.t_start && lo <= strip.t_end
                    })
                    .cloned()
                    .collect();
                picked = clip_cells_to_boundary(
                    picked,
                    &outer_ext,
                    &strip.holes,
                    &spec,
                    params.margin,
                    false,
                );
                if (has_prev && !prev_tangent) || (has_next && !next_tangent) {
                    let t0 = if has_prev && !prev_tangent {
                        strip.t_start + if prev_sharp { sharp_inset } else { 0.0 }
                    } else {
                        sheet_domain.u_min - 10.0
                    };
                    let t1 = if has_next && !next_tangent {
                        strip.t_end - if next_sharp { sharp_inset } else { 0.0 }
                    } else {
                        sheet_domain.u_max + 10.0
                    };
                    let rect = [
                        [t0, sheet_domain.v_min - 10.0],
                        [t1, sheet_domain.v_min - 10.0],
                        [t1, sheet_domain.v_max + 10.0],
                        [t0, sheet_domain.v_max + 10.0],
                    ];
                    picked = clip_cells_to_boundary(
                        picked,
                        &rect,
                        &[],
                        &GridSpec {
                            clip: CellClip::Free,
                            edge_fade: 0.0,
                            ..spec
                        },
                        seam_margin,
                        false,
                    );
                }
                picked
            }
        } else {
            let pad = params.margin + spec.size.max(2.0) + 2.0;
            let outer_ext: Vec<Vec2> = strip
                .outer
                .iter()
                .map(|&[t, s]| {
                    let mut t_adj = t;
                    if has_prev && (t - strip.t_start).abs() <= 0.05 {
                        t_adj = strip.t_start - pad;
                    } else if has_next && (t - strip.t_end).abs() <= 0.05 {
                        t_adj = strip.t_end + pad;
                    }
                    [t_adj, s]
                })
                .collect();
            let pass1 = clip_cells_to_boundary(
                candidates.clone(),
                &outer_ext,
                &strip.holes,
                &spec,
                params.margin,
                false,
            );
            let seam_t0 = if has_prev {
                strip.t_start + if prev_sharp { sharp_inset } else { 0.0 }
            } else {
                sheet_domain.u_min - 10.0
            };
            let seam_t1 = if has_next {
                strip.t_end - if next_sharp { sharp_inset } else { 0.0 }
            } else {
                sheet_domain.u_max + 10.0
            };
            let strip_rect = [
                [seam_t0, sheet_domain.v_min - 10.0],
                [seam_t1, sheet_domain.v_min - 10.0],
                [seam_t1, sheet_domain.v_max + 10.0],
                [seam_t0, sheet_domain.v_max + 10.0],
            ];
            let seam_spec = GridSpec {
                clip: CellClip::Free,
                edge_fade: 0.0,
                ..spec
            };
            clip_cells_to_boundary(pass1, &strip_rect, &[], &seam_spec, seam_margin, false)
        };

        // Pass 3: classify cell centers on the true 3D surface. For a G1-tangent fillet strip
        // carrying whole cells that straddle onto adjacent flats, skip the single-face classify
        // filter for those straddling centers (they lie on the adjacent tangent plane, not the
        // cylinder alone).
        let map_3d = |pt: Vec2| -> Vec3 {
            let t_clamped = pt[0].clamp(strip.t_start + 1e-3, strip.t_end - 1e-3);
            match &strip.kind {
                StripKind::Plane {
                    origin_s0, t_dir, ..
                } => add3(
                    add3(*origin_s0, scale3(*t_dir, t_clamped - strip.t_start)),
                    scale3(h, pt[1]),
                ),
                StripKind::Cylinder {
                    origin_s0,
                    rad_start,
                    tan_start,
                    radius,
                    ..
                } => {
                    let ang = (t_clamped - strip.t_start) / *radius;
                    add3(
                        add3(*origin_s0, scale3(h, pt[1])),
                        scale3(turn(*rad_start, *tan_start, ang), *radius),
                    )
                }
            }
        };
        if !kept.is_empty() {
            let centers: Vec<Vec3> = kept.iter().map(|c| map_3d(c.center)).collect();
            let hits = ctx.classify(body, &centers, Some(&entry.face.name))?;
            let mut hit_iter = hits.into_iter().zip(centers);
            kept.retain(|_| {
                hit_iter.next().is_some_and(|(h, p3)| {
                    h.class == "on"
                        && (ctx.refs.regions.is_empty()
                            || ctx.refs.regions.iter().any(|r| r.contains_3d(p3)))
                })
            });
        }

        let local_cells: Vec<CellCandidate> = kept
            .into_iter()
            .map(|c| map_cell_to_local(c, strip.dt, strip.y_sign))
            .collect();

        let (kind, max_emboss_depth, sweep, clearance, frame_loops) = match &strip.kind {
            StripKind::Plane { original_holes, .. } => {
                let mut loops = Vec::new();
                if params.invert {
                    loops.push(
                        strip
                            .outer
                            .iter()
                            .map(|&[t, s]| [t + strip.dt, s * strip.y_sign])
                            .collect(),
                    );
                    for hole in original_holes {
                        loops.push(
                            hole.iter()
                                .map(|&[t, s]| [t + strip.dt, s * strip.y_sign])
                                .collect(),
                        );
                    }
                }
                (Kind::Plane, None, 0.5, 0.5, loops)
            }
            StripKind::Cylinder { radius, .. } => (
                Kind::Cylinder,
                Some((radius * 0.8 - 0.15).max(0.1)),
                radius * 2.2,
                2.5,
                vec![],
            ),
        };
        let local_domain = Domain2D {
            u_min: strip.t_start + strip.dt,
            u_max: strip.t_end + strip.dt,
            v_min: if strip.y_sign >= 0.0 {
                strip.s_min
            } else {
                -strip.s_max
            },
            v_max: if strip.y_sign >= 0.0 {
                strip.s_max
            } else {
                -strip.s_min
            },
        };
        out.push((
            strip.entry_idx,
            Plan {
                plane: strip.plane,
                kind,
                domain: local_domain,
                wrap_width: None,
                full_turn_bands: false,
                max_emboss_depth,
                extrude_sweep_distance: sweep,
                plane_clearance: clearance,
                surface_relief: 0.0,
                cells: local_cells,
                frame_loops,
                ops: None,
                cut_to: None,
                face_pick_point: strip.face_pick_point,
                cyl_meta: None,
            },
        ));
    }
    let chain_has_cells = out.iter().any(|(_, p): &(usize, Plan)| !p.cells.is_empty());
    let wrapped = out
        .into_iter()
        .map(|(idx, p)| {
            if chain_has_cells && p.cells.is_empty() {
                (idx, None)
            } else {
                (idx, Some(p))
            }
        })
        .collect();
    Ok(Some(wrapped))
}

fn project_anchor_to_chain(
    strips: &[Strip],
    anchor: Vec3,
    s_of: impl Fn(Vec3) -> f64,
) -> Option<Vec2> {
    let s = s_of(anchor);
    let mut best: Option<(f64, Vec2)> = None;
    for strip in strips {
        let (dist, t) = match &strip.kind {
            StripKind::Plane {
                origin_s0,
                t_dir,
                normal,
                ..
            } => {
                let rel = sub3(anchor, *origin_s0);
                let d_n = dot3(rel, *normal).abs();
                let t = strip.t_start + dot3(rel, *t_dir);
                let dt_out = (strip.t_start - t).max(0.0).max(t - strip.t_end);
                (d_n.hypot(dt_out), t)
            }
            StripKind::Cylinder {
                origin_s0,
                cyl_axis,
                rad_start,
                tan_start,
                radius,
                convex,
            } => {
                let h = if *convex {
                    *cyl_axis
                } else {
                    scale3(*cyl_axis, -1.0)
                };
                let rv = axial(sub3(anchor, *origin_s0), h);
                let d_r = (len3(rv) - *radius).abs();
                let Some(ru) = norm3(rv) else { continue };
                let ang = dot3(ru, *tan_start)
                    .atan2(dot3(ru, *rad_start))
                    .rem_euclid(TAU);
                let t = strip.t_start + ang * *radius;
                let dt_out = (strip.t_start - t).max(0.0).max(t - strip.t_end);
                (d_r.hypot(dt_out), t)
            }
        };
        if best.is_none_or(|(bd, _)| dist < bd) {
            best = Some((dist, [t, s]));
        }
    }
    best.map(|(_, uv)| uv)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    struct AlwaysOn;
    impl Runtime for AlwaysOn {
        fn run(&mut self, cmd: &str, args: &str) -> Result<String> {
            assert_eq!(cmd, "inspect.classify_points");
            let v: serde_json::Value = serde_json::from_str(args).unwrap();
            let pts = v["points"].as_array().unwrap();
            let face = v["face"].as_str().unwrap_or("");
            let res: Vec<_> = pts
                .iter()
                .map(|p| {
                    let pt = [
                        p[0].as_f64().unwrap(),
                        p[1].as_f64().unwrap(),
                        p[2].as_f64().unwrap(),
                    ];
                    // For convex cylinder centered at (x, 30, 20), outward normal is radial.
                    let n = if face.contains("blend") {
                        norm3([0., pt[1] - 30., pt[2] - 20.]).unwrap_or([0., -1., 1.])
                    } else {
                        [0., 0., 1.]
                    };
                    json!({"class": "on", "face": face, "normal": n})
                })
                .collect();
            Ok(json!({"results": res}).to_string())
        }
    }

    fn edge(name: &str, a: Vec3, b: Vec3) -> ModelEdge {
        ModelEdge {
            index: 0,
            name: name.into(),
            start: a,
            mid: scale3(add3(a, b), 0.5),
            end: b,
            length: dist3(a, b),
        }
    }

    #[test]
    fn unwraps_top_fillet_front_chain_with_zero_seam_gap_and_shared_hinge() {
        let s2 = 0.5_f64.sqrt();
        let top = ModelFace {
            index: 0,
            name: "F1:+z".into(),
            surface_type: "plane".into(),
            area: 120. * 94.,
            point: [60., 77., 50.],
            centroid: [60., 77., 50.],
            plane_normal: Some([0., 0., 1.]),
            ..Default::default()
        };
        let fillet = ModelFace {
            index: 1,
            name: "F2:blend(F1:+z|F1:-y)".into(),
            surface_type: "cylinder".into(),
            area: 120. * FRAC_PI_2 * 30.,
            point: [60., 30. - 30. * s2, 20. + 30. * s2],
            centroid: [60., 11., 39.],
            cylinder: Some(CylinderInfo {
                origin: [0., 30., 20.],
                axis: [1., 0., 0.],
                radius: 30.,
            }),
            ..Default::default()
        };
        let front = ModelFace {
            index: 2,
            name: "F1:-y".into(),
            surface_type: "plane".into(),
            area: 120. * 20.,
            point: [60., 0., 10.],
            centroid: [60., 0., 10.],
            plane_normal: Some([0., -1., 0.]),
            ..Default::default()
        };
        let top_edges = vec![
            edge(
                "F1:+z|F2:blend(F1:+z|F1:-y)",
                [0., 30., 50.],
                [120., 30., 50.],
            ),
            edge("F1:+z|F1:+x", [120., 30., 50.], [120., 124., 50.]),
            edge("F1:+z|F1:+y", [120., 124., 50.], [0., 124., 50.]),
            edge("F1:+z|F1:-x", [0., 124., 50.], [0., 30., 50.]),
        ];
        let fillet_edges = vec![
            edge(
                "F1:+z|F2:blend(F1:+z|F1:-y)",
                [0., 30., 50.],
                [120., 30., 50.],
            ),
            edge(
                "F1:-y|F2:blend(F1:+z|F1:-y)",
                [0., 0., 20.],
                [120., 0., 20.],
            ),
        ];
        let front_edges = vec![
            edge(
                "F1:-y|F2:blend(F1:+z|F1:-y)",
                [0., 0., 20.],
                [120., 0., 20.],
            ),
            edge("F1:-y|F1:+x", [120., 0., 20.], [120., 0., 0.]),
            edge("F1:-y|F1:-z", [120., 0., 0.], [0., 0., 0.]),
            edge("F1:-y|F1:-x", [0., 0., 0.], [0., 0., 20.]),
        ];
        let entries = vec![
            ChainEntry {
                body: "Body1",
                face: &top,
                pick_point: top.point,
                edges: &top_edges,
            },
            ChainEntry {
                body: "Body1",
                face: &fillet,
                pick_point: fillet.point,
                edges: &fillet_edges,
            },
            ChainEntry {
                body: "Body1",
                face: &front,
                pick_point: front.point,
                edges: &front_edges,
            },
        ];
        let params = Params::parse(
            &json!({
                "faces":[{"body":"Body1","name":"F1:+z"}],
                "shape":"square",
                "size":8.0,
                "web":1.5,
                "margin":3.0,
                "unwrap_bends":true
            })
            .to_string(),
        )
        .unwrap();
        let mut rt = AlwaysOn;
        let mut host = Host::new(&mut rt);
        let mut ctx = Context {
            host: &mut host,
            slices: vec![],
            refs: Default::default(),
        };
        let plans = plan_chains(&mut ctx, &entries, &params).unwrap();
        assert_eq!(plans.len(), 3);
        // All 3 faces share the exact same hinge axis (+X) as their sketch y_dir.
        for i in 0..3 {
            let p = plans[&i].as_ref().expect("expected non-empty strip plan");
            assert_eq!(p.plane.y_dir, [1., 0., 0.]);
            assert!(!p.cells.is_empty());
        }
        // Whole straddling cells live on the fillet emboss (extending past the fillet's
        // +/-23.56 mm arc bounds onto the tangent flats), while top cells stop cleanly before them.
        let fillet_min_x = plans[&1]
            .as_ref()
            .unwrap()
            .cells
            .iter()
            .flat_map(|c| c.check_points().iter().map(|p| p[0]))
            .fold(f64::INFINITY, f64::min);
        let fillet_half = FRAC_PI_2 * 30.0 * 0.5;
        assert!(
            fillet_min_x < -fillet_half - 0.5,
            "expected whole straddling cells on fillet emboss extending onto Top, got {fillet_min_x}"
        );
        // Outer back edge (x == 0) still respects the 3.0mm margin.
        let top_min_x = plans[&0]
            .as_ref()
            .unwrap()
            .cells
            .iter()
            .flat_map(|c| c.check_points().iter().map(|p| p[0]))
            .fold(f64::INFINITY, f64::min);
        assert!(
            top_min_x >= 2.9,
            "expected outer margin >= 3.0mm, got {top_min_x}"
        );

        // Concentric on the same 3-face fillet chain: fillet + top carry the rings cleanly, and
        // an outer strip whose cells are covered by the fillet or outside the inscribed circle
        // returns `None` instead of failing the whole chain.
        let conc_params = Params::parse(
            &json!({
                "faces":[{"body":"Body1","name":"F1:+z"}],
                "shape":"concentric",
                "ring_spacing":10.0,
                "hub_diameter":6.0,
                "spokes":8,
                "web":1.5,
                "margin":1.5,
                "unwrap_bends":true
            })
            .to_string(),
        )
        .unwrap();
        let conc_plans = plan_chains(&mut ctx, &entries, &conc_params).unwrap();
        assert_eq!(conc_plans.len(), 3);
        assert!(
            conc_plans.values().flatten().any(|p| !p.cells.is_empty()),
            "expected concentric cells across fillet chain"
        );
        assert!(
            conc_plans.values().flatten().all(|p| !p.cells.is_empty()),
            "empty covered strips in a non-empty chain must be returned as None"
        );
    }

    #[test]
    fn sharp_g0_step_and_chamfer_keep_web_crease_rib_and_phase_alignment() {
        let s2 = 0.5_f64.sqrt();
        let wall = ModelFace {
            index: 0,
            name: "F4:side:l1".into(),
            surface_type: "plane".into(),
            area: 120. * 12.,
            point: [60., 114., 56.],
            centroid: [60., 114., 56.],
            plane_normal: Some([0., -1., 0.]),
            ..Default::default()
        };
        let top = ModelFace {
            index: 1,
            name: "F1:+z".into(),
            surface_type: "plane".into(),
            area: 120. * 84.,
            point: [60., 72., 50.],
            centroid: [60., 72., 50.],
            plane_normal: Some([0., 0., 1.]),
            ..Default::default()
        };
        let chamfer = ModelFace {
            index: 2,
            name: "F2:blend(F1:+z|F1:-y)".into(),
            surface_type: "plane".into(),
            area: 120. * 30. * 2.0_f64.sqrt(),
            point: [60., 15., 35.],
            centroid: [60., 15., 35.],
            plane_normal: Some([0., -s2, s2]),
            ..Default::default()
        };
        let wall_edges = vec![
            edge("F4:side:l1|F1:+z", [0., 114., 50.], [120., 114., 50.]),
            edge("F4:side:l1|F4:top", [120., 114., 62.], [0., 114., 62.]),
            edge("F4:side:l1|F4:+x", [120., 114., 50.], [120., 114., 62.]),
            edge("F4:side:l1|F4:-x", [0., 114., 62.], [0., 114., 50.]),
        ];
        let top_edges = vec![
            edge("F4:side:l1|F1:+z", [0., 114., 50.], [120., 114., 50.]),
            edge(
                "F1:+z|F2:blend(F1:+z|F1:-y)",
                [0., 30., 50.],
                [120., 30., 50.],
            ),
            edge("F1:+z|F1:+x", [120., 30., 50.], [120., 114., 50.]),
            edge("F1:+z|F1:-x", [0., 114., 50.], [0., 30., 50.]),
        ];
        let chamfer_edges = vec![
            edge(
                "F1:+z|F2:blend(F1:+z|F1:-y)",
                [0., 30., 50.],
                [120., 30., 50.],
            ),
            edge(
                "F1:-y|F2:blend(F1:+z|F1:-y)",
                [0., 0., 20.],
                [120., 0., 20.],
            ),
            edge("F2:blend|+x", [120., 0., 20.], [120., 30., 50.]),
            edge("F2:blend|-x", [0., 30., 50.], [0., 0., 20.]),
        ];
        let entries = vec![
            ChainEntry {
                body: "Body1",
                face: &wall,
                pick_point: wall.point,
                edges: &wall_edges,
            },
            ChainEntry {
                body: "Body1",
                face: &top,
                pick_point: top.point,
                edges: &top_edges,
            },
            ChainEntry {
                body: "Body1",
                face: &chamfer,
                pick_point: chamfer.point,
                edges: &chamfer_edges,
            },
        ];
        let params = Params::parse(
            &json!({
                "faces":[{"body":"Body1","name":"F1:+z"}],
                "shape":"square",
                "size":8.0,
                "web":1.6,
                "margin":1.5,
                "unwrap_bends":true
            })
            .to_string(),
        )
        .unwrap();
        let mut rt = AlwaysOn;
        let mut host = Host::new(&mut rt);
        let mut ctx = Context {
            host: &mut host,
            slices: vec![],
            refs: Default::default(),
        };
        let plans = plan_chains(&mut ctx, &entries, &params).unwrap();
        assert_eq!(plans.len(), 3);
        // Top plane origin lies on the concave seam (`x = 0`) and extends to the convex chamfer
        // seam (`x = 84`). Both sharp G0 seams keep `web * 0.5 = 0.8 mm` clearance (forming a
        // crisp `web`-wide crease rib without colliding extrusions on the 45° chamfer edge).
        let top_xs: Vec<f64> = plans[&1]
            .as_ref()
            .unwrap()
            .cells
            .iter()
            .flat_map(|c| c.check_points().iter().map(|p| p[0]))
            .collect();
        let min_x = top_xs.iter().copied().fold(f64::INFINITY, f64::min);
        let max_x = top_xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        assert!(
            min_x >= 0.75,
            "expected concave inner corner clearance >= web*0.5 (0.8mm), got {min_x}"
        );
        assert!(
            max_x <= 83.25 && max_x > 82.0,
            "expected convex chamfer seam to keep web*0.5 (0.8mm) rib clearance near x=83.2, got {max_x}"
        );
    }
}
