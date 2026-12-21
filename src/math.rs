//! Geometry primitives shared by surface analysis, lattice generation and sketch emission.
use crate::host::ModelEdge;
use std::f64::consts::PI;
pub use std::f64::consts::TAU;

pub type Vec2 = [f64; 2];
pub type Vec3 = [f64; 3];

pub fn add3(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn sub3(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn scale3(a: Vec3, s: f64) -> Vec3 {
    a.map(|v| v * s)
}
pub fn dot3(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn cross3(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
pub fn len3(v: Vec3) -> f64 {
    dot3(v, v).sqrt()
}
pub fn dist3(a: Vec3, b: Vec3) -> f64 {
    len3(sub3(a, b))
}
pub fn norm3(v: Vec3) -> Option<Vec3> {
    let len = len3(v);
    (len.is_finite() && len >= 1e-12).then(|| v.map(|a| a / len))
}

#[derive(Clone, Copy, Debug)]
pub struct Basis {
    pub x: Vec3,
    pub y: Vec3,
    pub z: Vec3,
}
/// Right-handed basis with local Z along the supplied normal.
pub fn ortho_basis(normal: Vec3) -> Basis {
    let z = norm3(normal).unwrap_or([0., 0., 1.]);
    let up = if z[2].abs() < 0.92 {
        [0., 0., 1.]
    } else {
        [0., 1., 0.]
    };
    let x = norm3(cross3(up, z)).unwrap_or([1., 0., 0.]);
    let y = norm3(cross3(z, x)).unwrap_or([0., 1., 0.]);
    Basis { x, y, z }
}

pub fn rot2(p: Vec2, rad: f64) -> Vec2 {
    let (s, c) = rad.sin_cos();
    [p[0] * c - p[1] * s, p[0] * s + p[1] * c]
}
pub fn add2(a: Vec2, b: Vec2) -> Vec2 {
    [a[0] + b[0], a[1] + b[1]]
}
pub fn sub2(a: Vec2, b: Vec2) -> Vec2 {
    [a[0] - b[0], a[1] - b[1]]
}
pub fn dot2(a: Vec2, b: Vec2) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
fn cross2(a: Vec2, b: Vec2) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}
pub fn len2(v: Vec2) -> f64 {
    dot2(v, v).sqrt()
}
pub fn dist_sq2(a: Vec2, b: Vec2) -> f64 {
    let d = sub2(a, b);
    dot2(d, d)
}
/// Some fits have an empty interval, in which case we must still return the lower bound.
pub fn clamp(v: f64, lo: f64, hi: f64) -> f64 {
    lo.max(hi.min(v))
}
pub fn wrap_angle(rad: f64) -> f64 {
    let a = rad % TAU;
    if a <= -PI {
        a + TAU
    } else if a > PI {
        a - TAU
    } else {
        a
    }
}

pub fn edges2(poly: &[Vec2]) -> impl Iterator<Item = (Vec2, Vec2)> + '_ {
    poly.iter()
        .copied()
        .zip(poly.iter().skip(1).chain(poly.first()).copied())
}
/// Signed area, positive for counterclockwise polygons.
pub fn poly_area2(pts: &[Vec2]) -> f64 {
    edges2(pts).map(|(a, b)| cross2(a, b)).sum::<f64>() * 0.5
}

/// Clip to dot(p, normal) <= rhs. Reuse a second buffer in successive passes
/// (Voronoi and boundary cuts), leaving the original order intact if wholly inside.
pub fn clip_in_place(
    poly: &mut Vec<Vec2>,
    scratch: &mut Vec<Vec2>,
    normal: Vec2,
    rhs: f64,
) -> bool {
    if poly.len() < 3 {
        poly.clear();
        return true;
    }
    if poly.iter().all(|&p| dot2(p, normal) - rhs <= 1e-9) {
        return false;
    }
    scratch.clear();
    let mut push = |p| {
        if scratch.last().is_none_or(|&q| dist_sq2(p, q) > 1e-12) {
            scratch.push(p);
        }
    };
    let mut dc = dot2(poly[0], normal) - rhs;
    for (a, b) in edges2(poly) {
        let dn = dot2(b, normal) - rhs;
        if (dc <= 1e-9) != (dn <= 1e-9) {
            let t = dc / (dc - dn);
            push(add2(a, sub2(b, a).map(|v| v * t)));
        }
        if dn <= 1e-9 {
            push(b);
        }
        dc = dn;
    }
    if scratch.len() > 1 && dist_sq2(scratch[0], scratch[scratch.len() - 1]) <= 1e-12 {
        scratch.pop();
    }
    if scratch.len() < 3 {
        scratch.clear();
    }
    std::mem::swap(poly, scratch);
    true
}

#[cfg(test)]
fn clip_poly_half_plane(poly: &[Vec2], normal: Vec2, rhs: f64) -> Vec<Vec2> {
    let mut result = poly.to_vec();
    clip_in_place(&mut result, &mut Vec::new(), normal, rhs);
    result
}

/// Andrew monotone chain, returned CCW.
pub fn convex_hull2(points: &[Vec2]) -> Vec<Vec2> {
    let mut pts = points.to_vec();
    if pts.len() <= 2 {
        return pts;
    }
    pts.sort_unstable_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mut hull = Vec::with_capacity(pts.len() + 1);
    for _ in 0..2 {
        let start = hull.len();
        for &p in &pts {
            while hull.len() >= start + 2 {
                let a = hull[hull.len() - 2];
                let b = hull[hull.len() - 1];
                if cross2(sub2(b, a), sub2(p, a)) > 0. {
                    break;
                }
                hull.pop();
            }
            hull.push(p);
        }
        hull.pop();
        pts.reverse();
    }
    hull
}

pub fn is_convex_ccw2(poly: &[Vec2]) -> bool {
    if poly.len() < 3 || poly_area2(poly) <= 1e-9 {
        return false;
    }
    let mut prev = sub2(poly[0], poly[poly.len() - 1]);
    for (a, b) in edges2(poly) {
        let next = sub2(b, a);
        if cross2(prev, next) < -1e-5 {
            return false;
        }
        prev = next;
    }
    true
}

pub fn point_in_poly2(poly: &[Vec2], [x, y]: Vec2) -> bool {
    let mut inside = false;
    for ([xj, yj], [xi, yi]) in edges2(poly) {
        if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi + 1e-30) + xi {
            inside = !inside;
        }
    }
    inside
}

pub fn closest_on_segment2(a: Vec2, b: Vec2, p: Vec2) -> Vec2 {
    let d = sub2(b, a);
    let l2 = dot2(d, d);
    if l2 <= 1e-12 {
        return a;
    }
    let t = (dot2(sub2(p, a), d) / l2).clamp(0., 1.);
    add2(a, d.map(|x| x * t))
}
pub fn dist_to_poly_edges2(poly: &[Vec2], p: Vec2) -> f64 {
    edges2(poly)
        .map(|(a, b)| dist_sq2(p, closest_on_segment2(a, b, p)))
        .fold(f64::INFINITY, f64::min)
        .sqrt()
}
pub fn poly_edge_within_dist2(poly: &[Vec2], p: Vec2, limit: f64) -> bool {
    limit > 0.
        && edges2(poly).any(|(a, b)| dist_sq2(p, closest_on_segment2(a, b, p)) < limit * limit)
}

/// Mulberry32 uses JS Math.imul semantics (low 32 bits of each product).
pub fn mulberry32(seed: i32) -> impl FnMut() -> f64 {
    let mut a = seed as u32;
    move || {
        a = a.wrapping_add(0x6d2b79f5);
        let mut t = (a ^ (a >> 15)).wrapping_mul(1 | a);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        (t ^ (t >> 14)) as f64 / 4294967296.
    }
}
/// Math.round breaks ties toward positive infinity, including negative half values.
pub fn js_round(n: f64) -> f64 {
    let floor = n.floor();
    if n - floor >= 0.5 { floor + 1. } else { floor }
}
pub fn round_num(n: f64) -> f64 {
    let r = js_round(n * 1e6) / 1e6;
    if r == 0. { 0. } else { r }
}
pub fn round2(p: Vec2) -> Vec2 {
    p.map(round_num)
}
pub fn round3(p: Vec3) -> Vec3 {
    p.map(round_num)
}

/// Fit an arc through a, m, b. Keep only the midpoint when the supplied
/// edge length suggests a spline rather than a circular arc.
fn append_arc(points: &mut Vec<Vec3>, a: Vec3, m: Vec3, b: Vec3, expected_len: f64) {
    let u = sub3(m, a);
    let v = sub3(b, a);
    let chord = len3(v);
    if chord < 1e-6 {
        return;
    }
    let foot = add3(a, scale3(v, dot3(u, v) / (chord * chord)));
    if dist3(m, foot) <= 5e-3_f64.max(chord * 1e-3) {
        return;
    }

    let (Some(n), Some(e1)) = (norm3(cross3(u, v)), norm3(u)) else {
        return points.push(m);
    };
    let Some(e2) = norm3(cross3(n, e1)) else {
        return points.push(m);
    };
    let x1 = dot3(u, e1);
    let x2 = dot3(v, e1);
    let y2 = dot3(v, e2);
    if y2.abs() < 1e-6 || x1 < 1e-6 {
        return points.push(m);
    }
    let cx = 0.5 * x1;
    let cy = (x2 * x2 + y2 * y2 - x1 * x2) / (2. * y2);
    let radius = cx.hypot(cy);
    if !radius.is_finite() || radius < 1e-4 || radius > 5000_f64.max(chord * 80.) {
        return points.push(m);
    }
    let start = (-cy).atan2(-cx);
    let positive = |a: f64| (a % TAU + TAU) % TAU;
    let mid = positive((-cy).atan2(x1 - cx) - start);
    let end = positive((y2 - cy).atan2(x2 - cx) - start);
    let sweep = if mid < end { end } else { end - TAU };
    let arc_len = radius * sweep.abs();
    if expected_len > 1e-3 && (arc_len - expected_len).abs() > expected_len * 0.03 {
        return points.push(m);
    }
    let segments = (sweep.abs() / (12. * PI / 180.)).ceil().clamp(2., 24.) as usize;
    let center = add3(a, add3(scale3(e1, cx), scale3(e2, cy)));
    for i in 1..segments {
        let (s, c) = (start + sweep * i as f64 / segments as f64).sin_cos();
        points.push(add3(
            center,
            add3(scale3(e1, radius * c), scale3(e2, radius * s)),
        ));
    }
}

/// Chain unordered and arbitrarily directed edges. A single edge whose endpoints
/// coincide can represent an entire circle when the plane normal is known.
pub fn chain_edge_loops_3d(
    edges: &[ModelEdge],
    plane_normal: Option<Vec3>,
    tol: f64,
) -> Vec<Vec<Vec3>> {
    let mut used = vec![false; edges.len()];
    let mut loops = Vec::new();
    if let Some(n) = plane_normal.and_then(norm3) {
        for (i, e) in edges.iter().enumerate() {
            if dist3(e.start, e.end) <= tol && dist3(e.start, e.mid) > tol {
                used[i] = true;
                let center = scale3(add3(e.start, e.mid), 0.5);
                let x = sub3(e.start, center);
                if len3(x) > 1e-4 {
                    let y = cross3(n, x);
                    loops.push(
                        (0..36)
                            .map(|k| {
                                let (s, c) = (k as f64 * TAU / 36.).sin_cos();
                                add3(center, add3(scale3(x, c), scale3(y, s)))
                            })
                            .collect(),
                    );
                }
            }
        }
    }
    for (i, e) in edges.iter().enumerate() {
        if used[i] {
            continue;
        }
        used[i] = true;
        let mut pts = vec![e.start];
        append_arc(&mut pts, e.start, e.mid, e.end, e.length);
        let mut cur = e.end;
        while pts.len() < 2 || dist3(cur, e.start) > tol {
            pts.push(cur);
            let mut best = None;
            let mut best_dist = tol;
            for (j, edge) in edges.iter().enumerate() {
                if used[j] {
                    continue;
                }
                for (a, b) in [(edge.start, edge.end), (edge.end, edge.start)] {
                    let d = dist3(cur, a);
                    if d < best_dist {
                        best_dist = d;
                        best = Some((j, a, b));
                    }
                }
            }
            let Some((j, a, b)) = best else {
                break;
            };
            used[j] = true;
            append_arc(&mut pts, a, edges[j].mid, b, edges[j].length);
            cur = b;
        }
        if pts.len() >= 3 {
            loops.push(pts);
        }
    }
    loops
}

pub fn newell_normal(points: &[Vec3]) -> Option<Vec3> {
    if points.len() < 3 {
        return None;
    }
    let mut n = [0.; 3];
    for (a, b) in points
        .iter()
        .zip(points.iter().skip(1).chain(points.first()))
    {
        n[0] += (a[1] - b[1]) * (a[2] + b[2]);
        n[1] += (a[2] - b[2]) * (a[0] + b[0]);
        n[2] += (a[0] - b[0]) * (a[1] + b[1]);
    }
    norm3(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signed_rounding_and_wrap() {
        assert_eq!(js_round(-1.5), -1.);
        assert_eq!(js_round(0.49999999999999994), 0.);
        assert_eq!(round_num(-0.0000005).to_bits(), 0);
        assert_eq!(wrap_angle(-PI), PI);
    }
    #[test]
    fn basis_is_right_handed() {
        for n in [[0.; 3], [1., 3., -4.], [0., 0., -1.]] {
            let Basis { x, y, z } = ortho_basis(n);
            assert!(dist3(cross3(x, y), z) < 1e-12);
            assert!(dot3(z, x).abs() < 1e-12);
        }
    }
    #[test]
    fn hull_clip_and_winding() {
        let pts = [[0., 0.], [2., 2.], [1., 1.], [0., 2.], [2., 0.], [2., 2.]];
        let hull = convex_hull2(&pts);
        assert!(is_convex_ccw2(&hull));
        assert_eq!(hull.len(), 4);
        let poly = clip_poly_half_plane(&hull, [1., 1.], 2.);
        assert_eq!(poly.len(), 3);
        assert_eq!(poly_area2(&poly), 2.);
        assert!(point_in_poly2(&poly, [0.5, 0.5]));
        assert!(!point_in_poly2(&poly, [1.1, 1.1]));
        assert!(!poly_edge_within_dist2(&poly, [0.5, 0.5], 0.5));
        assert_eq!(dist_to_poly_edges2(&poly, [0.5, 0.5]), 0.5);
    }
    #[test]
    fn circular_arc_or_spline() {
        let mut pts = Vec::new();
        append_arc(&mut pts, [1., 0., 0.], [0., 1., 0.], [-1., 0., 0.], PI);
        assert_eq!(pts.len(), 14);
        assert!(
            pts.iter()
                .all(|&p| (len3(p) - 1.).abs() < 1e-12 && p[1] > 0.)
        );
        pts.clear();
        append_arc(&mut pts, [1., 0., 0.], [0., 1., 0.], [-1., 0., 0.], 4.);
        assert_eq!(pts, [[0., 1., 0.]]);
    }
}
