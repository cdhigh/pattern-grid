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

pub(super) fn ice_ray(domain: Domain2D, spec: &GridSpec, margin: f64) -> Vec<CellCandidate> {
    if spec.ice_style == IceStyle::Orthogonal {
        return orthogonal_ice_ray(domain, spec, margin);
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
