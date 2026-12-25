//! Trim cells against a face outline and its interior holes.
use super::*;
use std::borrow::Cow;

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
    }
    let snap = spec.clip == CellClip::Snap
        && !spec.is_fibonacci()
        && !spec.is_radial_gradient()
        && !matches!(
            spec.shape,
            CellShape::Voronoi
                | CellShape::IceRay
                | CellShape::LeafVein
                | CellShape::Concentric
                | CellShape::Stripe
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
            let snap_line = |step: f64, pitch: f64| {
                let k = ((rhs - origin + 1e-6) / step).floor();
                let line = origin + k * step;
                if rhs - line <= pitch * 0.24 {
                    line
                } else {
                    rhs
                }
            };
            if y.abs() > 0.985 && py > 1e-3 {
                // Interlocking tips extend beyond row midlines.
                let interlock = (matches!(spec.shape, CellShape::Seigaiha | CellShape::Diamond)
                    || (spec.shape == CellShape::Polygon && spec.dot_grid == DotGrid::Hexagonal))
                    && py * 0.5 < nominal.outer_radius - 1e-4;
                rhs = snap_line(if interlock { py } else { py * 0.5 }, py);
            } else if x.abs() > 0.985 && px > 1e-3 {
                rhs = snap_line(px * 0.5, px);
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

/// Cut against only the relevant supporting planes. On concave boundaries
/// the final containment test also covers points near re-entrant corners.
pub fn clip_cells_to_boundary(
    candidates: Vec<CellCandidate>,
    outer: &[Vec2],
    holes: &[Vec<Vec2>],
    spec: &GridSpec,
    margin: f64,
    skip_x: bool,
) -> Vec<CellCandidate> {
    if candidates.is_empty() || outer.len() < 3 {
        return candidates;
    }
    if spec.shape == CellShape::Stripe {
        return super::stripe::clip(candidates, outer, holes, spec, margin, skip_x);
    }
    let whole_seigaiha = spec.shape == CellShape::Seigaiha && spec.clip == CellClip::Whole;
    let seigaiha_expected = if whole_seigaiha {
        seigaiha::fan_band_count(&candidates)
    } else {
        0
    };
    let poly = ccw(outer);
    let convex = is_convex_ccw2(&poly);
    let outer_bbox = (!convex).then(|| bounds(&poly));
    let planes = half_planes(&poly, &candidates, spec, margin, skip_x);
    let holes: Vec<_> = holes
        .iter()
        .filter(|p| !p.is_empty())
        .map(|p| Hole::new(p, margin.max(0.) + 1e-3))
        .collect();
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
        if spec.clip == CellClip::Whole || cell.kind == CellKind::Quatrefoil {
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
        let mut clipped = convex_polygon(&mut cell);
        let mut clip_guard =
            |poly: &mut Vec<Vec2>, scratch: &mut Vec<Vec2>, normal: Vec2, rhs: f64| {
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
                if !clip_guard(&mut clipped, &mut scratch, hp.normal, hp.rhs) {
                    continue 'cell;
                }
            }
        }
        if !holes_clear {
            for h in &holes {
                if !h.overlaps(bounds(&clipped)) {
                    continue;
                }
                let p = centroid(&clipped);
                let (q, mut normal, d2) = h.closest_edge(p);
                if !point_in_poly2(&h.poly, p) && d2 > 1e-12 {
                    let d = d2.sqrt();
                    normal = sub2(p, q).map(|v| v / d);
                }
                if !clip_guard(
                    &mut clipped,
                    &mut scratch,
                    normal.map(|x| -x),
                    -(dot2(q, normal) + margin),
                ) {
                    continue 'cell;
                }
            }
        }
        let (c_area_min, c_edge_min, c_r_min) = if spec.is_radial_gradient() {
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
        cell.arc_outline = if spec.shape == CellShape::LeafVein {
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
