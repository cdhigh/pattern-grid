//! Jittered, periodic Voronoi and inset ice-ray polygons.
use super::clip::clean_polygon;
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
    let (lo, hi, pad) = if let Some(w) = wrap {
        (-w / 2., w / 2., 0.)
    } else {
        (local.u_min + margin, local.u_max - margin, spec.web * 0.5)
    };
    let (bottom, top) = (local.v_min + margin, local.v_max - margin);
    if hi - lo < spec.size * 0.6 || top - bottom < spec.size * 0.6 {
        return vec![];
    }

    let half_web = spec.web * 0.5;
    let net = build_ice_ray_network(
        IceRayParams {
            x0: lo - pad,
            x1: hi + pad,
            y0: bottom - half_web,
            y1: top + half_web,
            wrap_w: wrap.unwrap_or_default(),
            size: spec.size,
            web: spec.web,
            irr: spec.irregularity.clamp(0., 1.),
        },
        &mut random,
    );

    let mut cells = Vec::with_capacity(net.cells.len());
    let area = (spec.size * spec.size * 0.1).max(0.12);
    let edge = (spec.size * 0.06).clamp(0.05, 0.2);
    let inradius = (spec.size * 0.06).clamp(0.12, 0.4);
    let mut scratch = Vec::new();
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
        if angle.abs() >= 1e-6 || center != [0.; 2] {
            let (s, c) = angle.sin_cos();
            for p in &mut inset {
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
        cells.push(free_poly(inset, spec.size));
    }
    cells
}
