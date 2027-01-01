//! Jittered, periodic Voronoi and inset ice-ray polygons.
use super::clip::{clean_polygon, interior_point};
use super::*;
use crate::ice_ray::{IceRayParams, build_ice_ray_network};

/// The seed multiplication in the TS implementation happens in binary64
/// before the generator truncates to 32 bits. Preserve the loss of low bits.
fn generator(seed: i32, salt: f64) -> impl FnMut() -> f64 {
    mulberry32((seed as f64 * 2654435761. + salt) as i64 as i32)
}

pub(super) fn voronoi(domain: Domain2D, spec: &GridSpec, margin: f64) -> Vec<CellCandidate> {
    match spec.voronoi_style {
        VoronoiStyle::Cvt => return cvt_voronoi(domain, spec, margin),
        VoronoiStyle::Manhattan => return manhattan_voronoi(domain, spec, margin),
        VoronoiStyle::Weighted => return weighted_voronoi(domain, spec, margin),
        VoronoiStyle::Classic => {}
    }
    let mut random = generator(spec.seed, 17.);
    let pitch = spec.size + spec.web;
    let jitter = 0.42 * pitch * spec.irregularity.clamp(0., 1.);
    let wrap = spec.wrap_width.filter(|&w| w > 1e-3);
    let anchor = spec.anchor_uv.unwrap_or([0., 0.]);
    let (u_lo, u_hi, px, col_range) = if let Some(w) = wrap {
        let cols = (w / pitch).round().max(4.) as i32;
        (-w / 2., w / 2., w / cols as f64, 0..=cols - 1)
    } else {
        let lo = domain.u_min + margin;
        let hi = domain.u_max - margin;
        let pad = pitch * 2.2;
        (
            lo,
            hi,
            pitch,
            ((lo - anchor[0] - pad) / pitch).floor() as i32
                ..=((hi - anchor[0] + pad) / pitch).ceil() as i32,
        )
    };
    let py = px * (3_f64.sqrt() / 2.);
    let v_lo = domain.v_min + margin;
    let v_hi = domain.v_max - margin;
    if u_hi - u_lo < spec.size * 0.6 || v_hi - v_lo < spec.size * 0.6 {
        return vec![];
    }

    let row_min = ((v_lo - anchor[1] - px * 2.2) / py).floor() as i32;
    let row_max = ((v_hi - anchor[1] + px * 2.2) / py).ceil() as i32;
    let mut sites = Vec::new();
    let mut primary = Vec::new();
    for row in row_min..=row_max {
        let shift = (row & 1) as f64 * (px * 0.5);
        for col in col_range.clone() {
            let base = if wrap.is_some() {
                u_lo + (col as f64 + 0.5) * px + shift + anchor[0].rem_euclid(px)
            } else {
                anchor[0] + col as f64 * px + shift
            };
            let (s, c) = (random() * TAU).sin_cos();
            let d = random().sqrt() * jitter;
            let mut x = base + c * d;
            let y = anchor[1] + row as f64 * py + s * d;
            if let Some(w) = wrap {
                while x < u_lo {
                    x += w;
                }
                while x >= u_hi {
                    x -= w;
                }
            }
            if x >= u_lo && x <= u_hi && y >= v_lo && y <= v_hi {
                primary.push([x, y]);
            }
            sites.push([x, y]);
            if let Some(w) = wrap {
                // Ghost sites preserve the bisectors crossing the seam.
                if x < u_lo + px * 2.5 {
                    sites.push([x + w, y]);
                }
                if x > u_hi - px * 2.5 {
                    sites.push([x - w, y]);
                }
            }
        }
    }
    if primary.is_empty() {
        return vec![];
    }

    // A bucket is one search radius wide. Visit the containing bucket first,
    // then up to eight adjacent buckets in row-major order.
    let search = px * 2.6;
    let inv = 1. / search.max(1e-3);
    let Domain2D {
        u_min,
        u_max,
        v_min,
        v_max,
    } = bounds(&sites);
    let cols = ((u_max - u_min) * inv) as usize + 1;
    let rows = ((v_max - v_min) * inv) as usize + 1;
    let bucket = |[x, y]: Vec2| (((x - u_min) * inv) as usize, ((y - v_min) * inv) as usize);
    let mut grid = vec![vec![]; cols * rows];
    for p in sites {
        let (bx, by) = bucket(p);
        grid[by * cols + bx].push(p);
    }

    let half_web = spec.web / 2.;
    let min_area = 0.12 * spec.size * spec.size;
    let r = px * 1.4;
    let mut cells = Vec::with_capacity(primary.len());
    let mut scratch = Vec::with_capacity(12);
    'site: for p @ [x, y] in primary {
        let (x0, x1) = if wrap.is_some() {
            (x - r, x + r)
        } else {
            (u_lo.max(x - r), u_hi.min(x + r))
        };
        let (y0, y1) = (v_lo.max(y - r), v_hi.min(y + r));
        if x1 - x0 < 0.4 || y1 - y0 < 0.4 {
            continue;
        }
        let mut poly = Vec::with_capacity(12);
        poly.extend([[x0, y0], [x1, y0], [x1, y1], [x0, y1]]);
        let (bx, by) = bucket(p);
        let mut limit_sq = search * search;
        let mut clip_bucket = |points: &[Vec2]| {
            for &q in points {
                let delta = sub2(q, p);
                let d2 = dot2(delta, delta);
                if d2 < 1e-12 || d2 > limit_sq {
                    continue;
                }
                let dist = d2.sqrt();
                let normal = delta.map(|v| v / dist);
                let rhs = dot2(p, normal) + dist * 0.5 - half_web;
                if clip_in_place(&mut poly, &mut scratch, normal, rhs) {
                    if poly.is_empty() {
                        return false;
                    }
                    let limit = 2. * (radius_sq(&poly, p).sqrt() + half_web) + 1e-4;
                    limit_sq = limit_sq.min(limit * limit);
                }
            }
            true
        };
        if !clip_bucket(&grid[by * cols + bx]) {
            continue;
        }
        for gy in by.saturating_sub(1)..=(by + 1).min(rows - 1) {
            for gx in bx.saturating_sub(1)..=(bx + 1).min(cols - 1) {
                if (gx != bx || gy != by) && !clip_bucket(&grid[gy * cols + gx]) {
                    continue 'site;
                }
            }
        }
        // Voronoi checks the area before collapsing tiny edges.
        if poly_area2(&poly).abs() >= min_area && clean_polygon(&mut poly, 0., 0.15, 0.) {
            cells.push(free_poly(poly, spec.size));
        }
    }
    cells
}

/// Exact area-weighted centroid of a simple polygon (shoelace formula), shifted
/// relative to `poly[0]` for numerical stability on faces far from the origin.
fn poly_area_centroid(poly: &[Vec2]) -> Option<Vec2> {
    let n = poly.len();
    if n < 3 {
        return None;
    }
    let o = poly[0];
    let mut area2 = 0.0;
    let mut cx = 0.0;
    let mut cy = 0.0;
    for i in 0..n {
        let a = sub2(poly[i], o);
        let b = sub2(poly[(i + 1) % n], o);
        let cross = a[0] * b[1] - b[0] * a[1];
        area2 += cross;
        cx += (a[0] + b[0]) * cross;
        cy += (a[1] + b[1]) * cross;
    }
    if area2.abs() < 1e-12 {
        return None;
    }
    let inv = 1.0 / (3.0 * area2);
    Some([o[0] + cx * inv, o[1] + cy * inv])
}

struct VoronoiGrid {
    u_min: f64,
    v_min: f64,
    bucket_w: f64,
    inv: f64,
    cols: usize,
    rows: usize,
    buckets: Vec<Vec<Vec2>>,
}

impl VoronoiGrid {
    fn build(sites: &[Vec2], wrap: Option<f64>, pitch: f64) -> Self {
        let mut all =
            Vec::with_capacity(sites.len() + if wrap.is_some() { sites.len() / 2 } else { 0 });
        let ghost_pad = wrap.map_or(0., |w| (pitch * 4.0).min(w * 0.5));
        for &p @ [x, y] in sites {
            all.push(p);
            if let Some(w) = wrap {
                let lo = -w * 0.5;
                let hi = w * 0.5;
                if x < lo + ghost_pad {
                    all.push([x + w, y]);
                }
                if x > hi - ghost_pad {
                    all.push([x - w, y]);
                }
            }
        }
        let b = bounds(&all);
        let bucket_w = (pitch * 2.0).max(1e-3);
        let inv = 1.0 / bucket_w;
        let cols = ((b.u_max - b.u_min) * inv) as usize + 1;
        let rows = ((b.v_max - b.v_min) * inv) as usize + 1;
        let mut buckets = vec![Vec::new(); cols * rows];
        for p in all {
            let bx = (((p[0] - b.u_min) * inv) as usize).min(cols - 1);
            let by = (((p[1] - b.v_min) * inv) as usize).min(rows - 1);
            buckets[by * cols + bx].push(p);
        }
        Self {
            u_min: b.u_min,
            v_min: b.v_min,
            bucket_w,
            inv,
            cols,
            rows,
            buckets,
        }
    }

    fn clip_cell(
        &self,
        p: Vec2,
        poly: &mut Vec<Vec2>,
        scratch: &mut Vec<Vec2>,
        half_web: f64,
    ) -> bool {
        let bx = (((p[0] - self.u_min) * self.inv) as usize).min(self.cols - 1);
        let by = (((p[1] - self.v_min) * self.inv) as usize).min(self.rows - 1);
        let mut limit_sq = f64::INFINITY;
        let clip_bucket = |points: &[Vec2],
                           poly: &mut Vec<Vec2>,
                           scratch: &mut Vec<Vec2>,
                           limit_sq: &mut f64|
         -> bool {
            for &q in points {
                let delta = sub2(q, p);
                let d2 = dot2(delta, delta);
                if d2 < 1e-12 || d2 > *limit_sq {
                    continue;
                }
                let dist = d2.sqrt();
                let normal = delta.map(|v| v / dist);
                let rhs = dot2(p, normal) + dist * 0.5 - half_web;
                if clip_in_place(poly, scratch, normal, rhs) {
                    if poly.is_empty() {
                        return false;
                    }
                    let limit = 2. * (radius_sq(poly, p).sqrt() + half_web) + 1e-4;
                    *limit_sq = (*limit_sq).min(limit * limit);
                }
            }
            true
        };
        if !clip_bucket(
            &self.buckets[by * self.cols + bx],
            poly,
            scratch,
            &mut limit_sq,
        ) {
            return false;
        }
        let max_ring = self.cols.max(self.rows);
        for ring in 1..=max_ring {
            let min_d = (ring - 1) as f64 * self.bucket_w;
            if min_d * min_d > limit_sq {
                break;
            }
            let y_lo = by.saturating_sub(ring);
            let y_hi = (by + ring).min(self.rows - 1);
            let x_lo = bx.saturating_sub(ring);
            let x_hi = (bx + ring).min(self.cols - 1);
            if by >= ring {
                let gy = by - ring;
                for gx in x_lo..=x_hi {
                    if !clip_bucket(
                        &self.buckets[gy * self.cols + gx],
                        poly,
                        scratch,
                        &mut limit_sq,
                    ) {
                        return false;
                    }
                }
            }
            if by + ring < self.rows {
                let gy = by + ring;
                for gx in x_lo..=x_hi {
                    if !clip_bucket(
                        &self.buckets[gy * self.cols + gx],
                        poly,
                        scratch,
                        &mut limit_sq,
                    ) {
                        return false;
                    }
                }
            }
            let iy_lo = if by >= ring { y_lo + 1 } else { y_lo };
            let iy_hi = if by + ring < self.rows {
                y_hi.saturating_sub(1)
            } else {
                y_hi
            };
            if iy_lo <= iy_hi {
                if bx >= ring {
                    let gx = bx - ring;
                    for gy in iy_lo..=iy_hi {
                        if !clip_bucket(
                            &self.buckets[gy * self.cols + gx],
                            poly,
                            scratch,
                            &mut limit_sq,
                        ) {
                            return false;
                        }
                    }
                }
                if bx + ring < self.cols {
                    let gx = bx + ring;
                    for gy in iy_lo..=iy_hi {
                        if !clip_bucket(
                            &self.buckets[gy * self.cols + gx],
                            poly,
                            scratch,
                            &mut limit_sq,
                        ) {
                            return false;
                        }
                    }
                }
            }
            if bx < ring && bx + ring >= self.cols && by < ring && by + ring >= self.rows {
                break;
            }
        }
        true
    }
}

/// Centroidal Voronoi Tessellation (CVT) via exact bounded Lloyd relaxation
/// from uniform random sites, producing isotropic, equal-area foam cells with
/// exact constant `web` width and seamless periodic cylinder wrap.
fn cvt_voronoi(domain: Domain2D, spec: &GridSpec, margin: f64) -> Vec<CellCandidate> {
    let mut random = generator(spec.seed, 918273645.);
    let pitch = spec.size + spec.web;
    let wrap = spec.wrap_width.filter(|&w| w > 1e-3);
    let (u_lo, u_hi) = if let Some(w) = wrap {
        (-w * 0.5, w * 0.5)
    } else {
        (domain.u_min + margin, domain.u_max - margin)
    };
    let (v_lo, v_hi) = (domain.v_min + margin, domain.v_max - margin);
    let span_u = u_hi - u_lo;
    let span_v = v_hi - v_lo;
    if span_u < spec.size * 0.6 || span_v < spec.size * 0.6 {
        return vec![];
    }

    let cell_area = pitch * pitch * (3_f64.sqrt() * 0.5);
    let n = ((span_u * span_v) / cell_area).round().max(1.) as usize;
    // Fast grid-accelerated blue-noise initial seeding (min spacing 0.55 * pitch)
    // avoids raw Poisson clumps/voids and grid-row bias before Lloyd relaxation.
    let min_d = (0.55 * pitch).max(1e-3);
    let min_d2 = min_d * min_d;
    let s_cols = ((span_u / min_d).ceil() as usize).max(1);
    let s_rows = ((span_v / min_d).ceil() as usize).max(1);
    let mut seed_grid: Vec<Vec<Vec2>> = vec![Vec::new(); s_cols * s_rows];
    let mut sites: Vec<Vec2> = Vec::with_capacity(n);
    for _ in 0..n {
        let mut chosen = [u_lo + random() * span_u, v_lo + random() * span_v];
        for attempt in 0..12 {
            let cand = if attempt == 0 {
                chosen
            } else {
                [u_lo + random() * span_u, v_lo + random() * span_v]
            };
            let cx = (((cand[0] - u_lo) / min_d) as usize).min(s_cols - 1);
            let cy = (((cand[1] - v_lo) / min_d) as usize).min(s_rows - 1);
            let mut ok = true;
            'check: for dy in -1i32..=1 {
                let ny = cy as i32 + dy;
                if ny < 0 || ny >= s_rows as i32 {
                    continue;
                }
                for dx in -1i32..=1 {
                    let nx_raw = cx as i32 + dx;
                    let nx = if wrap.is_some() {
                        nx_raw.rem_euclid(s_cols as i32) as usize
                    } else if nx_raw >= 0 && nx_raw < s_cols as i32 {
                        nx_raw as usize
                    } else {
                        continue;
                    };
                    for &q in &seed_grid[ny as usize * s_cols + nx] {
                        let mut dux = cand[0] - q[0];
                        if let Some(w) = wrap {
                            if dux > w * 0.5 {
                                dux -= w;
                            } else if dux < -w * 0.5 {
                                dux += w;
                            }
                        }
                        let duy = cand[1] - q[1];
                        if dux * dux + duy * duy < min_d2 {
                            ok = false;
                            break 'check;
                        }
                    }
                }
            }
            if ok {
                chosen = cand;
                break;
            }
        }
        let cx = (((chosen[0] - u_lo) / min_d) as usize).min(s_cols - 1);
        let cy = (((chosen[1] - v_lo) / min_d) as usize).min(s_rows - 1);
        seed_grid[cy * s_cols + cx].push(chosen);
        sites.push(chosen);
    }

    // Irregularity maps continuously to Lloyd relaxation depth:
    // 0.0 -> 12 iterations (ultra-uniform CVT), 0.7 (default) -> 5, 1.0 -> 2.
    let irr = spec.irregularity.clamp(0., 1.);
    let mut steps = 2.0 + 10.0 * (1.0 - irr);
    if n > 2500 {
        steps = steps.min(4.0);
    }
    let full_steps = steps.floor() as usize;
    let frac = steps - full_steps as f64;
    let total_steps = full_steps + usize::from(frac > 1e-6);

    let mut poly = Vec::with_capacity(16);
    let mut scratch = Vec::with_capacity(16);
    let mut next_sites = vec![[0.; 2]; n];

    for step in 0..total_steps {
        let alpha = if step < full_steps { 1.0 } else { frac };
        let grid = VoronoiGrid::build(&sites, wrap, pitch);
        for (i, &p) in sites.iter().enumerate() {
            poly.clear();
            let (x0, x1) = if let Some(w) = wrap {
                (p[0] - w * 0.5, p[0] + w * 0.5)
            } else {
                (u_lo, u_hi)
            };
            poly.extend([[x0, v_lo], [x1, v_lo], [x1, v_hi], [x0, v_hi]]);
            let mut target = p;
            if grid.clip_cell(p, &mut poly, &mut scratch, 0.0)
                && let Some(c) = poly_area_centroid(&poly)
            {
                let mut nx = p[0] + alpha * (c[0] - p[0]);
                let ny = (p[1] + alpha * (c[1] - p[1])).clamp(v_lo, v_hi);
                if let Some(w) = wrap {
                    while nx < u_lo {
                        nx += w;
                    }
                    while nx >= u_hi {
                        nx -= w;
                    }
                } else {
                    nx = nx.clamp(u_lo, u_hi);
                }
                target = [nx, ny];
            }
            next_sites[i] = target;
        }
        std::mem::swap(&mut sites, &mut next_sites);
    }

    // Final emission pass with exact half-web inset on neighbor bisectors.
    let grid = VoronoiGrid::build(&sites, wrap, pitch);
    let half_web = spec.web * 0.5;
    let min_area = 0.12 * spec.size * spec.size;
    let mut cells = Vec::with_capacity(n);
    for p in sites {
        poly.clear();
        let (x0, x1) = if let Some(w) = wrap {
            (p[0] - w * 0.5, p[0] + w * 0.5)
        } else {
            (u_lo, u_hi)
        };
        poly.extend([[x0, v_lo], [x1, v_lo], [x1, v_hi], [x0, v_hi]]);
        if !grid.clip_cell(p, &mut poly, &mut scratch, half_web) {
            continue;
        }
        if poly_area2(&poly).abs() >= min_area && clean_polygon(&mut poly, 0., 0.15, 0.) {
            cells.push(free_poly(poly.clone(), spec.size));
        }
    }
    cells
}

/// Stitch a set of disjoint CCW convex polygons sharing internal collinear edges
/// into one or more simple CCW outer boundary loops (cancelling opposite shared
/// segments and merging consecutive collinear edges).
fn stitch_convex_pieces(pieces: Vec<Vec<Vec2>>) -> Vec<Vec<Vec2>> {
    if pieces.len() <= 1 {
        return pieces;
    }
    let mut raw_edges: Vec<(Vec2, Vec2)> = Vec::new();
    let mut verts: Vec<Vec2> = Vec::new();
    for poly in &pieces {
        for (a, b) in edges2(poly) {
            if dist_sq2(a, b) > 1e-10 {
                raw_edges.push((a, b));
                verts.push(a);
            }
        }
    }
    if raw_edges.is_empty() {
        return vec![];
    }

    // Subdivide every edge at any vertex from other pieces lying strictly on it.
    let mut segs: Vec<(Vec2, Vec2)> = Vec::with_capacity(raw_edges.len() * 2);
    let mut splits: Vec<f64> = Vec::new();
    for (a, b) in raw_edges {
        let d = sub2(b, a);
        let len = len2(d);
        if len <= 1e-6 {
            continue;
        }
        let u = [d[0] / len, d[1] / len];
        let n = [-u[1], u[0]];
        splits.clear();
        for &v in &verts {
            let dv = sub2(v, a);
            if dot2(dv, n).abs() < 1e-5 {
                let t = dot2(dv, u);
                if t > 1e-5 && t < len - 1e-5 {
                    splits.push(t);
                }
            }
        }
        if splits.is_empty() {
            segs.push((a, b));
            continue;
        }
        splits.sort_by(f64::total_cmp);
        let mut prev_t = 0.0;
        let mut prev_p = a;
        for &t in &splits {
            if t - prev_t <= 1e-5 {
                continue;
            }
            let p = [a[0] + u[0] * t, a[1] + u[1] * t];
            segs.push((prev_p, p));
            prev_t = t;
            prev_p = p;
        }
        if len - prev_t > 1e-5 {
            segs.push((prev_p, b));
        }
    }

    // Cancel identical opposite sub-segments (shared internal boundaries).
    let eps2 = 1e-8;
    let m = segs.len();
    let mut alive = vec![true; m];
    for i in 0..m {
        if !alive[i] {
            continue;
        }
        let (a, b) = segs[i];
        for j in (i + 1)..m {
            if alive[j] && dist_sq2(a, segs[j].1) < eps2 && dist_sq2(b, segs[j].0) < eps2 {
                alive[i] = false;
                alive[j] = false;
                break;
            }
        }
    }
    let boundary: Vec<(Vec2, Vec2)> = segs
        .into_iter()
        .zip(alive)
        .filter_map(|(e, ok)| ok.then_some(e))
        .collect();
    if boundary.len() < 3 {
        return vec![];
    }

    // Chain boundary segments into simple CCW loops; at any pinch vertex with
    // multiple outgoing edges, take the sharpest left turn to avoid crossings.
    let mut used = vec![false; boundary.len()];
    let mut loops = Vec::new();
    for start_idx in 0..boundary.len() {
        if used[start_idx] {
            continue;
        }
        used[start_idx] = true;
        let (s0, mut cur) = boundary[start_idx];
        let mut prev_dir = sub2(cur, s0);
        let mut ring = vec![s0];
        let mut closed = false;
        for _ in 0..=boundary.len() {
            if dist_sq2(cur, s0) < eps2 {
                closed = true;
                break;
            }
            ring.push(cur);
            let mut best_next: Option<(usize, f64)> = None;
            for (j, &(a, b)) in boundary.iter().enumerate() {
                if used[j] || dist_sq2(a, cur) >= eps2 {
                    continue;
                }
                let d_out = sub2(b, a);
                let cross = prev_dir[0] * d_out[1] - prev_dir[1] * d_out[0];
                let dot = dot2(prev_dir, d_out);
                let turn = cross.atan2(dot);
                if best_next.is_none_or(|(_, best_turn)| turn > best_turn) {
                    best_next = Some((j, turn));
                }
            }
            let Some((next_idx, _)) = best_next else {
                break;
            };
            used[next_idx] = true;
            let (na, nb) = boundary[next_idx];
            prev_dir = sub2(nb, na);
            cur = nb;
        }
        if !closed || ring.len() < 3 {
            continue;
        }
        // Merge consecutive collinear edges.
        let mut merged: Vec<Vec2> = Vec::with_capacity(ring.len());
        let rn = ring.len();
        for i in 0..rn {
            let prev = ring[(i + rn - 1) % rn];
            let v = ring[i];
            let next = ring[(i + 1) % rn];
            let d0 = sub2(v, prev);
            let d1 = sub2(next, v);
            let l0 = len2(d0);
            let l1 = len2(d1);
            if l0 < 1e-6 || l1 < 1e-6 {
                continue;
            }
            let cross = (d0[0] * d1[1] - d0[1] * d1[0]).abs();
            if cross <= 1e-5 * l0 * l1 && dot2(d0, d1) > 0. {
                continue;
            }
            merged.push(v);
        }
        if merged.len() >= 3 && poly_area2(&merged) > 1e-6 {
            loops.push(merged);
        }
    }
    loops
}

/// Exact Manhattan (L1) Voronoi tessellation with 0/45/90-degree stepped walls,
/// exact constant Euclidean rib width `web`, optional `angle_deg` rotation
/// (angle = 45° yields Chebyshev L∞), and seamless periodic cylinder wrap.
fn manhattan_voronoi(domain: Domain2D, spec: &GridSpec, margin: f64) -> Vec<CellCandidate> {
    let mut random = generator(spec.seed, 1618033988.);
    let pitch = spec.size + spec.web;
    let jitter = 0.42 * pitch * spec.irregularity.clamp(0., 1.);
    let wrap = spec.wrap_width.filter(|&w| w > 1e-3);
    let angle = if wrap.is_some() {
        0.
    } else {
        radians(spec.angle_deg)
    };
    let origin = if let Some(anchor) = spec.anchor_uv {
        if wrap.is_some() {
            [0., anchor[1]]
        } else {
            anchor
        }
    } else {
        [
            if wrap.is_some() {
                0.
            } else {
                (domain.u_min + domain.u_max) * 0.5
            },
            (domain.v_min + domain.v_max) * 0.5,
        ]
    };
    let local = if angle.abs() < 1e-6 {
        Domain2D {
            u_min: domain.u_min - origin[0],
            u_max: domain.u_max - origin[0],
            v_min: domain.v_min - origin[1],
            v_max: domain.v_max - origin[1],
        }
    } else {
        bounds(
            &[
                [domain.u_min, domain.v_min],
                [domain.u_max, domain.v_min],
                [domain.u_max, domain.v_max],
                [domain.u_min, domain.v_max],
            ]
            .map(|p| rot2(sub2(p, origin), -angle)),
        )
    };

    let (u_lo, u_hi, px, col_range) = if let Some(w) = wrap {
        let cols = (w / pitch).round().max(4.) as i32;
        (-w * 0.5, w * 0.5, w / cols as f64, 0..=cols - 1)
    } else {
        let lo = local.u_min + margin;
        let hi = local.u_max - margin;
        let pad = pitch * 2.5;
        (
            lo,
            hi,
            pitch,
            ((lo - pad) / pitch).floor() as i32..=((hi + pad) / pitch).ceil() as i32,
        )
    };
    let py = px * (3_f64.sqrt() / 2.);
    let v_lo = local.v_min + margin;
    let v_hi = local.v_max - margin;
    if u_hi - u_lo < spec.size * 0.6 || v_hi - v_lo < spec.size * 0.6 {
        return vec![];
    }

    let row_min = ((v_lo - px * 2.5) / py).floor() as i32;
    let row_max = ((v_hi + px * 2.5) / py).ceil() as i32;
    let mut sites = Vec::new();
    let mut primary = Vec::new();
    for row in row_min..=row_max {
        let shift = (row & 1) as f64 * (px * 0.5);
        for col in col_range.clone() {
            let base = if wrap.is_some() {
                u_lo + (col as f64 + 0.5) * px + shift
            } else {
                col as f64 * px + shift
            };
            let (s, c) = (random() * TAU).sin_cos();
            let d = random().sqrt() * jitter;
            let mut x = base + c * d;
            let y = row as f64 * py + s * d;
            if let Some(w) = wrap {
                while x < u_lo {
                    x += w;
                }
                while x >= u_hi {
                    x -= w;
                }
            }
            if x >= u_lo - px * 0.6
                && x <= u_hi + px * 0.6
                && y >= v_lo - px * 0.6
                && y <= v_hi + px * 0.6
            {
                primary.push([x, y]);
            }
            sites.push([x, y]);
            if let Some(w) = wrap {
                let ghost_pad = (px * 3.2).min(w * 0.5);
                if x < u_lo + ghost_pad {
                    sites.push([x + w, y]);
                }
                if x > u_hi - ghost_pad {
                    sites.push([x - w, y]);
                }
            }
        }
    }
    if primary.is_empty() {
        return vec![];
    }

    let search = px * 2.8;
    let inv = 1. / search.max(1e-3);
    let b = bounds(&sites);
    let cols = ((b.u_max - b.u_min) * inv) as usize + 1;
    let rows = ((b.v_max - b.v_min) * inv) as usize + 1;
    let bucket = |[x, y]: Vec2| {
        (
            (((x - b.u_min) * inv) as usize).min(cols - 1),
            (((y - b.v_min) * inv) as usize).min(rows - 1),
        )
    };
    let mut grid = vec![vec![]; cols * rows];
    for p in sites {
        let (bx, by) = bucket(p);
        grid[by * cols + bx].push(p);
    }

    let half_web = spec.web * 0.5;
    let min_area = (0.12 * spec.size * spec.size).max(0.08);
    let min_inradius = (spec.size * 0.08).clamp(0.08, 0.35);
    let r = px * 1.65;
    let (sa, ca) = angle.sin_cos();
    let to_world = |[x, y]: Vec2| {
        if angle.abs() < 1e-6 {
            [origin[0] + x, origin[1] + y]
        } else {
            [origin[0] + x * ca - y * sa, origin[1] + x * sa + y * ca]
        }
    };

    let mut cells = Vec::with_capacity(primary.len());
    let mut scratch = Vec::with_capacity(16);
    let mut scratch_r = Vec::with_capacity(16);
    let mut next_pieces: Vec<Vec<Vec2>> = Vec::with_capacity(8);

    'site: for p @ [px0, py0] in primary {
        let (x0, x1) = if wrap.is_some() {
            (px0 - r, px0 + r)
        } else {
            (u_lo.max(px0 - r), u_hi.min(px0 + r))
        };
        let (y0, y1) = (v_lo.max(py0 - r), v_hi.min(py0 + r));
        if x1 - x0 < 0.3 || y1 - y0 < 0.3 {
            continue;
        }
        let mut pieces: Vec<Vec<Vec2>> = vec![vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]]];
        let mut limit_l1 = search * 2.0;

        let clip_bucket = |points: &[Vec2],
                           pieces: &mut Vec<Vec<Vec2>>,
                           next_pieces: &mut Vec<Vec<Vec2>>,
                           scratch: &mut Vec<Vec2>,
                           scratch_r: &mut Vec<Vec2>,
                           limit_l1: &mut f64|
         -> bool {
            for &q in points {
                let dx = q[0] - px0;
                let dy = q[1] - py0;
                if dx * dx + dy * dy < 1e-12 {
                    continue;
                }
                let d1 = dx.abs() + dy.abs();
                if d1 > *limit_l1 {
                    continue;
                }
                // Canonical octant reduction: swap iff |dy| > |dx| (symmetric for -delta).
                let swap = dy.abs() > dx.abs();
                let (adx, ady) = if swap { (dy, dx) } else { (dx, dy) };
                let sx = if adx < 0. { -1. } else { 1. };
                let sy = if ady < 0. { -1. } else { 1. };
                let ux = adx.abs();
                let uy = ady.abs();
                let ex = if swap { [0., sx] } else { [sx, 0.] };
                let ey = if swap { [sy, 0.] } else { [0., sy] };
                let ed = [
                    (ex[0] + ey[0]) * FRAC_1_SQRT_2,
                    (ex[1] + ey[1]) * FRAC_1_SQRT_2,
                ];
                let pe = dot2(p, ex);
                let pd = dot2(p, ed);
                let rhs_a = pe + 0.5 * (ux + uy) - half_web;
                let rhs_c = pe + 0.5 * (ux - uy) - half_web;
                let rhs_b = pd + 0.5 * (ux + uy) * FRAC_1_SQRT_2 - half_web;

                next_pieces.clear();
                let mut changed = false;
                for mut poly in pieces.drain(..) {
                    if clip_in_place(&mut poly, scratch, ex, rhs_a) {
                        changed = true;
                    }
                    if poly.len() < 3 || poly_area2(&poly) < 1e-7 {
                        continue;
                    }
                    if uy < 1e-9
                        || poly.iter().all(|&v| dot2(v, ex) <= rhs_c + 1e-9)
                        || poly.iter().all(|&v| dot2(v, ed) <= rhs_b + 1e-9)
                    {
                        next_pieces.push(poly);
                        continue;
                    }
                    changed = true;
                    // Split into disjoint convex pieces: left = poly ∩ C, right = poly ∩ ¬C ∩ B.
                    let mut right = poly.clone();
                    clip_in_place(&mut poly, scratch, ex, rhs_c);
                    if poly.len() >= 3 && poly_area2(&poly) >= 1e-7 {
                        next_pieces.push(poly);
                    }
                    let neg_ex = [-ex[0], -ex[1]];
                    clip_in_place(&mut right, scratch_r, neg_ex, -rhs_c);
                    if right.len() >= 3 {
                        clip_in_place(&mut right, scratch_r, ed, rhs_b);
                        if right.len() >= 3 && poly_area2(&right) >= 1e-7 {
                            next_pieces.push(right);
                        }
                    }
                }
                std::mem::swap(pieces, next_pieces);
                if pieces.is_empty() {
                    return false;
                }
                if changed {
                    let max_r1 = pieces
                        .iter()
                        .flat_map(|poly| poly.iter())
                        .map(|&v| (v[0] - px0).abs() + (v[1] - py0).abs())
                        .fold(0.0_f64, f64::max);
                    *limit_l1 = (*limit_l1).min(2.0 * (max_r1 + SQRT_2 * half_web) + 1e-4);
                }
            }
            true
        };

        let (bx, by) = bucket(p);
        if !clip_bucket(
            &grid[by * cols + bx],
            &mut pieces,
            &mut next_pieces,
            &mut scratch,
            &mut scratch_r,
            &mut limit_l1,
        ) {
            continue;
        }
        for gy in by.saturating_sub(1)..=(by + 1).min(rows - 1) {
            for gx in bx.saturating_sub(1)..=(bx + 1).min(cols - 1) {
                if (gx != bx || gy != by)
                    && !clip_bucket(
                        &grid[gy * cols + gx],
                        &mut pieces,
                        &mut next_pieces,
                        &mut scratch,
                        &mut scratch_r,
                        &mut limit_l1,
                    )
                {
                    continue 'site;
                }
            }
        }

        for mut loop_poly in stitch_convex_pieces(pieces) {
            if !clean_polygon(&mut loop_poly, min_area, 1e-4, min_inradius) {
                continue;
            }
            for v in &mut loop_poly {
                *v = to_world(*v);
            }
            let mut center = interior_point(&loop_poly);
            if let Some(w) = wrap {
                let mut shift = 0.0;
                while center[0] + shift < -w * 0.5 - 1e-6 {
                    shift += w;
                }
                while center[0] + shift >= w * 0.5 - 1e-6 {
                    shift -= w;
                }
                if shift != 0.0 {
                    for v in &mut loop_poly {
                        v[0] += shift;
                    }
                    center[0] += shift;
                }
            }
            let outer_radius = radius_sq(&loop_poly, center).sqrt();
            cells.push(CellCandidate {
                center,
                outer_radius,
                diameter: spec.size,
                sides: loop_poly.len(),
                vertices: loop_poly,
                ..Default::default()
            });
        }
    }
    cells
}

/// Multi-scale Laguerre (Power Diagram) Voronoi tessellation from non-overlapping
/// multi-radius disk packing. Guarantees strictly convex cells, exact constant
/// rib width `web`, zero swallowed sites, and seamless periodic cylinder wrap.
fn weighted_voronoi(domain: Domain2D, spec: &GridSpec, margin: f64) -> Vec<CellCandidate> {
    let mut random = generator(spec.seed, 2718281828.);
    let pitch = spec.size + spec.web;
    let half_web = spec.web * 0.5;
    let irr = spec.irregularity.clamp(0., 1.);
    let wrap = spec.wrap_width.filter(|&w| w > 1e-3);
    let (u_lo, u_hi) = if let Some(w) = wrap {
        (-w * 0.5, w * 0.5)
    } else {
        (domain.u_min + margin, domain.u_max - margin)
    };
    let (v_lo, v_hi) = (domain.v_min + margin, domain.v_max - margin);
    let span_u = u_hi - u_lo;
    let span_v = v_hi - v_lo;
    if span_u < spec.size * 0.6 || span_v < spec.size * 0.6 {
        return vec![];
    }

    let r_nom = 0.5 * pitch;
    let r_min_safe = half_web + (0.24 * spec.size).max(0.25);
    let r_cap = (span_u.min(span_v) * 0.42).max(r_min_safe);
    let r_big = (r_nom * (1.0 + 1.05 * irr)).min(r_cap);
    let r_med = (r_nom * (1.0 + 0.20 * irr)).min(r_big);
    let r_small = (r_nom * (1.0 - 0.52 * irr)).max(r_min_safe).min(r_med);

    // Spatial hash for O(1) non-overlapping disk placement (cell width = 2 * r_big).
    let pack_cell = (2.0 * r_big).max(1e-3);
    let p_cols = ((span_u / pack_cell).ceil() as usize).max(1);
    let p_rows = ((span_v / pack_cell).ceil() as usize).max(1);
    let mut pack_grid: Vec<Vec<(Vec2, f64)>> = vec![Vec::new(); p_cols * p_rows];
    let mut disks: Vec<(Vec2, f64)> = Vec::new();

    let can_place = |pack_grid: &[Vec<(Vec2, f64)>],
                     x: f64,
                     y: f64,
                     r: f64,
                     sep_scale: f64,
                     edge_pad: f64|
     -> bool {
        if y < v_lo + edge_pad || y > v_hi - edge_pad {
            return false;
        }
        if wrap.is_none() && (x < u_lo + edge_pad || x > u_hi - edge_pad) {
            return false;
        }
        let cx = (((x - u_lo) / pack_cell) as usize).min(p_cols - 1);
        let cy = (((y - v_lo) / pack_cell) as usize).min(p_rows - 1);
        for dy in -1i32..=1 {
            let ny = cy as i32 + dy;
            if ny < 0 || ny >= p_rows as i32 {
                continue;
            }
            for dx in -1i32..=1 {
                let nx_raw = cx as i32 + dx;
                let nx = if wrap.is_some() {
                    nx_raw.rem_euclid(p_cols as i32) as usize
                } else if nx_raw >= 0 && nx_raw < p_cols as i32 {
                    nx_raw as usize
                } else {
                    continue;
                };
                for &(q, qr) in &pack_grid[ny as usize * p_cols + nx] {
                    let mut dux = x - q[0];
                    if let Some(w) = wrap {
                        if dux > w * 0.5 {
                            dux -= w;
                        } else if dux < -w * 0.5 {
                            dux += w;
                        }
                    }
                    let duy = y - q[1];
                    let min_sep = (r + qr) * sep_scale;
                    if dux * dux + duy * duy < min_sep * min_sep {
                        return false;
                    }
                }
            }
        }
        true
    };

    let insert_disk = |pack_grid: &mut [Vec<(Vec2, f64)>],
                       disks: &mut Vec<(Vec2, f64)>,
                       x: f64,
                       y: f64,
                       r: f64| {
        let cx = (((x - u_lo) / pack_cell) as usize).min(p_cols - 1);
        let cy = (((y - v_lo) / pack_cell) as usize).min(p_rows - 1);
        pack_grid[cy * p_cols + cx].push(([x, y], r));
        disks.push(([x, y], r));
    };

    // Pass 1: Large hero disks (when irregularity introduces scale contrast).
    if irr > 0.05 && r_big > r_small * 1.15 {
        let target_big = ((0.28 * span_u * span_v) / (PI * r_big * r_big))
            .round()
            .clamp(1., 180.) as usize;
        let max_tries = target_big * 16;
        let mut placed = 0usize;
        for _ in 0..max_tries {
            if placed >= target_big {
                break;
            }
            let r = r_big * (0.85 + 0.15 * random());
            let x = u_lo + random() * span_u;
            let y = v_lo + random() * span_v;
            if can_place(&pack_grid, x, y, r, 1.04, 0.30 * r) {
                insert_disk(&mut pack_grid, &mut disks, x, y, r);
                placed += 1;
            }
        }
    }

    // Pass 2 & Pass 3: Stratified randomized grid sweeps for medium and small filler disks.
    let mut sweep_tier = |step: f64,
                          r_lo: f64,
                          r_hi: f64,
                          tries_per_cell: usize,
                          sep_scale: f64,
                          edge_scale: f64| {
        let sc = ((span_u / step).ceil() as usize).clamp(1, 220);
        let sr = ((span_v / step).ceil() as usize).clamp(1, 220);
        let du = span_u / sc as f64;
        let dv = span_v / sr as f64;
        let mut order: Vec<(usize, usize)> = Vec::with_capacity(sc * sr);
        for gy in 0..sr {
            for gx in 0..sc {
                order.push((gx, gy));
            }
        }
        for i in (1..order.len()).rev() {
            let j = (random() * (i + 1) as f64).floor() as usize;
            order.swap(i, j.min(i));
        }
        for (gx, gy) in order {
            for _ in 0..tries_per_cell {
                let r = r_lo + (r_hi - r_lo) * random();
                let x = u_lo + (gx as f64 + random()) * du;
                let y = v_lo + (gy as f64 + random()) * dv;
                if can_place(&pack_grid, x, y, r, sep_scale, edge_scale * r) {
                    insert_disk(&mut pack_grid, &mut disks, x, y, r);
                    break;
                }
            }
        }
    };

    if irr > 0.05 {
        sweep_tier(1.65 * r_med, 0.85 * r_med, 1.05 * r_med, 3, 1.0, 0.25);
    }
    sweep_tier(
        1.45 * r_small,
        r_small,
        (r_small * 1.25).min(r_med),
        4,
        1.0,
        0.20,
    );

    if disks.is_empty() {
        disks.push(([0.5 * (u_lo + u_hi), 0.5 * (v_lo + v_hi)], r_small));
    }

    // Build weighted spatial bucket grid with periodic cylinder ghosts.
    let mut all: Vec<(Vec2, f64)> =
        Vec::with_capacity(disks.len() + if wrap.is_some() { disks.len() / 2 } else { 0 });
    let ghost_pad = wrap.map_or(0., |w| (r_big * 4.5).min(w * 0.5));
    let mut r_max_sq = 0.0_f64;
    for &(p @ [x, y], r) in &disks {
        let r2 = r * r;
        r_max_sq = r_max_sq.max(r2);
        all.push((p, r2));
        if let Some(w) = wrap {
            if x < u_lo + ghost_pad {
                all.push(([x + w, y], r2));
            }
            if x > u_hi - ghost_pad {
                all.push(([x - w, y], r2));
            }
        }
    }
    let b = bounds(&all.iter().map(|&(p, _)| p).collect::<Vec<_>>());
    let bucket_w = (r_big * 2.5).max(1e-3);
    let inv = 1.0 / bucket_w;
    let cols = ((b.u_max - b.u_min) * inv) as usize + 1;
    let rows = ((b.v_max - b.v_min) * inv) as usize + 1;
    let mut buckets: Vec<Vec<(Vec2, f64)>> = vec![Vec::new(); cols * rows];
    for item in all {
        let bx = (((item.0[0] - b.u_min) * inv) as usize).min(cols - 1);
        let by = (((item.0[1] - b.v_min) * inv) as usize).min(rows - 1);
        buckets[by * cols + bx].push(item);
    }

    let min_clear = (2.0 * (r_small - half_web)).max(0.4);
    let min_area = (0.12 * min_clear * min_clear).max(0.08);
    let mut cells = Vec::with_capacity(disks.len());
    let mut poly = Vec::with_capacity(16);
    let mut scratch = Vec::with_capacity(16);

    for (p, r_p) in disks {
        let rp_sq = r_p * r_p;
        poly.clear();
        let (x0, x1) = if let Some(w) = wrap {
            (p[0] - w * 0.5, p[0] + w * 0.5)
        } else {
            (u_lo, u_hi)
        };
        poly.extend([[x0, v_lo], [x1, v_lo], [x1, v_hi], [x0, v_hi]]);
        let bx = (((p[0] - b.u_min) * inv) as usize).min(cols - 1);
        let by = (((p[1] - b.v_min) * inv) as usize).min(rows - 1);
        let extra = (r_max_sq - rp_sq).max(0.0);
        let mut limit_sq = f64::INFINITY;

        let clip_bucket = |points: &[(Vec2, f64)],
                           poly: &mut Vec<Vec2>,
                           scratch: &mut Vec<Vec2>,
                           limit_sq: &mut f64|
         -> bool {
            for &(q, rq_sq) in points {
                let delta = sub2(q, p);
                let d2 = dot2(delta, delta);
                if d2 < 1e-12 || d2 > *limit_sq {
                    continue;
                }
                let dist = d2.sqrt();
                let normal = delta.map(|v| v / dist);
                let t = 0.5 * dist + (rp_sq - rq_sq) / (2.0 * dist);
                let rhs = dot2(p, normal) + t - half_web;
                if clip_in_place(poly, scratch, normal, rhs) {
                    if poly.is_empty() {
                        return false;
                    }
                    let reach = radius_sq(poly, p).sqrt() + half_web;
                    let limit = reach + (reach * reach + extra).sqrt() + 1e-4;
                    *limit_sq = (*limit_sq).min(limit * limit);
                }
            }
            true
        };

        if !clip_bucket(
            &buckets[by * cols + bx],
            &mut poly,
            &mut scratch,
            &mut limit_sq,
        ) {
            continue;
        }
        let max_ring = cols.max(rows);
        let mut alive = true;
        for ring in 1..=max_ring {
            let min_d = (ring - 1) as f64 * bucket_w;
            if min_d * min_d > limit_sq {
                break;
            }
            let y_lo = by.saturating_sub(ring);
            let y_hi = (by + ring).min(rows - 1);
            let x_lo = bx.saturating_sub(ring);
            let x_hi = (bx + ring).min(cols - 1);
            if by >= ring {
                let gy = by - ring;
                for gx in x_lo..=x_hi {
                    if !clip_bucket(
                        &buckets[gy * cols + gx],
                        &mut poly,
                        &mut scratch,
                        &mut limit_sq,
                    ) {
                        alive = false;
                        break;
                    }
                }
            }
            if !alive {
                break;
            }
            if by + ring < rows {
                let gy = by + ring;
                for gx in x_lo..=x_hi {
                    if !clip_bucket(
                        &buckets[gy * cols + gx],
                        &mut poly,
                        &mut scratch,
                        &mut limit_sq,
                    ) {
                        alive = false;
                        break;
                    }
                }
            }
            if !alive {
                break;
            }
            let iy_lo = if by >= ring { y_lo + 1 } else { y_lo };
            let iy_hi = if by + ring < rows {
                y_hi.saturating_sub(1)
            } else {
                y_hi
            };
            if iy_lo <= iy_hi {
                if bx >= ring {
                    let gx = bx - ring;
                    for gy in iy_lo..=iy_hi {
                        if !clip_bucket(
                            &buckets[gy * cols + gx],
                            &mut poly,
                            &mut scratch,
                            &mut limit_sq,
                        ) {
                            alive = false;
                            break;
                        }
                    }
                }
                if !alive {
                    break;
                }
                if bx + ring < cols {
                    let gx = bx + ring;
                    for gy in iy_lo..=iy_hi {
                        if !clip_bucket(
                            &buckets[gy * cols + gx],
                            &mut poly,
                            &mut scratch,
                            &mut limit_sq,
                        ) {
                            alive = false;
                            break;
                        }
                    }
                }
            }
            if !alive || (bx < ring && bx + ring >= cols && by < ring && by + ring >= rows) {
                break;
            }
        }
        if !alive {
            continue;
        }
        if poly_area2(&poly).abs() >= min_area && clean_polygon(&mut poly, 0., 0.12, 0.) {
            let clear_d = (2.0 * (r_p - half_web)).max(0.4);
            cells.push(free_poly(poly.clone(), clear_d));
        }
    }
    cells
}

pub(super) fn ice_ray(domain: Domain2D, spec: &GridSpec, margin: f64) -> Vec<CellCandidate> {
    if spec.ice_style == IceStyle::Orthogonal {
        return orthogonal_ice_ray(domain, spec, margin);
    }
    if spec.ice_style == IceStyle::Mondrian {
        return mondrian_ice_ray(domain, spec, margin);
    }
    let mut random = generator(spec.seed, 1597334677.);
    let wrap = spec.wrap_width.filter(|&w| w > 1e-3);
    let angle = if wrap.is_some() {
        0.
    } else {
        radians(spec.angle_deg)
    };
    let center = if let Some(anchor) = spec.anchor_uv {
        if wrap.is_some() {
            [0., anchor[1]]
        } else {
            anchor
        }
    } else {
        [
            if wrap.is_some() {
                0.
            } else {
                (domain.u_min + domain.u_max) * 0.5
            },
            (domain.v_min + domain.v_max) * 0.5,
        ]
    };
    let Domain2D {
        u_min,
        u_max,
        v_min,
        v_max,
    } = domain;
    let local = bounds(
        &[
            [u_min, v_min],
            [u_max, v_min],
            [u_max, v_max],
            [u_min, v_max],
        ]
        .map(|p| rot2(sub2(p, center), -angle)),
    );
    let striped = spec.is_striped_ice_ray();
    let macro_web = if striped { spec.web * 1.5 } else { spec.web };
    let half_web = macro_web * 0.5;
    let (lo, hi, pad) = if let Some(w) = wrap {
        (-w / 2., w / 2., 0.)
    } else {
        (local.u_min + margin, local.u_max - margin, half_web)
    };
    let (bottom, top) = (local.v_min + margin, local.v_max - margin);
    if hi - lo < spec.size * 0.6 || top - bottom < spec.size * 0.6 {
        return vec![];
    }

    let net = build_ice_ray_network(
        IceRayParams {
            x0: lo - pad,
            x1: hi + pad,
            y0: bottom - half_web,
            y1: top + half_web,
            wrap_w: wrap.unwrap_or_default(),
            size: spec.size,
            web: macro_web,
            irr: spec.irregularity.clamp(0., 1.),
        },
        &mut random,
    );

    let area = (spec.size * spec.size * 0.1).max(0.12);
    let edge = (spec.size * 0.06).clamp(0.05, 0.2);
    let inradius = (spec.size * 0.06).clamp(0.12, 0.4);
    let mut scratch = Vec::new();
    let transform = |poly: &mut [Vec2]| {
        if angle.abs() >= 1e-6 || center != [0.; 2] {
            let (s, c) = angle.sin_cos();
            for p in poly {
                let [x, y] = *p;
                *p = add2(
                    center,
                    if angle.abs() < 1e-6 {
                        *p
                    } else {
                        [x * c - y * s, x * s + y * c]
                    },
                );
            }
        }
    };
    if !striped {
        let mut cells = Vec::with_capacity(net.cells.len());
        for raw in net.cells {
            let mut inset = raw.clone();
            for (a, b) in edges2(&raw) {
                let [dx, dy] = sub2(b, a);
                let len = len2([dx, dy]);
                if len < 1e-6 {
                    continue;
                }
                let normal = [dy / len, -dx / len];
                clip_in_place(&mut inset, &mut scratch, normal, dot2(a, normal) - half_web);
                if inset.is_empty() {
                    break;
                }
            }
            if !clean_polygon(&mut inset, area, edge, inradius) {
                continue;
            }
            transform(&mut inset);
            cells.push(free_poly(inset, spec.size));
        }
        return cells;
    }

    let n_stripes = spec.cube_stripes.clamp(2, 8) as f64;
    let slot_w = (spec.size - (n_stripes - 1.) * spec.web) / n_stripes;
    if slot_w < 0.08 {
        return vec![];
    }
    let pitch = slot_w + spec.web;
    let mut polygons: Vec<(Vec<Vec2>, Vec<Vec2>, Domain2D)> = Vec::with_capacity(net.cells.len());
    for raw in net.cells {
        let mut inset = raw.clone();
        for (a, b) in edges2(&raw) {
            let [dx, dy] = sub2(b, a);
            let len = len2([dx, dy]);
            if len < 1e-6 {
                continue;
            }
            let normal = [dy / len, -dx / len];
            clip_in_place(&mut inset, &mut scratch, normal, dot2(a, normal) - half_web);
            if inset.is_empty() {
                break;
            }
        }
        if !clean_polygon(&mut inset, area, edge, inradius) {
            continue;
        }
        let bbox = bounds(&raw);
        polygons.push((raw, inset, bbox));
    }

    let dirs = assign_stripe_directions(&polygons, spec.size, wrap);
    let mut cells = Vec::with_capacity(polygons.len() * spec.cube_stripes);
    for ((_, inset, _), u) in polygons.into_iter().zip(dirs) {
        let normal = [-u[1], u[0]];
        let (mut t_min, mut t_max) = (f64::INFINITY, f64::NEG_INFINITY);
        for &p in &inset {
            let t = dot2(p, normal);
            t_min = t_min.min(t);
            t_max = t_max.max(t);
        }
        let span = t_max - t_min;
        if span < 0.2 {
            continue;
        }
        let mut k = ((span + spec.web) / pitch).round().max(1.) as usize;
        let min_slot = (slot_w * 0.7).max(0.2);
        while k > 1 && (span - (k - 1) as f64 * spec.web) / (k as f64) < min_slot {
            k -= 1;
        }
        let w_local = (span - (k - 1) as f64 * spec.web) / k as f64;
        if w_local < 0.08 {
            continue;
        }
        let step = w_local + spec.web;
        let eff = w_local.min(slot_w).max(0.2);
        let s_area = (eff * eff * 0.30).max(0.10);
        let s_edge = (eff * 0.10).clamp(0.05, 0.22);
        let s_inradius = (eff * 0.22).clamp(0.10, 0.45);
        let neg_normal = [-normal[0], -normal[1]];
        for j in 0..k {
            let lo_t = t_min + j as f64 * step;
            let hi_t = if j + 1 == k { t_max } else { lo_t + w_local };
            let mut strip = inset.clone();
            if j > 0 {
                clip_in_place(&mut strip, &mut scratch, neg_normal, -lo_t);
            }
            if j + 1 < k && !strip.is_empty() {
                clip_in_place(&mut strip, &mut scratch, normal, hi_t);
            }
            if !clean_polygon(&mut strip, s_area, s_edge, s_inradius) {
                continue;
            }
            transform(&mut strip);
            cells.push(free_poly(strip, w_local));
        }
    }
    cells
}

fn edge_directions(poly: &[Vec2]) -> Vec<(Vec2, f64)> {
    let mut dirs: Vec<(Vec2, f64)> = Vec::new();
    for (a, b) in edges2(poly) {
        let d = sub2(b, a);
        let len = len2(d);
        if len < 1e-4 {
            continue;
        }
        let mut u = [d[0] / len, d[1] / len];
        if u[1] < -1e-9 || (u[1].abs() <= 1e-9 && u[0] < 0.) {
            u = [-u[0], -u[1]];
        }
        if let Some((_, weight)) = dirs
            .iter_mut()
            .find(|(existing, _)| (existing[0] * u[1] - existing[1] * u[0]).abs() < 0.15)
        {
            *weight += len;
        } else {
            dirs.push((u, len));
        }
    }
    if dirs.is_empty() {
        dirs.push(([1., 0.], 1.));
    }
    dirs
}

fn edges_share_overlap(a0: Vec2, a1: Vec2, b0: Vec2, b1: Vec2, tol: f64, min_overlap: f64) -> f64 {
    let da = sub2(a1, a0);
    let la = len2(da);
    let db = sub2(b1, b0);
    let lb = len2(db);
    if la < min_overlap || lb < min_overlap {
        return 0.;
    }
    let u = [da[0] / la, da[1] / la];
    let v = [db[0] / lb, db[1] / lb];
    if (u[0] * v[1] - u[1] * v[0]).abs() > 0.04 {
        return 0.;
    }
    let n = [-u[1], u[0]];
    if dot2(sub2(b0, a0), n).abs() > tol || dot2(sub2(b1, a0), n).abs() > tol {
        return 0.;
    }
    let t0 = dot2(sub2(b0, a0), u);
    let t1 = dot2(sub2(b1, a0), u);
    let overlap = t0.max(t1).min(la) - t0.min(t1).max(0.);
    if overlap >= min_overlap { overlap } else { 0. }
}

fn shared_border_length(
    a: &[Vec2],
    ba: Domain2D,
    b: &[Vec2],
    bb: Domain2D,
    tol: f64,
    min_overlap: f64,
    wrap: Option<f64>,
) -> f64 {
    if ba.v_max + tol < bb.v_min || bb.v_max + tol < ba.v_min {
        return 0.;
    }
    let shifts: [f64; 3] = match wrap {
        Some(w) => [0., w, -w],
        None => [0., f64::NAN, f64::NAN],
    };
    let mut total = 0.;
    for dx in shifts {
        if !dx.is_finite() {
            continue;
        }
        if ba.u_max + tol < bb.u_min + dx || bb.u_max + dx + tol < ba.u_min {
            continue;
        }
        for (a0, a1) in edges2(a) {
            for (b0, b1) in edges2(b) {
                total += edges_share_overlap(
                    a0,
                    a1,
                    [b0[0] + dx, b0[1]],
                    [b1[0] + dx, b1[1]],
                    tol,
                    min_overlap,
                );
            }
        }
    }
    total
}

/// Assign each ice-ray polygon a stripe direction parallel to one of its own edges
/// that maximizes border-length-weighted angular contrast with adjacent polygons.
fn assign_stripe_directions(
    polygons: &[(Vec<Vec2>, Vec<Vec2>, Domain2D)],
    size: f64,
    wrap: Option<f64>,
) -> Vec<Vec2> {
    let n = polygons.len();
    let tol = (size * 0.015).max(0.05);
    let min_overlap = (size * 0.1).max(0.1);
    let cands: Vec<Vec<(Vec2, f64)>> = polygons
        .iter()
        .map(|(raw, _, _)| edge_directions(raw))
        .collect();
    let mut adj: Vec<Vec<(usize, f64)>> = vec![Vec::new(); n];
    for i in 0..n {
        let (ref raw_i, _, bbox_i) = polygons[i];
        for j in (i + 1)..n {
            let (ref raw_j, _, bbox_j) = polygons[j];
            let shared = shared_border_length(raw_i, bbox_i, raw_j, bbox_j, tol, min_overlap, wrap);
            if shared > 0. {
                adj[i].push((j, shared));
                adj[j].push((i, shared));
            }
        }
    }
    let pick = |cand: &[(Vec2, f64)], neighbors: &[(Vec2, f64)]| -> Vec2 {
        if neighbors.is_empty() {
            return cand
                .iter()
                .max_by(|a, b| a.1.total_cmp(&b.1))
                .map_or([1., 0.], |&(u, _)| u);
        }
        cand.iter()
            .max_by(|&&(ua, wa), &&(ub, wb)| {
                let score = |u: Vec2, w: f64| {
                    let contrast: f64 = neighbors
                        .iter()
                        .map(|&(d, len)| len * (u[0] * d[1] - u[1] * d[0]).abs())
                        .sum();
                    contrast + 1e-4 * w
                };
                score(ua, wa).total_cmp(&score(ub, wb))
            })
            .map_or([1., 0.], |&(u, _)| u)
    };

    let mut assigned: Vec<Vec2> = Vec::with_capacity(n);
    let mut nb_dirs = Vec::new();
    for i in 0..n {
        nb_dirs.clear();
        for &(j, shared) in &adj[i] {
            if j < i {
                nb_dirs.push((assigned[j], shared));
            }
        }
        assigned.push(pick(&cands[i], &nb_dirs));
    }
    // Two relaxation sweeps resolve greedy order lock-in across all shared borders.
    for _ in 0..2 {
        let mut changed = false;
        for i in 0..n {
            if adj[i].is_empty() || cands[i].len() <= 1 {
                continue;
            }
            nb_dirs.clear();
            for &(j, shared) in &adj[i] {
                nb_dirs.push((assigned[j], shared));
            }
            let next = pick(&cands[i], &nb_dirs);
            if dist_sq2(next, assigned[i]) > 1e-9 {
                assigned[i] = next;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    assigned
}

fn exceeds_u_span(poly: &[(i32, i32)], cand: (i32, i32), max_u_cols: i32) -> bool {
    let mut lo = cand.0;
    let mut hi = cand.0;
    for &(c, _) in poly {
        lo = lo.min(c);
        hi = hi.max(c);
    }
    hi - lo + 1 > max_u_cols
}

fn creates_2x2(poly: &[(i32, i32)], cand: (i32, i32)) -> bool {
    let has = |p: (i32, i32)| p == cand || poly.contains(&p);
    let (x, y) = cand;
    for dx in [-1, 0] {
        for dy in [-1, 0] {
            if has((x + dx, y + dy))
                && has((x + dx + 1, y + dy))
                && has((x + dx, y + dy + 1))
                && has((x + dx + 1, y + dy + 1))
            {
                return true;
            }
        }
    }
    false
}

/// Trace the exact CCW boundary of a connected 1..=4-cell polyomino (no 2x2 blocks),
/// offsetting every edge inward by `hw = web / 2` so all remaining orthogonal ribs have
/// exact uniform width `web`.
fn trace_polyomino(cells: &[(i32, i32)], x0: f64, y0: f64, pitch: f64, hw: f64) -> Vec<Vec2> {
    let mut next_of: Vec<((i32, i32), (i32, i32))> = Vec::with_capacity(cells.len() * 4);
    let has = |c: i32, r: i32| cells.contains(&(c, r));
    for &(c, r) in cells {
        if !has(c, r - 1) {
            next_of.push(((c, r), (c + 1, r)));
        }
        if !has(c + 1, r) {
            next_of.push(((c + 1, r), (c + 1, r + 1)));
        }
        if !has(c, r + 1) {
            next_of.push(((c + 1, r + 1), (c, r + 1)));
        }
        if !has(c - 1, r) {
            next_of.push(((c, r + 1), (c, r)));
        }
    }
    if next_of.is_empty() {
        return vec![];
    }
    let start = next_of[0].0;
    let mut ring = Vec::with_capacity(next_of.len());
    let mut cur = start;
    for _ in 0..next_of.len() {
        ring.push(cur);
        let Some(&(_, nxt)) = next_of.iter().find(|&&(a, _)| a == cur) else {
            return vec![];
        };
        cur = nxt;
        if cur == start {
            break;
        }
    }
    let m = ring.len();
    if m < 4 || cur != start {
        return vec![];
    }
    let mut out = Vec::with_capacity(m);
    for i in 0..m {
        let prev = ring[(i + m - 1) % m];
        let v = ring[i];
        let next = ring[(i + 1) % m];
        let d_in = (v.0 - prev.0, v.1 - prev.1);
        let d_out = (next.0 - v.0, next.1 - v.1);
        if d_in == d_out {
            continue;
        }
        // Left normals of incoming and outgoing unit boundary edges point inward.
        let ox = (-d_in.1 - d_out.1) as f64 * hw;
        let oy = (d_in.0 + d_out.0) as f64 * hw;
        out.push([x0 + v.0 as f64 * pitch + ox, y0 + v.1 as f64 * pitch + oy]);
    }
    out
}

/// Orthogonal Chinese fretwork (Bubujin / L-polyomino grid) on a square grid of pitch
/// `size + web`, with exact uniform rib width `web` and optional periodic cylinder wrap.
fn orthogonal_ice_ray(domain: Domain2D, spec: &GridSpec, margin: f64) -> Vec<CellCandidate> {
    let mut random = generator(spec.seed, 2246822519.);
    let wrap = spec.wrap_width.filter(|&w| w > 1e-3);
    let angle = if wrap.is_some() {
        0.
    } else {
        radians(spec.angle_deg)
    };
    let origin = if let Some(anchor) = spec.anchor_uv {
        if wrap.is_some() {
            [0., anchor[1]]
        } else {
            anchor
        }
    } else {
        [
            if wrap.is_some() {
                0.
            } else {
                (domain.u_min + domain.u_max) * 0.5
            },
            (domain.v_min + domain.v_max) * 0.5,
        ]
    };
    let Domain2D {
        u_min,
        u_max,
        v_min,
        v_max,
    } = domain;
    let local = bounds(
        &[
            [u_min, v_min],
            [u_max, v_min],
            [u_max, v_max],
            [u_min, v_max],
        ]
        .map(|p| rot2(sub2(p, origin), -angle)),
    );
    let nominal = spec.size + spec.web;
    if nominal <= 1e-4 {
        return vec![];
    }
    let hw = spec.web * 0.5;
    let (pitch, cols, x0, rows, y0) = if let Some(w) = wrap {
        let cols = (w / nominal).round().max(4.) as usize;
        let pitch = w / cols as f64;
        if pitch - spec.web < 0.2 {
            return vec![];
        }
        let v_span = (local.v_max - local.v_min - 2. * margin + spec.web).max(0.);
        let rows = (v_span / pitch).ceil().max(1.) as usize;
        let y0 = 0.5 * (local.v_min + local.v_max) - 0.5 * rows as f64 * pitch;
        (pitch, cols, -0.5 * w, rows, y0)
    } else {
        let u_span = (local.u_max - local.u_min - 2. * margin + spec.web).max(0.);
        let v_span = (local.v_max - local.v_min - 2. * margin + spec.web).max(0.);
        if u_span < spec.size * 0.6 || v_span < spec.size * 0.6 {
            return vec![];
        }
        let cols = (u_span / nominal).ceil().max(1.) as usize;
        let rows = (v_span / nominal).ceil().max(1.) as usize;
        let x0 = 0.5 * (local.u_min + local.u_max) - 0.5 * cols as f64 * nominal;
        let y0 = 0.5 * (local.v_min + local.v_max) - 0.5 * rows as f64 * nominal;
        (nominal, cols, x0, rows, y0)
    };
    let periodic_x = wrap.is_some();
    // SolidCraft's cylinder emboss projects each profile along the normal at its centroid,
    // so circumferential span must stay well within the inner cut radius (~1.15 * r).
    let max_u_cols = wrap
        .map(|w| {
            let cyl_r = w / TAU;
            (((1.15 * cyl_r + spec.web) / pitch).floor() as i32).max(1)
        })
        .unwrap_or(i32::MAX);
    let total = cols * rows;
    if total == 0 {
        return vec![];
    }
    let idx = |c: i32, r: i32| -> Option<usize> {
        if r < 0 || r >= rows as i32 {
            return None;
        }
        let wc = if periodic_x {
            c.rem_euclid(cols as i32)
        } else if c >= 0 && c < cols as i32 {
            c
        } else {
            return None;
        };
        Some(r as usize * cols + wc as usize)
    };

    let irr = spec.irregularity.clamp(0., 1.);
    let mut order: Vec<(i32, i32)> = Vec::with_capacity(total);
    for r in 0..rows as i32 {
        for c in 0..cols as i32 {
            order.push((c, r));
        }
    }
    // Fisher-Yates shuffle controlled by irregularity (0 = structured L-weave, 1 = organic fretwork).
    if irr > 1e-4 {
        for i in (1..order.len()).rev() {
            if random() <= irr {
                let j = (random() * (i + 1) as f64).floor() as usize;
                order.swap(i, j.min(i));
            }
        }
    }

    let dirs = [(1i32, 0i32), (0, 1), (-1, 0), (0, -1)];
    let mut owner = vec![usize::MAX; total];
    let mut polys: Vec<Vec<(i32, i32)>> = Vec::with_capacity(total / 2);

    for (sc, sr) in order {
        let Some(si) = idx(sc, sr) else { continue };
        if owner[si] != usize::MAX {
            continue;
        }
        let pid = polys.len();
        owner[si] = pid;
        let mut poly = vec![(sc, sr)];
        let roll = random();
        let target = if irr <= 0.05 || roll < 0.58 {
            3
        } else if roll < 0.90 {
            4
        } else {
            2
        };

        while poly.len() < target {
            let mut cands: Vec<((i32, i32), bool)> = Vec::new();
            for &(pc, pr) in &poly {
                for (dc, dr) in dirs {
                    let nb = (pc + dc, pr + dr);
                    let Some(ni) = idx(nb.0, nb.1) else { continue };
                    if owner[ni] != usize::MAX
                        || poly.contains(&nb)
                        || creates_2x2(&poly, nb)
                        || exceeds_u_span(&poly, nb, max_u_cols)
                    {
                        continue;
                    }
                    // Prefer 90-degree bends when growing from a 2-cell domino into an L-tromino.
                    let is_bend = if poly.len() == 2 {
                        let same_x = poly[0].0 == poly[1].0 && nb.0 == poly[0].0;
                        let same_y = poly[0].1 == poly[1].1 && nb.1 == poly[0].1;
                        !(same_x || same_y)
                    } else {
                        false
                    };
                    if !cands.iter().any(|&(p, _)| p == nb) {
                        cands.push((nb, is_bend));
                    }
                }
            }
            if cands.is_empty() {
                break;
            }
            let bends: Vec<(i32, i32)> =
                cands.iter().filter_map(|&(p, b)| b.then_some(p)).collect();
            let chosen = if !bends.is_empty() && (irr <= 0.05 || random() < 0.82) {
                let k = if irr <= 0.05 {
                    0
                } else {
                    (random() * bends.len() as f64).floor() as usize % bends.len()
                };
                bends[k]
            } else {
                let k = if irr <= 0.05 {
                    0
                } else {
                    (random() * cands.len() as f64).floor() as usize % cands.len()
                };
                cands[k].0
            };
            let ni = idx(chosen.0, chosen.1).unwrap();
            owner[ni] = pid;
            poly.push(chosen);
        }
        polys.push(poly);
    }

    // Merge isolated 1x1 singletons into an adjacent <=3-cell polyomino when no 2x2 block forms.
    for pid in 0..polys.len() {
        if polys[pid].len() != 1 {
            continue;
        }
        let (sc, sr) = polys[pid][0];
        let mut best: Option<(usize, (i32, i32), usize)> = None;
        for (dc, dr) in dirs {
            let Some(ni) = idx(sc + dc, sr + dr) else {
                continue;
            };
            let npid = owner[ni];
            if npid == pid || npid == usize::MAX || polys[npid].len() >= 4 || polys[npid].is_empty()
            {
                continue;
            }
            // Express singleton in the neighbor polyomino's contiguous coordinate frame.
            let anchor = polys[npid]
                .iter()
                .copied()
                .find(|&(c, r)| idx(c, r) == Some(ni));
            let Some((ac, ar)) = anchor else { continue };
            let rel = (ac - dc, ar - dr);
            if polys[npid].contains(&rel)
                || creates_2x2(&polys[npid], rel)
                || exceeds_u_span(&polys[npid], rel, max_u_cols)
            {
                continue;
            }
            let len = polys[npid].len();
            if best.is_none_or(|b| len < b.2) {
                best = Some((npid, rel, len));
            }
        }
        if let Some((npid, rel, _)) = best {
            let si = idx(sc, sr).unwrap();
            owner[si] = npid;
            polys[npid].push(rel);
            polys[pid].clear();
        }
    }

    let (sin_a, cos_a) = angle.sin_cos();
    let mut out = Vec::with_capacity(polys.len());
    for poly in polys {
        if poly.is_empty() {
            continue;
        }
        let mut verts = trace_polyomino(&poly, x0, y0, pitch, hw);
        if verts.len() < 4 || poly_area2(&verts) <= 1e-6 {
            continue;
        }
        if angle.abs() >= 1e-6 || origin != [0.; 2] {
            for p in &mut verts {
                let [x, y] = *p;
                *p = add2(
                    origin,
                    if angle.abs() < 1e-6 {
                        *p
                    } else {
                        [x * cos_a - y * sin_a, x * sin_a + y * cos_a]
                    },
                );
            }
        }
        let mut center = interior_point(&verts);
        if let Some(w) = wrap {
            let shift = if center[0] < -w * 0.5 - 1e-6 {
                w
            } else if center[0] >= w * 0.5 - 1e-6 {
                -w
            } else {
                0.
            };
            if shift != 0. {
                center[0] += shift;
                for p in &mut verts {
                    p[0] += shift;
                }
            }
        }
        out.push(CellCandidate {
            center,
            outer_radius: radius_sq(&verts, center).sqrt(),
            diameter: (pitch - spec.web).max(0.2),
            vertices: verts,
            ..Default::default()
        });
    }
    out
}

/// Recursive axis-aligned Mondrian BSP grid: splits the face into pure rectangular
/// panels of varied architectural proportions separated by exact uniform `web` ribs.
/// `irregularity = 0` yields a clean regular grid; higher values produce bold
/// asymmetrical hero panels alongside smaller medium and accent rectangles.
fn mondrian_ice_ray(domain: Domain2D, spec: &GridSpec, margin: f64) -> Vec<CellCandidate> {
    let mut random = generator(spec.seed, 3141592653.);
    let wrap = spec.wrap_width.filter(|&w| w > 1e-3);
    let angle = if wrap.is_some() {
        0.
    } else {
        radians(spec.angle_deg)
    };
    let origin = if let Some(anchor) = spec.anchor_uv {
        if wrap.is_some() {
            [0., anchor[1]]
        } else {
            anchor
        }
    } else {
        [
            if wrap.is_some() {
                0.
            } else {
                (domain.u_min + domain.u_max) * 0.5
            },
            (domain.v_min + domain.v_max) * 0.5,
        ]
    };
    let Domain2D {
        u_min,
        u_max,
        v_min,
        v_max,
    } = domain;
    let local = bounds(
        &[
            [u_min, v_min],
            [u_max, v_min],
            [u_max, v_max],
            [u_min, v_max],
        ]
        .map(|p| rot2(sub2(p, origin), -angle)),
    );
    let hw = spec.web * 0.5;
    let (x0, x1) = if let Some(w) = wrap {
        (-0.5 * w, 0.5 * w)
    } else {
        (local.u_min + margin - hw, local.u_max - margin + hw)
    };
    let (y0, y1) = (local.v_min + margin - hw, local.v_max - margin + hw);

    let irr = spec.irregularity.clamp(0., 1.);
    let nominal = spec.size + spec.web;
    let min_cell = (spec.size * (0.92 - 0.42 * irr)).max(0.4);
    let min_side = min_cell + spec.web;
    if x1 - x0 < min_side || y1 - y0 < min_side {
        return vec![];
    }

    // Keep circumferential panel width within SolidCraft's cylinder emboss projection limit.
    let cyl_max_w = wrap.map(|w| (1.10 * (w / TAU) + spec.web).max(2.0 * min_side));
    let max_side_base = nominal * (1.35 + 1.85 * irr);
    let max_w = cyl_max_w.map_or(max_side_base, |cw| max_side_base.min(cw));
    let max_h = max_side_base;
    let target_area = nominal * nominal * (1.05 + 1.45 * irr);

    #[derive(Clone, Copy)]
    struct RectNode {
        x0: f64,
        x1: f64,
        y0: f64,
        y1: f64,
        last_vertical: Option<bool>,
        depth: u32,
    }

    let mut stack = vec![RectNode {
        x0,
        x1,
        y0,
        y1,
        last_vertical: None,
        depth: 0,
    }];
    let mut leaves: Vec<[f64; 4]> = Vec::new();
    let max_leaves = 4096usize;

    while let Some(node) = stack.pop() {
        let w = node.x1 - node.x0;
        let h = node.y1 - node.y0;
        let can_v = w >= 2.0 * min_side;
        let can_h = h >= 2.0 * min_side;
        if (!can_v && !can_h) || leaves.len() + stack.len() >= max_leaves {
            leaves.push([node.x0, node.x1, node.y0, node.y1]);
            continue;
        }

        let must_v = can_v && (w > max_w || cyl_max_w.is_some_and(|cw| w > cw));
        let must_h = can_h && h > max_h;
        let must_split = must_v || must_h || node.depth == 0;

        if !must_split {
            let area = w * h;
            let aspect = (w / h).max(h / w);
            if irr <= 1e-4 {
                if w < 1.5 * nominal && h < 1.5 * nominal {
                    leaves.push([node.x0, node.x1, node.y0, node.y1]);
                    continue;
                }
            } else if area <= target_area && aspect <= 2.35 {
                // Early stop creates signature Mondrian hero panels alongside finer subdivisions.
                let size_factor = (target_area / area.max(1e-6)).clamp(1.0, 4.0);
                let stop_prob = (0.18 + 0.34 * irr) * (0.55 + 0.25 * (size_factor - 1.0));
                if random() < stop_prob.min(0.88) {
                    leaves.push([node.x0, node.x1, node.y0, node.y1]);
                    continue;
                }
            }
        }

        // Choose vertical vs horizontal split direction.
        let split_v = if must_v && !must_h {
            true
        } else if must_h && !must_v {
            false
        } else if can_v && !can_h {
            true
        } else if can_h && !can_v {
            false
        } else if w > h * 1.45 {
            true
        } else if h > w * 1.45 {
            false
        } else {
            // Mild alternation bias produces crisp Mondrian T-junctions.
            let p_v = match node.last_vertical {
                Some(true) => 0.34,
                Some(false) => 0.66,
                None => {
                    if w >= h {
                        0.55
                    } else {
                        0.45
                    }
                }
            };
            random() < p_v
        };

        let (lo, hi) = if split_v {
            (node.x0, node.x1)
        } else {
            (node.y0, node.y1)
        };
        let span = hi - lo;
        let t_min = (min_side / span).min(0.5);
        let t_max = 1.0 - t_min;
        let t = if irr <= 1e-4 || t_max - t_min <= 1e-6 {
            0.5
        } else {
            // Sample off-center ratios (golden/rule-of-thirds feel) scaled by irregularity.
            let u = random();
            let biased = if irr > 0.35 {
                // Push away from exact 0.5 slightly for stronger Mondrian asymmetry.
                let s = 2.0 * u - 1.0;
                let pushed = s.signum() * s.abs().powf(1.0 - 0.35 * irr);
                0.5 + 0.5 * pushed
            } else {
                u
            };
            let spread = (0.5 - t_min) * irr;
            (0.5 + (2.0 * biased - 1.0) * spread).clamp(t_min, t_max)
        };
        let split_at = lo + span * t;

        if split_v {
            stack.push(RectNode {
                x0: split_at,
                x1: node.x1,
                y0: node.y0,
                y1: node.y1,
                last_vertical: Some(true),
                depth: node.depth + 1,
            });
            stack.push(RectNode {
                x0: node.x0,
                x1: split_at,
                y0: node.y0,
                y1: node.y1,
                last_vertical: Some(true),
                depth: node.depth + 1,
            });
        } else {
            stack.push(RectNode {
                x0: node.x0,
                x1: node.x1,
                y0: split_at,
                y1: node.y1,
                last_vertical: Some(false),
                depth: node.depth + 1,
            });
            stack.push(RectNode {
                x0: node.x0,
                x1: node.x1,
                y0: node.y0,
                y1: split_at,
                last_vertical: Some(false),
                depth: node.depth + 1,
            });
        }
    }

    let (sin_a, cos_a) = angle.sin_cos();
    let mut out = Vec::with_capacity(leaves.len());
    for [lx0, lx1, ly0, ly1] in leaves {
        let ix0 = lx0 + hw;
        let ix1 = lx1 - hw;
        let iy0 = ly0 + hw;
        let iy1 = ly1 - hw;
        let rw = ix1 - ix0;
        let rh = iy1 - iy0;
        if rw < 0.15 || rh < 0.15 {
            continue;
        }
        let mut verts = vec![[ix0, iy0], [ix1, iy0], [ix1, iy1], [ix0, iy1]];
        if angle.abs() >= 1e-6 || origin != [0.; 2] {
            for p in &mut verts {
                let [x, y] = *p;
                *p = add2(
                    origin,
                    if angle.abs() < 1e-6 {
                        *p
                    } else {
                        [x * cos_a - y * sin_a, x * sin_a + y * cos_a]
                    },
                );
            }
        }
        let center = [
            0.25 * (verts[0][0] + verts[1][0] + verts[2][0] + verts[3][0]),
            0.25 * (verts[0][1] + verts[1][1] + verts[2][1] + verts[3][1]),
        ];
        out.push(CellCandidate {
            center,
            outer_radius: radius_sq(&verts, center).sqrt(),
            diameter: rw.min(rh),
            sides: 4,
            vertices: verts,
            ..Default::default()
        });
    }
    out
}
