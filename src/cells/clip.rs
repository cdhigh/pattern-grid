//! Trim cells against a face outline and its interior holes.
use super::*;
use std::borrow::Cow;

/// Exact circular-arc + straight-segment loop representation (`Vec<(vertex, bulge)>`)
/// for cells that contain true circular arcs, enabling exact DXF arc preservation when clipped.
fn exact_arc_loop(cell: &CellCandidate) -> Option<Vec<(Vec2, f64)>> {
    if !cell.arc_outline.is_empty() {
        return Some(cell.arc_outline.clone());
    }
    let r = cell.diameter * 0.5;
    if !r.is_finite() || r <= 1e-4 {
        return None;
    }
    match cell.kind {
        CellKind::Circle => Some(vec![
            ([cell.center[0] - r, cell.center[1]], 1.0),
            ([cell.center[0] + r, cell.center[1]], 1.0),
        ]),
        CellKind::Slot => {
            let half = cell.slot_half_len;
            if half <= 1e-4 {
                return Some(vec![
                    ([cell.center[0] - r, cell.center[1]], 1.0),
                    ([cell.center[0] + r, cell.center[1]], 1.0),
                ]);
            }
            let (sin, cos) = radians(cell.angle_deg).sin_cos();
            let xform = |x: f64, y: f64| add2(cell.center, [x * cos - y * sin, x * sin + y * cos]);
            Some(vec![
                (xform(-half, -r), 0.0),
                (xform(half, -r), 1.0),
                (xform(half, r), 0.0),
                (xform(-half, r), 1.0),
            ])
        }
        _ => None,
    }
}

/// Recover circle `(center, radius, start_angle, sweep_theta)` for a DXF bulge arc `a -> b`.
fn bulge_arc_geom(a: Vec2, b: Vec2, bulge: f64) -> Option<(Vec2, f64, f64, f64)> {
    let d = sub2(b, a);
    let chord = len2(d);
    if chord <= 1e-9 || !bulge.is_finite() || bulge.abs() <= 1e-7 {
        return None;
    }
    let theta = 4.0 * bulge.atan();
    let sin_half = (theta.abs() * 0.5).sin();
    if sin_half <= 1e-9 {
        return None;
    }
    let r = chord / (2.0 * sin_half);
    let cot_half = (1.0 - bulge * bulge) / (2.0 * bulge);
    let mid = [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5];
    let perp = [-d[1] / chord, d[0] / chord];
    let offset = 0.5 * chord * cot_half;
    let center = [mid[0] + perp[0] * offset, mid[1] + perp[1] * offset];
    let a0 = (a[1] - center[1]).atan2(a[0] - center[0]);
    Some((center, r, a0, theta))
}

/// Clip a closed bulge-encoded arc/line loop against the half-plane `dot(p, normal) <= rhs`,
/// preserving exact circular arcs as DXF bulges. Returns `None` if a non-convex loop would
/// split into overlapping/disconnected cut bridges.
pub(super) fn clip_arc_loop(
    loop_in: &[(Vec2, f64)],
    normal: Vec2,
    rhs: f64,
) -> Option<Vec<(Vec2, f64)>> {
    let n = loop_in.len();
    if n < 2 {
        return Some(vec![]);
    }
    let mut kept: Vec<(Vec2, Vec2, f64)> = Vec::with_capacity(n + 2);
    for i in 0..n {
        let (a, bulge) = loop_in[i];
        let (b, _) = loop_in[(i + 1) % n];
        if dist_sq2(a, b) <= 1e-12 {
            continue;
        }
        if let Some((center, r, a0, theta)) = bulge_arc_geom(a, b, bulge) {
            let point_at = |u: f64| -> Vec2 {
                let (s, c) = (a0 + u * theta).sin_cos();
                [center[0] + r * c, center[1] + r * s]
            };
            let s = rhs - dot2(center, normal);
            let mut params = [0.0_f64; 4];
            let mut plen = 2usize;
            params[0] = 0.0;
            params[1] = 1.0;
            if s.abs() < r - 1e-9 {
                let h = (r * r - s * s).max(0.0).sqrt();
                let t_line = [-normal[1], normal[0]];
                for sign in [-1.0_f64, 1.0_f64] {
                    let q = [
                        center[0] + s * normal[0] + sign * h * t_line[0],
                        center[1] + s * normal[1] + sign * h * t_line[1],
                    ];
                    let ang_q = (q[1] - center[1]).atan2(q[0] - center[0]);
                    let du = if theta > 0.0 {
                        (ang_q - a0).rem_euclid(TAU) / theta
                    } else {
                        (a0 - ang_q).rem_euclid(TAU) / (-theta)
                    };
                    if du > 1e-7 && du < 1.0 - 1e-7 && plen < 4 {
                        params[plen] = du;
                        plen += 1;
                    }
                }
            }
            let slice = &mut params[..plen];
            slice.sort_by(|x, y| x.total_cmp(y));
            let mut prev_u = slice[0];
            for &u1 in &slice[1..] {
                if u1 - prev_u <= 1e-7 {
                    continue;
                }
                let u_mid = 0.5 * (prev_u + u1);
                let p_mid = point_at(u_mid);
                if dot2(p_mid, normal) <= rhs + 1e-7 {
                    let p0 = if prev_u <= 1e-9 { a } else { point_at(prev_u) };
                    let p1 = if u1 >= 1.0 - 1e-9 { b } else { point_at(u1) };
                    if dist_sq2(p0, p1) > 1e-10 {
                        let sub_theta = (u1 - prev_u) * theta;
                        let sub_bulge = if sub_theta.abs() > 1e-5 {
                            (sub_theta * 0.25).tan()
                        } else {
                            0.0
                        };
                        kept.push((p0, p1, sub_bulge));
                    }
                }
                prev_u = u1;
            }
        } else {
            let da = dot2(a, normal) - rhs;
            let db = dot2(b, normal) - rhs;
            let a_in = da <= 1e-9;
            let b_in = db <= 1e-9;
            match (a_in, b_in) {
                (true, true) => kept.push((a, b, 0.0)),
                (true, false) => {
                    let t = (da / (da - db)).clamp(0.0, 1.0);
                    let hit = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                    if dist_sq2(a, hit) > 1e-10 {
                        kept.push((a, hit, 0.0));
                    }
                }
                (false, true) => {
                    let t = (da / (da - db)).clamp(0.0, 1.0);
                    let hit = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                    if dist_sq2(hit, b) > 1e-10 {
                        kept.push((hit, b, 0.0));
                    }
                }
                (false, false) => {}
            }
        }
    }
    if kept.is_empty() {
        return Some(vec![]);
    }
    let m = kept.len();
    let tangent = [-normal[1], normal[0]];
    let mut bridges: Vec<(f64, f64)> = Vec::new();
    for i in 0..m {
        let p1 = kept[i].1;
        let next_p0 = kept[(i + 1) % m].0;
        if dist_sq2(p1, next_p0) > 1e-8 {
            let u0 = dot2(p1, tangent);
            let u1 = dot2(next_p0, tangent);
            bridges.push((u0.min(u1), u0.max(u1)));
        }
    }
    if bridges.len() > 1 {
        for (i, &(a0, a1)) in bridges.iter().enumerate() {
            for &(b0, b1) in &bridges[i + 1..] {
                if a1 > b0 + 1e-6 && b1 > a0 + 1e-6 {
                    return None;
                }
            }
        }
    }
    let mut out: Vec<(Vec2, f64)> = Vec::with_capacity(m + bridges.len());
    for i in 0..m {
        let (p0, p1, bulge) = kept[i];
        let next_p0 = kept[(i + 1) % m].0;
        out.push((p0, bulge));
        if dist_sq2(p1, next_p0) > 1e-8 {
            out.push((p1, 0.0));
        }
    }
    Some(clean_arc_outline(out))
}

/// Drop zero-length stubs and ensure any closed 2-vertex arc loop is split at an arc midpoint
/// so emitted DXF `LWPOLYLINE` entities always have >= 3 vertices with exact circular arcs.
fn clean_arc_outline(mut outline: Vec<(Vec2, f64)>) -> Vec<(Vec2, f64)> {
    let mut cleaned: Vec<(Vec2, f64)> = Vec::with_capacity(outline.len());
    let n = outline.len();
    for i in 0..n {
        let (a, bulge) = outline[i];
        let (b, _) = outline[(i + 1) % n];
        if dist_sq2(a, b) > 1e-10 {
            cleaned.push((a, bulge));
        }
    }
    outline = cleaned;
    if outline.len() == 2 {
        for i in 0..2 {
            let (a, bulge) = outline[i];
            let (b, _) = outline[1 - i];
            if let Some((center, r, a0, theta)) = bulge_arc_geom(a, b, bulge) {
                let (s, c) = (a0 + 0.5 * theta).sin_cos();
                let mid = [center[0] + r * c, center[1] + r * s];
                let half_bulge = (theta * 0.125).tan();
                let other = outline[1 - i];
                return if i == 0 {
                    vec![(a, half_bulge), (mid, half_bulge), other]
                } else {
                    vec![other, (a, half_bulge), (mid, half_bulge)]
                };
            }
        }
    }
    outline
}

/// Sample a bulge-encoded arc/line loop into a dense polygon for containment & sliver checks.
pub(super) fn sample_arc_outline(outline: &[(Vec2, f64)]) -> Vec<Vec2> {
    let n = outline.len();
    let mut pts = Vec::with_capacity(n * 4);
    for i in 0..n {
        let (a, bulge) = outline[i];
        let (b, _) = outline[(i + 1) % n];
        if let Some((center, r, a0, theta)) = bulge_arc_geom(a, b, bulge) {
            let segs = ((theta.abs() / (PI / 8.0)).ceil() as usize).clamp(2, 16);
            for k in 0..segs {
                let u = k as f64 / segs as f64;
                let (s, c) = (a0 + u * theta).sin_cos();
                pts.push([center[0] + r * c, center[1] + r * s]);
            }
        } else {
            pts.push(a);
        }
    }
    pts
}

fn convex_polygon(cell: &mut CellCandidate) -> Vec<Vec2> {
    if cell.vertices.len() >= 3 {
        return std::mem::take(&mut cell.vertices);
    }
    let r = cell.diameter * 0.5;
    match cell.kind {
        CellKind::Circle => circle_check_points(cell.center, r, 16),
        CellKind::Slot => {
            let half = if cell.slot_half_len > 0. {
                cell.slot_half_len
            } else {
                r
            };
            let mut pts = Vec::with_capacity(16);
            let rad = radians(cell.angle_deg);
            for (x, a) in [(half, -PI / 2.), (-half, PI / 2.)] {
                for i in 0..=7 {
                    let (s, c) = (a + i as f64 * PI / 7.).sin_cos();
                    pts.push(add2(cell.center, rot2([x + r * c, r * s], rad)));
                }
            }
            pts
        }
        _ => regular_poly_vertices(
            cell.center,
            cell.diameter,
            if cell.sides >= 3 { cell.sides } else { 6 },
            cell.angle_deg,
        ),
    }
}

/// Collapse adjacent sliver edges, then check minimum area and the
/// area/perimeter ratio to reject narrow fragments before sketch export.
pub(super) fn clean_polygon(
    poly: &mut Vec<Vec2>,
    area_min: f64,
    edge_min: f64,
    r_min: f64,
) -> bool {
    if poly.len() < 3 {
        return false;
    }
    let edge_sq = edge_min * edge_min;
    poly.dedup_by(|a, b| dist_sq2(*a, *b) < edge_sq);
    if poly.len() > 1 && dist_sq2(poly[0], poly[poly.len() - 1]) < edge_sq {
        poly.pop();
    }
    if poly.len() < 3 {
        return false;
    }
    if area_min == 0. && r_min == 0. {
        return true;
    }
    let area = poly_area2(poly).abs();
    if area < area_min {
        return false;
    }
    if r_min > 0. {
        let perimeter: f64 = edges2(poly).map(|(a, b)| len2(sub2(a, b))).sum();
        if perimeter <= 1e-6 || 2. * area / perimeter < r_min {
            return false;
        }
    }
    true
}

pub(super) fn ccw(poly: &[Vec2]) -> Cow<'_, [Vec2]> {
    if poly_area2(poly) >= 0. {
        Cow::Borrowed(poly)
    } else {
        Cow::Owned(poly.iter().rev().copied().collect())
    }
}

fn poly_centroid_x(poly: &[Vec2]) -> f64 {
    let mut a2 = 0.;
    let mut cx = 0.;
    for (a, b) in edges2(poly) {
        let cr = a[0] * b[1] - b[0] * a[1];
        a2 += cr;
        cx += (a[0] + b[0]) * cr;
    }
    if a2.abs() > 1e-9 {
        cx / (3. * a2)
    } else {
        poly.iter().map(|p| p[0]).sum::<f64>() / poly.len().max(1) as f64
    }
}

/// Pre-compensate circumferential `u` coordinates of a cylinder slice around its
/// area centroid so SolidCraft's tangent-plane `arcsin((u - cx) / r)` projection
/// lands every vertex back at its true arc-length coordinate `u`.
pub(crate) fn prewarp_cylinder_u(poly: &mut [Vec2], radius: f64) {
    if poly.len() < 3 || radius <= 1e-3 {
        return;
    }
    let mut c = poly_centroid_x(poly);
    let mut warped = vec![[0.; 2]; poly.len()];
    for _ in 0..3 {
        for (dst, &p) in warped.iter_mut().zip(poly.iter()) {
            let ang = ((p[0] - c) / radius).clamp(-1.2, 1.2);
            *dst = [c + radius * ang.sin(), p[1]];
        }
        c = poly_centroid_x(&warped);
    }
    for (dst, &p) in warped.iter_mut().zip(poly.iter()) {
        let ang = ((p[0] - c) / radius).clamp(-1.2, 1.2);
        *dst = [c + radius * ang.sin(), p[1]];
    }
    poly.copy_from_slice(&warped);
}

/// Split cylinder cells whose circumferential span exceeds the safe single-pass
/// arc span (`1.15 * radius`) into vertical slices (`<= 0.65 * radius`)
/// distributed across two disjoint emboss batches so SolidCraft's per-profile
/// tangent-plane projection never stretches wide profiles across adjacent ribs
/// or clips depth prematurely. Cut planes avoid polygon apex vertices so
/// overlapping slices never create grazing apex slivers in SMLib booleans.
/// Returns `None` when every cell fits cleanly in a single emboss pass.
pub(crate) fn split_wide_for_cylinder(
    cells: &[CellCandidate],
    radius: f64,
) -> Option<(Vec<CellCandidate>, Vec<CellCandidate>)> {
    let slice_span = (0.65 * radius).max(1.0);
    let trigger_span = (1.15 * radius).max(1.0);
    let cell_u_span = |c: &CellCandidate| -> f64 {
        if !c.arc_outline.is_empty() {
            let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
            for &(p, _) in &c.arc_outline {
                lo = lo.min(p[0]);
                hi = hi.max(p[0]);
            }
            hi - lo
        } else if !c.vertices.is_empty() {
            let b = bounds(&c.vertices);
            b.u_max - b.u_min
        } else {
            let pts = c.check_points();
            if pts.is_empty() {
                c.outer_radius * 2.
            } else {
                let b = bounds(pts);
                b.u_max - b.u_min
            }
        }
    };
    if !cells.iter().any(|c| cell_u_span(c) > trigger_span) {
        return None;
    }

    let mut batch1 = Vec::with_capacity(cells.len());
    let mut batch2 = Vec::new();
    for cell in cells {
        let span = cell_u_span(cell);
        if span <= slice_span {
            batch1.push(cell.clone());
            continue;
        }
        let mut base_poly = if !cell.arc_outline.is_empty() {
            sample_arc_outline(&cell.arc_outline)
        } else {
            let mut copy = cell.clone();
            convex_polygon(&mut copy)
        };
        if base_poly.len() < 3 {
            batch1.push(cell.clone());
            continue;
        }
        if poly_area2(&base_poly) < 0. {
            base_poly.reverse();
        }
        let b = bounds(&base_poly);
        let actual_span = b.u_max - b.u_min;
        if actual_span <= slice_span {
            batch1.push(cell.clone());
            continue;
        }
        let mut k = (actual_span / slice_span).ceil().max(2.) as usize;
        let vertex_clearance = |u: f64| -> f64 {
            base_poly
                .iter()
                .map(|p| (p[0] - u).abs())
                .fold(f64::INFINITY, f64::min)
        };
        // Avoid slicing a symmetric polygon (e.g. rhombus/diamond) straight
        // through its top/bottom apexes at k = 2.
        if k == 2 {
            let mid = b.u_min + 0.5 * actual_span;
            let ov2 = (0.15_f64).min(0.5 * actual_span * 0.15);
            if vertex_clearance(mid) < ov2 + 0.25 {
                k = 3;
            }
        }
        let step = actual_span / k as f64;
        let overlap = (0.15_f64).min(step * 0.15);
        let mut cuts = Vec::with_capacity(k - 1);
        for j in 1..k {
            let base_cut = b.u_min + j as f64 * step;
            let mut best_cut = base_cut;
            let mut best_clr = vertex_clearance(base_cut);
            if best_clr < overlap + 0.20 {
                let max_shift = ((slice_span - step).max(0.0) * 0.45).min(step * 0.22);
                for frac in [-1.0, 1.0, -0.5, 0.5] {
                    let cand = base_cut + frac * max_shift;
                    let clr = vertex_clearance(cand);
                    if clr > best_clr {
                        best_clr = clr;
                        best_cut = cand;
                    }
                }
            }
            cuts.push(best_cut);
        }
        for j in 0..k {
            let mut pieces = vec![base_poly.clone()];
            if j > 0 {
                let lo = cuts[j - 1] - overlap;
                pieces = pieces
                    .into_iter()
                    .flat_map(|p| split_poly_half_plane(&p, [-1., 0.], -lo))
                    .collect();
            }
            if j + 1 < k {
                let hi = cuts[j] + overlap;
                pieces = pieces
                    .into_iter()
                    .flat_map(|p| split_poly_half_plane(&p, [1., 0.], hi))
                    .collect();
            }
            let target = if j % 2 == 0 { &mut batch1 } else { &mut batch2 };
            for mut piece in pieces {
                if !clean_polygon(&mut piece, 0.05, 0.03, 0.) {
                    continue;
                }
                prewarp_cylinder_u(&mut piece, radius);
                let center = interior_point(&piece);
                let mut part = cell.clone();
                part.kind = CellKind::FreePoly;
                part.center = center;
                part.sides = 0;
                part.angle_deg = 0.;
                part.slot_half_len = 0.;
                part.outer_radius = radius_sq(&piece, center).sqrt();
                part.check_points.clear();
                part.arc_outline.clear();
                part.vertices = piece;
                target.push(part);
            }
        }
    }
    if batch2.is_empty() {
        None
    } else {
        Some((batch1, batch2))
    }
}

/// Split a simple (possibly non-convex) CCW polygon by the half-plane
/// `dot(p, normal) <= rhs` into zero or more simple CCW loops.
pub(super) fn split_poly_half_plane(poly: &[Vec2], normal: Vec2, rhs: f64) -> Vec<Vec<Vec2>> {
    let n = poly.len();
    if n < 3 {
        return vec![];
    }
    let oriented = ccw(poly);
    let pts = oriented.as_ref();

    // Nudge the cut line slightly inward (by nanometers) if any vertex sits
    // squarely on it, guaranteeing strictly transversal crossings without
    // leaving hairline bridges across tangent reflex vertices.
    let mut rhs_eff = rhs;
    if pts
        .iter()
        .any(|&p| (dot2(p, normal) - rhs_eff).abs() < 1e-8)
    {
        for k in 1..=(n as i32 + 2) {
            let cand = rhs - k as f64 * 2e-8;
            if pts.iter().all(|&p| (dot2(p, normal) - cand).abs() >= 1e-8) {
                rhs_eff = cand;
                break;
            }
        }
    }

    let mut all_in = true;
    let mut all_out = true;
    let mut first_entry = None;
    for i in 0..n {
        let a_in = dot2(pts[i], normal) <= rhs_eff;
        let b_in = dot2(pts[(i + 1) % n], normal) <= rhs_eff;
        all_in &= a_in;
        all_out &= !a_in;
        if !a_in && b_in && first_entry.is_none() {
            first_entry = Some(i);
        }
    }
    if all_in {
        return vec![pts.to_vec()];
    }
    if all_out {
        return vec![];
    }
    let Some(start) = first_entry else {
        return vec![];
    };

    let tangent = [-normal[1], normal[0]];
    let mut chains: Vec<Vec<Vec2>> = Vec::new();
    let mut entries: Vec<(f64, usize)> = Vec::new();
    let mut exits: Vec<(f64, usize)> = Vec::new();
    let mut cur: Vec<Vec2> = Vec::new();
    let mut inside = false;

    for step in 0..n {
        let i = (start + step) % n;
        let a = pts[i];
        let b = pts[(i + 1) % n];
        let da = dot2(a, normal) - rhs_eff;
        let db = dot2(b, normal) - rhs_eff;
        let a_in = da <= 0.;
        let b_in = db <= 0.;
        match (a_in, b_in) {
            (false, true) => {
                let t = (da / (da - db)).clamp(0., 1.);
                let hit = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                let idx = chains.len();
                entries.push((dot2(hit, tangent), idx));
                cur.clear();
                cur.push(hit);
                cur.push(b);
                inside = true;
            }
            (true, true) => {
                if inside {
                    cur.push(b);
                }
            }
            (true, false) => {
                if inside {
                    let t = (da / (da - db)).clamp(0., 1.);
                    let hit = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                    let idx = chains.len();
                    exits.push((dot2(hit, tangent), idx));
                    cur.push(hit);
                    chains.push(std::mem::take(&mut cur));
                    inside = false;
                }
            }
            (false, false) => {}
        }
    }

    let m = chains.len();
    if m == 0 || exits.len() != m || entries.len() != m {
        return vec![];
    }
    if m == 1 {
        return chains;
    }

    exits.sort_by(|a, b| a.0.total_cmp(&b.0));
    entries.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut next_chain = vec![0usize; m];
    for k in 0..m {
        next_chain[exits[k].1] = entries[k].1;
    }

    let mut visited = vec![false; m];
    let mut loops = Vec::with_capacity(m);
    for i in 0..m {
        if visited[i] {
            continue;
        }
        let mut loop_pts = Vec::new();
        let mut c = i;
        while !visited[c] {
            visited[c] = true;
            loop_pts.extend_from_slice(&chains[c]);
            c = next_chain[c];
        }
        if loop_pts.len() >= 3 && poly_area2(&loop_pts) > 1e-8 {
            loops.push(loop_pts);
        }
    }
    loops
}

/// Return a point strictly inside a simple polygon (falls back to the deepest
/// convex ear midpoint when a non-convex polygon's vertex average lies outside).
pub(super) fn interior_point(poly: &[Vec2]) -> Vec2 {
    let c = centroid(poly);
    if poly.len() < 3 || point_in_poly2(poly, c) {
        return c;
    }
    let oriented = ccw(poly);
    let pts = oriented.as_ref();
    let n = pts.len();
    let mut best = c;
    let mut best_d = -1.0_f64;
    for i in 0..n {
        let a = pts[(i + n - 1) % n];
        let b = pts[i];
        let d = pts[(i + 1) % n];
        let ab = sub2(b, a);
        let bd = sub2(d, b);
        if ab[0] * bd[1] - ab[1] * bd[0] <= 1e-9 {
            continue;
        }
        let mid = [(a[0] + b[0] + d[0]) / 3., (a[1] + b[1] + d[1]) / 3.];
        if point_in_poly2(pts, mid) {
            let clearance = dist_to_poly_edges2(pts, mid);
            if clearance > best_d + 1e-9 {
                best_d = clearance;
                best = mid;
            }
        }
    }
    best
}

struct HalfPlane {
    a: Vec2,
    b: Vec2,
    normal: Vec2,
    rhs: f64,
}

#[inline]
fn cross2(a: Vec2, b: Vec2) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

#[inline]
fn bbox_overlap(a: Domain2D, b: Domain2D, eps: f64) -> bool {
    a.u_max >= b.u_min - eps
        && a.u_min <= b.u_max + eps
        && a.v_max >= b.v_min - eps
        && a.v_min <= b.v_max + eps
}

fn segs_intersect_or_touch(a0: Vec2, a1: Vec2, b0: Vec2, b1: Vec2) -> bool {
    if a0[0].max(a1[0]) < b0[0].min(b1[0]) - 1e-7
        || b0[0].max(b1[0]) < a0[0].min(a1[0]) - 1e-7
        || a0[1].max(a1[1]) < b0[1].min(b1[1]) - 1e-7
        || b0[1].max(b1[1]) < a0[1].min(a1[1]) - 1e-7
    {
        return false;
    }
    let d1 = sub2(a1, a0);
    let d2 = sub2(b1, b0);
    let l1 = len2(d1);
    let l2 = len2(d2);
    if l1 <= 1e-9 || l2 <= 1e-9 {
        return false;
    }
    let denom = cross2(d1, d2);
    let r = sub2(b0, a0);
    if denom.abs() > 1e-10 * l1 * l2 {
        let t = cross2(r, d2) / denom;
        let u = cross2(r, d1) / denom;
        let et = 1e-7 / l1;
        let eu = 1e-7 / l2;
        return t >= -et && t <= 1.0 + et && u >= -eu && u <= 1.0 + eu;
    }
    if cross2(r, d1).abs() > 1e-6 * l1 {
        return false;
    }
    let inv = 1.0 / (l1 * l1);
    let t0 = dot2(r, d1) * inv;
    let t1 = dot2(sub2(b1, a0), d1) * inv;
    t0.max(t1) >= -1e-7 / l1 && t0.min(t1) <= 1.0 + 1e-7 / l1
}

fn polys_intersect(a: &[Vec2], b: &[Vec2]) -> bool {
    if a.len() < 3 || b.len() < 3 {
        return false;
    }
    if a.iter().any(|&p| point_in_poly2(b, p)) || b.iter().any(|&p| point_in_poly2(a, p)) {
        return true;
    }
    for (a0, a1) in edges2(a) {
        for (b0, b1) in edges2(b) {
            if segs_intersect_or_touch(a0, a1, b0, b1) {
                return true;
            }
        }
    }
    false
}

fn split_poly_edges(src: &[Vec2], against: &[Vec2]) -> Vec<(Vec2, Vec2)> {
    let mut out = Vec::with_capacity(src.len() * 2);
    let mut ts = Vec::with_capacity(8);
    for (p0, p1) in edges2(src) {
        let d1 = sub2(p1, p0);
        let l1 = len2(d1);
        if l1 <= 1e-9 {
            continue;
        }
        let p_min_x = p0[0].min(p1[0]) - 1e-6;
        let p_max_x = p0[0].max(p1[0]) + 1e-6;
        let p_min_y = p0[1].min(p1[1]) - 1e-6;
        let p_max_y = p0[1].max(p1[1]) + 1e-6;
        let eps_t = 1e-7 / l1;
        ts.clear();
        ts.push(0.0);
        ts.push(1.0);
        for (q0, q1) in edges2(against) {
            if q0[0].max(q1[0]) < p_min_x
                || q0[0].min(q1[0]) > p_max_x
                || q0[1].max(q1[1]) < p_min_y
                || q0[1].min(q1[1]) > p_max_y
            {
                continue;
            }
            let d2 = sub2(q1, q0);
            let l2 = len2(d2);
            if l2 <= 1e-9 {
                continue;
            }
            let denom = cross2(d1, d2);
            let r = sub2(q0, p0);
            if denom.abs() > 1e-10 * l1 * l2 {
                let t = cross2(r, d2) / denom;
                let u = cross2(r, d1) / denom;
                let eps_u = 1e-7 / l2;
                if t >= -eps_t && t <= 1.0 + eps_t && u >= -eps_u && u <= 1.0 + eps_u {
                    let tc = t.clamp(0.0, 1.0);
                    if tc > eps_t && tc < 1.0 - eps_t {
                        ts.push(tc);
                    }
                }
            } else if cross2(r, d1).abs() <= 1e-6 * l1 {
                let inv = 1.0 / (l1 * l1);
                let t0 = dot2(r, d1) * inv;
                let t1 = dot2(sub2(q1, p0), d1) * inv;
                if t0 > eps_t && t0 < 1.0 - eps_t {
                    ts.push(t0);
                }
                if t1 > eps_t && t1 < 1.0 - eps_t {
                    ts.push(t1);
                }
            }
        }
        ts.sort_by(|x, y| x.total_cmp(y));
        let mut prev_t = ts[0];
        let mut prev_p = p0;
        for &t in &ts[1..] {
            if t - prev_t <= eps_t {
                continue;
            }
            let cur_p = if t >= 1.0 - eps_t {
                p1
            } else {
                [p0[0] + d1[0] * t, p0[1] + d1[1] * t]
            };
            if dist_sq2(prev_p, cur_p) > 1e-12 {
                out.push((prev_p, cur_p));
                prev_t = t;
                prev_p = cur_p;
            }
        }
    }
    out
}

fn on_boundary_dir(poly: &[Vec2], s: Vec2, e: Vec2) -> Option<Vec2> {
    let mid = [(s[0] + e[0]) * 0.5, (s[1] + e[1]) * 0.5];
    let d_seg = sub2(e, s);
    let l_seg = len2(d_seg);
    if l_seg <= 1e-9 {
        return None;
    }
    for (q0, q1) in edges2(poly) {
        if dist_sq2(mid, closest_on_segment2(q0, q1, mid)) <= 1e-10 {
            let d_edge = sub2(q1, q0);
            let l_edge = len2(d_edge);
            if l_edge > 1e-9 && cross2(d_seg, d_edge).abs() <= 1e-3 * l_seg * l_edge {
                return Some(d_edge);
            }
        }
    }
    None
}

fn simplify_collinear_loop(pts: &mut Vec<Vec2>) {
    let mut changed = true;
    while changed && pts.len() >= 3 {
        changed = false;
        let n = pts.len();
        let mut next = Vec::with_capacity(n);
        for i in 0..n {
            let a = pts[(i + n - 1) % n];
            let b = pts[i];
            let c = pts[(i + 1) % n];
            let ab = sub2(b, a);
            let bc = sub2(c, b);
            let lab = len2(ab);
            let lbc = len2(bc);
            if lab <= 1e-7
                || (lbc > 1e-7 && cross2(ab, bc).abs() <= 1e-7 * lab * lbc && dot2(ab, bc) > 0.0)
            {
                changed = true;
                continue;
            }
            next.push(b);
        }
        *pts = next;
    }
}

/// Exact 2D boolean (`a ∩ b` when `!subtract`, `a \ b` when `subtract`) on simple CCW polygons.
/// Returns zero or more simple CCW outer loops.
fn poly_boolean(a: &[Vec2], b: &[Vec2], subtract: bool) -> Vec<Vec<Vec2>> {
    if a.len() < 3 || b.len() < 3 {
        return if subtract && a.len() >= 3 {
            vec![a.to_vec()]
        } else {
            vec![]
        };
    }
    if !bbox_overlap(bounds(a), bounds(b), 1e-6) {
        return if subtract { vec![a.to_vec()] } else { vec![] };
    }

    let a_segs = split_poly_edges(a, b);
    let b_segs = split_poly_edges(b, a);

    let mut raw_edges: Vec<(Vec2, Vec2)> = Vec::with_capacity(a_segs.len() + b_segs.len());
    for (s, e) in a_segs {
        let keep = if let Some(b_dir) = on_boundary_dir(b, s, e) {
            let same = dot2(sub2(e, s), b_dir) > 0.0;
            if subtract { !same } else { same }
        } else {
            let mid = [(s[0] + e[0]) * 0.5, (s[1] + e[1]) * 0.5];
            let in_b = point_in_poly2(b, mid);
            if subtract { !in_b } else { in_b }
        };
        if keep {
            raw_edges.push((s, e));
        }
    }
    for (s, e) in b_segs {
        if on_boundary_dir(a, s, e).is_some() {
            continue;
        }
        let mid = [(s[0] + e[0]) * 0.5, (s[1] + e[1]) * 0.5];
        if point_in_poly2(a, mid) {
            if subtract {
                raw_edges.push((e, s));
            } else {
                raw_edges.push((s, e));
            }
        }
    }
    if raw_edges.len() < 3 {
        return vec![];
    }

    let weld_sq = 1e-10; // (1e-5 mm)^2
    let mut verts: Vec<Vec2> = Vec::with_capacity(raw_edges.len());
    let mut intern = |p: Vec2| -> usize {
        if let Some(idx) = verts.iter().position(|&v| dist_sq2(v, p) <= weld_sq) {
            idx
        } else {
            let idx = verts.len();
            verts.push(p);
            idx
        }
    };
    let mut edges: Vec<(usize, usize)> = Vec::with_capacity(raw_edges.len());
    for (s, e) in raw_edges {
        let u = intern(s);
        let v = intern(e);
        if u == v {
            continue;
        }
        if let Some(rev) = edges.iter().position(|&(a, b)| a == v && b == u) {
            edges.swap_remove(rev);
        } else {
            edges.push((u, v));
        }
    }
    if edges.len() < 3 {
        return vec![];
    }

    let mut out_adj: Vec<Vec<usize>> = vec![Vec::new(); verts.len()];
    for (ei, &(u, _)) in edges.iter().enumerate() {
        out_adj[u].push(ei);
    }
    let mut used = vec![false; edges.len()];
    let mut loops = Vec::new();
    for start_e in 0..edges.len() {
        if used[start_e] {
            continue;
        }
        let (start_v, mut cur) = edges[start_e];
        used[start_e] = true;
        let mut prev = start_v;
        let mut loop_pts = vec![verts[start_v]];
        let mut closed = false;
        for _ in 0..=edges.len() {
            if cur == start_v {
                closed = true;
                break;
            }
            loop_pts.push(verts[cur]);
            let in_dir = sub2(verts[cur], verts[prev]);
            let mut best_e = None;
            let mut best_ang = f64::NEG_INFINITY;
            for &ei in &out_adj[cur] {
                if used[ei] {
                    continue;
                }
                let nxt = edges[ei].1;
                let out_dir = sub2(verts[nxt], verts[cur]);
                let ang = cross2(in_dir, out_dir).atan2(dot2(in_dir, out_dir));
                if ang > best_ang {
                    best_ang = ang;
                    best_e = Some(ei);
                }
            }
            let Some(next_e) = best_e else {
                break;
            };
            used[next_e] = true;
            prev = cur;
            cur = edges[next_e].1;
        }
        if closed && loop_pts.len() >= 3 {
            simplify_collinear_loop(&mut loop_pts);
            if loop_pts.len() >= 3 && poly_area2(&loop_pts) > 1e-8 {
                loops.push(loop_pts);
            }
        }
    }
    loops
}

/// Build convex forbidden inset strips and circumscribed reflex-corner caps for a non-convex
/// CCW outer boundary so cells are clipped cleanly without infinite half-plane overshoot.
fn concave_forbidden_zones(
    planes: &[HalfPlane],
    margin: f64,
) -> (Vec<(Vec<Vec2>, Domain2D)>, Vec<Vec2>) {
    let mut zones = Vec::with_capacity(planes.len() * 2);
    let mut reflex_verts = Vec::new();
    for hp in planes {
        let m = (dot2(hp.a, hp.normal) - hp.rhs).max(0.0);
        if m > 1e-6 {
            let n = hp.normal;
            let strip = vec![
                hp.a,
                hp.b,
                [hp.b[0] - n[0] * m, hp.b[1] - n[1] * m],
                [hp.a[0] - n[0] * m, hp.a[1] - n[1] * m],
            ];
            if poly_area2(&strip) > 1e-8 {
                let b = bounds(&strip);
                zones.push((strip, b));
            }
        }
    }
    let n = planes.len();
    for i in 0..n {
        let hp_prev = &planes[(i + n - 1) % n];
        let hp_curr = &planes[i];
        if dist_sq2(hp_prev.b, hp_curr.a) > 1e-6 {
            continue;
        }
        let t0 = [-hp_prev.normal[1], hp_prev.normal[0]];
        let t1 = [-hp_curr.normal[1], hp_curr.normal[0]];
        let cr = cross2(t0, t1);
        if cr < -1e-5 {
            let v = hp_curr.a;
            reflex_verts.push(v);
            let m_prev = (dot2(hp_prev.a, hp_prev.normal) - hp_prev.rhs).max(0.0);
            let m_curr = (dot2(hp_curr.a, hp_curr.normal) - hp_curr.rhs).max(0.0);
            let r_cap = m_prev.min(m_curr).max(margin.max(0.0));
            if r_cap > 1e-6 {
                let u1 = [-hp_curr.normal[0], -hp_curr.normal[1]];
                let u0 = [-hp_prev.normal[0], -hp_prev.normal[1]];
                let beta = (-cr).atan2(dot2(t0, t1)).clamp(1e-4, PI - 1e-4);
                let segs = ((beta / (PI / 6.0)).ceil() as usize).clamp(1, 6);
                let a_start = u1[1].atan2(u1[0]);
                let dtheta = beta / segs as f64;
                let r_mid = r_cap / (0.5 * dtheta).cos();
                let mut cap = Vec::with_capacity(segs + 3);
                cap.push(v);
                cap.push([v[0] + r_cap * u1[0], v[1] + r_cap * u1[1]]);
                for k in 0..segs {
                    let ang = a_start + (k as f64 + 0.5) * dtheta;
                    let (s, c) = ang.sin_cos();
                    cap.push([v[0] + r_mid * c, v[1] + r_mid * s]);
                }
                cap.push([v[0] + r_cap * u0[0], v[1] + r_cap * u0[1]]);
                if poly_area2(&cap) > 1e-8 {
                    let b = bounds(&cap);
                    zones.push((cap, b));
                }
            }
        }
    }
    (zones, reflex_verts)
}

fn clip_poly_concave(
    poly_in: &[Vec2],
    outer: &[Vec2],
    forbidden: &[(Vec<Vec2>, Domain2D)],
) -> Vec<Vec<Vec2>> {
    let oriented = ccw(poly_in);
    let mut pieces = poly_boolean(oriented.as_ref(), outer, false);
    if pieces.is_empty() {
        return pieces;
    }
    for (f_poly, f_bbox) in forbidden {
        let mut next = Vec::with_capacity(pieces.len());
        for p in pieces {
            if bbox_overlap(bounds(&p), *f_bbox, 1e-6) {
                next.extend(poly_boolean(&p, f_poly, true));
            } else {
                next.push(p);
            }
        }
        pieces = next;
        if pieces.is_empty() {
            break;
        }
    }
    pieces
}

/// Snap long straight edges to lattice lines. Short segments on a curved outline
/// retain their original inset so circles are not dented by the snapping.
fn half_planes(
    poly: &[Vec2],
    cells: &[CellCandidate],
    spec: &GridSpec,
    margin: f64,
    skip_x: bool,
) -> Vec<HalfPlane> {
    let nominal = lattice_pitch(spec);
    let (mut px, mut py) = (nominal.pitch_x, nominal.pitch_y);
    let mut reference = cells[0].center;
    if let Some((origin, lattice)) = cells.iter().find_map(|c| Some((c.center, c.lattice?))) {
        reference = origin;
        if lattice.pitch_x > 1e-3 {
            px = lattice.pitch_x;
        }
        if lattice.pitch_y > 1e-3 {
            py = lattice.pitch_y;
        }
    }
    if let Some(anchor) = spec.anchor_uv {
        if spec.is_striped_square() {
            px = py;
        }
        reference = anchor;
    } else if spec.centered_motif() {
        let d = bounds(poly);
        reference = [(d.u_min + d.u_max) * 0.5, (d.v_min + d.v_max) * 0.5];
    } else if spec.is_striped_square() {
        px = py;
        let d = bounds(poly);
        reference = [
            if skip_x {
                0.
            } else {
                (d.u_min + d.u_max) * 0.5
            },
            (d.v_min + d.v_max) * 0.5,
        ];
    }
    let snap = spec.clip == CellClip::Snap
        && !(spec.shape == CellShape::Clover && !spec.is_styled_clover())
        && !spec.is_fibonacci()
        && !spec.is_gradient()
        && !spec.is_packed()
        && !spec.is_pinwheel_square()
        && !spec.is_aperture_triangle()
        && !spec.is_aperture_kagome()
        && !spec.is_pinwheel_kagome()
        && !spec.is_span_stripe()
        && !matches!(
            spec.shape,
            CellShape::Voronoi | CellShape::IceRay | CellShape::LeafVein | CellShape::Concentric
        );
    let n_poly = poly.len();
    let mut reflex = vec![false; n_poly];
    for i in 0..n_poly {
        let prev = poly[(i + n_poly - 1) % n_poly];
        let curr = poly[i];
        let next = poly[(i + 1) % n_poly];
        let e0 = sub2(curr, prev);
        let e1 = sub2(next, curr);
        let l0 = len2(e0);
        let l1 = len2(e1);
        if l0 > 1e-8 && l1 > 1e-8 && cross2(e0, e1) < -1e-5 * l0 * l1 {
            reflex[i] = true;
        }
    }
    let mut planes = Vec::with_capacity(n_poly);
    for (i, (a, b)) in edges2(poly).enumerate() {
        let [dx, dy] = sub2(b, a);
        let len = dx.hypot(dy);
        if len < 1e-8 {
            continue;
        }
        let normal = [dy / len, -dx / len];
        if skip_x && normal[0].abs() > 0.9 {
            continue;
        }
        let mut rhs = dot2(a, normal) - margin;
        let touches_reflex = reflex[i] || reflex[(i + 1) % n_poly];
        if snap && !touches_reflex && len >= px.min(py) * 0.55 {
            let [x, y] = rot2(normal, -radians(spec.angle_deg));
            let origin = dot2(reference, normal);
            let max_snap = (spec.size + spec.web) * 0.24;
            let snap_line = |step: f64, pitch: f64| {
                let k = ((rhs - origin + 1e-6) / step).floor();
                let line = origin + k * step;
                if rhs - line <= (pitch * 0.24).min(max_snap) {
                    line
                } else {
                    rhs
                }
            };
            if y.abs() > 0.985 && py > 1e-3 {
                // Interlocking tips extend beyond row midlines.
                let interlock = (spec.shape == CellShape::Shippo
                    && matches!(
                        spec.shippo_style,
                        ShippoStyle::Classic | ShippoStyle::Interlocking | ShippoStyle::Jali
                    ))
                    || spec.is_lattice_clover()
                    || spec.is_blossom_clover()
                    || spec.is_moroccan_clover()
                    || spec.is_lattice_square()
                    || spec.is_deco_square()
                    || spec.is_fretwork_square()
                    || spec.is_mosaic_square()
                    || spec.is_kite_square()
                    || spec.is_bowtie_square()
                    || spec.is_chevron_stripe()
                    || spec.is_pinwheel_diamond()
                    || spec.is_styled_triangle()
                    || spec.is_star_kagome()
                    || spec.is_shutter_kagome()
                    || spec.is_crystal_kumiko()
                    || spec.is_styled_y_chevron()
                    || ((spec.shape == CellShape::Seigaiha && !spec.is_flame_seigaiha())
                        || (spec.shape == CellShape::Diamond
                            && !spec.is_interlaced_diamond()
                            && !spec.is_weave_diamond()
                            && !spec.is_twill_diamond())
                        || (spec.shape == CellShape::Polygon
                            && spec.dot_grid == DotGrid::Hexagonal))
                        && py * 0.5 < nominal.outer_radius - 1e-4;
                rhs = snap_line(if interlock { py } else { py * 0.5 }, py);
            } else if x.abs() > 0.985 && px > 1e-3 {
                rhs = if spec.is_lattice_square()
                    || spec.is_deco_square()
                    || spec.is_fretwork_square()
                    || spec.is_mosaic_square()
                    || spec.is_kite_square()
                    || spec.is_bowtie_square()
                    || spec.is_arrow_y_chevron()
                {
                    snap_line(py, py)
                } else {
                    snap_line(px * 0.5, px)
                };
            }
        }
        planes.push(HalfPlane { a, b, normal, rhs });
    }
    planes
}

struct Hole<'a> {
    poly: Cow<'a, [Vec2]>,
    bbox: Domain2D,
}

impl<'a> Hole<'a> {
    fn new(points: &'a [Vec2], pad: f64) -> Self {
        let mut bbox = bounds(points);
        bbox.u_min -= pad;
        bbox.u_max += pad;
        bbox.v_min -= pad;
        bbox.v_max += pad;
        Self {
            poly: ccw(points),
            bbox,
        }
    }
    fn covers(&self, [x, y]: Vec2) -> bool {
        let b = self.bbox;
        x >= b.u_min && x <= b.u_max && y >= b.v_min && y <= b.v_max
    }
    fn overlaps(&self, b: Domain2D) -> bool {
        let h = self.bbox;
        b.u_max >= h.u_min && b.u_min <= h.u_max && b.v_max >= h.v_min && b.v_min <= h.v_max
    }
    fn closest_edge(&self, p: Vec2) -> (Vec2, Vec2, f64) {
        let mut best = f64::INFINITY;
        let mut nearest = self.poly[0];
        let mut normal = [1., 0.];
        for (a, b) in edges2(&self.poly) {
            let q = closest_on_segment2(a, b, p);
            let d = dist_sq2(q, p);
            if d < best {
                best = d;
                nearest = q;
                let [x, y] = sub2(b, a);
                let len = len2([x, y]);
                if len > 1e-9 {
                    normal = [y / len, -x / len];
                }
            }
        }
        (nearest, normal, best)
    }
}

fn scale_cell_about_center(cell: &mut CellCandidate, scale: f64) {
    let c = cell.center;
    let lerp = |p: Vec2| [c[0] + (p[0] - c[0]) * scale, c[1] + (p[1] - c[1]) * scale];
    cell.diameter *= scale;
    cell.slot_half_len *= scale;
    cell.outer_radius *= scale;
    for p in &mut cell.vertices {
        *p = lerp(*p);
    }
    for p in &mut cell.check_points {
        *p = lerp(*p);
    }
    for (p, _) in &mut cell.arc_outline {
        *p = lerp(*p);
    }
}

fn signed_dist_outer(poly: &[Vec2], p: Vec2, skip_x: bool) -> f64 {
    let mut best_d2 = f64::INFINITY;
    for (a, b) in edges2(poly) {
        if skip_x {
            let [dx, dy] = sub2(b, a);
            let len = dx.hypot(dy);
            if len > 1e-8 && (dy / len).abs() > 0.9 {
                continue;
            }
        }
        let q = closest_on_segment2(a, b, p);
        best_d2 = best_d2.min(dist_sq2(p, q));
    }
    if !best_d2.is_finite() {
        return f64::INFINITY;
    }
    let d = best_d2.sqrt();
    if point_in_poly2(poly, p) { d } else { -d }
}

fn apply_edge_fade(
    candidates: Vec<CellCandidate>,
    poly: &[Vec2],
    holes: &[Hole],
    spec: &GridSpec,
    margin: f64,
    skip_x: bool,
) -> Vec<CellCandidate> {
    let fade = spec.edge_fade;
    let mut out = Vec::with_capacity(candidates.len());
    for mut cell in candidates {
        let mut sdf = signed_dist_outer(poly, cell.center, skip_x) - margin;
        for h in holes {
            let dh = dist_to_poly_edges2(&h.poly, cell.center);
            let signed_h = if point_in_poly2(&h.poly, cell.center) {
                -dh
            } else {
                dh
            };
            sdf = sdf.min(signed_h - margin);
        }
        if sdf <= 0.0 {
            continue;
        }
        if sdf < fade || sdf < cell.outer_radius {
            let min_scale = (0.4 / cell.diameter.max(0.4)).clamp(0.18, 0.95);
            let t = (sdf / fade).clamp(0.0, 1.0);
            let target_scale = min_scale + (1.0 - min_scale) * t;
            let fit_scale = (sdf / cell.outer_radius.max(1e-6)).min(1.0);
            let scale = target_scale.min(fit_scale);
            if scale < min_scale - 1e-6 || cell.diameter * scale < 0.4 - 1e-6 {
                continue;
            }
            if scale < 1.0 - 1e-6 {
                scale_cell_about_center(&mut cell, scale);
            }
        }
        out.push(cell);
    }
    out
}

/// Cut against only the relevant supporting planes. On concave boundaries
/// the final containment test also covers points near re-entrant corners.
pub fn clip_cells_to_boundary(
    mut candidates: Vec<CellCandidate>,
    outer: &[Vec2],
    holes: &[Vec<Vec2>],
    spec: &GridSpec,
    margin: f64,
    skip_x: bool,
) -> Vec<CellCandidate> {
    if candidates.is_empty() || outer.len() < 3 {
        return candidates;
    }
    if spec.is_span_stripe() {
        return super::stripe::clip(candidates, outer, holes, spec, margin, skip_x);
    }
    let whole_seigaiha = spec.shape == CellShape::Seigaiha
        && !spec.is_flame_seigaiha()
        && spec.clip == CellClip::Whole;
    let seigaiha_expected = if whole_seigaiha {
        seigaiha::fan_band_count(&candidates)
    } else {
        0
    };
    let poly = ccw(outer);
    let convex = is_convex_ccw2(&poly);
    let outer_bbox = (!convex).then(|| bounds(&poly));
    let holes: Vec<_> = holes
        .iter()
        .filter(|p| !p.is_empty())
        .map(|p| Hole::new(p, margin.max(0.) + 1e-3))
        .collect();
    if spec.edge_fade > 1e-4 && spec.supports_edge_fade() {
        candidates = apply_edge_fade(candidates, &poly, &holes, spec, margin, skip_x);
        if candidates.is_empty() {
            return candidates;
        }
    }
    let planes = half_planes(&poly, &candidates, spec, margin, skip_x);
    let (concave_forbidden, reflex_verts) = if !convex && !skip_x {
        concave_forbidden_zones(&planes, margin)
    } else {
        (Vec::new(), Vec::new())
    };
    let max_inset = planes
        .iter()
        .map(|hp| (dot2(hp.a, hp.normal) - hp.rhs).max(0.0))
        .fold(margin.max(0.0), f64::max);
    let hole_margin = margin - 1e-3;
    let clear = |center: Vec2, vertices: &[Vec2]| {
        holes.iter().all(|h| {
            let test = |p| {
                !h.covers(p)
                    || (!point_in_poly2(&h.poly, p)
                        && !poly_edge_within_dist2(&h.poly, p, hole_margin))
            };
            test(center) && vertices.iter().copied().all(test)
        })
    };

    let (area_min, edge_min, r_min) = if spec.shape == CellShape::Concentric {
        (0.02, 0.01, 0.06)
    } else if spec.is_interlaced_diamond() {
        let ratio = spec.diamond_ratio.clamp(0.15, 0.85);
        let eff = (spec.size * ratio.min(1. - ratio) / (1. + ratio)).max(0.2);
        (
            (eff * eff * 0.25).max(0.08),
            (eff * 0.08).clamp(0.05, 0.22),
            (eff * 0.16).clamp(0.10, 0.45),
        )
    } else if spec.is_plaid_diamond() {
        let eff = (spec.size * 0.30).max(0.2);
        (
            (eff * eff * 0.25).max(0.06),
            (eff * 0.08).clamp(0.04, 0.22),
            (eff * 0.16).clamp(0.08, 0.45),
        )
    } else if spec.is_pinwheel_diamond() {
        let eff = (spec.size * 0.35).max(0.2);
        (
            (eff * eff * 0.25).max(0.06),
            (eff * 0.08).clamp(0.04, 0.22),
            (eff * 0.16).clamp(0.08, 0.45),
        )
    } else if spec.is_chevron_diamond() {
        let ratio = spec.diamond_ratio.clamp(0.15, 0.85);
        let eff = (spec.size * ratio.min(1. - ratio)).max(0.2);
        (
            (eff * eff * 0.25).max(0.06),
            (eff * 0.08).clamp(0.04, 0.22),
            (eff * 0.16).clamp(0.08, 0.45),
        )
    } else if spec.is_bracketed_diamond() {
        let t = 0.05 + 0.5 * spec.diamond_ratio.clamp(0.15, 0.85);
        let eff = (spec.size * t).max(0.2);
        (
            (eff * eff * 0.25).max(0.05),
            (eff * 0.08).clamp(0.04, 0.22),
            (eff * 0.16).clamp(0.08, 0.45),
        )
    } else if spec.is_weave_diamond() {
        let k = 0.25 + 0.80 * spec.diamond_ratio.clamp(0.15, 0.85);
        let eff = (spec.size * k.min(1.)).max(0.2);
        (
            (eff * eff * 0.25).max(0.05),
            (eff * 0.08).clamp(0.04, 0.22),
            (eff * 0.16).clamp(0.08, 0.45),
        )
    } else if spec.is_twill_diamond() {
        let k = 0.50 + 1.20 * spec.diamond_ratio.clamp(0.15, 0.85);
        let eff = (spec.size * k.min(1.)).max(0.2);
        (
            (eff * eff * 0.25).max(0.05),
            (eff * 0.08).clamp(0.04, 0.22),
            (eff * 0.16).clamp(0.08, 0.45),
        )
    } else if spec.is_trapezoid_triangle() {
        let eff = (spec.size * 0.5).max(0.2);
        (
            (eff * eff * 0.25).max(0.06),
            (eff * 0.08).clamp(0.04, 0.22),
            (eff * 0.16).clamp(0.08, 0.45),
        )
    } else if spec.is_aperture_triangle() {
        let alpha = 0.20 + 0.60 * spec.triangle_ratio.clamp(0.15, 0.85);
        let eff = (spec.size * alpha.min(1. - alpha) * 0.5).max(0.15);
        (
            (eff * eff * 0.25).max(0.04),
            (eff * 0.08).clamp(0.04, 0.22),
            (eff * 0.16).clamp(0.08, 0.45),
        )
    } else if spec.is_swirl_triangle() {
        let eff = (spec.size * 0.5).max(0.2);
        (
            (eff * eff * 0.25).max(0.06),
            (eff * 0.08).clamp(0.04, 0.22),
            (eff * 0.16).clamp(0.08, 0.45),
        )
    } else if spec.is_aperture_kagome() {
        let alpha = 0.25 + 0.50 * spec.kagome_ratio.clamp(0.15, 0.85);
        let eff = (spec.size * (2. * alpha).min(1. - alpha)).max(0.15);
        (
            (eff * eff * 0.25).max(0.04),
            (eff * 0.08).clamp(0.04, 0.22),
            (eff * 0.16).clamp(0.08, 0.45),
        )
    } else if spec.is_pinwheel_kagome() {
        let r = spec.kagome_ratio.clamp(0.15, 0.85);
        let eff = (spec.size * (0.5 + r).min(0.75 - 0.5 * r)).max(0.15);
        (
            (eff * eff * 0.25).max(0.04),
            (eff * 0.08).clamp(0.04, 0.22),
            (eff * 0.16).clamp(0.08, 0.45),
        )
    } else if spec.is_star_kagome() {
        let eff = (spec.size * 0.5).max(0.15);
        (
            (eff * eff * 0.25).max(0.04),
            (eff * 0.08).clamp(0.04, 0.22),
            (eff * 0.16).clamp(0.08, 0.45),
        )
    } else if spec.is_shutter_kagome() {
        let r = spec.kagome_ratio.clamp(0.15, 0.85);
        let eff = (spec.size * (0.25 + 0.50 * r).min(0.65 - 0.50 * r)).max(0.15);
        (
            (eff * eff * 0.25).max(0.04),
            (eff * 0.08).clamp(0.04, 0.22),
            (eff * 0.16).clamp(0.08, 0.45),
        )
    } else if spec.is_crystal_kumiko() {
        let eff = (spec.size / 3_f64.sqrt()).max(0.15);
        (
            (eff * eff * 0.25).max(0.04),
            (eff * 0.08).clamp(0.04, 0.22),
            (eff * 0.16).clamp(0.08, 0.45),
        )
    } else if spec.has_circle_gaps() {
        let eff = (spec.size * 0.25).max(0.2);
        (
            (eff * eff * 0.25).max(0.06),
            (eff * 0.08).clamp(0.04, 0.22),
            (eff * 0.16).clamp(0.08, 0.45),
        )
    } else if spec.is_lattice_clover() {
        let eff = (spec.size * 0.25 - spec.web * 0.5).max(0.2);
        (
            (eff * eff * 0.25).max(0.06),
            (eff * 0.08).clamp(0.04, 0.22),
            (eff * 0.16).clamp(0.08, 0.45),
        )
    } else if spec.is_petal_clover() {
        let eff = (spec.size * 0.25).max(0.15);
        (
            (eff * eff * 0.25).max(0.04),
            (eff * 0.08).clamp(0.04, 0.22),
            (eff * 0.16).clamp(0.08, 0.45),
        )
    } else if spec.is_blossom_clover() {
        let eff = (spec.size * 0.5).max(0.15);
        (
            (eff * eff * 0.25).max(0.04),
            (eff * 0.08).clamp(0.04, 0.22),
            (eff * 0.16).clamp(0.08, 0.45),
        )
    } else if spec.is_moroccan_clover() {
        let eff = (spec.size * 0.24).max(0.15);
        (
            (eff * eff * 0.25).max(0.04),
            (eff * 0.08).clamp(0.04, 0.22),
            (eff * 0.16).clamp(0.08, 0.45),
        )
    } else if spec.is_rosette_clover() {
        let eff = (spec.size * 0.26).max(0.15);
        (
            (eff * eff * 0.25).max(0.04),
            (eff * 0.08).clamp(0.04, 0.22),
            (eff * 0.16).clamp(0.08, 0.45),
        )
    } else if spec.is_styled_slot() {
        let eff = (spec.size * 0.35).max(0.15);
        (
            (eff * eff * 0.25).max(0.04),
            (eff * 0.08).clamp(0.04, 0.22),
            (eff * 0.16).clamp(0.08, 0.45),
        )
    } else if spec.is_fountain_seigaiha() || spec.is_plume_seigaiha() {
        let eff = (spec.size * 0.28).max(0.15);
        (
            (eff * eff * 0.25).max(0.04),
            (eff * 0.08).clamp(0.04, 0.22),
            (eff * 0.16).clamp(0.08, 0.45),
        )
    } else if spec.shape == CellShape::Shippo
        && matches!(
            spec.shippo_style,
            ShippoStyle::Double
                | ShippoStyle::Interlocking
                | ShippoStyle::Jali
                | ShippoStyle::Swirl
        )
    {
        let eff = (spec.size * 0.35).max(0.2);
        (
            (eff * eff * 0.25).max(0.08),
            (eff * 0.08).clamp(0.04, 0.22),
            (eff * 0.16).clamp(0.08, 0.45),
        )
    } else if spec.is_pinwheel_square() {
        let eff = (spec.size * spec.square_ratio.clamp(0.15, 0.85)).max(0.15);
        (
            (eff * eff * 0.25).max(0.05),
            (eff * 0.08).clamp(0.04, 0.22),
            (eff * 0.16).clamp(0.08, 0.45),
        )
    } else if spec.is_lattice_square() {
        let eff = (spec.size * (0.06 + 0.32 * spec.square_ratio.clamp(0.15, 0.85))).max(0.15);
        (
            (eff * eff * 0.25).max(0.05),
            (eff * 0.08).clamp(0.04, 0.22),
            (eff * 0.16).clamp(0.08, 0.45),
        )
    } else if spec.is_tumbled_square() {
        let eff = (spec.size * 0.35 - spec.web * 0.8).max(0.15);
        (
            (eff * eff * 0.25).max(0.05),
            (eff * 0.08).clamp(0.04, 0.22),
            (eff * 0.16).clamp(0.08, 0.45),
        )
    } else if spec.is_deco_square() {
        let eff = (spec.size * 0.5 - spec.web * std::f64::consts::FRAC_1_SQRT_2).max(0.15);
        (
            (eff * eff * 0.25).max(0.05),
            (eff * 0.08).clamp(0.04, 0.22),
            (eff * 0.16).clamp(0.08, 0.45),
        )
    } else if spec.is_fretwork_square() {
        let alpha = 0.25 + 0.50 * spec.square_ratio.clamp(0.15, 0.85);
        let eff = (spec.size * (2. * alpha).min(1. - alpha)).max(0.15);
        (
            (eff * eff * 0.25).max(0.05),
            (eff * 0.08).clamp(0.04, 0.22),
            (eff * 0.16).clamp(0.08, 0.45),
        )
    } else if spec.is_tic_tac_toe_square() {
        let eff = tic_tac_toe::min_feature_width(spec.size);
        (
            (eff * eff * 0.25).max(0.05),
            (eff * 0.08).clamp(0.04, 0.22),
            (eff * 0.16).clamp(0.08, 0.45),
        )
    } else if spec.is_sudoku_square() {
        let eff = sudoku::min_feature_width(spec.size);
        (
            (eff * eff * 0.25).max(0.05),
            (eff * 0.08).clamp(0.04, 0.22),
            (eff * 0.16).clamp(0.08, 0.45),
        )
    } else if spec.is_mosaic_square() {
        let r = spec.square_ratio.clamp(0.15, 0.85);
        let eff = (spec.size * (0.30 + 0.40 * r).min(0.35)).max(0.15);
        (
            (eff * eff * 0.25).max(0.05),
            (eff * 0.08).clamp(0.04, 0.22),
            (eff * 0.16).clamp(0.08, 0.45),
        )
    } else if spec.is_kite_square() {
        let r = spec.square_ratio.clamp(0.15, 0.85);
        let eff = (spec.size * (0.35 + 0.65 * r)).max(0.15);
        (
            (eff * eff * 0.25).max(0.05),
            (eff * 0.08).clamp(0.04, 0.22),
            (eff * 0.16).clamp(0.08, 0.45),
        )
    } else if spec.is_bowtie_square() {
        let r = spec.square_ratio.clamp(0.15, 0.85);
        let k = 0.20 + 0.50 * r;
        let eff = (spec.size * (1. - k)).max(0.15);
        (
            (eff * eff * 0.25).max(0.05),
            (eff * 0.08).clamp(0.04, 0.22),
            (eff * 0.16).clamp(0.08, 0.45),
        )
    } else if spec.is_striped_square() || spec.is_striped_ice_ray() {
        let n = spec.cube_stripes.clamp(2, 8) as f64;
        let eff = ((spec.size - (n - 1.) * spec.web) / n).max(0.2);
        (
            (eff * eff * 0.30).max(0.10),
            (eff * 0.10).clamp(0.05, 0.22),
            (eff * 0.22).clamp(0.10, 0.45),
        )
    } else if spec.is_hollow_cube() || spec.is_beveled_cube() {
        let r = spec.cube_ratio.clamp(0.15, 0.85);
        let eff = (spec.size * r.min(1. - r)).max(0.15);
        (
            (eff * eff * 0.25).max(0.05),
            (eff * 0.08).clamp(0.04, 0.22),
            (eff * 0.16).clamp(0.08, 0.45),
        )
    } else if spec.shape == CellShape::IsometricCube && spec.cube_stripes > 1 {
        let eff = spec.size / spec.cube_stripes.clamp(1, 8) as f64;
        (
            (eff * eff * 0.30).max(0.15),
            (eff * 0.10).clamp(0.05, 0.22),
            (eff * 0.22).clamp(0.12, 0.45),
        )
    } else if spec.shape == CellShape::YChevron {
        let eff = spec.size * 0.5;
        (
            (eff * eff * 0.22).max(0.12),
            (eff * 0.08).clamp(0.05, 0.22),
            (eff * 0.16).clamp(0.10, 0.45),
        )
    } else {
        (
            (PI * (spec.size * 0.5) * (spec.size * 0.5) * 0.05).max(0.1),
            (spec.size * 0.08).clamp(0.05, 0.22),
            (spec.size * 0.06).clamp(0.12, 0.45),
        )
    };
    let mut crossing = Vec::new();
    let mut scratch = Vec::new();
    let mut exits = Vec::new();
    let mut entries = Vec::new();
    let mut segs = Vec::new();
    let mut out = Vec::with_capacity(candidates.len());
    'cell: for mut cell in candidates {
        let r = cell.outer_radius;
        let mut inside = true;
        crossing.clear();
        if convex {
            for hp in &planes {
                let dc = dot2(cell.center, hp.normal) - hp.rhs;
                if dc <= -r - 1e-4 {
                    continue;
                }
                if dc > r + 1e-4 {
                    continue 'cell;
                }
                crossing.push(hp);
                if inside
                    && cell
                        .check_points()
                        .iter()
                        .any(|&p| dot2(p, hp.normal) > hp.rhs + 1e-4)
                {
                    inside = false;
                }
            }
        } else {
            let b = outer_bbox.unwrap();
            let pts = cell.check_points();
            inside = point_in_poly2(&poly, cell.center)
                && !poly_edge_within_dist2(&poly, cell.center, hole_margin)
                && pts.iter().all(|&p| {
                    p[0] >= b.u_min
                        && p[0] <= b.u_max
                        && p[1] >= b.v_min
                        && p[1] <= b.v_max
                        && point_in_poly2(&poly, p)
                        && !poly_edge_within_dist2(&poly, p, hole_margin)
                });
            if inside && !skip_x && !pts.is_empty() {
                let cb = if cell.kind == CellKind::Circle {
                    let cr = cell.diameter * 0.5;
                    Domain2D {
                        u_min: cell.center[0] - cr,
                        u_max: cell.center[0] + cr,
                        v_min: cell.center[1] - cr,
                        v_max: cell.center[1] + cr,
                    }
                } else {
                    bounds(pts)
                };
                let intrudes_outer = poly.iter().any(|&v| {
                    v[0] >= cb.u_min - hole_margin.max(0.) - 1e-4
                        && v[0] <= cb.u_max + hole_margin.max(0.) + 1e-4
                        && v[1] >= cb.v_min - hole_margin.max(0.) - 1e-4
                        && v[1] <= cb.v_max + hole_margin.max(0.) + 1e-4
                }) && if cell.kind == CellKind::Circle {
                    poly_edge_within_dist2(
                        &poly,
                        cell.center,
                        cell.diameter * 0.5 + hole_margin.max(0.) + 1e-4,
                    )
                } else {
                    poly.iter().any(|&v| point_in_poly2(pts, v))
                        || edges2(pts).any(|(a0, a1)| {
                            edges2(&poly).any(|(b0, b1)| segs_intersect_or_touch(a0, a1, b0, b1))
                        })
                };
                let intrudes_forbidden = spec.clip != CellClip::Whole
                    && cell.kind != CellKind::Clover
                    && concave_forbidden.iter().any(|(fp, fb)| {
                        bbox_overlap(cb, *fb, 1e-4)
                            && if cell.kind == CellKind::Circle {
                                point_in_poly2(fp, cell.center)
                                    || poly_edge_within_dist2(
                                        fp,
                                        cell.center,
                                        cell.diameter * 0.5 + 1e-4,
                                    )
                            } else {
                                polys_intersect(pts, fp)
                            }
                    });
                if intrudes_outer || intrudes_forbidden {
                    inside = false;
                }
            }
        }
        let holes_clear = clear(cell.center, cell.check_points());
        if inside && holes_clear {
            out.push(cell);
            continue;
        }
        if spec.clip == CellClip::Whole || cell.kind == CellKind::Clover {
            continue;
        }
        if !holes_clear {
            let reach = r - margin;
            for h in &holes {
                if h.covers(cell.center)
                    && point_in_poly2(&h.poly, cell.center)
                    && (reach <= 0. || h.closest_edge(cell.center).2 >= reach * reach)
                {
                    continue 'cell;
                }
            }
        }

        if !inside && !convex {
            let b = outer_bbox.unwrap();
            if cell.center[0] < b.u_min - r
                || cell.center[0] > b.u_max + r
                || cell.center[1] < b.v_min - r
                || cell.center[1] > b.v_max + r
                || (!point_in_poly2(&poly, cell.center)
                    && !poly_edge_within_dist2(&poly, cell.center, r))
            {
                continue;
            }
            let near = r + max_inset + 0.5;
            for hp in &planes {
                if dist_sq2(cell.center, closest_on_segment2(hp.a, hp.b, cell.center))
                    <= near * near
                {
                    crossing.push(hp);
                }
            }
            if !skip_x {
                let near_reflex = reflex_verts
                    .iter()
                    .any(|&v| dist_sq2(v, cell.center) <= near * near);
                let arc_safe = !near_reflex
                    && exact_arc_loop(&cell).is_some()
                    && (crossing.len() == 1
                        || (crossing.len() == 2
                            && (dist_sq2(crossing[0].b, crossing[1].a) <= 1e-6
                                || dist_sq2(crossing[1].b, crossing[0].a) <= 1e-6)));
                if !arc_safe {
                    let base = if let Some(arcs) = exact_arc_loop(&cell) {
                        sample_arc_outline(&arcs)
                    } else {
                        convex_polygon(&mut cell)
                    };
                    let mut pieces = clip_poly_concave(&base, &poly, &concave_forbidden);
                    if pieces.is_empty() {
                        continue 'cell;
                    }
                    if !holes_clear {
                        for h in &holes {
                            let mut next = Vec::new();
                            for p in pieces {
                                if p.is_empty() || !h.overlaps(bounds(&p)) {
                                    next.push(p);
                                    continue;
                                }
                                let pt = interior_point(&p);
                                let (q, mut normal, d2) = h.closest_edge(pt);
                                if !point_in_poly2(&h.poly, pt) && d2 > 1e-12 {
                                    let d = d2.sqrt();
                                    normal = sub2(pt, q).map(|v| v / d);
                                }
                                next.extend(split_poly_half_plane(
                                    &p,
                                    normal.map(|x| -x),
                                    -(dot2(q, normal) + margin),
                                ));
                            }
                            pieces = next;
                            if pieces.is_empty() {
                                continue 'cell;
                            }
                        }
                    }
                    let (c_area_min, c_edge_min, c_r_min) = if spec.is_gradient()
                        || spec.is_packed()
                        || (spec.edge_fade > 1e-4 && spec.supports_edge_fade())
                    {
                        let sz = cell.diameter;
                        (
                            (PI * (sz * 0.5) * (sz * 0.5) * 0.05).max(0.02),
                            (sz * 0.08).clamp(0.02, 0.22),
                            (sz * 0.06).clamp(0.05, 0.45),
                        )
                    } else {
                        (area_min, edge_min, r_min)
                    };
                    let tol = (margin - 0.15).max(0.);
                    let valid = |p| {
                        (point_in_poly2(&poly, p)
                            || (tol == 0. && poly_edge_within_dist2(&poly, p, 1e-3)))
                            && !poly_edge_within_dist2(&poly, p, tol)
                    };
                    for mut piece in pieces {
                        if !clean_polygon(&mut piece, c_area_min, c_edge_min, c_r_min) {
                            continue;
                        }
                        let center = interior_point(&piece);
                        if !valid(center) || !piece.iter().copied().all(valid) {
                            continue;
                        }
                        if !clear(center, &piece) {
                            continue;
                        }
                        let mut part = cell.clone();
                        part.kind = CellKind::FreePoly;
                        part.center = center;
                        part.sides = 0;
                        part.angle_deg = 0.;
                        part.slot_half_len = 0.;
                        part.outer_radius = radius_sq(&piece, center).sqrt();
                        part.check_points.clear();
                        part.arc_outline = if spec.shape == CellShape::LeafVein {
                            super::leaf_vein::refit_clipped(&piece, spec.size, spec.web)
                        } else {
                            vec![]
                        };
                        part.vertices = piece;
                        out.push(part);
                    }
                    continue 'cell;
                }
            }
        }
        if spec.shape == CellShape::YChevron
            || spec.is_orthogonal_ice_ray()
            || spec.is_tic_tac_toe_square()
            || spec.is_sudoku_square()
            || spec.is_mosaic_square()
            || spec.is_bowtie_square()
            || spec.is_star_kagome()
            || spec.is_interlaced_diamond()
            || spec.is_chevron_diamond()
            || spec.is_bracketed_diamond()
            || spec.is_hollow_cube()
            || spec.is_stepped_cube()
            || spec.is_manhattan_voronoi()
        {
            let mut pieces = vec![convex_polygon(&mut cell)];
            if !inside {
                for hp in &crossing {
                    let mut next = Vec::new();
                    for p in &pieces {
                        next.extend(split_poly_half_plane(p, hp.normal, hp.rhs));
                    }
                    pieces = next;
                    if pieces.is_empty() {
                        continue 'cell;
                    }
                }
            }
            if !holes_clear {
                for h in &holes {
                    let mut next = Vec::new();
                    for p in pieces {
                        if p.is_empty() || !h.overlaps(bounds(&p)) {
                            next.push(p);
                            continue;
                        }
                        let pt = interior_point(&p);
                        let (q, mut normal, d2) = h.closest_edge(pt);
                        if !point_in_poly2(&h.poly, pt) && d2 > 1e-12 {
                            let d = d2.sqrt();
                            normal = sub2(pt, q).map(|v| v / d);
                        }
                        next.extend(split_poly_half_plane(
                            &p,
                            normal.map(|x| -x),
                            -(dot2(q, normal) + margin),
                        ));
                    }
                    pieces = next;
                    if pieces.is_empty() {
                        continue 'cell;
                    }
                }
            }
            for mut piece in pieces {
                if !clean_polygon(&mut piece, area_min, edge_min, r_min) {
                    continue;
                }
                let mut center = interior_point(&piece);
                if skip_x && let Some(w) = spec.wrap_width.filter(|&w| w > 1e-3) {
                    let shift = if center[0] < -w * 0.5 - 1e-6 {
                        w
                    } else if center[0] >= w * 0.5 - 1e-6 {
                        -w
                    } else {
                        0.
                    };
                    if shift != 0. {
                        center[0] += shift;
                        for p in &mut piece {
                            p[0] += shift;
                        }
                    }
                }
                if !convex {
                    let tol = (margin - 0.15).max(0.);
                    let valid =
                        |p| point_in_poly2(&poly, p) && !poly_edge_within_dist2(&poly, p, tol);
                    if !valid(center) || !piece.iter().copied().all(valid) {
                        continue;
                    }
                }
                if !clear(center, &piece) {
                    continue;
                }
                let mut part = cell.clone();
                part.kind = CellKind::FreePoly;
                part.center = center;
                part.sides = 0;
                part.angle_deg = 0.;
                part.slot_half_len = 0.;
                part.outer_radius = radius_sq(&piece, center).sqrt();
                part.check_points.clear();
                part.arc_outline.clear();
                part.vertices = piece;
                out.push(part);
            }
            continue 'cell;
        }
        let mut exact_arcs = exact_arc_loop(&cell);
        let mut clipped = if exact_arcs.is_some() {
            Vec::new()
        } else {
            convex_polygon(&mut cell)
        };
        let mut clip_guard = |poly: &mut Vec<Vec2>,
                              arcs: &mut Option<Vec<(Vec2, f64)>>,
                              scratch: &mut Vec<Vec2>,
                              normal: Vec2,
                              rhs: f64| {
            if let Some(loop_arcs) = arcs.as_mut() {
                let Some(next) = clip_arc_loop(loop_arcs, normal, rhs) else {
                    return false;
                };
                *loop_arcs = next;
                return !loop_arcs.is_empty();
            }
            if matches!(spec.shape, CellShape::Seigaiha | CellShape::LeafVein) {
                // Collect alternating exit/entry coordinates along the cut line.
                // Four crossings stay one simple loop when the two cut segments
                // are disjoint (e.g. a bottom-clipped rainbow arch), and split
                // into disconnected lobes with a bridge only when they overlap.
                let tangent = [-normal[1], normal[0]];
                exits.clear();
                entries.clear();
                let mut first_is_exit = None;
                for (a, b) in edges2(poly) {
                    let da = dot2(a, normal) - rhs;
                    let db = dot2(b, normal) - rhs;
                    let a_in = da <= 1e-9;
                    let b_in = db <= 1e-9;
                    if a_in != b_in {
                        let t = da / (da - db);
                        let hit = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                        let u = dot2(hit, tangent);
                        first_is_exit.get_or_insert(a_in);
                        if a_in {
                            exits.push(u);
                        } else {
                            entries.push(u);
                        }
                    }
                }
                if exits.len() > 1 && exits.len() == entries.len() {
                    let shift = usize::from(first_is_exit == Some(false));
                    segs.clear();
                    for i in 0..exits.len() {
                        let a = exits[i];
                        let b = entries[(i + shift) % entries.len()];
                        segs.push((a.min(b), a.max(b)));
                    }
                    for (i, &(a0, a1)) in segs.iter().enumerate() {
                        for &(b0, b1) in &segs[i + 1..] {
                            if a1 > b0 + 1e-6 && b1 > a0 + 1e-6 {
                                return false;
                            }
                        }
                    }
                }
            }
            clip_in_place(poly, scratch, normal, rhs);
            !poly.is_empty()
        };
        if !inside {
            for hp in &crossing {
                if !clip_guard(
                    &mut clipped,
                    &mut exact_arcs,
                    &mut scratch,
                    hp.normal,
                    hp.rhs,
                ) {
                    continue 'cell;
                }
            }
        }
        if !holes_clear {
            for h in &holes {
                let cur_pts = if let Some(arcs) = &exact_arcs {
                    sample_arc_outline(arcs)
                } else {
                    clipped.clone()
                };
                if cur_pts.is_empty() || !h.overlaps(bounds(&cur_pts)) {
                    continue;
                }
                let p = centroid(&cur_pts);
                let (q, mut normal, d2) = h.closest_edge(p);
                if !point_in_poly2(&h.poly, p) && d2 > 1e-12 {
                    let d = d2.sqrt();
                    normal = sub2(p, q).map(|v| v / d);
                }
                if !clip_guard(
                    &mut clipped,
                    &mut exact_arcs,
                    &mut scratch,
                    normal.map(|x| -x),
                    -(dot2(q, normal) + margin),
                ) {
                    continue 'cell;
                }
            }
        }
        if let Some(arcs) = &exact_arcs {
            clipped = sample_arc_outline(arcs);
        }
        let (c_area_min, c_edge_min, c_r_min) = if spec.is_gradient()
            || spec.is_packed()
            || (spec.edge_fade > 1e-4 && spec.supports_edge_fade())
        {
            let sz = cell.diameter;
            (
                (PI * (sz * 0.5) * (sz * 0.5) * 0.05).max(0.02),
                (sz * 0.08).clamp(0.02, 0.22),
                (sz * 0.06).clamp(0.05, 0.45),
            )
        } else {
            (area_min, edge_min, r_min)
        };
        if !clean_polygon(&mut clipped, c_area_min, c_edge_min, c_r_min) {
            continue;
        }
        let mut center = centroid(&clipped);
        if skip_x && let Some(w) = spec.wrap_width.filter(|&w| w > 1e-3) {
            let shift = if center[0] < -w * 0.5 - 1e-6 {
                w
            } else if center[0] >= w * 0.5 - 1e-6 {
                -w
            } else {
                0.
            };
            if shift != 0. {
                center[0] += shift;
                for p in &mut clipped {
                    p[0] += shift;
                }
                if let Some(arcs) = exact_arcs.as_mut() {
                    for (p, _) in arcs.iter_mut() {
                        p[0] += shift;
                    }
                }
            }
        }
        if !convex {
            let tol = (margin - 0.15).max(0.);
            let valid = |p| point_in_poly2(&poly, p) && !poly_edge_within_dist2(&poly, p, tol);
            if !valid(center) || !clipped.iter().copied().all(valid) {
                continue;
            }
        }
        if !clear(center, &clipped) {
            continue;
        }

        cell.kind = CellKind::FreePoly;
        cell.center = center;
        cell.sides = 0;
        cell.angle_deg = 0.;
        cell.slot_half_len = 0.;
        cell.outer_radius = radius_sq(&clipped, center).sqrt();
        cell.check_points.clear();
        cell.arc_outline = if let Some(arcs) =
            exact_arcs.filter(|a| a.len() >= 3 && a.iter().any(|&(_, b)| b.abs() > 1e-6))
        {
            arcs
        } else if spec.shape == CellShape::LeafVein {
            super::leaf_vein::refit_clipped(&clipped, spec.size, spec.web)
        } else {
            vec![]
        };
        cell.vertices = clipped;
        out.push(cell);
    }
    if whole_seigaiha {
        seigaiha::retain_whole_fans(&mut out, seigaiha_expected);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clipped_circle_preserves_exact_dxf_bulge_arcs_and_area() {
        let r = 5.0;
        let circle = build_single_cell(
            [0., 0.],
            &GridSpec {
                shape: CellShape::Circle,
                size: 2. * r,
                clip: CellClip::Free,
                ..Default::default()
            },
            false,
        );
        // Clip circle to left half (x <= 0) inside [-10..0, -10..10] with margin 0.
        let clipped = clip_cells_to_boundary(
            vec![circle.clone()],
            &[[-10., -10.], [0., -10.], [0., 10.], [-10., 10.]],
            &[],
            &GridSpec {
                shape: CellShape::Circle,
                size: 2. * r,
                clip: CellClip::Free,
                ..Default::default()
            },
            0.0,
            false,
        );
        assert_eq!(clipped.len(), 1);
        let semi = &clipped[0];
        assert!(semi.arc_outline.len() >= 3);
        assert!(semi.arc_outline.iter().any(|&(_, b)| b.abs() > 1e-4));
        let expected_semi = 0.5 * PI * r * r;
        assert!(
            (cell_area(semi) - expected_semi).abs() < 1e-4,
            "semi area {} vs {}",
            cell_area(semi),
            expected_semi
        );

        // Clip circle to bottom-left quarter (x <= 0, y <= 0).
        let quarter = clip_cells_to_boundary(
            vec![circle],
            &[[-10., -10.], [0., -10.], [0., 0.], [-10., 0.]],
            &[],
            &GridSpec {
                shape: CellShape::Circle,
                size: 2. * r,
                clip: CellClip::Free,
                ..Default::default()
            },
            0.0,
            false,
        );
        assert_eq!(quarter.len(), 1);
        let q = &quarter[0];
        assert!(q.arc_outline.iter().any(|&(_, b)| b.abs() > 1e-4));
        let expected_quarter = 0.25 * PI * r * r;
        assert!(
            (cell_area(q) - expected_quarter).abs() < 1e-4,
            "quarter area {} vs {}",
            cell_area(q),
            expected_quarter
        );
    }

    #[test]
    fn clipped_slot_and_concentric_ring_preserve_exact_arcs() {
        let slot_spec = GridSpec {
            shape: CellShape::Slot,
            size: 4.0,
            slot_ratio: 3.0,
            clip: CellClip::Free,
            ..Default::default()
        };
        let slot = build_single_cell([0., 0.], &slot_spec, false);
        // Cut off the right end cap at x = 2.0 (right semicircle is centered at x = 4.0).
        let clipped = clip_cells_to_boundary(
            vec![slot],
            &[[-10., -10.], [2., -10.], [2., 10.], [-10., 10.]],
            &[],
            &slot_spec,
            0.0,
            false,
        );
        assert_eq!(clipped.len(), 1);
        assert!(
            clipped[0].arc_outline.iter().any(|&(_, b)| b.abs() > 0.5),
            "expected preserved left end-cap semicircle bulge"
        );
        // Exact area: left semicircle (0.5*pi*2^2) + rectangle from x=-4 to x=2 (6 * 4 = 24).
        let expected = 0.5 * PI * 4.0 + 24.0;
        assert!(
            (cell_area(&clipped[0]) - expected).abs() < 1e-4,
            "slot area {} vs {}",
            cell_area(&clipped[0]),
            expected
        );

        // Concentric ring arch clipped against a straight edge preserves outer (+bulge) & inner (-bulge).
        let conc_spec = GridSpec {
            shape: CellShape::Concentric,
            spokes: 4,
            ring_spacing: 6.0,
            hub_diameter: 4.0,
            web: 1.5,
            clip: CellClip::Free,
            ..Default::default()
        };
        let domain = Domain2D {
            u_min: -15.,
            u_max: 15.,
            v_min: -15.,
            v_max: 15.,
        };
        let bands = concentric::generate(domain, &conc_spec, 0.0);
        let clipped_bands = clip_cells_to_boundary(
            bands,
            &[[-15., -15.], [10., -15.], [10., 15.], [-15., 15.]],
            &[],
            &conc_spec,
            0.0,
            false,
        );
        assert!(
            clipped_bands
                .iter()
                .any(|c| c.arc_outline.iter().any(|&(_, b)| b > 0.05)
                    && c.arc_outline.iter().any(|&(_, b)| b < -0.05)),
            "expected clipped concentric band to preserve both outer (+) and inner (-) arcs"
        );
    }

    #[test]
    fn clipped_leaf_vein_keeps_straight_seam_edges_without_arc_overshoot() {
        let spec = GridSpec {
            shape: CellShape::LeafVein,
            size: 9.0,
            web: 1.5,
            clip: CellClip::Free,
            ..Default::default()
        };
        let domain = Domain2D {
            u_min: 0.0,
            u_max: 80.0,
            v_min: 0.0,
            v_max: 60.0,
        };
        let sheet = [[0.0, 0.0], [80.0, 0.0], [80.0, 60.0], [0.0, 60.0]];
        let cells = super::super::generate_leaf_vein_bounded(domain, &sheet, &[], &spec, 1.5);
        let seam_x = 40.0;
        let clipped = clip_cells_to_boundary(
            cells,
            &[[0.0, 0.0], [seam_x, 0.0], [seam_x, 60.0], [0.0, 60.0]],
            &[],
            &spec,
            0.0,
            false,
        );
        let mut saw_seam_edge = false;
        for c in &clipped {
            assert!(
                !c.arc_outline.is_empty(),
                "expected LeafVein cell to keep exact arc_outline"
            );
            let n = c.arc_outline.len();
            for i in 0..n {
                let (a, bulge) = c.arc_outline[i];
                let (b, _) = c.arc_outline[(i + 1) % n];
                assert!(
                    a[0] <= seam_x + 1e-4,
                    "vertex crossed seam x={seam_x}: {a:?}"
                );
                if (a[0] - seam_x).abs() < 1e-3 && (b[0] - seam_x).abs() < 1e-3 {
                    saw_seam_edge = true;
                    assert!(
                        bulge.abs() < 1e-6,
                        "seam-cut edge must stay straight (bulge=0), got {bulge}"
                    );
                }
            }
        }
        assert!(
            saw_seam_edge,
            "expected at least one LeafVein cell straddling x={seam_x}"
        );
    }

    #[test]
    fn split_poly_half_plane_handles_concave_split_single_loop_and_vertex_hit() {
        // Concave U-shape: outer [-3..3, -3..2], cutout [-2..2, -2..2].
        // Total area = 6*5 - 4*4 = 14.
        let u_shape = vec![
            [-3., -3.],
            [3., -3.],
            [3., 2.],
            [2., 2.],
            [2., -2.],
            [-2., -2.],
            [-2., 2.],
            [-3., 2.],
        ];
        // Cut keeping y >= 0 -> splits into two 1x2 legs (area 2 each).
        let split = split_poly_half_plane(&u_shape, [0., -1.], 0.);
        assert_eq!(split.len(), 2, "expected 2 disjoint legs");
        let total_split: f64 = split.iter().map(|p| poly_area2(p)).sum();
        assert!((total_split - 4.0).abs() < 1e-6, "area={total_split}");
        for leg in &split {
            assert!(poly_area2(leg) > 1.9);
            assert!(point_in_poly2(leg, interior_point(leg)));
        }

        // Cut keeping y <= 0 -> stays 1 simple loop (area = 14 - 4 = 10).
        let kept = split_poly_half_plane(&u_shape, [0., 1.], 0.);
        assert_eq!(kept.len(), 1, "expected 1 connected bottom U");
        assert!((poly_area2(&kept[0]) - 10.0).abs() < 1e-6);

        // Cut right on the reflex vertex line y >= -2 -> splits into two 1x4 legs (area 4 each).
        let on_vtx = split_poly_half_plane(&u_shape, [0., -1.], 2.0);
        assert_eq!(on_vtx.len(), 2, "expected 2 legs on vertex cut");
        let area_vtx: f64 = on_vtx.iter().map(|p| poly_area2(p)).sum();
        assert!((area_vtx - 8.0).abs() < 1e-5, "area={area_vtx}");

        // Vertex average of U-shape lies inside the cutout (outside polygon),
        // while interior_point must land strictly inside.
        let avg = centroid(&u_shape);
        assert!(!point_in_poly2(&u_shape, avg));
        assert!(point_in_poly2(&u_shape, interior_point(&u_shape)));
    }

    #[test]
    fn edge_fade_smoothly_shrinks_boundary_cells_on_regular_grid() {
        let outer = vec![[-35., -25.], [35., -25.], [35., 25.], [-35., 25.]];
        let domain = bounds(&outer);
        let spec = GridSpec {
            shape: CellShape::Circle,
            dot_grid: DotGrid::Hexagonal,
            size: 6.0,
            web: 1.5,
            edge_fade: 12.0,
            clip: CellClip::Free,
            ..Default::default()
        };
        let raw = generate_cells(domain, &spec, 1.5);
        let faded = clip_cells_to_boundary(raw, &outer, &[], &spec, 1.5, false);
        assert!(faded.len() >= 25);
        let interior_d = faded
            .iter()
            .filter(|c| c.center[0].abs() < 10. && c.center[1].abs() < 6.)
            .map(|c| c.diameter)
            .fold(0.0_f64, f64::max);
        let border_d = faded
            .iter()
            .filter(|c| c.center[0].abs() > 26. || c.center[1].abs() > 16.)
            .map(|c| c.diameter)
            .fold(f64::INFINITY, f64::min);
        assert!(
            (interior_d - 6.0).abs() < 1e-6,
            "interior must keep full diameter, got {interior_d}"
        );
        assert!(
            border_d < 4.5,
            "border cells must shrink smoothly, got {border_d}"
        );
        for c in &faded {
            assert!(
                c.kind == CellKind::Circle,
                "faded circles should remain unclipped whole circles"
            );
            let r = c.diameter * 0.5;
            assert!(c.center[0].abs() + r <= 35.0 - 1.5 + 1e-5);
            assert!(c.center[1].abs() + r <= 25.0 - 1.5 + 1e-5);
        }
    }

    #[test]
    fn split_wide_for_cylinder_slices_wide_z_bars_and_preserves_exact_arc_landing() {
        let r = 12.0;
        let w = TAU * r;
        let domain = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: 0.,
            v_max: 25.,
        };
        let spec = GridSpec {
            shape: CellShape::YChevron,
            y_chevron_style: YChevronStyle::Star,
            size: 8.0,
            web: 1.5,
            wrap_width: Some(w),
            ..Default::default()
        };
        let rect = [
            [-w * 0.5, 0.],
            [w * 0.5, 0.],
            [w * 0.5, 25.],
            [-w * 0.5, 25.],
        ];
        let clipped = clip_cells_to_boundary(
            generate_cells(domain, &spec, 1.5),
            &rect,
            &[],
            &spec,
            1.5,
            true,
        );
        let (b1, b2) = split_wide_for_cylinder(&clipped, r).expect("wide Z-bars must split");
        assert!(!b1.is_empty() && !b2.is_empty());
        let max_span = 0.65 * r + 0.35;
        for c in b1.iter().chain(&b2) {
            let b = bounds(&c.vertices);
            assert!(
                b.u_max - b.u_min <= max_span,
                "slice span {} > {max_span}",
                b.u_max - b.u_min
            );
            assert!(poly_area2(&c.vertices) > 0.);
        }
        // Verify prewarp_cylinder_u inverse exactness: cx + r * asin((wx - cx) / r) == x.
        let orig = vec![[0., 0.], [7., 0.], [7., 3.], [0., 3.]];
        let mut warped = orig.clone();
        prewarp_cylinder_u(&mut warped, r);
        let cx = poly_centroid_x(&warped);
        for (o, wpt) in orig.iter().zip(&warped) {
            let landed = cx + r * ((wpt[0] - cx) / r).asin();
            assert!(
                (landed - o[0]).abs() < 1e-6,
                "landed={landed} vs orig={}",
                o[0]
            );
        }
        // Narrow cells on a large cylinder should not split.
        assert!(split_wide_for_cylinder(&clipped, 80.0).is_none());

        // Shaded isometric cube top rhombus (~15.85 mm wide) stays unsplit on r = 21..24 mm
        // cylinders instead of slicing through its symmetric top/bottom apexes.
        for r_cyl in [21.0_f64, 24.0_f64] {
            let w_cyl = TAU * r_cyl;
            let dom = Domain2D {
                u_min: -w_cyl * 0.5,
                u_max: w_cyl * 0.5,
                v_min: 0.,
                v_max: 30.,
            };
            let rect_cyl = [
                [-w_cyl * 0.5, 0.],
                [w_cyl * 0.5, 0.],
                [w_cyl * 0.5, 30.],
                [-w_cyl * 0.5, 30.],
            ];
            let s_shaded = GridSpec {
                shape: CellShape::IsometricCube,
                cube_style: CubeStyle::Shaded,
                cube_stripes: 2,
                size: 6.0,
                web: 1.5,
                wrap_width: Some(w_cyl),
                ..Default::default()
            };
            let c_shaded = clip_cells_to_boundary(
                generate_cells(dom, &s_shaded, 1.5),
                &rect_cyl,
                &[],
                &s_shaded,
                1.5,
                true,
            );
            assert!(
                split_wide_for_cylinder(&c_shaded, r_cyl).is_none(),
                "r={r_cyl}: shaded cube should stay in a single emboss pass"
            );
        }

        // When a symmetric rhombus genuinely exceeds 1.15 * r (where k=2 would bisect its
        // top/bottom apexes), split_wide_for_cylinder bumps to k=3 so no cut hits an apex.
        let r_small = 14.0;
        let big_rhombus = CellCandidate {
            kind: CellKind::FreePoly,
            center: [0., 6.],
            outer_radius: 10.,
            vertices: vec![[0., 0.], [9., 6.], [0., 12.], [-9., 6.]],
            ..Default::default()
        };
        let (sb1, sb2) =
            split_wide_for_cylinder(&[big_rhombus], r_small).expect("18 mm rhombus on r=14 splits");
        assert_eq!(sb1.len(), 2, "outer left/right slices in batch1 (k=3)");
        assert_eq!(sb2.len(), 1, "center slice containing apexes in batch2");
    }

    #[test]
    fn concave_rib_preserves_cells_near_end_cap_and_both_sides_of_rib() {
        // Exact 2D outline of Face 21 from `3d printer tool holder back cap.sc`
        // (u = z in [1.5..88.0], v = x in [1.5..32.0], with 1.5 mm rib at v in [15.0..16.5], u in [1.5..82.0]).
        let origin = [44.88717, 33.469629];
        let to_uv = |z: f64, x: f64| [z - origin[0], x - origin[1]];
        let face21 = vec![
            to_uv(1.5, 1.5),
            to_uv(88.0, 1.5),
            to_uv(88.0, 32.0),
            to_uv(1.5, 32.0),
            to_uv(1.5, 16.5),
            to_uv(82.0, 16.5),
            to_uv(82.0, 15.0),
            to_uv(1.5, 15.0),
        ];
        assert!(!is_convex_ccw2(&ccw(&face21)));
        let spec = GridSpec {
            shape: CellShape::Polygon,
            dot_grid: DotGrid::Hexagonal,
            sides: 6,
            size: 6.0,
            web: 1.5,
            clip: CellClip::Snap,
            anchor_uv: Some([0.0, 0.0]),
            ..Default::default()
        };
        let raw = generate_cells(bounds(&face21), &spec, 1.5);
        let kept = clip_cells_to_boundary(raw, &face21, &[], &spec, 1.5, false);

        // Every cell must remain strictly inside face21 and >= margin - 0.15 from all edges.
        let poly = ccw(&face21);
        for c in &kept {
            assert!(point_in_poly2(&poly, c.center));
            assert!(!poly_edge_within_dist2(&poly, c.center, 1.35));
            for &p in c.check_points() {
                assert!(point_in_poly2(&poly, p));
                assert!(
                    !poly_edge_within_dist2(&poly, p, 1.35),
                    "vertex {p:?} too close to boundary"
                );
            }
        }

        // Row 4 leftmost cell (around z=82.39, x=20.48) must NOT be chopped at z=83.5 by the rib end-cap.
        let row4_left = kept
            .iter()
            .find(|c| {
                let z = c.center[0] + origin[0];
                let x = c.center[1] + origin[1];
                z > 79.0 && z < 86.0 && x > 18.0 && x < 23.5
            })
            .expect("expected leftmost cell in row below top rib");
        let b = bounds(&row4_left.vertices);
        let z_span = b.u_max - b.u_min;
        assert!(
            z_span > 5.5,
            "row 4 leftmost cell was truncated by rib end-cap: z=[{:.2}, {:.2}] (span {z_span:.2})",
            b.u_min + origin[0],
            b.u_max + origin[0]
        );

        // Row 3 (above top rib, x in [10.5..13.5]) must survive instead of being wiped out by opposing rib walls.
        let row3_along_rib = kept
            .iter()
            .filter(|c| {
                let z = c.center[0] + origin[0];
                let x = c.center[1] + origin[1];
                z < 82.0 && x > 10.5 && x < 14.0
            })
            .count();
        assert!(
            row3_along_rib >= 10,
            "expected >=10 clipped half-hexagons above top rib, got {row3_along_rib}"
        );

        // Leftmost half-hexagon directly in front of the rib tip (z in [83.5..86.14], x around 14) must survive.
        let rib_tip_cell = kept.iter().find(|c| {
            let z = c.center[0] + origin[0];
            let x = c.center[1] + origin[1];
            z > 83.5 && z < 86.5 && x > 11.0 && x < 17.0
        });
        assert!(
            rib_tip_cell.is_some(),
            "expected half-hexagon in open gap past rib tip"
        );
    }

    #[test]
    fn concave_l_shape_and_whole_mode_respect_reflex_corner_and_preserve_straight_arcs() {
        // L-shape: [0..50, 0..50] minus [20..50, 20..50] -> reflex corner at (20, 20).
        let l_shape = vec![
            [0., 0.],
            [50., 0.],
            [50., 20.],
            [20., 20.],
            [20., 50.],
            [0., 50.],
        ];
        // Circle straddling the straight outer edge y=0 (far from reflex corner) preserves exact arcs.
        let circ_spec = GridSpec {
            shape: CellShape::Circle,
            dot_grid: DotGrid::Square,
            size: 6.0,
            web: 1.5,
            clip: CellClip::Free,
            ..Default::default()
        };
        let edge_circle = build_single_cell([10.0, 2.0], &circ_spec, false);
        let kept_circles =
            clip_cells_to_boundary(vec![edge_circle], &l_shape, &[], &circ_spec, 1.5, false);
        assert_eq!(kept_circles.len(), 1);
        assert!(
            !kept_circles[0].arc_outline.is_empty(),
            "expected clipped circle along straight outer edge to preserve exact DXF arcs"
        );

        // Whole mode must reject a large hexagon straddling a thin rib even if all 6 vertices miss the rib.
        let thin_rib = vec![
            [0., 0.],
            [40., 0.],
            [40., 40.],
            [0., 40.],
            [0., 20.5],
            [30., 20.5],
            [30., 19.5],
            [0., 19.5],
        ];
        let whole_spec = GridSpec {
            shape: CellShape::Polygon,
            sides: 6,
            size: 12.0,
            web: 1.5,
            clip: CellClip::Whole,
            ..Default::default()
        };
        let straddler = build_single_cell([15., 20.], &whole_spec, false);
        let kept_whole =
            clip_cells_to_boundary(vec![straddler], &thin_rib, &[], &whole_spec, 1.5, false);
        assert!(
            kept_whole.is_empty(),
            "whole mode must not keep a cell straddling a thin rib"
        );
    }

    #[test]
    fn weave_diamond_does_not_oversnap_internal_rib_wall() {
        // Exact 2D outline of Face 5 from `3d printer tool holder back cap.sc`
        // (u = z in [1.5..88.0], v = x in [33.5..67.0], rib at v in [52.0..53.5], u in [1.5..82.0]).
        let face5 = vec![
            [1.5, 33.5],
            [88.0, 33.5],
            [88.0, 67.0],
            [1.5, 67.0],
            [1.5, 53.5],
            [82.0, 53.5],
            [82.0, 52.0],
            [1.5, 52.0],
        ];
        let spec = GridSpec {
            shape: CellShape::Diamond,
            diamond_style: DiamondStyle::Weave,
            diamond_ratio: 0.5,
            size: 6.0,
            web: 1.5,
            clip: CellClip::Snap,
            center_origin: true,
            ..Default::default()
        };
        let raw = generate_cells(bounds(&face5), &spec, 1.5);
        let kept = clip_cells_to_boundary(raw, &face5, &[], &spec, 1.5, false);
        // Below the rib (x > 53.5, z < 80), cells must reach right up to x = 55.0 (margin = 1.5),
        // rather than leaving a ~5.8 mm solid block from snapping the reflex-adjacent rib edge.
        let min_x_below_rib = kept
            .iter()
            .filter(|c| c.center[0] < 80.0 && c.center[1] > 53.5)
            .flat_map(|c| c.check_points().iter().map(|p| p[1]))
            .fold(f64::INFINITY, f64::min);
        assert!(
            min_x_below_rib <= 55.2,
            "expected cells below rib to reach margin x=55.0, got min_x={min_x_below_rib:.2}"
        );
    }

    #[test]
    fn pinwheel_and_all_diamond_styles_do_not_oversnap_coplanar_outer_edges() {
        let origin = [44.88717, 33.469629];
        let to_uv = |z: f64, x: f64| [z - origin[0], x - origin[1]];
        let face5 = vec![
            to_uv(1.5, 33.5),
            to_uv(88.0, 33.5),
            to_uv(88.0, 67.0),
            to_uv(1.5, 67.0),
            to_uv(1.5, 53.5),
            to_uv(82.0, 53.5),
            to_uv(82.0, 52.0),
            to_uv(1.5, 52.0),
        ];
        for style in [
            DiamondStyle::Classic,
            DiamondStyle::Interlaced,
            DiamondStyle::Plaid,
            DiamondStyle::Pinwheel,
            DiamondStyle::Chevron,
            DiamondStyle::Bracketed,
            DiamondStyle::Weave,
            DiamondStyle::Twill,
        ] {
            let spec = GridSpec {
                shape: CellShape::Diamond,
                diamond_style: style,
                size: 6.0,
                web: 1.5,
                clip: CellClip::Snap,
                anchor_uv: Some([0.0, 0.0]),
                ..Default::default()
            };
            let raw = generate_cells(bounds(&face5), &spec, 1.5);
            let kept = clip_cells_to_boundary(raw, &face5, &[], &spec, 1.5, false);
            let min_z = kept
                .iter()
                .flat_map(|c| c.check_points().iter().map(|p| p[0] + origin[0]))
                .fold(f64::INFINITY, f64::min);
            let max_z = kept
                .iter()
                .flat_map(|c| c.check_points().iter().map(|p| p[0] + origin[0]))
                .fold(f64::NEG_INFINITY, f64::max);
            assert!(
                min_z <= 5.5,
                "{style:?}: right edge oversnapped, min_z={min_z:.2}"
            );
            assert!(
                max_z >= 84.0,
                "{style:?}: left edge oversnapped, max_z={max_z:.2}"
            );
        }
    }

    #[test]
    fn triangle_classic_keeps_compact_margins_on_coplanar_faces() {
        let origin = [44.88717, 33.469629];
        let to_uv = |z: f64, x: f64| [z - origin[0], x - origin[1]];
        let face21 = vec![
            to_uv(1.5, 1.5),
            to_uv(88.0, 1.5),
            to_uv(88.0, 32.0),
            to_uv(1.5, 32.0),
            to_uv(1.5, 16.5),
            to_uv(82.0, 16.5),
            to_uv(82.0, 15.0),
            to_uv(1.5, 15.0),
        ];
        let spec = GridSpec {
            shape: CellShape::Triangle,
            triangle_style: TriangleStyle::Classic,
            size: 6.0,
            web: 1.5,
            clip: CellClip::Snap,
            anchor_uv: Some([0.0, 0.0]),
            ..Default::default()
        };
        let raw = generate_cells(bounds(&face21), &spec, 1.5);
        let kept = clip_cells_to_boundary(raw, &face21, &[], &spec, 1.5, false);
        let min_x = kept
            .iter()
            .flat_map(|c| c.check_points().iter().map(|p| p[1] + origin[1]))
            .fold(f64::INFINITY, f64::min);
        let min_z = kept
            .iter()
            .flat_map(|c| c.check_points().iter().map(|p| p[0] + origin[0]))
            .fold(f64::INFINITY, f64::min);
        let max_z = kept
            .iter()
            .flat_map(|c| c.check_points().iter().map(|p| p[0] + origin[0]))
            .fold(f64::NEG_INFINITY, f64::max);
        assert!(
            min_x <= 3.5,
            "top edge of Triangle Classic oversnapped: min_x={min_x:.2}"
        );
        assert!(
            min_z <= 3.5,
            "right edge of Triangle Classic oversnapped: min_z={min_z:.2}"
        );
        assert!(
            max_z >= 85.5,
            "left edge of Triangle Classic oversnapped: max_z={max_z:.2}"
        );
    }

    #[test]
    fn clover_classic_hexagonal_keeps_whole_rows_without_snap_cropping() {
        let origin = [44.88717, 33.469629];
        let to_uv = |z: f64, x: f64| [z - origin[0], x - origin[1]];
        let face5 = vec![
            to_uv(1.5, 33.5),
            to_uv(88.0, 33.5),
            to_uv(88.0, 67.0),
            to_uv(1.5, 67.0),
            to_uv(1.5, 53.5),
            to_uv(82.0, 53.5),
            to_uv(82.0, 52.0),
            to_uv(1.5, 52.0),
        ];
        let spec = GridSpec {
            shape: CellShape::Clover,
            clover_style: CloverStyle::Classic,
            dot_grid: DotGrid::Hexagonal,
            size: 6.0,
            web: 1.5,
            clip: CellClip::Snap,
            anchor_uv: Some([0.0, 0.0]),
            ..Default::default()
        };
        let raw = generate_cells(bounds(&face5), &spec, 1.5);
        let kept = clip_cells_to_boundary(raw, &face5, &[], &spec, 1.5, false);
        // Channel 3 (x in [33.5..52.0]) must keep BOTH staggered rows (x ≈ 38.15 and x ≈ 42.83).
        let row_r1 = kept
            .iter()
            .filter(|c| (c.center[1] + origin[1] - 38.15).abs() < 0.5)
            .count();
        let row_r2 = kept
            .iter()
            .filter(|c| (c.center[1] + origin[1] - 42.83).abs() < 0.5)
            .count();
        assert!(
            row_r1 >= 8,
            "expected >=8 staggered clovers in r=+1 row, got {row_r1}"
        );
        assert!(
            row_r2 >= 8,
            "expected >=8 clovers in r=+2 row, got {row_r2}"
        );
    }
}
