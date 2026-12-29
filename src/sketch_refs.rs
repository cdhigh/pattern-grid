//! Resolve optional sketch profiles (region masks & keep-out zones), origin anchor points,
//! and reference alignment edges into 3D geometry usable by all surface planners.
use crate::{
    host::{Host, ModelEdge, Result, invalid},
    math::*,
    params::Params,
    surface::Plane,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::BTreeMap, f64::consts::TAU};

#[derive(Clone, Debug)]
pub struct ResolvedProfile {
    pub plane: Plane,
    pub outer_2d: Vec<Vec2>,
    pub holes_2d: Vec<Vec<Vec2>>,
    pub outer_3d: Vec<Vec3>,
    pub holes_3d: Vec<Vec<Vec3>>,
    pub area_mm2: f64,
}

impl ResolvedProfile {
    /// Test whether a 3D point projects inside this profile's outer loop and outside its holes.
    pub fn contains_3d(&self, p: Vec3) -> bool {
        let rel = sub3(p, self.plane.origin);
        let uv = [dot3(rel, self.plane.x_dir), dot3(rel, self.plane.y_dir)];
        point_in_poly2(&self.outer_2d, uv) && self.holes_2d.iter().all(|h| !point_in_poly2(h, uv))
    }
}

#[derive(Clone, Debug, Default)]
pub struct ResolvedRefs {
    pub regions: Vec<ResolvedProfile>,
    pub keepouts: Vec<ResolvedProfile>,
    pub anchor_3d: Option<Vec3>,
    pub align_dir_3d: Option<Vec3>,
}

#[derive(Deserialize)]
struct SketchPlane {
    origin: Vec3,
    x_dir: Vec3,
    y_dir: Vec3,
}

#[derive(Deserialize)]
struct SketchPoint {
    id: String,
    world: Vec3,
}

#[derive(Deserialize)]
struct SketchProfile {
    index: usize,
    #[serde(default)]
    area_mm2: f64,
    #[serde(default)]
    curves: Vec<String>,
    #[serde(default)]
    holes: Vec<Vec<String>>,
}

#[derive(Deserialize)]
struct SketchCurve {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    start_at: Option<Vec2>,
    end_at: Option<Vec2>,
    center_at: Option<Vec2>,
    radius: Option<f64>,
    #[serde(default)]
    clockwise: Option<bool>,
    #[serde(default)]
    ccw: Option<bool>,
    #[serde(default)]
    sweep: Option<f64>,
    major_at: Option<Vec2>,
    minor_radius: Option<f64>,
    #[serde(default)]
    points_at: Vec<Option<Vec2>>,
    #[serde(default)]
    control: bool,
    #[serde(default)]
    degree: Option<u8>,
    #[serde(default)]
    periodic: bool,
    #[serde(default)]
    knots: Option<Vec<f64>>,
    #[serde(default)]
    weights: Option<Vec<f64>>,
    apex_at: Option<Vec2>,
    rho: Option<f64>,
}

#[derive(Deserialize)]
struct SketchInspected {
    world_plane: SketchPlane,
    #[serde(default)]
    points: Vec<SketchPoint>,
    #[serde(default)]
    curves: Vec<SketchCurve>,
    #[serde(default)]
    profiles: Vec<SketchProfile>,
}

fn arc_steps(radius: f64, abs_sweep: f64, min_steps: usize, max_steps: usize) -> usize {
    // Target ~0.05 mm chord sagitta error: r * (1 - cos(dtheta / 2)) <= tol.
    const TOL: f64 = 0.05;
    let by_sagitta = if radius > TOL {
        let half_ang = (1.0 - TOL / radius).clamp(-1.0, 1.0).acos();
        if half_ang > 1e-6 {
            (abs_sweep / (2.0 * half_ang)).ceil() as usize
        } else {
            max_steps
        }
    } else {
        min_steps
    };
    let by_angle = (abs_sweep / (TAU / 32.0)).ceil() as usize;
    by_sagitta.max(by_angle).clamp(min_steps, max_steps)
}

/// Evaluate a rational (NURBS) or polynomial B-spline at parameter `t` via de Boor's algorithm.
fn de_boor(
    pts: &[Vec2],
    weights: Option<&[f64]>,
    knots: &[f64],
    degree: usize,
    t: f64,
) -> Option<Vec2> {
    let n = pts.len();
    if n == 0 || degree == 0 || knots.len() != n + degree + 1 {
        return None;
    }
    let lo = knots[degree];
    let hi = knots[n];
    let t = t.clamp(lo, hi);
    let mut s = degree;
    while s + 1 < n && knots[s + 1] <= t {
        s += 1;
    }
    let mut d: Vec<[f64; 3]> = (0..=degree)
        .map(|j| {
            let idx = j + s - degree;
            let p = pts[idx];
            let w = weights
                .and_then(|ws| ws.get(idx).copied())
                .filter(|&w| w.is_finite() && w > 0.0)
                .unwrap_or(1.0);
            [p[0] * w, p[1] * w, w]
        })
        .collect();
    for r in 1..=degree {
        for j in (r..=degree).rev() {
            let i0 = j + s - degree;
            let k_lo = knots[i0];
            let k_hi = knots[i0 + degree + 1 - r];
            let a = if (k_hi - k_lo).abs() > 1e-15 {
                (t - k_lo) / (k_hi - k_lo)
            } else {
                0.0
            };
            let prev = d[j - 1];
            let cur = d[j];
            d[j] = [
                prev[0] * (1.0 - a) + cur[0] * a,
                prev[1] * (1.0 - a) + cur[1] * a,
                prev[2] * (1.0 - a) + cur[2] * a,
            ];
        }
    }
    let h = d[degree];
    if h[2].abs() <= 1e-15 {
        return None;
    }
    Some([h[0] / h[2], h[1] / h[2]])
}

fn sample_nurbs(
    pts: &[Vec2],
    weights: Option<&[f64]>,
    knots: &[f64],
    degree: usize,
) -> Option<Vec<Vec2>> {
    let n = pts.len();
    if n < 2 || degree == 0 || knots.len() != n + degree + 1 {
        return None;
    }
    let spans: Vec<(f64, f64)> = (degree..n)
        .filter_map(|i| {
            let a = knots[i];
            let b = knots[i + 1];
            (b > a + 1e-12).then_some((a, b))
        })
        .collect();
    if spans.is_empty() {
        return None;
    }
    let per_span = (192 / spans.len()).clamp(4, 16);
    let mut out = Vec::with_capacity(spans.len() * per_span + 1);
    for (si, &(a, b)) in spans.iter().enumerate() {
        let start = usize::from(si > 0);
        for k in start..=per_span {
            let t = a + (b - a) * (k as f64 / per_span as f64);
            if let Some(p) = de_boor(pts, weights, knots, degree, t)
                && out.last().is_none_or(|&q| dist_sq2(p, q) > 1e-10)
            {
                out.push(p);
            }
        }
    }
    (out.len() >= 2).then_some(out)
}

fn sample_control_bspline(pts: &[Vec2], degree: usize, periodic: bool) -> Vec<Vec2> {
    let n = pts.len();
    if n < 2 {
        return pts.to_vec();
    }
    let d = degree.min(n - 1).max(1);
    if periodic && n > d {
        let wrapped: Vec<Vec2> = (0..n + d).map(|i| pts[i % n]).collect();
        let knots: Vec<f64> = (0..=n + 2 * d).map(|i| i as f64).collect();
        if let Some(mut poly) = sample_nurbs(&wrapped, None, &knots, d) {
            if poly.len() > 2 && dist_sq2(poly[0], *poly.last().unwrap()) <= 1e-8 {
                poly.pop();
            }
            return poly;
        }
    }
    let spans = n - d;
    let mut knots = Vec::with_capacity(n + d + 1);
    knots.extend(std::iter::repeat_n(0.0, d + 1));
    for i in 1..spans {
        knots.push(i as f64 / spans as f64);
    }
    knots.extend(std::iter::repeat_n(1.0, d + 1));
    sample_nurbs(pts, None, &knots, d).unwrap_or_else(|| pts.to_vec())
}

fn hermite2(p0: Vec2, p1: Vec2, m0: Vec2, m1: Vec2, s: f64) -> Vec2 {
    let s2 = s * s;
    let s3 = s2 * s;
    let h00 = 2.0 * s3 - 3.0 * s2 + 1.0;
    let h10 = s3 - 2.0 * s2 + s;
    let h01 = -2.0 * s3 + 3.0 * s2;
    let h11 = s3 - s2;
    [
        h00 * p0[0] + h10 * m0[0] + h01 * p1[0] + h11 * m1[0],
        h00 * p0[1] + h10 * m0[1] + h01 * p1[1] + h11 * m1[1],
    ]
}

/// Natural or periodic C² cubic spline through fit points (chord-length parameterized),
/// matching SolidCraft's fit-spline interpolation.
fn sample_fit_spline(raw_pts: &[Vec2], periodic: bool) -> Vec<Vec2> {
    let mut pts: Vec<Vec2> = Vec::with_capacity(raw_pts.len());
    for &p in raw_pts {
        if pts.last().is_none_or(|&q| dist_sq2(p, q) > 1e-10) {
            pts.push(p);
        }
    }
    if periodic && pts.len() > 2 && dist_sq2(pts[0], *pts.last().unwrap()) <= 1e-10 {
        pts.pop();
    }
    let n = pts.len();
    if n < 3 {
        return pts;
    }

    let spans = if periodic { n } else { n - 1 };
    let h: Vec<f64> = (0..spans)
        .map(|i| len2(sub2(pts[(i + 1) % n], pts[i])).max(1e-6))
        .collect();

    // Solve for per-point velocity vectors d[i] = dp/ds (in chord-length parameter units).
    let mut d = vec![[0.0; 2]; n];
    if periodic {
        // Cyclic tridiagonal system solved via Sherman-Morrison on the chord-length spline:
        // a_i d_{i-1} + b_i d_i + c_i d_{i+1} = rhs_i
        let mut a = vec![0.0; n];
        let mut b = vec![0.0; n];
        let mut c = vec![0.0; n];
        let mut rhs = vec![[0.0; 2]; n];
        for i in 0..n {
            let im = (i + n - 1) % n;
            let ip = (i + 1) % n;
            let hm = h[im];
            let hp = h[i];
            a[i] = 1.0 / hm;
            b[i] = 2.0 * (1.0 / hm + 1.0 / hp);
            c[i] = 1.0 / hp;
            for axis in 0..2 {
                rhs[i][axis] = 3.0
                    * ((pts[i][axis] - pts[im][axis]) / (hm * hm)
                        + (pts[ip][axis] - pts[i][axis]) / (hp * hp));
            }
        }
        // Solve two-component cyclic tridiagonal system (gamma = -b[0]).
        let gamma = -b[0];
        let mut b_mod = b.clone();
        b_mod[0] -= gamma;
        b_mod[n - 1] -= (c[n - 1] * a[0]) / gamma;
        let solve_tri = |r: &[[f64; 2]]| -> Vec<[f64; 2]> {
            let mut cp = vec![0.0; n];
            let mut dp = vec![[0.0; 2]; n];
            cp[0] = c[0] / b_mod[0];
            dp[0] = [r[0][0] / b_mod[0], r[0][1] / b_mod[0]];
            for i in 1..n {
                let denom = (b_mod[i] - a[i] * cp[i - 1]).max(1e-12);
                cp[i] = if i + 1 < n { c[i] / denom } else { 0.0 };
                for axis in 0..2 {
                    dp[i][axis] = (r[i][axis] - a[i] * dp[i - 1][axis]) / denom;
                }
            }
            let mut x = vec![[0.0; 2]; n];
            x[n - 1] = dp[n - 1];
            for i in (0..n - 1).rev() {
                for axis in 0..2 {
                    x[i][axis] = dp[i][axis] - cp[i] * x[i + 1][axis];
                }
            }
            x
        };
        let y = solve_tri(&rhs);
        let mut u = vec![[0.0; 2]; n];
        u[0] = [gamma, gamma];
        u[n - 1] = [c[n - 1], c[n - 1]];
        let z = solve_tri(&u);
        for axis in 0..2 {
            let num = y[0][axis] + (a[0] / gamma) * y[n - 1][axis];
            let den = 1.0 + z[0][axis] + (a[0] / gamma) * z[n - 1][axis];
            let factor = if den.abs() > 1e-12 { num / den } else { 0.0 };
            for i in 0..n {
                d[i][axis] = y[i][axis] - factor * z[i][axis];
            }
        }
    } else {
        // Natural cubic spline (zero second derivative at both ends).
        let mut a = vec![0.0; n];
        let mut b = vec![0.0; n];
        let mut c = vec![0.0; n];
        let mut rhs = vec![[0.0; 2]; n];
        b[0] = 2.0 / h[0];
        c[0] = 1.0 / h[0];
        for axis in 0..2 {
            rhs[0][axis] = 3.0 * (pts[1][axis] - pts[0][axis]) / (h[0] * h[0]);
        }
        for i in 1..n - 1 {
            let hm = h[i - 1];
            let hp = h[i];
            a[i] = 1.0 / hm;
            b[i] = 2.0 * (1.0 / hm + 1.0 / hp);
            c[i] = 1.0 / hp;
            for axis in 0..2 {
                rhs[i][axis] = 3.0
                    * ((pts[i][axis] - pts[i - 1][axis]) / (hm * hm)
                        + (pts[i + 1][axis] - pts[i][axis]) / (hp * hp));
            }
        }
        let hl = h[n - 2];
        a[n - 1] = 1.0 / hl;
        b[n - 1] = 2.0 / hl;
        for axis in 0..2 {
            rhs[n - 1][axis] = 3.0 * (pts[n - 1][axis] - pts[n - 2][axis]) / (hl * hl);
        }
        // Thomas algorithm.
        let mut cp = vec![0.0; n];
        let mut dp = vec![[0.0; 2]; n];
        cp[0] = c[0] / b[0];
        dp[0] = [rhs[0][0] / b[0], rhs[0][1] / b[0]];
        for i in 1..n {
            let denom = (b[i] - a[i] * cp[i - 1]).max(1e-12);
            cp[i] = if i + 1 < n { c[i] / denom } else { 0.0 };
            for axis in 0..2 {
                dp[i][axis] = (rhs[i][axis] - a[i] * dp[i - 1][axis]) / denom;
            }
        }
        d[n - 1] = dp[n - 1];
        for i in (0..n - 1).rev() {
            for axis in 0..2 {
                d[i][axis] = dp[i][axis] - cp[i] * d[i + 1][axis];
            }
        }
    }

    let per_span = (192 / spans).clamp(4, 16);
    let mut out = Vec::with_capacity(spans * per_span + 1);
    for i in 0..spans {
        let ip = (i + 1) % n;
        let m0 = [d[i][0] * h[i], d[i][1] * h[i]];
        let m1 = [d[ip][0] * h[i], d[ip][1] * h[i]];
        let start = usize::from(i > 0);
        let end = if periodic && i + 1 == spans {
            per_span - 1
        } else {
            per_span
        };
        for k in start..=end {
            let s = k as f64 / per_span as f64;
            let p = hermite2(pts[i], pts[ip], m0, m1, s);
            if out.last().is_none_or(|&q| dist_sq2(p, q) > 1e-10) {
                out.push(p);
            }
        }
    }
    out
}

fn sample_curve(curve: &SketchCurve) -> Vec<Vec2> {
    match curve.kind.as_str() {
        "line" => match (curve.start_at, curve.end_at) {
            (Some(a), Some(b)) => vec![a, b],
            _ => vec![],
        },
        "circle" => match (curve.center_at, curve.radius) {
            (Some(c), Some(r)) if r > 1e-6 => {
                let n = arc_steps(r, TAU, 24, 64);
                (0..n)
                    .map(|i| {
                        let (s, co) = (i as f64 * TAU / n as f64).sin_cos();
                        [c[0] + r * co, c[1] + r * s]
                    })
                    .collect()
            }
            _ => vec![],
        },
        "arc" => match (curve.center_at, curve.start_at, curve.end_at) {
            (Some(c), Some(a), Some(b)) => {
                let ra = len2(sub2(a, c));
                let rb = len2(sub2(b, c));
                let r = curve
                    .radius
                    .filter(|&r| r > 1e-6)
                    .unwrap_or(0.5 * (ra + rb));
                if r <= 1e-6 {
                    return vec![a, b];
                }
                let a0 = (a[1] - c[1]).atan2(a[0] - c[0]);
                let a1 = (b[1] - c[1]).atan2(b[0] - c[0]);
                // SolidCraft arcs are counter-clockwise from start_at to end_at; honor explicit
                // sweep / clockwise / ccw metadata when provided.
                let sweep = if let Some(s) = curve.sweep.filter(|s| s.is_finite() && s.abs() > 1e-6)
                {
                    s
                } else {
                    let is_cw = curve.clockwise == Some(true) || curve.ccw == Some(false);
                    if is_cw {
                        let mut s = -((a0 - a1).rem_euclid(TAU));
                        if s.abs() < 1e-6 {
                            s = -TAU;
                        }
                        s
                    } else {
                        let mut s = (a1 - a0).rem_euclid(TAU);
                        if s < 1e-6 {
                            s = TAU;
                        }
                        s
                    }
                };
                let steps = arc_steps(r, sweep.abs(), 4, 64);
                let mut pts = Vec::with_capacity(steps + 1);
                pts.push(a);
                for k in 1..steps {
                    let ang = a0 + sweep * (k as f64 / steps as f64);
                    let (s, co) = ang.sin_cos();
                    pts.push([c[0] + r * co, c[1] + r * s]);
                }
                pts.push(b);
                pts
            }
            _ => vec![],
        },
        "ellipse" => match (curve.center_at, curve.major_at, curve.minor_radius) {
            (Some(c), Some(m), Some(b)) if b > 1e-6 => {
                let major = sub2(m, c);
                let a = len2(major);
                if a <= 1e-6 {
                    return vec![];
                }
                let ux = [major[0] / a, major[1] / a];
                let uy = [-ux[1], ux[0]];
                let n = arc_steps(a.max(b), TAU, 24, 64);
                (0..n)
                    .map(|i| {
                        let (s, co) = (i as f64 * TAU / n as f64).sin_cos();
                        [
                            c[0] + a * co * ux[0] + b * s * uy[0],
                            c[1] + a * co * ux[1] + b * s * uy[1],
                        ]
                    })
                    .collect()
            }
            _ => vec![],
        },
        "conic" => match (curve.start_at, curve.end_at, curve.apex_at) {
            (Some(a), Some(b), Some(apex)) => {
                let rho = curve.rho.unwrap_or(0.5).clamp(0.05, 0.95);
                let w = rho / (1.0 - rho);
                const STEPS: usize = 12;
                (0..=STEPS)
                    .map(|i| {
                        let t = i as f64 / STEPS as f64;
                        let u = 1.0 - t;
                        let wa = u * u;
                        let wm = 2.0 * u * t * w;
                        let wb = t * t;
                        let denom = wa + wm + wb;
                        [
                            (wa * a[0] + wm * apex[0] + wb * b[0]) / denom,
                            (wa * a[1] + wm * apex[1] + wb * b[1]) / denom,
                        ]
                    })
                    .collect()
            }
            _ => vec![],
        },
        "spline" => {
            let pts: Vec<Vec2> = curve.points_at.iter().filter_map(|p| *p).collect();
            if pts.len() < 3 {
                return pts;
            }
            let degree = curve.degree.unwrap_or(3).clamp(1, 7) as usize;
            if let Some(knots) = curve.knots.as_deref()
                && let Some(sampled) = sample_nurbs(&pts, curve.weights.as_deref(), knots, degree)
            {
                return sampled;
            }
            if curve.control {
                sample_control_bspline(&pts, degree, curve.periodic)
            } else {
                sample_fit_spline(&pts, curve.periodic)
            }
        }
        _ => vec![],
    }
}

fn chain_loop(curve_ids: &[String], by_id: &BTreeMap<&str, &SketchCurve>) -> Vec<Vec2> {
    if curve_ids.is_empty() {
        return vec![];
    }
    let mut pieces: Vec<Vec<Vec2>> = curve_ids
        .iter()
        .filter_map(|id| by_id.get(id.as_str()).map(|c| sample_curve(c)))
        .filter(|pts| !pts.is_empty())
        .collect();
    if pieces.is_empty() {
        return vec![];
    }
    if pieces.len() == 1 {
        let mut single = pieces.into_iter().next().unwrap();
        if single.len() > 2 && dist_sq2(single[0], *single.last().unwrap()) <= 1e-8 {
            single.pop();
        }
        return single;
    }
    // Orient the first curve so its end meets the closest neighbor curve cleanly.
    let mut out = pieces.remove(0);
    if let (Some(&first_start), Some(&first_end)) = (out.first(), out.last()) {
        let best_end = pieces
            .iter()
            .filter_map(|p| {
                Some(dist_sq2(first_end, *p.first()?).min(dist_sq2(first_end, *p.last()?)))
            })
            .fold(f64::INFINITY, f64::min);
        let best_start = pieces
            .iter()
            .filter_map(|p| {
                Some(dist_sq2(first_start, *p.first()?).min(dist_sq2(first_start, *p.last()?)))
            })
            .fold(f64::INFINITY, f64::min);
        if best_start + 1e-9 < best_end {
            out.reverse();
        }
    }
    // Greedily chain by nearest endpoint so out-of-order curve lists still form a valid loop.
    while !pieces.is_empty() {
        let tail = *out.last().unwrap();
        let mut best_idx = 0usize;
        let mut best_rev = false;
        let mut best_d2 = f64::INFINITY;
        for (i, piece) in pieces.iter().enumerate() {
            let d_start = dist_sq2(tail, piece[0]);
            let d_end = dist_sq2(tail, *piece.last().unwrap());
            if d_start < best_d2 {
                best_d2 = d_start;
                best_idx = i;
                best_rev = false;
            }
            if d_end < best_d2 {
                best_d2 = d_end;
                best_idx = i;
                best_rev = true;
            }
        }
        let mut piece = pieces.remove(best_idx);
        if best_rev {
            piece.reverse();
        }
        for p in piece {
            if out.last().is_none_or(|&q| dist_sq2(p, q) > 1e-8) {
                out.push(p);
            }
        }
    }
    if out.len() > 2 && dist_sq2(out[0], *out.last().unwrap()) <= 1e-8 {
        out.pop();
    }
    out
}

fn to_world(plane: &Plane, uv: Vec2) -> Vec3 {
    add3(
        plane.origin,
        add3(scale3(plane.x_dir, uv[0]), scale3(plane.y_dir, uv[1])),
    )
}

fn inspect_sketch<'a>(
    host: &mut Host,
    cache: &'a mut BTreeMap<u64, SketchInspected>,
    sketch_id: u64,
    field: &str,
) -> Result<&'a SketchInspected> {
    match cache.entry(sketch_id) {
        std::collections::btree_map::Entry::Occupied(o) => Ok(o.into_mut()),
        std::collections::btree_map::Entry::Vacant(v) => {
            let inspected: SketchInspected = host
                .run("sketch.inspect", &json!({ "sketch": sketch_id }))
                .map_err(|_| {
                    invalid(
                        field,
                        format!("Could not inspect sketch {sketch_id}; ensure it is evaluated before this pattern."),
                    )
                })?;
            Ok(v.insert(inspected))
        }
    }
}

fn resolve_profile_list(
    host: &mut Host,
    cache: &mut BTreeMap<u64, SketchInspected>,
    picks: &[Value],
    field: &str,
) -> Result<Vec<ResolvedProfile>> {
    let mut out = Vec::with_capacity(picks.len());
    for pick in picks {
        let sketch_id = pick
            .get("sketch")
            .and_then(Value::as_u64)
            .ok_or_else(|| invalid(field, "Each profile selection must reference a sketch id."))?;
        let index = pick.get("index").and_then(Value::as_u64).ok_or_else(|| {
            invalid(
                field,
                "Each profile selection must reference a profile index.",
            )
        })? as usize;
        let sk = inspect_sketch(host, cache, sketch_id, field)?;
        let prof = sk
            .profiles
            .iter()
            .find(|p| p.index == index)
            .ok_or_else(|| {
                invalid(
                    field,
                    format!("Profile {index} was not found in sketch {sketch_id}."),
                )
            })?;
        let plane = Plane {
            origin: sk.world_plane.origin,
            x_dir: norm3(sk.world_plane.x_dir).unwrap_or([1., 0., 0.]),
            y_dir: norm3(sk.world_plane.y_dir).unwrap_or([0., 1., 0.]),
        };
        let by_id: BTreeMap<&str, &SketchCurve> =
            sk.curves.iter().map(|c| (c.id.as_str(), c)).collect();
        let outer_2d = chain_loop(&prof.curves, &by_id);
        if outer_2d.len() < 3 {
            return Err(invalid(
                field,
                format!("Profile {index} in sketch {sketch_id} has no usable closed loop."),
            ));
        }
        let holes_2d: Vec<Vec<Vec2>> = prof
            .holes
            .iter()
            .map(|h| chain_loop(h, &by_id))
            .filter(|h| h.len() >= 3)
            .collect();
        let outer_3d = outer_2d.iter().map(|&p| to_world(&plane, p)).collect();
        let holes_3d = holes_2d
            .iter()
            .map(|h| h.iter().map(|&p| to_world(&plane, p)).collect())
            .collect();
        let area_mm2 = if prof.area_mm2 > 0. {
            prof.area_mm2
        } else {
            let outer_a = poly_area2(&outer_2d).abs();
            let holes_a: f64 = holes_2d.iter().map(|h| poly_area2(h).abs()).sum();
            (outer_a - holes_a).max(0.)
        };
        out.push(ResolvedProfile {
            plane,
            outer_2d,
            holes_2d,
            outer_3d,
            holes_3d,
            area_mm2,
        });
    }
    Ok(out)
}

fn parse_vec3(v: Option<&Value>) -> Option<Vec3> {
    let a = v?.as_array()?;
    if a.len() < 3 {
        return None;
    }
    let pt = [a[0].as_f64()?, a[1].as_f64()?, a[2].as_f64()?];
    pt.iter().all(|x| x.is_finite()).then_some(pt)
}

pub fn resolve(
    host: &mut Host,
    p: &Params,
    body_edges: &mut BTreeMap<String, Vec<ModelEdge>>,
) -> Result<ResolvedRefs> {
    if p.region_profiles.is_empty()
        && p.keepout_profiles.is_empty()
        && p.anchor.is_none()
        && p.align_edge.is_none()
    {
        return Ok(ResolvedRefs::default());
    }
    let mut sketch_cache: BTreeMap<u64, SketchInspected> = BTreeMap::new();
    let regions = resolve_profile_list(
        host,
        &mut sketch_cache,
        &p.region_profiles,
        "region_profiles",
    )?;
    let keepouts = resolve_profile_list(
        host,
        &mut sketch_cache,
        &p.keepout_profiles,
        "keepout_profiles",
    )?;

    let anchor_3d = if let Some(pick) = &p.anchor {
        if let Some(pt) = parse_vec3(pick.get("point")) {
            Some(pt)
        } else if let (Some(sk_id), Some(pt_id)) = (
            pick.get("sketch").and_then(Value::as_u64),
            pick.get("id").and_then(Value::as_str),
        ) {
            let sk = inspect_sketch(host, &mut sketch_cache, sk_id, "anchor")?;
            let pt = sk.points.iter().find(|pt| pt.id == pt_id).ok_or_else(|| {
                invalid(
                    "anchor",
                    format!("Sketch point \"{pt_id}\" was not found in sketch {sk_id}."),
                )
            })?;
            Some(pt.world)
        } else {
            return Err(invalid(
                "anchor",
                "Origin anchor must be a vertex or sketch point.",
            ));
        }
    } else {
        None
    };

    let align_dir_3d = if let Some(pick) = &p.align_edge {
        let body = pick
            .get("body")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| invalid("align_edge", "Align edge must belong to a valid body."))?;
        let edges = match body_edges.entry(body.to_string()) {
            std::collections::btree_map::Entry::Occupied(o) => o.into_mut(),
            std::collections::btree_map::Entry::Vacant(v) => {
                #[derive(Deserialize)]
                struct Edges {
                    #[serde(default)]
                    edges: Vec<ModelEdge>,
                }
                let reply: Edges = host.run("model.edges", &json!({ "body": body }))?;
                v.insert(reply.edges)
            }
        };
        let pick_pt = parse_vec3(pick.get("point"));
        let edge = pick
            .get("index")
            .and_then(Value::as_u64)
            .and_then(|idx| edges.iter().find(|e| e.index == idx as usize))
            .or_else(|| {
                let target = pick_pt?;
                edges
                    .iter()
                    .min_by(|a, b| dist3(a.mid, target).total_cmp(&dist3(b.mid, target)))
            })
            .ok_or_else(|| {
                invalid(
                    "align_edge",
                    format!("Could not resolve selected align edge on body \"{body}\"."),
                )
            })?;
        let dir = norm3(sub3(edge.end, edge.start))
            .or_else(|| norm3(sub3(edge.mid, edge.start)))
            .ok_or_else(|| invalid("align_edge", "Selected edge has zero length."))?;
        Some(dir)
    } else {
        None
    };

    Ok(ResolvedRefs {
        regions,
        keepouts,
        anchor_3d,
        align_dir_3d,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::FRAC_1_SQRT_2;

    fn curve_from_json(v: Value) -> SketchCurve {
        serde_json::from_value(v).unwrap()
    }

    #[test]
    fn samples_ccw_and_cw_arcs_and_adapts_density_for_large_radii() {
        // Quarter arc CCW from (10, 0) to (0, 10) around (0, 0) passes through (+7.07, +7.07).
        let ccw = curve_from_json(json!({
            "id": "a1",
            "type": "arc",
            "center_at": [0.0, 0.0],
            "start_at": [10.0, 0.0],
            "end_at": [0.0, 10.0],
            "radius": 10.0
        }));
        let pts = sample_curve(&ccw);
        assert!(pts.len() >= 5);
        let mid = pts[pts.len() / 2];
        assert!(
            mid[0] > 5.0 && mid[1] > 5.0,
            "expected Q1 midpoint, got {mid:?}"
        );

        // Same endpoints with clockwise=true sweeps 270 deg through Q3 (-7.07, -7.07).
        let cw = curve_from_json(json!({
            "id": "a2",
            "type": "arc",
            "center_at": [0.0, 0.0],
            "start_at": [10.0, 0.0],
            "end_at": [0.0, 10.0],
            "radius": 10.0,
            "clockwise": true
        }));
        let cw_pts = sample_curve(&cw);
        assert!(cw_pts.iter().any(|p| p[0] < -5.0 && p[1] < -5.0));

        // Large radius semicircle uses denser sampling than small radius semicircle.
        let big = curve_from_json(json!({
            "id": "a3",
            "type": "arc",
            "center_at": [0.0, 0.0],
            "start_at": [200.0, 0.0],
            "end_at": [-200.0, 0.0],
            "radius": 200.0
        }));
        let small = curve_from_json(json!({
            "id": "a4",
            "type": "arc",
            "center_at": [0.0, 0.0],
            "start_at": [5.0, 0.0],
            "end_at": [-5.0, 0.0],
            "radius": 5.0
        }));
        assert!(sample_curve(&big).len() > sample_curve(&small).len());
    }

    #[test]
    fn evaluates_fit_control_periodic_and_rational_nurbs_splines() {
        // 1. Open C2 fit spline interpolates every fit point and bows smoothly between them.
        let fit_open = curve_from_json(json!({
            "id": "s1",
            "type": "spline",
            "points_at": [[0.0, 0.0], [10.0, 10.0], [20.0, 0.0], [30.0, 10.0]],
            "control": false,
            "periodic": false
        }));
        let pts = sample_curve(&fit_open);
        assert!(pts.len() >= 15, "fit spline should be smoothly subdivided");
        assert!(dist_sq2(pts[0], [0.0, 0.0]) < 1e-9);
        assert!(dist_sq2(*pts.last().unwrap(), [30.0, 10.0]) < 1e-9);
        // Should pass through interior fit point (10, 10).
        assert!(pts.iter().any(|&p| dist_sq2(p, [10.0, 10.0]) < 1e-6));

        // 2. Closed periodic fit spline through 4 diamond points forms a smooth near-circle.
        let fit_closed = curve_from_json(json!({
            "id": "s2",
            "type": "spline",
            "points_at": [[10.0, 0.0], [0.0, 10.0], [-10.0, 0.0], [0.0, -10.0]],
            "control": false,
            "periodic": true
        }));
        let closed_pts = sample_curve(&fit_closed);
        assert!(closed_pts.len() >= 24);
        let area = poly_area2(&closed_pts).abs();
        // Square diamond has area 200; smooth circle of r=10 has area ~314.16.
        assert!(
            area > 290.0 && area < 330.0,
            "expected smooth closed loop area ~314, got {area}"
        );

        // 3. Rational NURBS exact quarter circle: P=[(10,0),(10,10),(0,10)], w=[1, 1/sqrt(2), 1].
        let nurbs_arc = curve_from_json(json!({
            "id": "s3",
            "type": "spline",
            "points_at": [[10.0, 0.0], [10.0, 10.0], [0.0, 10.0]],
            "control": true,
            "degree": 2,
            "knots": [0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
            "weights": [1.0, FRAC_1_SQRT_2, 1.0]
        }));
        let npts = sample_curve(&nurbs_arc);
        assert!(npts.len() >= 8);
        for p in &npts {
            let r = len2(*p);
            assert!(
                (r - 10.0).abs() < 1e-6,
                "NURBS point {p:?} off circle r=10: {r}"
            );
        }

        // 4. Closed periodic cubic control B-spline forms a smooth closed curve inside control hull.
        let ctrl_closed = curve_from_json(json!({
            "id": "s4",
            "type": "spline",
            "points_at": [[10.0, -10.0], [10.0, 10.0], [-10.0, 10.0], [-10.0, -10.0]],
            "control": true,
            "degree": 3,
            "periodic": true
        }));
        let cpts = sample_curve(&ctrl_closed);
        assert!(cpts.len() >= 16);
        assert!(poly_area2(&cpts).abs() > 150.0);
    }

    #[test]
    fn chains_out_of_order_and_reversed_curves_cleanly() {
        let c0 = curve_from_json(
            json!({"id":"c0","type":"line","start_at":[0.0,0.0],"end_at":[10.0,0.0]}),
        );
        let c1 = curve_from_json(
            json!({"id":"c1","type":"line","start_at":[0.0,10.0],"end_at":[10.0,10.0]}),
        );
        let c2 = curve_from_json(
            json!({"id":"c2","type":"line","start_at":[10.0,0.0],"end_at":[10.0,10.0]}),
        );
        let c3 = curve_from_json(
            json!({"id":"c3","type":"line","start_at":[0.0,10.0],"end_at":[0.0,0.0]}),
        );
        let mut by_id = BTreeMap::new();
        for c in [&c0, &c1, &c2, &c3] {
            by_id.insert(c.id.as_str(), c);
        }
        let ids: Vec<String> = ["c0", "c1", "c2", "c3"]
            .into_iter()
            .map(String::from)
            .collect();
        let poly = chain_loop(&ids, &by_id);
        assert_eq!(poly.len(), 4);
        assert!((poly_area2(&poly).abs() - 100.0).abs() < 1e-6);
    }
}
