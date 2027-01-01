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
fn prewarp_cylinder_u(poly: &mut [Vec2], radius: f64) {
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

/// Split cylinder cells whose circumferential span exceeds `max_span` into
/// vertical slices distributed across two disjoint emboss batches so SolidCraft's
/// per-profile tangent-plane projection never stretches wide profiles across
/// adjacent ribs or clips depth prematurely. Returns `None` when every cell is
/// already narrow enough for a single emboss pass.
pub(crate) fn split_wide_for_cylinder(
    cells: &[CellCandidate],
    radius: f64,
) -> Option<(Vec<CellCandidate>, Vec<CellCandidate>)> {
    let max_span = (0.65 * radius).max(1.0);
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
    if !cells.iter().any(|c| cell_u_span(c) > max_span) {
        return None;
    }

    let mut batch1 = Vec::with_capacity(cells.len());
    let mut batch2 = Vec::new();
    for cell in cells {
        let span = cell_u_span(cell);
        if span <= max_span {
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
        if actual_span <= max_span {
            batch1.push(cell.clone());
            continue;
        }
        let k = (actual_span / max_span).ceil().max(2.) as usize;
        let step = actual_span / k as f64;
        let overlap = (0.15_f64).min(step * 0.15);
        for j in 0..k {
            let mut pieces = vec![base_poly.clone()];
            if j > 0 {
                let lo = b.u_min + j as f64 * step - overlap;
                pieces = pieces
                    .into_iter()
                    .flat_map(|p| split_poly_half_plane(&p, [-1., 0.], -lo))
                    .collect();
            }
            if j + 1 < k {
                let hi = b.u_min + (j + 1) as f64 * step + overlap;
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
    if spec.centered_motif() {
        let d = bounds(poly);
        reference = [(d.u_min + d.u_max) * 0.5, (d.v_min + d.v_max) * 0.5];
    } else if spec.is_striped_square() {
        px = py;
        let d = bounds(poly);
        reference = spec.anchor_uv.unwrap_or([
            if skip_x {
                0.
            } else {
                (d.u_min + d.u_max) * 0.5
            },
            (d.v_min + d.v_max) * 0.5,
        ]);
    }
    let snap = spec.clip == CellClip::Snap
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
    let mut planes = Vec::with_capacity(poly.len());
    for (a, b) in edges2(poly) {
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
        if snap && len >= px.min(py) * 0.55 {
            let [x, y] = rot2(normal, -radians(spec.angle_deg));
            let origin = dot2(reference, normal);
            let max_snap = if spec.is_rosette_clover()
                || spec.is_styled_slot()
                || spec.is_twill_diamond()
                || spec.is_shutter_kagome()
                || spec.is_swirl_triangle()
                || spec.is_flame_seigaiha()
                || spec.is_fountain_seigaiha()
                || spec.is_plume_seigaiha()
                || spec.is_styled_y_chevron()
                || (spec.shape == CellShape::Shippo && spec.shippo_style == ShippoStyle::Swirl)
            {
                (spec.size + spec.web) * 0.24
            } else {
                f64::INFINITY
            };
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
            inside = cell.check_points().iter().all(|&p| {
                p[0] >= b.u_min
                    && p[0] <= b.u_max
                    && p[1] >= b.v_min
                    && p[1] <= b.v_max
                    && point_in_poly2(&poly, p)
                    && !poly_edge_within_dist2(&poly, p, hole_margin)
            });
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
            let near = r + margin + 0.5;
            for hp in &planes {
                if dist_sq2(cell.center, closest_on_segment2(hp.a, hp.b, cell.center))
                    <= near * near
                {
                    crossing.push(hp);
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
    }
}
