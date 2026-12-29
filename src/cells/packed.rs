//! Organic variable-radius circle & polygon circumcircle packing, with optional
//! directional/radial/random size distributions and automatic boundary-only
//! curved-triangle residual pockets for Circle.
use super::clip::{ccw, interior_point};
use super::*;
use std::cmp::Ordering;
use std::collections::BinaryHeap;

const MAX_PACKED_CELLS: usize = 2500;
const MAX_STAR_GRID_CELLS: usize = 24_000;

#[derive(Clone, Copy, Debug)]
struct Disk {
    center: Vec2,
    r: f64,
}

fn rng_for(seed: i32) -> impl FnMut() -> f64 {
    mulberry32((seed as f64 * 2654435761. + 918273645.) as i64 as i32)
}

#[inline]
fn wrap_dx(dx: f64, wrap: Option<f64>) -> f64 {
    let Some(w) = wrap else { return dx };
    let half = 0.5 * w;
    let mut d = (dx + half).rem_euclid(w) - half;
    if d < -half {
        d += w;
    }
    d
}

#[inline]
fn wrap_x(x: f64, wrap: Option<f64>) -> f64 {
    let Some(w) = wrap else { return x };
    let half = 0.5 * w;
    (x + half).rem_euclid(w) - half
}

#[inline]
fn sub2_wrap(a: Vec2, b: Vec2, wrap: Option<f64>) -> Vec2 {
    [wrap_dx(a[0] - b[0], wrap), a[1] - b[1]]
}

#[inline]
fn dist_wrap(a: Vec2, b: Vec2, wrap: Option<f64>) -> f64 {
    let d = sub2_wrap(a, b, wrap);
    d[0].hypot(d[1])
}

#[inline]
fn circumradius_factor(spec: &GridSpec) -> f64 {
    match spec.shape {
        CellShape::Polygon => 1.0 / (PI / spec.sides.clamp(3, 16) as f64).cos(),
        _ => 1.0,
    }
}

struct PackEnv {
    domain: Domain2D,
    outer: Vec<Vec2>,
    has_explicit_outer: bool,
    holes: Vec<Vec<Vec2>>,
    wrap: Option<f64>,
    margin: f64,
    web: f64,
    free_clip: bool,
    dir: GradientDir,
    along: Vec2,
    a_min: f64,
    span_a: f64,
    center: Vec2,
    r_ref: f64,
    edge_fade_ref: f64,
    r_max: f64,
    r_min: f64,
}

impl PackEnv {
    fn new(
        domain: Domain2D,
        outer: Option<&[Vec2]>,
        holes: &[Vec<Vec2>],
        spec: &GridSpec,
        margin: f64,
    ) -> Self {
        let wrap = spec.wrap_width.filter(|&w| w > 1e-3);
        let has_explicit_outer = wrap.is_none() && outer.is_some_and(|o| o.len() >= 3);
        let outer_vec = if has_explicit_outer {
            ccw(outer.unwrap()).into_owned()
        } else {
            let (u0, u1) = if let Some(w) = wrap {
                (-0.5 * w, 0.5 * w)
            } else {
                (domain.u_min, domain.u_max)
            };
            vec![
                [u0, domain.v_min],
                [u1, domain.v_min],
                [u1, domain.v_max],
                [u0, domain.v_max],
            ]
        };
        let eff_domain = if has_explicit_outer {
            bounds(&outer_vec)
        } else if let Some(w) = wrap {
            Domain2D {
                u_min: -0.5 * w,
                u_max: 0.5 * w,
                v_min: domain.v_min,
                v_max: domain.v_max,
            }
        } else {
            domain
        };
        let hole_vecs: Vec<Vec<Vec2>> = holes
            .iter()
            .filter(|h| h.len() >= 3)
            .map(|h| ccw(h).into_owned())
            .collect();

        let factor = circumradius_factor(spec);
        let d_max = spec.size.max(0.4);
        let d_min = spec.min_size.clamp(0.4, d_max);
        let r_max = 0.5 * d_max * factor;
        let r_min = 0.5 * d_min * factor;

        let theta = radians(spec.angle_deg);
        let (sin, cos) = theta.sin_cos();
        let along = [cos, sin];

        let (mut a_lo, mut a_hi) = (f64::INFINITY, f64::NEG_INFINITY);
        for &p in &outer_vec {
            let a = dot2(p, along);
            a_lo = a_lo.min(a);
            a_hi = a_hi.max(a);
        }
        // Inset linear span by margin (and half-radii) so the full [r_min, r_max] range
        // is realized smoothly across the actual playable interior.
        let a_min = a_lo + margin + r_max * 0.6;
        let a_max = (a_hi - margin - r_min * 0.6).max(a_min + 1e-3);
        let span_a = (a_max - a_min).max(1e-3);

        let center = spec.anchor_uv.unwrap_or([
            0.5 * (eff_domain.u_min + eff_domain.u_max),
            0.5 * (eff_domain.v_min + eff_domain.v_max),
        ]);
        let r_end = match spec.gradient_dir {
            GradientDir::RadialIn => r_max,
            _ => r_min,
        };
        let max_corner = outer_vec
            .iter()
            .map(|&p| dist_wrap(p, center, wrap))
            .fold(0.0_f64, f64::max);
        let r_ref = (max_corner - margin - r_end).max(1e-3);

        let mut env = Self {
            domain: eff_domain,
            outer: outer_vec,
            has_explicit_outer,
            holes: hole_vecs,
            wrap,
            margin,
            web: spec.web,
            free_clip: spec.clip == CellClip::Free,
            dir: spec.gradient_dir,
            along,
            a_min,
            span_a,
            center,
            r_ref,
            edge_fade_ref: 1.0,
            r_max,
            r_min,
        };
        env.edge_fade_ref = if spec.edge_fade > 1e-4 {
            spec.edge_fade
        } else {
            let mut max_sdf = 0.0_f64;
            let du = (env.domain.u_max - env.domain.u_min).max(1e-3);
            let dv = (env.domain.v_max - env.domain.v_min).max(1e-3);
            for iy in 1..=9 {
                for ix in 1..=9 {
                    let p = [
                        env.domain.u_min + du * (ix as f64 / 10.0),
                        env.domain.v_min + dv * (iy as f64 / 10.0),
                    ];
                    max_sdf = max_sdf.max(env.boundary_sdf(p));
                }
            }
            (max_sdf - r_max).max(r_max * 2.0).max(1e-3)
        };
        env
    }

    /// Exact signed distance inside the playable region (`> 0` means strictly inside
    /// `outer` inset by `margin` and outside every `hole` outset by `margin`).
    fn boundary_sdf(&self, p: Vec2) -> f64 {
        if !self.has_explicit_outer {
            let d_v = (p[1] - (self.domain.v_min + self.margin))
                .min((self.domain.v_max - self.margin) - p[1]);
            let mut d = if self.wrap.is_some() {
                d_v
            } else {
                let d_u = (p[0] - (self.domain.u_min + self.margin))
                    .min((self.domain.u_max - self.margin) - p[0]);
                d_u.min(d_v)
            };
            for h in &self.holes {
                let dh = dist_to_poly_edges2(h, p);
                let signed = if point_in_poly2(h, p) { -dh } else { dh };
                d = d.min(signed - self.margin);
            }
            return d;
        }
        let d_out = dist_to_poly_edges2(&self.outer, p);
        let mut d = if point_in_poly2(&self.outer, p) {
            d_out - self.margin
        } else {
            -d_out - self.margin
        };
        for h in &self.holes {
            let dh = dist_to_poly_edges2(h, p);
            let signed = if point_in_poly2(h, p) { -dh } else { dh };
            d = d.min(signed - self.margin);
        }
        d
    }

    /// Returns `(boundary_sdf, inward_unit_normal)` pointing away from the closest boundary edge.
    fn boundary_sdf_and_normal(&self, p: Vec2) -> (f64, Vec2) {
        if !self.has_explicit_outer && self.holes.is_empty() {
            let mut best = (p[1] - (self.domain.v_min + self.margin), [0., 1.]);
            let top = ((self.domain.v_max - self.margin) - p[1], [0., -1.]);
            if top.0 < best.0 {
                best = top;
            }
            if self.wrap.is_none() {
                let left = (p[0] - (self.domain.u_min + self.margin), [1., 0.]);
                let right = ((self.domain.u_max - self.margin) - p[0], [-1., 0.]);
                if left.0 < best.0 {
                    best = left;
                }
                if right.0 < best.0 {
                    best = right;
                }
            }
            return best;
        }
        let inside_outer = point_in_poly2(&self.outer, p);
        let mut best_d2 = f64::INFINITY;
        let mut nearest = self.outer[0];
        let mut inward = [0., 1.];
        for (a, b) in edges2(&self.outer) {
            let q = closest_on_segment2(a, b, p);
            let d2 = dist_sq2(p, q);
            if d2 < best_d2 {
                best_d2 = d2;
                nearest = q;
                let e = sub2(b, a);
                let l = len2(e);
                if l > 1e-10 {
                    inward = [-e[1] / l, e[0] / l];
                }
            }
        }
        let d_out = best_d2.sqrt();
        let mut best_sdf = if inside_outer {
            d_out - self.margin
        } else {
            -d_out - self.margin
        };
        let mut best_normal = if d_out > 1e-9 {
            let dir = sub2(p, nearest).map(|v| v / d_out);
            if inside_outer {
                dir
            } else {
                [-dir[0], -dir[1]]
            }
        } else {
            inward
        };
        for h in &self.holes {
            let inside_h = point_in_poly2(h, p);
            let mut hd2 = f64::INFINITY;
            let mut hq = h[0];
            for (a, b) in edges2(h) {
                let q = closest_on_segment2(a, b, p);
                let d2 = dist_sq2(p, q);
                if d2 < hd2 {
                    hd2 = d2;
                    hq = q;
                }
            }
            let hd = hd2.sqrt();
            let hsdf = (if inside_h { -hd } else { hd }) - self.margin;
            if hsdf < best_sdf {
                best_sdf = hsdf;
                if hd > 1e-9 {
                    let dir = sub2(p, hq).map(|v| v / hd);
                    best_normal = if inside_h { [-dir[0], -dir[1]] } else { dir };
                }
            }
        }
        (best_sdf, best_normal)
    }

    /// Spatial target radius at `p` for directional/radial modes; returns `r_max` for `Random`.
    #[inline]
    fn field_radius(&self, p: Vec2) -> f64 {
        match self.dir {
            GradientDir::Linear => {
                let t = ((dot2(p, self.along) - self.a_min) / self.span_a).clamp(0., 1.);
                self.r_max + (self.r_min - self.r_max) * t
            }
            GradientDir::Radial => {
                let t = (dist_wrap(p, self.center, self.wrap) / self.r_ref).clamp(0., 1.);
                self.r_max + (self.r_min - self.r_max) * t
            }
            GradientDir::RadialIn => {
                let t = (dist_wrap(p, self.center, self.wrap) / self.r_ref).clamp(0., 1.);
                self.r_min + (self.r_max - self.r_min) * t
            }
            GradientDir::EdgeFade => {
                let d = self.boundary_sdf(p).max(0.0);
                let t = (d / self.edge_fade_ref).clamp(0., 1.);
                self.r_min + (self.r_max - self.r_min) * t
            }
            GradientDir::Random => self.r_max,
        }
    }

    /// Allowed `(r_lo, r_hi)` bounds at `p` during primary frontier packing.
    #[inline]
    fn local_radius_range(&self, p: Vec2) -> (f64, f64) {
        if self.dir == GradientDir::Random {
            return (self.r_min, self.r_max);
        }
        let f = self.field_radius(p);
        let hi = (f * 1.06).min(self.r_max);
        let lo = (f * 0.50).clamp(self.r_min, hi);
        (lo, hi)
    }

    /// Allowed `(r_lo, r_hi)` bounds for interior gap-filling: interior voids can accept
    /// circles all the way down to `r_min`, while large-side rim pockets preserve the
    /// local gradient scale so residual boundary triangles stay clean.
    #[inline]
    fn gap_fill_radius_range(&self, p: Vec2) -> (f64, f64) {
        if self.dir == GradientDir::Random {
            return (self.r_min, self.r_max);
        }
        let f = self.field_radius(p);
        let hi = (f * 1.06).min(self.r_max);
        let bsdf = self.boundary_sdf(p);
        let lo = if bsdf > f * 0.85 {
            self.r_min
        } else {
            (f * 0.48).clamp(self.r_min, hi)
        };
        (lo, hi)
    }

    /// Effective boundary radius allowance at `p` (`Free` clip permits circles to cross the edge
    /// so downstream clipping trims them cleanly).
    #[inline]
    fn boundary_radius_limit(&self, p: Vec2) -> f64 {
        let sdf = self.boundary_sdf(p);
        if self.free_clip {
            let f = self.field_radius(p);
            if sdf < -0.35 * f {
                return -1.0;
            }
            sdf + 0.45 * f
        } else {
            sdf
        }
    }
}

struct DiskGrid {
    disks: Vec<Disk>,
    u_min: f64,
    v_min: f64,
    inv_cell: f64,
    cols: usize,
    rows: usize,
    wrap: Option<f64>,
    buckets: Vec<Vec<usize>>,
}

impl DiskGrid {
    fn new(env: &PackEnv) -> Self {
        let cell = (2.0 * env.r_max + env.web).max(1.0);
        let inv_cell = 1.0 / cell;
        let span_u = (env.domain.u_max - env.domain.u_min).max(cell);
        let span_v = (env.domain.v_max - env.domain.v_min).max(cell);
        let cols = ((span_u * inv_cell).ceil() as usize).clamp(1, 256);
        let rows = ((span_v * inv_cell).ceil() as usize).clamp(1, 256);
        Self {
            disks: Vec::with_capacity(256),
            u_min: env.domain.u_min,
            v_min: env.domain.v_min,
            inv_cell: cols as f64 / span_u.max(1e-6),
            cols,
            rows,
            wrap: env.wrap,
            buckets: vec![Vec::new(); cols * rows],
        }
    }

    #[inline]
    fn cell_coords(&self, p: Vec2) -> (isize, isize) {
        let x = wrap_x(p[0], self.wrap);
        let gx = ((x - self.u_min) * self.inv_cell).floor() as isize;
        let gy = ((p[1] - self.v_min) * self.inv_cell).floor() as isize;
        (gx, gy)
    }

    #[inline]
    fn bucket_idx(&self, gx: isize, gy: isize) -> Option<usize> {
        if gy < 0 || gy >= self.rows as isize {
            return None;
        }
        let bx = if self.wrap.is_some() {
            gx.rem_euclid(self.cols as isize) as usize
        } else if gx >= 0 && gx < self.cols as isize {
            gx as usize
        } else {
            return None;
        };
        Some(gy as usize * self.cols + bx)
    }

    fn insert(&mut self, mut d: Disk) -> usize {
        d.center[0] = wrap_x(d.center[0], self.wrap);
        let id = self.disks.len();
        self.disks.push(d);
        let (gx, gy) = self.cell_coords(d.center);
        let bx = if self.wrap.is_some() {
            gx.rem_euclid(self.cols as isize) as usize
        } else {
            gx.clamp(0, self.cols as isize - 1) as usize
        };
        let by = gy.clamp(0, self.rows as isize - 1) as usize;
        self.buckets[by * self.cols + bx].push(id);
        id
    }

    /// Maximum legal disk radius centered at `p` respecting boundary and all existing disks
    /// (optionally skipping disk index `skip` during in-place inflation).
    fn clear_radius_skip(&self, p: Vec2, env: &PackEnv, r_floor: f64, skip: Option<usize>) -> f64 {
        let mut best = env.boundary_radius_limit(p);
        if best < r_floor {
            return best;
        }
        let (gx, gy) = self.cell_coords(p);
        let span = ((2.0 * env.r_max + env.web) * self.inv_cell)
            .ceil()
            .max(1.0) as isize;
        let span = span.min(3);
        for dy in -span..=span {
            let ny = gy + dy;
            if ny < 0 || ny >= self.rows as isize {
                continue;
            }
            for dx in -span..=span {
                let Some(bi) = self.bucket_idx(gx + dx, ny) else {
                    continue;
                };
                for &idx in &self.buckets[bi] {
                    if skip == Some(idx) {
                        continue;
                    }
                    let other = self.disks[idx];
                    let avail = dist_wrap(p, other.center, self.wrap) - other.r - env.web;
                    if avail < best {
                        best = avail;
                        if best < r_floor {
                            return best;
                        }
                    }
                }
            }
        }
        best
    }

    #[inline]
    fn clear_radius(&self, p: Vec2, env: &PackEnv, r_floor: f64) -> f64 {
        self.clear_radius_skip(p, env, r_floor, None)
    }

    /// Collect indices of disks within `max_dist` of `p`.
    fn nearby(&self, p: Vec2, max_dist: f64, out: &mut Vec<usize>) {
        out.clear();
        let (gx, gy) = self.cell_coords(p);
        let span = ((max_dist * self.inv_cell).ceil().max(1.0) as isize).min(4);
        let max_d2 = max_dist * max_dist;
        for dy in -span..=span {
            let ny = gy + dy;
            if ny < 0 || ny >= self.rows as isize {
                continue;
            }
            for dx in -span..=span {
                let Some(bi) = self.bucket_idx(gx + dx, ny) else {
                    continue;
                };
                for &idx in &self.buckets[bi] {
                    let d = sub2_wrap(p, self.disks[idx].center, self.wrap);
                    if dot2(d, d) <= max_d2 {
                        out.push(idx);
                    }
                }
            }
        }
    }
}

/// Exact 2-circle intersection points at distances `d1` from `c1` and `d2` from `c2`.
fn tangent_centers(c1: Vec2, d1: f64, c2: Vec2, d2: f64, wrap: Option<f64>) -> Option<[Vec2; 2]> {
    let diff = sub2_wrap(c2, c1, wrap);
    let d = len2(diff);
    if d <= 1e-7 || d > d1 + d2 - 1e-6 || d < (d1 - d2).abs() + 1e-6 {
        return None;
    }
    let x = (d1 * d1 - d2 * d2 + d * d) / (2.0 * d);
    let h2 = d1 * d1 - x * x;
    if h2 <= 1e-10 {
        return None;
    }
    let h = h2.sqrt();
    let ux = diff[0] / d;
    let uy = diff[1] / d;
    let mx = c1[0] + x * ux;
    let my = c1[1] + x * uy;
    Some([
        [wrap_x(mx - h * uy, wrap), my + h * ux],
        [wrap_x(mx + h * uy, wrap), my - h * ux],
    ])
}

#[derive(Clone, Copy)]
struct Cand {
    score: f64,
    seq: u64,
    pos: Vec2,
    r: f64,
}
impl PartialEq for Cand {
    fn eq(&self, other: &Self) -> bool {
        self.seq == other.seq
    }
}
impl Eq for Cand {}
impl PartialOrd for Cand {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Cand {
    fn cmp(&self, other: &Self) -> Ordering {
        self.score
            .total_cmp(&other.score)
            .then_with(|| other.seq.cmp(&self.seq))
    }
}

fn sample_target_r(env: &PackEnv, p: Vec2, rng: &mut impl FnMut() -> f64) -> f64 {
    if env.dir == GradientDir::Random {
        let u = rng();
        env.r_min + (env.r_max - env.r_min) * u.powf(1.5)
    } else {
        let (lo, hi) = env.local_radius_range(p);
        let f = env.field_radius(p);
        let jitter = 0.92 + 0.12 * rng();
        (f * jitter).clamp(lo, hi)
    }
}

#[allow(clippy::too_many_arguments)]
fn push_candidate(
    heap: &mut BinaryHeap<Cand>,
    seq: &mut u64,
    grid: &DiskGrid,
    env: &PackEnv,
    pos: Vec2,
    r_want: f64,
    r_floor_override: Option<f64>,
    rng: &mut impl FnMut() -> f64,
) {
    let pos = [wrap_x(pos[0], env.wrap), pos[1]];
    let (r_lo, r_hi) = if let Some(fl) = r_floor_override {
        (fl, env.r_max)
    } else {
        env.local_radius_range(pos)
    };
    let r_clear = grid.clear_radius(pos, env, r_lo - 1e-6);
    if r_clear < r_lo - 1e-6 {
        return;
    }
    let r = r_clear.min(r_want.clamp(r_lo, r_hi));
    if r < r_lo - 1e-6 {
        return;
    }
    let bsdf = env.boundary_sdf(pos);
    // Slight preference for circles hugging the outer rim cleanly like organic coasters.
    let rim_bonus = if !env.free_clip && (bsdf - r).abs() <= r * 0.25 + 0.3 {
        0.16 * r
    } else {
        0.0
    };
    // In Random mode, mix candidate priority so large, medium, and small bubbles interleave
    // organically throughout the face instead of segregating big center vs small edge.
    let score = if env.dir == GradientDir::Random {
        0.35 * r + 0.65 * env.r_max * rng() + rim_bonus
    } else {
        r + rim_bonus
    };
    *seq += 1;
    heap.push(Cand {
        score,
        seq: *seq,
        pos,
        r,
    });
}

fn emit_frontier_from(
    idx_a: usize,
    grid: &DiskGrid,
    env: &PackEnv,
    heap: &mut BinaryHeap<Cand>,
    seq: &mut u64,
    rng: &mut impl FnMut() -> f64,
    near_buf: &mut Vec<usize>,
) {
    let a = grid.disks[idx_a];
    let local_cap = env.field_radius(a.center).min(env.r_max);
    let search_r = a.r + 2.0 * local_cap + env.r_max + 2.0 * env.web;
    grid.nearby(a.center, search_r, near_buf);
    // Sort by actual surface-to-surface gap so dense small-circle zones always pair with
    // their true immediate neighbors instead of arbitrary distant disks.
    near_buf.sort_by(|&ia, &ib| {
        let da = grid.disks[ia];
        let db = grid.disks[ib];
        let ga = dist_wrap(a.center, da.center, env.wrap) - a.r - da.r;
        let gb = dist_wrap(a.center, db.center, env.wrap) - a.r - db.r;
        ga.total_cmp(&gb)
    });

    // 1. Exact circle-circle tangent candidates with closest placed disks.
    let n_near = near_buf.len().min(14);
    for &idx_b in &near_buf[..n_near] {
        if idx_b == idx_a {
            continue;
        }
        let b = grid.disks[idx_b];
        let mid = [
            wrap_x(
                a.center[0] + 0.5 * sub2_wrap(b.center, a.center, env.wrap)[0],
                env.wrap,
            ),
            0.5 * (a.center[1] + b.center[1]),
        ];
        let trials = if env.dir == GradientDir::Random { 2 } else { 1 };
        for _ in 0..trials {
            let r_est = sample_target_r(env, mid, rng);
            let d1 = a.r + r_est + env.web;
            let d2 = b.r + r_est + env.web;
            let Some(pts) = tangent_centers(a.center, d1, b.center, d2, env.wrap) else {
                continue;
            };
            for raw_p in pts {
                let (r_lo, r_hi) = env.local_radius_range(raw_p);
                let mut r_try = if env.dir == GradientDir::Random {
                    r_est.clamp(r_lo, r_hi)
                } else {
                    sample_target_r(env, raw_p, rng)
                };
                // Refine tangent position with local target radius so it kisses A and B at exact `web`.
                let mut p = raw_p;
                if let Some(refined) = tangent_centers(
                    a.center,
                    a.r + r_try + env.web,
                    b.center,
                    b.r + r_try + env.web,
                    env.wrap,
                ) {
                    p = if dist_wrap(refined[0], raw_p, env.wrap)
                        <= dist_wrap(refined[1], raw_p, env.wrap)
                    {
                        refined[0]
                    } else {
                        refined[1]
                    };
                }
                let r_clear = grid.clear_radius(p, env, r_lo - 1e-6);
                if r_clear >= r_lo - 1e-6 {
                    if r_clear < r_try * 0.99 {
                        r_try = r_clear;
                        // Re-solve tangent position with shrunken radius so gap circles kiss tightly.
                        if let Some(snug) = tangent_centers(
                            a.center,
                            a.r + r_try + env.web,
                            b.center,
                            b.r + r_try + env.web,
                            env.wrap,
                        ) {
                            let sp = if dist_wrap(snug[0], p, env.wrap)
                                <= dist_wrap(snug[1], p, env.wrap)
                            {
                                snug[0]
                            } else {
                                snug[1]
                            };
                            push_candidate(heap, seq, grid, env, sp, r_try, None, rng);
                        }
                    }
                    push_candidate(heap, seq, grid, env, p, r_try, None, rng);
                }
            }
        }
    }

    // 2. Ring tangent candidates around A alone (especially useful for rim-hugging and early seeds).
    let base_ang = rng() * TAU;
    let ring_n = 12usize;
    for k in 0..ring_n {
        let ang = base_ang + (k as f64 + 0.15 * (rng() - 0.5)) * (TAU / ring_n as f64);
        let (s, c) = ang.sin_cos();
        let probe_dist = a.r + env.field_radius(a.center).min(env.r_max) + env.web;
        let guess = [
            wrap_x(a.center[0] + probe_dist * c, env.wrap),
            a.center[1] + probe_dist * s,
        ];
        let r_want = sample_target_r(env, guess, rng);
        let dist_a = a.r + r_want + env.web;
        let mut p = [
            wrap_x(a.center[0] + dist_a * c, env.wrap),
            a.center[1] + dist_a * s,
        ];
        // If near the outer boundary, nudge inward along boundary normal and re-project onto
        // the tangent circle around A so large circles hug the rim cleanly.
        if !env.free_clip {
            let (bsdf, n_in) = env.boundary_sdf_and_normal(p);
            if bsdf > -r_want && bsdf < r_want {
                let shift = r_want - bsdf + 1e-4;
                let nudged = [
                    wrap_x(p[0] + n_in[0] * shift, env.wrap),
                    p[1] + n_in[1] * shift,
                ];
                let v = sub2_wrap(nudged, a.center, env.wrap);
                let vl = len2(v);
                if vl > 1e-6 {
                    p = [
                        wrap_x(a.center[0] + v[0] * (dist_a / vl), env.wrap),
                        a.center[1] + v[1] * (dist_a / vl),
                    ];
                }
            }
        }
        push_candidate(heap, seq, grid, env, p, r_want, None, rng);
    }
}

fn drain_frontier(
    grid: &mut DiskGrid,
    env: &PackEnv,
    heap: &mut BinaryHeap<Cand>,
    seq: &mut u64,
    rng: &mut impl FnMut() -> f64,
    near_buf: &mut Vec<usize>,
    limit: usize,
) {
    let mut pops = 0usize;
    let max_pops = limit * 24;
    while let Some(cand) = heap.pop() {
        pops += 1;
        if grid.disks.len() >= limit || pops > max_pops {
            break;
        }
        let (r_lo, r_hi) = env.local_radius_range(cand.pos);
        let r_clear = grid.clear_radius(cand.pos, env, r_lo - 1e-6);
        if r_clear < r_lo - 1e-6 {
            continue;
        }
        let r_final = r_clear.min(cand.r.clamp(r_lo, r_hi));
        if r_final < r_lo - 1e-6 {
            continue;
        }
        // If the candidate had to shrink significantly since being queued, re-queue at its true
        // radius so larger pending candidates still get placed first.
        if r_final < cand.r * 0.85 {
            *seq += 1;
            heap.push(Cand {
                score: r_final,
                seq: *seq,
                pos: cand.pos,
                r: r_final,
            });
            continue;
        }
        let id = grid.insert(Disk {
            center: cand.pos,
            r: r_final,
        });
        emit_frontier_from(id, grid, env, heap, seq, rng, near_buf);
    }
}

/// Local hill-climb to maximize clearance in an open void.
fn refine_void_center(
    mut p: Vec2,
    grid: &DiskGrid,
    env: &PackEnv,
    r_floor: f64,
    near_buf: &mut Vec<usize>,
) -> (Vec2, f64) {
    let mut best_r = grid.clear_radius(p, env, r_floor);
    if best_r < r_floor {
        return (p, best_r);
    }
    let mut step = (best_r * 0.5).clamp(0.12, env.r_max * 0.45);
    for _ in 0..10 {
        // Find vector pushing away from the single tightest obstacle.
        let (bsdf, mut push) = env.boundary_sdf_and_normal(p);
        let mut tight = if env.free_clip {
            env.boundary_radius_limit(p)
        } else {
            bsdf
        };
        grid.nearby(p, best_r + env.r_max + env.web + step, near_buf);
        for &idx in near_buf.iter() {
            let d = grid.disks[idx];
            let v = sub2_wrap(p, d.center, env.wrap);
            let dist = len2(v);
            let avail = dist - d.r - env.web;
            if avail < tight && dist > 1e-8 {
                tight = avail;
                push = [v[0] / dist, v[1] / dist];
            }
        }
        let cand = [
            wrap_x(p[0] + push[0] * step, env.wrap),
            p[1] + push[1] * step,
        ];
        let cand_r = grid.clear_radius(cand, env, best_r);
        if cand_r > best_r + 1e-4 {
            p = cand;
            best_r = cand_r;
        } else {
            step *= 0.5;
        }
    }
    (p, best_r)
}

/// Targeted triple-circle interior void filler: probes the weighted centroid of every
/// close triple `(A, B, C)` and hill-climbs to the exact maximum inscribed circle.
fn fill_triple_voids(grid: &mut DiskGrid, env: &PackEnv, near_buf: &mut Vec<usize>, limit: usize) {
    if grid.disks.len() < 3 || grid.disks.len() >= limit {
        return;
    }
    let mut voids: Vec<(f64, Vec2)> = Vec::new();
    let n = grid.disks.len();
    let mut nbrs: Vec<usize> = Vec::with_capacity(16);
    for i in 0..n {
        let a = grid.disks[i];
        let search = a.r + 2.0 * env.r_max + 2.0 * env.web;
        grid.nearby(a.center, search, &mut nbrs);
        nbrs.retain(|&idx| idx > i);
        nbrs.sort_by(|&ia, &ib| {
            let da = grid.disks[ia];
            let db = grid.disks[ib];
            let ga = dist_wrap(a.center, da.center, env.wrap) - a.r - da.r;
            let gb = dist_wrap(a.center, db.center, env.wrap) - a.r - db.r;
            ga.total_cmp(&gb)
        });
        let m = nbrs.len().min(8);
        for u in 0..m {
            let b = grid.disks[nbrs[u]];
            for v in (u + 1)..m {
                let c = grid.disks[nbrs[v]];
                let db = sub2_wrap(b.center, a.center, env.wrap);
                let dc = sub2_wrap(c.center, a.center, env.wrap);
                let bc = sub2(dc, db);
                if len2(bc) > b.r + c.r + 2.0 * env.r_max + 2.0 * env.web {
                    continue;
                }
                let mid = [
                    wrap_x(a.center[0] + (db[0] + dc[0]) / 3.0, env.wrap),
                    a.center[1] + (db[1] + dc[1]) / 3.0,
                ];
                let (r_lo, r_hi) = env.gap_fill_radius_range(mid);
                let rc = grid.clear_radius(mid, env, r_lo * 0.4);
                if rc >= r_lo * 0.4 {
                    voids.push((rc.min(r_hi), mid));
                }
            }
        }
    }
    voids.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, raw_p) in voids {
        if grid.disks.len() >= limit {
            break;
        }
        let (r_lo, r_hi) = env.gap_fill_radius_range(raw_p);
        let (p, rc) = refine_void_center(raw_p, grid, env, r_lo * 0.4, near_buf);
        let (r_lo2, r_hi2) = env.gap_fill_radius_range(p);
        let r_final = rc.min(r_hi2.min(r_hi));
        if r_final >= r_lo2 - 1e-6 {
            grid.insert(Disk {
                center: p,
                r: r_final,
            });
        }
    }
}

/// Gently expand placed disks right up to exact `web` / `margin` clearance (respecting the
/// local gradient ceiling) so adjacent circles sit snugly with uniform ribs.
fn inflate_disks(grid: &mut DiskGrid, env: &PackEnv) {
    let n = grid.disks.len();
    for pass in 0..2 {
        let blend = if pass == 0 { 0.65 } else { 1.0 };
        for i in 0..n {
            let d = grid.disks[i];
            let (_, r_hi) = env.local_radius_range(d.center);
            let target_cap = r_hi.min(env.r_max);
            if d.r >= target_cap - 1e-4 {
                continue;
            }
            let avail = grid.clear_radius_skip(d.center, env, d.r, Some(i));
            let next_r = avail.min(target_cap);
            if next_r > d.r + 1e-3 {
                grid.disks[i].r = d.r + blend * (next_r - d.r);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn fill_voids(
    grid: &mut DiskGrid,
    env: &PackEnv,
    heap: &mut BinaryHeap<Cand>,
    seq: &mut u64,
    rng: &mut impl FnMut() -> f64,
    near_buf: &mut Vec<usize>,
    allow_interior_down_to_min: bool,
    expand_frontier: bool,
    limit: usize,
) {
    if grid.disks.len() >= limit {
        return;
    }
    let span_u = (env.domain.u_max - env.domain.u_min).max(1e-3);
    let span_v = (env.domain.v_max - env.domain.v_min).max(1e-3);
    let step = (env.r_min * 0.85).max(span_u.max(span_v) / 80.0).max(0.35);
    let nx = ((span_u / step).ceil() as usize).clamp(4, 80);
    let ny = ((span_v / step).ceil() as usize).clamp(4, 80);
    let du = span_u / nx as f64;
    let dv = span_v / ny as f64;

    let mut seeds: Vec<(f64, Vec2)> = Vec::new();
    for iy in 0..ny {
        for ix in 0..nx {
            let p = [
                wrap_x(
                    env.domain.u_min + (ix as f64 + 0.15 + 0.7 * rng()) * du,
                    env.wrap,
                ),
                env.domain.v_min + (iy as f64 + 0.15 + 0.7 * rng()) * dv,
            ];
            let (r_lo, r_hi) = if allow_interior_down_to_min {
                env.gap_fill_radius_range(p)
            } else {
                env.local_radius_range(p)
            };
            let rc = grid.clear_radius(p, env, r_lo * 0.5);
            if rc >= r_lo * 0.5 {
                seeds.push((rc.min(r_hi), p));
            }
        }
    }
    // Sort largest voids first for cohesive packing.
    seeds.sort_by(|a, b| b.0.total_cmp(&a.0));

    for (_, raw_p) in seeds {
        if grid.disks.len() >= limit {
            break;
        }
        let (r_lo0, _) = if allow_interior_down_to_min {
            env.gap_fill_radius_range(raw_p)
        } else {
            env.local_radius_range(raw_p)
        };
        let (p, rc) = refine_void_center(raw_p, grid, env, r_lo0 * 0.5, near_buf);
        let (r_lo, r_hi) = if allow_interior_down_to_min {
            env.gap_fill_radius_range(p)
        } else {
            env.local_radius_range(p)
        };
        if rc < r_lo - 1e-6 {
            continue;
        }
        let r_want = if allow_interior_down_to_min {
            rc.min(r_hi)
        } else {
            sample_target_r(env, p, rng).min(rc)
        };
        let r_final = r_want.clamp(r_lo, r_hi).min(rc);
        if r_final < r_lo - 1e-6 {
            continue;
        }
        let id = grid.insert(Disk {
            center: p,
            r: r_final,
        });
        if expand_frontier {
            emit_frontier_from(id, grid, env, heap, seq, rng, near_buf);
            drain_frontier(grid, env, heap, seq, rng, near_buf, limit);
        }
    }
}

fn seed_initial_candidates(
    grid: &DiskGrid,
    env: &PackEnv,
    rng: &mut impl FnMut() -> f64,
) -> Option<(Vec2, f64)> {
    let mut best: Option<(f64, Vec2, f64)> = None;
    let mut consider = |p: Vec2, bonus: f64, noise: f64| {
        let (r_lo, r_hi) = env.local_radius_range(p);
        let rc = grid.clear_radius(p, env, r_lo - 1e-6);
        if rc < r_lo - 1e-6 {
            return;
        }
        let r = rc.min(r_hi);
        let score = r + bonus + 0.04 * env.r_max * noise;
        if best.is_none_or(|(bs, _, _)| score > bs) {
            best = Some((score, p, r));
        }
    };

    // 1. Rim-hugging probes along the outer boundary (inward by local target radius).
    if env.has_explicit_outer {
        let mut accum = 0.0;
        let sample_step = (env.r_max * 0.6).max(1.0);
        for (a, b) in edges2(&env.outer) {
            let e = sub2(b, a);
            let l = len2(e);
            if l < 1e-6 {
                continue;
            }
            let n_in = [-e[1] / l, e[0] / l];
            let mut t = accum;
            while t < l {
                let q = [a[0] + e[0] * (t / l), a[1] + e[1] * (t / l)];
                let r_est = env.field_radius(q);
                let p = [
                    q[0] + n_in[0] * (env.margin + r_est),
                    q[1] + n_in[1] * (env.margin + r_est),
                ];
                let noise = rng();
                consider(p, 0.15 * env.r_max, noise);
                t += sample_step;
            }
            accum = t - l;
        }
    }

    // 2. Interior probe grid (essential for Radial center seed, EdgeFade interior, and non-rim faces).
    if matches!(env.dir, GradientDir::Radial | GradientDir::EdgeFade) {
        let noise = rng();
        consider(env.center, 0.25 * env.r_max, noise);
    }
    let span_u = (env.domain.u_max - env.domain.u_min).max(1e-3);
    let span_v = (env.domain.v_max - env.domain.v_min).max(1e-3);
    let nx = 16usize;
    let ny = 16usize;
    for iy in 0..ny {
        for ix in 0..nx {
            let p = [
                wrap_x(
                    env.domain.u_min + (ix as f64 + 0.2 + 0.6 * rng()) * (span_u / nx as f64),
                    env.wrap,
                ),
                env.domain.v_min + (iy as f64 + 0.2 + 0.6 * rng()) * (span_v / ny as f64),
            ];
            let noise = rng();
            consider(p, 0.0, noise);
        }
    }

    best.map(|(_, p, r)| (p, r))
}

// ---------------------------------------------------------------------------
// Residual curved-triangle gap pockets (`gap_holes: Star` in Circle Packed)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Obs {
    Boundary,
    Circle(usize),
}

/// Fast grid SDF evaluation: check nearby circles first and skip expensive polygon
/// boundary distance when deeply buried inside an expanded circle.
fn eval_residual_sdf_fast(p: Vec2, grid: &DiskGrid, env: &PackEnv, skip_below: f64) -> f64 {
    let mut best = f64::INFINITY;
    let (gx, gy) = grid.cell_coords(p);
    let span = ((2.0 * env.r_max + env.web) * grid.inv_cell)
        .ceil()
        .max(1.0) as isize;
    let span = span.min(3);
    for dy in -span..=span {
        let ny = gy + dy;
        if ny < 0 || ny >= grid.rows as isize {
            continue;
        }
        for dx in -span..=span {
            let Some(bi) = grid.bucket_idx(gx + dx, ny) else {
                continue;
            };
            for &idx in &grid.buckets[bi] {
                let d = grid.disks[idx];
                let val = dist_wrap(p, d.center, grid.wrap) - (d.r + env.web);
                if val < best {
                    best = val;
                    if best <= skip_below {
                        return best;
                    }
                }
            }
        }
    }
    best.min(env.boundary_sdf(p))
}

fn eval_residual_sdf(p: Vec2, grid: &DiskGrid, env: &PackEnv) -> (f64, Obs) {
    let mut best = env.boundary_sdf(p);
    let mut obs = Obs::Boundary;
    let (gx, gy) = grid.cell_coords(p);
    let span = ((2.0 * env.r_max + env.web) * grid.inv_cell)
        .ceil()
        .max(1.0) as isize;
    let span = span.min(3);
    for dy in -span..=span {
        let ny = gy + dy;
        if ny < 0 || ny >= grid.rows as isize {
            continue;
        }
        for dx in -span..=span {
            let Some(bi) = grid.bucket_idx(gx + dx, ny) else {
                continue;
            };
            for &idx in &grid.buckets[bi] {
                let d = grid.disks[idx];
                let val = dist_wrap(p, d.center, grid.wrap) - (d.r + env.web);
                if val < best {
                    best = val;
                    obs = Obs::Circle(idx);
                }
            }
        }
    }
    (best, obs)
}

#[inline]
fn angle_from(c: Vec2, p: Vec2, wrap: Option<f64>) -> f64 {
    let d = sub2_wrap(p, c, wrap);
    d[1].atan2(d[0])
}

#[inline]
fn cw_sweep(start: f64, end: f64) -> f64 {
    let mut d = (end - start).rem_euclid(TAU);
    if d > 0.0 {
        d -= TAU;
    }
    d
}

/// Extract closed CCW loops of the `sdf == 0` isocontour (around `sdf > 0` pockets) via
/// unambiguous marching squares.
fn marching_squares_loops(
    vals: &[f64],
    nx: usize,
    ny: usize,
    x0: f64,
    y0: f64,
    dx: f64,
    dy: f64,
) -> Vec<Vec<Vec2>> {
    // Directed edge segments oriented so the positive pocket interior lies to the LEFT (CCW).
    // Edge key encodes (edge_kind: 0=horizontal, 1=vertical, ix, iy).
    type EdgeKey = (u8, usize, usize);
    let mut segs: Vec<(EdgeKey, EdgeKey, Vec2, Vec2)> = Vec::new();
    let interp = |v0: f64, v1: f64| -> f64 {
        let denom = v0 - v1;
        if denom.abs() < 1e-12 {
            0.5
        } else {
            (v0 / denom).clamp(0.0, 1.0)
        }
    };

    for iy in 0..ny - 1 {
        let y_bot = y0 + iy as f64 * dy;
        let y_top = y_bot + dy;
        for ix in 0..nx - 1 {
            let x_l = x0 + ix as f64 * dx;
            let x_r = x_l + dx;
            // Corners: 0=BL, 1=BR, 2=TR, 3=TL.
            let v0 = vals[iy * nx + ix];
            let v1 = vals[iy * nx + (ix + 1)];
            let v2 = vals[(iy + 1) * nx + (ix + 1)];
            let v3 = vals[(iy + 1) * nx + ix];
            let mask = ((v0 > 0.0) as u8)
                | (((v1 > 0.0) as u8) << 1)
                | (((v2 > 0.0) as u8) << 2)
                | (((v3 > 0.0) as u8) << 3);
            if mask == 0 || mask == 15 {
                continue;
            }
            // Edge midpoints:
            // 0 = bottom (BL-BR), 1 = right (BR-TR), 2 = top (TL-TR), 3 = left (BL-TL).
            let e_pt = |e: u8| -> ((u8, usize, usize), Vec2) {
                match e {
                    0 => ((0, ix, iy), [x_l + interp(v0, v1) * dx, y_bot]),
                    1 => ((1, ix + 1, iy), [x_r, y_bot + interp(v1, v2) * dy]),
                    2 => ((0, ix, iy + 1), [x_l + interp(v3, v2) * dx, y_top]),
                    _ => ((1, ix, iy), [x_l, y_bot + interp(v0, v3) * dy]),
                }
            };
            // Each pair (from_edge, to_edge) keeps `sdf > 0` on the LEFT of from -> to (CCW).
            let center_pos = 0.25 * (v0 + v1 + v2 + v3) > 0.0;
            let pairs: &[(u8, u8)] = match mask {
                1 => &[(0, 3)],
                2 => &[(1, 0)],
                3 => &[(1, 3)],
                4 => &[(2, 1)],
                5 => {
                    if center_pos {
                        &[(2, 3), (0, 1)]
                    } else {
                        &[(0, 3), (2, 1)]
                    }
                }
                6 => &[(2, 0)],
                7 => &[(2, 3)],
                8 => &[(3, 2)],
                9 => &[(0, 2)],
                10 => {
                    if center_pos {
                        &[(3, 0), (1, 2)]
                    } else {
                        &[(1, 0), (3, 2)]
                    }
                }
                11 => &[(1, 2)],
                12 => &[(3, 1)],
                13 => &[(0, 1)],
                14 => &[(3, 0)],
                _ => &[],
            };
            for &(ea, eb) in pairs {
                let (ka, pa) = e_pt(ea);
                let (kb, pb) = e_pt(eb);
                segs.push((ka, kb, pa, pb));
            }
        }
    }

    if segs.is_empty() {
        return vec![];
    }
    use std::collections::HashMap;
    let mut next_map: HashMap<(u8, usize, usize), usize> = HashMap::with_capacity(segs.len());
    for (i, &(ka, _, _, _)) in segs.iter().enumerate() {
        next_map.insert(ka, i);
    }
    let mut visited = vec![false; segs.len()];
    let mut loops = Vec::new();
    for start in 0..segs.len() {
        if visited[start] {
            continue;
        }
        let mut pts = Vec::new();
        let mut cur = start;
        let mut closed = false;
        while !visited[cur] {
            visited[cur] = true;
            let (_, kb, pa, _) = segs[cur];
            if pts.last().is_none_or(|&prev| dist_sq2(prev, pa) > 1e-10) {
                pts.push(pa);
            }
            if let Some(&nxt) = next_map.get(&kb) {
                if nxt == start {
                    closed = true;
                    break;
                }
                cur = nxt;
            } else {
                break;
            }
        }
        if closed && pts.len() >= 3 {
            if dist_sq2(pts[0], *pts.last().unwrap()) <= 1e-10 {
                pts.pop();
            }
            if pts.len() >= 3 && poly_area2(&pts) > 0.0 {
                loops.push(pts);
            }
        }
    }
    loops
}

/// Exact transition corner where `obs_a` meets `obs_b` near `p_raw`.
fn sharpen_corner(
    obs_a: Obs,
    obs_b: Obs,
    p_raw: Vec2,
    h: f64,
    grid: &DiskGrid,
    env: &PackEnv,
) -> Vec2 {
    let max_shift = 2.6 * h;
    match (obs_a, obs_b) {
        (Obs::Circle(i), Obs::Circle(j)) if i != j => {
            let da = grid.disks[i];
            let db = grid.disks[j];
            if let Some(pts) = tangent_centers(
                da.center,
                da.r + env.web,
                db.center,
                db.r + env.web,
                grid.wrap,
            ) {
                let best =
                    if dist_wrap(pts[0], p_raw, grid.wrap) <= dist_wrap(pts[1], p_raw, grid.wrap) {
                        pts[0]
                    } else {
                        pts[1]
                    };
                if dist_wrap(best, p_raw, grid.wrap) <= max_shift {
                    return best;
                }
            }
            p_raw
        }
        (Obs::Circle(i), Obs::Boundary) | (Obs::Boundary, Obs::Circle(i)) => {
            let d = grid.disks[i];
            let rad = d.r + env.web;
            if rad <= 1e-4 {
                return p_raw;
            }
            let a_mid = angle_from(d.center, p_raw, grid.wrap);
            let span = (2.2 * h / rad).min(0.6);
            let pt_at = |a: f64| -> Vec2 {
                let (s, c) = a.sin_cos();
                [
                    wrap_x(d.center[0] + rad * c, grid.wrap),
                    d.center[1] + rad * s,
                ]
            };
            // Find sign change of `boundary_sdf` along the circle arc near `a_mid`.
            let steps = 8;
            let mut bracket: Option<(f64, f64, f64)> = None;
            let mut prev_a = a_mid - span;
            let mut prev_f = env.boundary_sdf(pt_at(prev_a));
            for k in 1..=steps {
                let cur_a = a_mid - span + (2.0 * span) * (k as f64 / steps as f64);
                let cur_f = env.boundary_sdf(pt_at(cur_a));
                if (prev_f <= 0.0) != (cur_f <= 0.0) {
                    let mid_a = 0.5 * (prev_a + cur_a);
                    let dist_mid = (mid_a - a_mid).abs();
                    if bracket.is_none_or(|(_, _, bd)| dist_mid < bd) {
                        bracket = Some((prev_a, cur_a, dist_mid));
                    }
                }
                prev_a = cur_a;
                prev_f = cur_f;
            }
            if let Some((mut lo, mut hi, _)) = bracket {
                let f_lo = env.boundary_sdf(pt_at(lo));
                for _ in 0..16 {
                    let mid = 0.5 * (lo + hi);
                    let f_mid = env.boundary_sdf(pt_at(mid));
                    if (f_lo <= 0.0) == (f_mid <= 0.0) {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                let solved = pt_at(0.5 * (lo + hi));
                if dist_wrap(solved, p_raw, grid.wrap) <= max_shift {
                    return solved;
                }
            }
            p_raw
        }
        _ => p_raw,
    }
}

/// Remove nearly collinear intermediate points along a boundary polyline run.
fn simplify_polyline(pts: &[Vec2], tol: f64) -> Vec<Vec2> {
    if pts.len() <= 2 {
        return pts.to_vec();
    }
    let mut out = Vec::with_capacity(pts.len());
    out.push(pts[0]);
    for i in 1..pts.len() - 1 {
        let a = *out.last().unwrap();
        let b = pts[i];
        let c = pts[i + 1];
        if dist_sq2(a, b) < 1e-6 {
            continue;
        }
        let ab = sub2(b, a);
        let ac = sub2(c, a);
        let ac_len = len2(ac);
        let dev = if ac_len > 1e-9 {
            (ab[0] * ac[1] - ab[1] * ac[0]).abs() / ac_len
        } else {
            len2(ab)
        };
        if dev > tol {
            out.push(b);
        }
    }
    let last = *pts.last().unwrap();
    if out.last().is_none_or(|&q| dist_sq2(q, last) > 1e-6) {
        out.push(last);
    }
    out
}

fn segments_cross(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> bool {
    let cross =
        |p: Vec2, q: Vec2, r: Vec2| (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
    let d1 = cross(a, b, c);
    let d2 = cross(a, b, d);
    let d3 = cross(c, d, a);
    let d4 = cross(c, d, b);
    ((d1 > 1e-7 && d2 < -1e-7) || (d1 < -1e-7 && d2 > 1e-7))
        && ((d3 > 1e-7 && d4 < -1e-7) || (d3 < -1e-7 && d4 > 1e-7))
}

fn has_self_intersection(poly: &[Vec2]) -> bool {
    let n = poly.len();
    if n < 4 {
        return false;
    }
    for i in 0..n {
        let a = poly[i];
        let b = poly[(i + 1) % n];
        for j in (i + 2)..n {
            if i == 0 && j == n - 1 {
                continue;
            }
            if segments_cross(a, b, poly[j], poly[(j + 1) % n]) {
                return true;
            }
        }
    }
    false
}

/// Unwrap loop coordinates continuously around `ref_x` when working on a wrapped cylinder.
fn unwrap_loop_x(pts: &mut [Vec2], ref_x: f64, wrap: Option<f64>) {
    let Some(w) = wrap else { return };
    for p in pts {
        p[0] = ref_x + wrap_dx(p[0] - ref_x, Some(w));
    }
}

fn extract_boundary_pockets(
    grid: &DiskGrid,
    env: &PackEnv,
    max_extra: usize,
) -> Vec<CellCandidate> {
    if grid.disks.is_empty() || max_extra == 0 {
        return vec![];
    }
    let min_inradius = (0.42 * env.web).max(0.45).min(0.60 * env.r_max);
    let min_area = (0.45 * env.web * env.web).max(0.70);
    // Only form rim triangles next to genuinely large circles (never awkward teeth
    // wedged between tiny rim circles in small-size zones).
    let grad_floor = if env.r_max > env.r_min + 1e-3 {
        env.r_min + 0.30 * (env.r_max - env.r_min)
    } else {
        0.0
    };
    let min_large_r = (1.75 * env.web).max(grad_floor);

    let pad = if env.wrap.is_some() {
        0.0
    } else {
        env.margin * 0.5
    };
    let u0 = env.domain.u_min + pad;
    let u1 = env.domain.u_max - pad;
    let v0 = env.domain.v_min + env.margin * 0.5;
    let v1 = env.domain.v_max - env.margin * 0.5;
    let span_u = u1 - u0;
    let span_v = v1 - v0;
    if span_u <= min_inradius * 2.0 || span_v <= min_inradius * 2.0 {
        return vec![];
    }

    // Choose grid step fine enough to resolve curved triangles while bounding total cells.
    let area_box = span_u * span_v;
    let h_cap = (area_box / MAX_STAR_GRID_CELLS as f64).sqrt();
    let h = (min_inradius * 0.42).max(h_cap).clamp(0.12, 2.0);
    let nx = ((span_u / h).ceil() as usize + 1).clamp(8, 300);
    let ny = ((span_v / h).ceil() as usize + 1).clamp(8, 300);
    let dx = span_u / (nx - 1) as f64;
    let dy = span_v / (ny - 1) as f64;
    let h_eff = dx.max(dy);

    let mut vals = vec![-1.0_f64; nx * ny];
    let skip_below = -2.2 * h_eff;
    for iy in 0..ny {
        let y = v0 + iy as f64 * dy;
        for ix in 0..nx {
            let x = u0 + ix as f64 * dx;
            vals[iy * nx + ix] = eval_residual_sdf_fast([x, y], grid, env, skip_below);
        }
    }

    let raw_loops = marching_squares_loops(&vals, nx, ny, u0, v0, dx, dy);
    let mut pockets = Vec::new();

    for raw in raw_loops {
        if pockets.len() >= max_extra {
            break;
        }
        if poly_area2(&raw) < min_area * 0.6 {
            continue;
        }
        // Measure peak interior inradius from grid samples inside this loop's bbox.
        let lb = bounds(&raw);
        let ix0 = (((lb.u_min - u0) / dx).floor() as isize).clamp(0, (nx - 1) as isize) as usize;
        let ix1 = (((lb.u_max - u0) / dx).ceil() as isize).clamp(0, (nx - 1) as isize) as usize;
        let iy0 = (((lb.v_min - v0) / dy).floor() as isize).clamp(0, (ny - 1) as isize) as usize;
        let iy1 = (((lb.v_max - v0) / dy).ceil() as isize).clamp(0, (ny - 1) as isize) as usize;
        let mut peak = 0.0_f64;
        let mut peak_pt = interior_point(&raw);
        for iy in iy0..=iy1 {
            let y = v0 + iy as f64 * dy;
            for ix in ix0..=ix1 {
                let v = vals[iy * nx + ix];
                if v > peak {
                    let pt = [u0 + ix as f64 * dx, y];
                    if point_in_poly2(&raw, pt) {
                        peak = v;
                        peak_pt = pt;
                    }
                }
            }
        }
        let center_sdf = eval_residual_sdf(peak_pt, grid, env).0;
        if center_sdf > peak {
            peak = center_sdf;
        }
        if peak < min_inradius {
            continue;
        }
        // Skip pockets crossing the wrap seam duplicate zone.
        if let Some(w) = env.wrap
            && (peak_pt[0] < -0.5 * w - 1e-6 || peak_pt[0] >= 0.5 * w - 1e-6)
        {
            continue;
        }

        // Tag each contour point with its nearest active obstacle.
        let mut runs: Vec<(Obs, Vec<Vec2>)> = Vec::new();
        for &p in &raw {
            let (_, obs) = eval_residual_sdf(p, grid, env);
            if let Some(last) = runs.last_mut()
                && last.0 == obs
            {
                last.1.push(p);
            } else {
                runs.push((obs, vec![p]));
            }
        }
        if runs.len() >= 2 && runs.first().unwrap().0 == runs.last().unwrap().0 {
            let tail = runs.pop().unwrap().1;
            let mut merged = tail;
            merged.extend_from_slice(&runs[0].1);
            runs[0].1 = merged;
        }
        // Filter out single-point obstacle noise flicker between identical neighbors.
        if runs.len() >= 3 {
            let mut cleaned: Vec<(Obs, Vec<Vec2>)> = Vec::with_capacity(runs.len());
            for run in runs {
                if run.1.len() == 1
                    && let Some(prev) = cleaned.last_mut()
                {
                    let p = run.1[0];
                    let near_prev = match prev.0 {
                        Obs::Boundary => env.boundary_sdf(p).abs() <= 0.35 * h_eff,
                        Obs::Circle(ci) => {
                            let d = grid.disks[ci];
                            (dist_wrap(p, d.center, grid.wrap) - (d.r + env.web)).abs()
                                <= 0.35 * h_eff
                        }
                    };
                    if near_prev {
                        prev.1.push(p);
                        continue;
                    }
                }
                if let Some(prev) = cleaned.last_mut()
                    && prev.0 == run.0
                {
                    prev.1.extend(run.1);
                } else {
                    cleaned.push(run);
                }
            }
            if cleaned.len() >= 2 && cleaned.first().unwrap().0 == cleaned.last().unwrap().0 {
                let tail = cleaned.pop().unwrap().1;
                let mut merged = tail;
                merged.extend_from_slice(&cleaned[0].1);
                cleaned[0].1 = merged;
            }
            runs = cleaned;
        }
        // Strictly clean curved-triangle boundary pockets:
        // - 2 large circles + 1 outer boundary segment/arc (typical circular/straight rim triangle)
        // - 1 large circle + 1 bent outer boundary (sharp polygon/rectangle corner)
        // Never emit 4+-sided irregular teeth or pockets wedged between small rim circles.
        let mut bound_runs = 0usize;
        let mut circle_runs = 0usize;
        let mut all_large_circles = true;
        for &(obs, _) in &runs {
            match obs {
                Obs::Boundary => bound_runs += 1,
                Obs::Circle(ci) => {
                    circle_runs += 1;
                    if grid.disks[ci].r < min_large_r {
                        all_large_circles = false;
                    }
                }
            }
        }
        if bound_runs != 1 || !(1..=2).contains(&circle_runs) || !all_large_circles {
            continue;
        }

        // Compute exact corner vertex at every transition `runs[k-1] -> runs[k]`.
        let m = runs.len();
        let mut corners = Vec::with_capacity(m);
        for k in 0..m {
            let prev = &runs[(k + m - 1) % m];
            let curr = &runs[k];
            let p_raw = [
                0.5 * (prev.1.last().unwrap()[0] + curr.1[0][0]),
                0.5 * (prev.1.last().unwrap()[1] + curr.1[0][1]),
            ];
            corners.push(sharpen_corner(prev.0, curr.0, p_raw, h_eff, grid, env));
        }

        // Build exact DXF `arc_outline` (concave bulges on circle sides, straight/smooth polyline
        // on boundary sides) and sampled `vertices` for clipping and checks.
        let mut arc_outline: Vec<(Vec2, f64)> = Vec::new();
        let mut vertices: Vec<Vec2> = Vec::new();
        let mut ok = true;

        for k in 0..m {
            let v_start = corners[k];
            let v_end = corners[(k + 1) % m];
            if dist_wrap(v_start, v_end, grid.wrap) < 0.04 {
                continue;
            }
            match runs[k].0 {
                Obs::Circle(ci) => {
                    let d = grid.disks[ci];
                    let rad = d.r + env.web;
                    let a0 = angle_from(d.center, v_start, grid.wrap);
                    let a1 = angle_from(d.center, v_end, grid.wrap);
                    let sweep = cw_sweep(a0, a1);
                    if sweep >= -1e-4 || sweep.abs() >= PI * 0.98 {
                        ok = false;
                        break;
                    }
                    let bulge = (sweep * 0.25).tan();
                    if !bulge.is_finite() {
                        ok = false;
                        break;
                    }
                    arc_outline.push((v_start, bulge));
                    let steps = ((sweep.abs() / (PI / 12.0)).ceil() as usize).clamp(2, 20);
                    for s_idx in 0..steps {
                        let a = a0 + sweep * (s_idx as f64 / steps as f64);
                        let (sn, cs) = a.sin_cos();
                        let pt = [
                            wrap_x(d.center[0] + rad * cs, grid.wrap),
                            d.center[1] + rad * sn,
                        ];
                        if vertices.last().is_none_or(|&q| dist_sq2(q, pt) > 1e-8) {
                            vertices.push(pt);
                        }
                    }
                }
                Obs::Boundary => {
                    let mut chain = Vec::with_capacity(runs[k].1.len() + 2);
                    chain.push(v_start);
                    for &pt in &runs[k].1 {
                        if dist_wrap(pt, v_start, grid.wrap) > 0.25 * h_eff
                            && dist_wrap(pt, v_end, grid.wrap) > 0.25 * h_eff
                        {
                            // Project onto exact `boundary_sdf == 0` along boundary normal.
                            let (bsdf, n_in) = env.boundary_sdf_and_normal(pt);
                            let proj = [
                                wrap_x(pt[0] - n_in[0] * bsdf, grid.wrap),
                                pt[1] - n_in[1] * bsdf,
                            ];
                            chain.push(proj);
                        }
                    }
                    chain.push(v_end);
                    let simp = simplify_polyline(&chain, 0.015);
                    for &pt in &simp[..simp.len() - 1] {
                        arc_outline.push((pt, 0.0));
                        if vertices.last().is_none_or(|&q| dist_sq2(q, pt) > 1e-8) {
                            vertices.push(pt);
                        }
                    }
                }
            }
        }
        if !ok || arc_outline.len() < 3 || vertices.len() < 3 {
            continue;
        }
        if env.wrap.is_some() {
            unwrap_loop_x(&mut vertices, peak_pt[0], env.wrap);
            for (p, _) in &mut arc_outline {
                p[0] = peak_pt[0] + wrap_dx(p[0] - peak_pt[0], env.wrap);
            }
        }
        if dist_sq2(vertices[0], *vertices.last().unwrap()) <= 1e-8 {
            vertices.pop();
        }
        if vertices.len() < 3 || poly_area2(&vertices) < min_area {
            continue;
        }
        if has_self_intersection(&vertices) {
            continue;
        }
        // Safety verification: every sampled point must respect boundary margin and web to circles.
        let tol = 0.04;
        let all_safe = vertices.iter().all(|&q| {
            let (s, _) = eval_residual_sdf(q, grid, env);
            s >= -tol
        });
        if !all_safe {
            continue;
        }
        let outer_radius = radius_sq(&vertices, peak_pt).sqrt();
        // Reject skinny ribbon-like crevices whose span vastly exceeds their inscribed radius.
        if outer_radius > peak * 3.5 {
            continue;
        }
        let cell = CellCandidate {
            kind: CellKind::FreePoly,
            center: peak_pt,
            diameter: 2.0 * peak,
            outer_radius,
            vertices,
            arc_outline,
            ..Default::default()
        };
        if cell_area(&cell) < min_area {
            continue;
        }
        pockets.push(cell);
    }
    pockets
}

fn build_packed_cell(disk: Disk, spec: &GridSpec, factor: f64) -> CellCandidate {
    let d = 2.0 * disk.r / factor;
    if spec.shape == CellShape::Circle {
        CellCandidate {
            kind: CellKind::Circle,
            center: disk.center,
            diameter: d,
            outer_radius: disk.r,
            check_points: circle_check_points(disk.center, disk.r, 8),
            ..Default::default()
        }
    } else {
        build_single_cell(disk.center, &GridSpec { size: d, ..*spec }, false)
    }
}

pub(super) fn generate(domain: Domain2D, spec: &GridSpec, margin: f64) -> Vec<CellCandidate> {
    generate_bounded(domain, &[], &[], spec, margin)
}

pub fn generate_bounded(
    domain: Domain2D,
    outer: &[Vec2],
    holes: &[Vec<Vec2>],
    spec: &GridSpec,
    margin: f64,
) -> Vec<CellCandidate> {
    let width = domain.u_max - domain.u_min;
    let height = domain.v_max - domain.v_min;
    if width <= 0.0 || height <= 0.0 {
        return vec![];
    }
    let env = PackEnv::new(
        domain,
        if outer.len() >= 3 { Some(outer) } else { None },
        holes,
        spec,
        margin,
    );
    let mut rng = rng_for(spec.seed);
    let mut grid = DiskGrid::new(&env);
    let mut heap: BinaryHeap<Cand> = BinaryHeap::new();
    let mut seq = 0u64;
    let mut near_buf: Vec<usize> = Vec::with_capacity(32);

    // Phase 1: Seed initial large bubble and expand tangent frontier.
    if let Some((seed_pos, seed_r)) = seed_initial_candidates(&grid, &env, &mut rng) {
        let id = grid.insert(Disk {
            center: seed_pos,
            r: seed_r,
        });
        emit_frontier_from(
            id,
            &grid,
            &env,
            &mut heap,
            &mut seq,
            &mut rng,
            &mut near_buf,
        );
        drain_frontier(
            &mut grid,
            &env,
            &mut heap,
            &mut seq,
            &mut rng,
            &mut near_buf,
            MAX_PACKED_CELLS,
        );
    }

    // Phase 2: Multi-pass void filler (reaches behind holes, tight corners, and every interior gap).
    fill_voids(
        &mut grid,
        &env,
        &mut heap,
        &mut seq,
        &mut rng,
        &mut near_buf,
        false,
        true,
        MAX_PACKED_CELLS,
    );
    fill_triple_voids(&mut grid, &env, &mut near_buf, MAX_PACKED_CELLS);
    fill_voids(
        &mut grid,
        &env,
        &mut heap,
        &mut seq,
        &mut rng,
        &mut near_buf,
        true,
        true,
        MAX_PACKED_CELLS,
    );
    fill_triple_voids(&mut grid, &env, &mut near_buf, MAX_PACKED_CELLS);
    // Phase 3: Gentle radius inflation closes residual slack so walls sit right at `web`.
    inflate_disks(&mut grid, &env);

    let factor = circumradius_factor(spec);
    let mut cells: Vec<CellCandidate> = grid
        .disks
        .iter()
        .copied()
        .map(|d| build_packed_cell(d, spec, factor))
        .collect();

    // Automatic boundary-only curved-triangle residual pockets for Circle (disabled in Whole clip).
    if spec.shape == CellShape::Circle && spec.clip != CellClip::Whole {
        let remaining = MAX_PACKED_CELLS.saturating_sub(cells.len());
        let pockets = extract_boundary_pockets(&grid, &env, remaining);
        cells.extend(pockets);
    }

    cells
}

#[cfg(test)]
mod tests {
    use super::*;

    fn disk_polygon(radius: f64, sides: usize) -> Vec<Vec2> {
        (0..sides)
            .map(|i| {
                let (s, c) = (i as f64 * TAU / sides as f64).sin_cos();
                [radius * c, radius * s]
            })
            .collect()
    }

    #[test]
    fn circle_packed_linear_on_disk_maintains_web_margin_and_size_gradient() {
        let outer = disk_polygon(30.0, 72);
        let domain = bounds(&outer);
        let spec = GridSpec {
            shape: CellShape::Circle,
            dot_grid: DotGrid::Packed,
            gradient_dir: GradientDir::Linear,
            size: 12.0,
            min_size: 2.0,
            web: 1.5,
            angle_deg: 180.0, // Large on right (+X), small on left (-X)
            seed: 7,
            clip: CellClip::Whole,
            ..Default::default()
        };
        let cells = generate_bounded(domain, &outer, &[], &spec, 1.5);
        assert!(
            cells.len() >= 35,
            "expected dense packing, got {}",
            cells.len()
        );

        let mut min_gap = f64::INFINITY;
        let mut right_sum = 0.0;
        let mut right_n = 0usize;
        let mut left_sum = 0.0;
        let mut left_n = 0usize;
        for (i, a) in cells.iter().enumerate() {
            assert_eq!(a.kind, CellKind::Circle);
            assert!(a.diameter >= spec.min_size - 1e-6);
            assert!(a.diameter <= spec.size + 1e-6);
            // Every circle stays strictly inside the disk rim minus margin.
            assert!(
                len2(a.center) + a.outer_radius <= 30.0 - 1.5 + 0.05,
                "circle exceeded disk rim: center={:?}, r={}",
                a.center,
                a.outer_radius
            );
            if a.center[0] > 8.0 {
                right_sum += a.diameter;
                right_n += 1;
            } else if a.center[0] < -8.0 {
                left_sum += a.diameter;
                left_n += 1;
            }
            for b in &cells[i + 1..] {
                let gap = len2(sub2(a.center, b.center)) - (a.outer_radius + b.outer_radius);
                min_gap = min_gap.min(gap);
            }
        }
        assert!(
            min_gap >= spec.web - 1e-5,
            "expected web >= {}, got {min_gap}",
            spec.web
        );
        assert!(right_n >= 3 && left_n >= 10);
        let right_avg = right_sum / right_n as f64;
        let left_avg = left_sum / left_n as f64;
        assert!(
            right_avg > left_avg * 1.8,
            "expected strong linear gradient: right_avg={right_avg}, left_avg={left_avg}"
        );
    }

    #[test]
    fn circle_packed_cuts_boundary_only_curved_rim_triangles_automatically() {
        let outer = disk_polygon(30.0, 72);
        let domain = bounds(&outer);
        let spec = GridSpec {
            shape: CellShape::Circle,
            dot_grid: DotGrid::Packed,
            gradient_dir: GradientDir::Linear,
            size: 13.0,
            min_size: 2.0,
            web: 1.5,
            angle_deg: 180.0,
            seed: 3,
            clip: CellClip::Snap,
            ..Default::default()
        };
        let cells = generate_bounded(domain, &outer, &[], &spec, 1.5);
        let circles: Vec<&CellCandidate> = cells
            .iter()
            .filter(|c| c.kind == CellKind::Circle)
            .collect();
        let pockets: Vec<&CellCandidate> = cells
            .iter()
            .filter(|c| c.kind == CellKind::FreePoly)
            .collect();
        assert!(circles.len() >= 30, "circles={}", circles.len());
        assert!(
            !pockets.is_empty(),
            "expected boundary curved-triangle residual pockets on right rim"
        );
        for s in &pockets {
            assert!(s.arc_outline.len() >= 3);
            assert!(
                s.arc_outline.iter().any(|&(_, b)| b < -1e-4),
                "expected concave circular arc(s) in boundary pocket"
            );
            assert!(poly_area2(&s.vertices) > 0.5);
            assert!(cell_area(s) > 0.5);
            // Every curved-triangle pocket MUST touch the outer boundary rim (no interior stars).
            let max_r = s.vertices.iter().map(|&v| len2(v)).fold(0.0_f64, f64::max);
            assert!(
                max_r >= 30.0 - 1.5 - 0.15,
                "non-circle pocket must touch the outer boundary, max_r={max_r}"
            );
            // Verify every vertex clears all circles by web and stays inside the disk rim.
            for &v in &s.vertices {
                assert!(
                    len2(v) <= 30.0 - 1.5 + 0.08,
                    "pocket vertex outside margin: r={}",
                    len2(v)
                );
                for c in &circles {
                    let gap = len2(sub2(v, c.center)) - c.outer_radius;
                    assert!(
                        gap >= spec.web - 0.08,
                        "pocket vertex violated web: gap={gap} < {}",
                        spec.web
                    );
                }
            }
        }

        // Radial (center -> edge) with small outer circles (6 -> 1.5 mm) must NOT emit
        // irregular rim teeth next to small circles.
        let radial_outer = disk_polygon(23.0, 72);
        let radial_spec = GridSpec {
            shape: CellShape::Circle,
            dot_grid: DotGrid::Packed,
            gradient_dir: GradientDir::Radial,
            size: 6.0,
            min_size: 1.5,
            web: 1.5,
            seed: 0,
            clip: CellClip::Snap,
            ..Default::default()
        };
        let radial_cells =
            generate_bounded(bounds(&radial_outer), &radial_outer, &[], &radial_spec, 1.5);
        assert!(radial_cells.len() >= 45);
        assert!(
            radial_cells.iter().all(|c| c.kind == CellKind::Circle),
            "small-circle radial rim should not emit irregular non-circle pockets"
        );
    }

    #[test]
    fn packed_supports_radial_radial_in_random_polygon_and_cylinder_wrap() {
        let domain = Domain2D {
            u_min: -30.0,
            u_max: 30.0,
            v_min: -30.0,
            v_max: 30.0,
        };
        // 1. Radial & RadialIn on Circle
        for dir in [
            GradientDir::Radial,
            GradientDir::RadialIn,
            GradientDir::Random,
        ] {
            let spec = GridSpec {
                shape: CellShape::Circle,
                dot_grid: DotGrid::Packed,
                gradient_dir: dir,
                size: 10.0,
                min_size: 2.5,
                web: 1.5,
                seed: 11,
                clip: CellClip::Whole,
                ..Default::default()
            };
            let cells = generate(domain, &spec, 1.5);
            assert!(cells.len() >= 25, "{dir:?}: only {} cells", cells.len());
            let mut min_gap = f64::INFINITY;
            let mut min_d = f64::INFINITY;
            let mut max_d = 0.0_f64;
            for (i, a) in cells.iter().enumerate() {
                min_d = min_d.min(a.diameter);
                max_d = max_d.max(a.diameter);
                for b in &cells[i + 1..] {
                    min_gap = min_gap
                        .min(len2(sub2(a.center, b.center)) - (a.outer_radius + b.outer_radius));
                }
            }
            assert!(min_gap >= spec.web - 1e-5, "{dir:?}: min_gap={min_gap}");
            assert!(
                max_d > min_d * 1.4,
                "{dir:?}: expected varied diameters, min={min_d}, max={max_d}"
            );
        }

        // 2. Polygon circumcircle packing keeps exact web clearance regardless of vertices.
        let poly_spec = GridSpec {
            shape: CellShape::Polygon,
            sides: 6,
            dot_grid: DotGrid::Packed,
            gradient_dir: GradientDir::Random,
            size: 8.0,
            min_size: 2.5,
            web: 1.5,
            seed: 5,
            ..Default::default()
        };
        let polys = generate(domain, &poly_spec, 1.5);
        assert!(polys.len() >= 20);
        for (i, a) in polys.iter().enumerate() {
            assert_eq!(a.kind, CellKind::FreePoly);
            assert_eq!(a.sides, 6);
            for b in &polys[i + 1..] {
                let gap = len2(sub2(a.center, b.center)) - (a.outer_radius + b.outer_radius);
                assert!(gap >= poly_spec.web - 1e-5, "polygon gap={gap}");
            }
        }

        // 3. Cylinder wrap keeps periodic seam clearance >= web.
        let w = TAU * 20.0;
        let cyl_domain = Domain2D {
            u_min: -0.5 * w,
            u_max: 0.5 * w,
            v_min: -20.0,
            v_max: 20.0,
        };
        let cyl_spec = GridSpec {
            shape: CellShape::Circle,
            dot_grid: DotGrid::Packed,
            gradient_dir: GradientDir::Random,
            size: 8.0,
            min_size: 2.5,
            web: 1.5,
            wrap_width: Some(w),
            seed: 9,
            clip: CellClip::Whole,
            ..Default::default()
        };
        let cyl_cells = generate(cyl_domain, &cyl_spec, 1.5);
        assert!(cyl_cells.len() >= 30);
        for (i, a) in cyl_cells.iter().enumerate() {
            assert!(a.center[0] >= -0.5 * w - 1e-6 && a.center[0] < 0.5 * w + 1e-6);
            for b in &cyl_cells[i + 1..] {
                let gap =
                    dist_wrap(a.center, b.center, Some(w)) - (a.outer_radius + b.outer_radius);
                assert!(gap >= cyl_spec.web - 1e-5, "cyl seam gap={gap}");
            }
        }
    }

    #[test]
    fn packed_edge_fade_shrinks_cells_near_boundary_and_keeps_web() {
        let outer = vec![[-35., -25.], [35., -25.], [35., 25.], [-35., 25.]];
        let spec = GridSpec {
            shape: CellShape::Circle,
            dot_grid: DotGrid::Packed,
            gradient_dir: GradientDir::EdgeFade,
            size: 8.0,
            min_size: 2.0,
            web: 1.5,
            seed: 4,
            clip: CellClip::Whole,
            ..Default::default()
        };
        let cells = generate_bounded(bounds(&outer), &outer, &[], &spec, 1.5);
        assert!(cells.len() >= 30);
        let interior_max = cells
            .iter()
            .filter(|c| c.center[0].abs() < 12. && c.center[1].abs() < 8.)
            .map(|c| c.diameter)
            .fold(0.0_f64, f64::max);
        let border_min = cells
            .iter()
            .filter(|c| c.center[0].abs() > 24. || c.center[1].abs() > 15.)
            .map(|c| c.diameter)
            .fold(f64::INFINITY, f64::min);
        assert!(
            interior_max > 5.5 && border_min < 4.5,
            "expected large interior ({interior_max}) and smaller border ({border_min})"
        );
        for (i, a) in cells.iter().enumerate() {
            for b in &cells[i + 1..] {
                let gap = len2(sub2(a.center, b.center)) - (a.outer_radius + b.outer_radius);
                assert!(gap >= spec.web - 1e-5, "packed edge_fade gap={gap}");
            }
        }
    }
}
