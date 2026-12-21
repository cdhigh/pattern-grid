//! Blue-noise seeds, labelled half-plane clipping and periodic mesh assembly.
use super::*;
use std::collections::BTreeMap;
const ARTIFICIAL: usize = 4;
const INSTANCE: usize = 16;

pub(super) fn build(
    p: IceRayParams,
    h: f64,
    shift: f64,
    rand: &mut dyn FnMut() -> f64,
) -> Option<Graph> {
    let w = if p.wrap_w > 1e-6 { p.wrap_w } else { 0. };
    let x1 = if w > 0. { p.x0 + w } else { p.x1 };
    let y1 = if h > 0. { p.y0 + h } else { p.y1 };
    let width = x1 - p.x0;
    let height = y1 - p.y0;
    let h3 = 3f64.sqrt() / 2.;
    let mut a = (p.size + p.web) * SPACING;
    let n = width * height / (a * a * h3);
    if n > MAX_SEEDS as f64 {
        a *= (n / MAX_SEEDS as f64).sqrt()
    }
    let cols = (width / a).round().max(if w > 0. { 3. } else { 1. }) as usize;
    let rows = if h > 0. {
        (height / a).round().max(3.)
    } else {
        (height / (a * h3)).round().max(1.)
    } as usize;
    let d = Domain {
        x0: p.x0,
        x1,
        y0: p.y0,
        y1,
        w,
        h,
        shift,
        spacing: a,
        inv: 1. / a,
        min_edge: (0.2 * a).max(1.3 * p.web),
        max_len: 2.55 * a,
        forbid_opposite: h == 0. && rows >= 2 && cols >= 2,
    };
    let mut seeds = if w == 0. && h == 0. && rows <= 1 && cols <= 1 {
        vec![[0.5 * (p.x0 + x1), 0.5 * (p.y0 + y1)]]
    } else {
        d.seeds(cols, p.irr, rand)
    };
    for step in [1. - 0.25 * p.irr, 0.7]
        .into_iter()
        .take(if p.irr < 0.35 { 2 } else { 1 })
    {
        if let Some((polys, _)) = d.voronoi(&seeds) {
            for (s, poly) in seeds.iter_mut().zip(polys) {
                let mut area = 0.;
                let mut sum = [0.; 2];
                for (a, b) in poly.iter().zip(poly.iter().cycle().skip(1)) {
                    let cr = cross(a.point, b.point);
                    area += cr;
                    sum = add(sum, mul(add(a.point, b.point), cr));
                }
                if area.abs() >= 1e-12 {
                    let centroid = sum.map(|v| v / (3. * area));
                    *s = d.constrain(add(*s, mul(sub(centroid, *s), step)), [1e-3; 2])
                }
            }
        }
    }
    let (polys, images) = d.voronoi(&seeds)?;
    topology(d, &polys, &images)
}

impl Domain {
    fn constrain(&self, [mut x, mut y]: Vec2, pad: Vec2) -> Vec2 {
        if self.h > 0. {
            let k = ((y - self.y0) / self.h).floor();
            y -= k * self.h;
            x -= k * self.shift;
        } else {
            y = y.max(self.y0 + pad[1]).min(self.y1 - pad[1])
        }
        if self.w > 0. {
            x = self.x0 + (((x - self.x0) % self.w + self.w) % self.w)
        } else {
            x = x.max(self.x0 + pad[0]).min(self.x1 - pad[0])
        }
        [x, y]
    }

    fn seeds(&self, cols: usize, irr: f64, rand: &mut dyn FnMut() -> f64) -> Vec<Vec2> {
        let height = self.y1 - self.y0;
        let rows = (height / self.spacing)
            .round()
            .max(if self.h > 0. { 3. } else { 1. }) as usize;
        let cw = (self.x1 - self.x0) / cols as f64;
        let ch = height / rows as f64;
        let jitter = 0.42 + 0.42 * irr;
        let lo = 0.5 - 0.5 * jitter;
        let pad = [0.18 * cw, 0.18 * ch];
        let n = cols.saturating_mul(rows).min(MAX_SEEDS);
        let mut seeds = Vec::with_capacity(n);
        for i in 0..n {
            let r = i / cols;
            if i % cols != 0 {
                continue;
            }
            let offset = (rand() - 0.5) * 0.45 * cw;
            for c in 0..cols.min(n - i) {
                let x = self.x0 + (c as f64 + lo + rand() * jitter) * cw + offset;
                let y = self.y0 + (r as f64 + lo + rand() * jitter) * ch;
                seeds.push(self.constrain([x, y], pad));
            }
        }
        // Two passes over each pair of adjacent strata. Cross the Y seam with
        // a half-tile X shift for the brick pattern.
        let target = self.spacing * (0.86 - 0.06 * irr);
        let brick = if self.shift > 1e-6 {
            (self.shift / self.w * cols as f64).round() as i32
        } else {
            0
        };
        for _ in 0..2 {
            for i in 0..n {
                let r = i / cols;
                let c = i % cols;
                for (dr, dc) in [(0, 1), (1, -1), (1, 0), (1, 1)] {
                    let seam = r + dr >= rows;
                    if seam && self.h == 0. {
                        continue;
                    }
                    let mut nc = c as i32 + dc - if seam { brick } else { 0 };
                    if self.w > 0. {
                        nc = nc.rem_euclid(cols as i32)
                    } else if nc < 0 || nc as usize >= cols {
                        continue;
                    }
                    let j = if seam { 0 } else { r + dr } * cols + nc as usize;
                    if j >= n || j == i {
                        continue;
                    }
                    let [mut x, mut y] = sub(seeds[j], seeds[i]);
                    if self.h > 0. && y.abs() > 0.5 * self.h {
                        x -= self.shift * y.signum();
                        y -= self.h * y.signum();
                    }
                    if self.w > 0. && x.abs() > 0.5 * self.w {
                        x -= self.w * x.signum()
                    }
                    let d2 = x * x + y * y;
                    if d2 >= target * target || d2 == 0. {
                        continue;
                    }
                    let dist = d2.sqrt();
                    let push = mul([x, y], 0.45 * (target - dist) / dist);
                    seeds[i] = self.constrain(sub(seeds[i], push), pad);
                    seeds[j] = self.constrain(add(seeds[j], push), pad);
                }
            }
        }
        seeds
    }
}

#[derive(Copy, Clone)]
struct Corner {
    point: Vec2,
    // Label of the outgoing edge, either a frame side or the neighboring seed image.
    label: usize,
}
type Polygons = Vec<Vec<Corner>>;

impl Domain {
    fn voronoi(&self, seeds: &[Vec2]) -> Option<(Polygons, Vec<Image>)> {
        let mut images = Vec::with_capacity(
            seeds.len()
                * if self.h > 0. {
                    9
                } else if self.w > 0. {
                    3
                } else {
                    1
                },
        );
        for id in 0..seeds.len() {
            if self.h > 0. {
                for y in -1..=1 {
                    for x in -1..=1 {
                        images.push(Image { id, x, y })
                    }
                }
            } else {
                images.push(Image::new(id));
                if self.w > 0. {
                    for x in [-1, 1] {
                        images.push(Image { id, x, y: 0 })
                    }
                }
            }
        }
        let points: Vec<_> = images.iter().map(|&im| im.at(seeds, self)).collect();
        let gx0 = self.x0 - self.w - self.shift - self.spacing;
        let gy0 = self.y0 - self.h - self.spacing;
        let cols=(((self.x1-self.x0+2.*(self.w+self.shift+self.spacing))/self.spacing).ceil() as usize).saturating_add(1);
        let rows = (((self.y1 - self.y0 + 2. * (self.h + self.spacing)) / self.spacing).ceil()
            as usize)
            .saturating_add(1);
        // Avoid large bucket arrays on extremely thin, nonphysical domains.
        let area = cols.checked_mul(rows)?;
        if area > MAX_SEEDS * 100 {
            return None;
        }
        let mut heads = vec![NONE; area];
        let mut next = Vec::with_capacity(points.len());
        let gx = |x: f64| (((x - gx0) * self.inv) as usize).min(cols - 1);
        let gy = |y: f64| (((y - gy0) * self.inv) as usize).min(rows - 1);
        for (k, &[x, y]) in points.iter().enumerate() {
            let b = gy(y) * cols + gx(x);
            next.push(std::mem::replace(&mut heads[b], k));
        }

        let mut out = Vec::with_capacity(seeds.len());
        let mut candidates = Vec::with_capacity(32);
        let mut poly = Vec::with_capacity(16);
        let mut scratch = Vec::with_capacity(16);
        let mut dist = Vec::with_capacity(16);
        for (i, &center) in seeds.iter().enumerate() {
            let [cx, cy] = center;
            let mut range = 2. * self.spacing;
            let max_r2 = |poly: &[Corner]| {
                poly.iter()
                    .map(|v| norm2(sub(v.point, center)))
                    .fold(0., f64::max)
            };
            for _ in 0..5 {
                let r = range * 0.5;
                let (x0, l) = if self.w == 0. && cx - r <= self.x0 {
                    (self.x0, LEFT)
                } else {
                    (cx - r, ARTIFICIAL)
                };
                let (x1, b) = if self.w == 0. && cx + r >= self.x1 {
                    (self.x1, RIGHT)
                } else {
                    (cx + r, ARTIFICIAL)
                };
                let (y0, bot) = if self.h == 0. && cy - r <= self.y0 {
                    (self.y0, BOTTOM)
                } else {
                    (cy - r, ARTIFICIAL)
                };
                let (y1, t) = if self.h == 0. && cy + r >= self.y1 {
                    (self.y1, TOP)
                } else {
                    (cy + r, ARTIFICIAL)
                };
                poly.clear();
                poly.extend([
                    Corner {
                        point: [x0, y0],
                        label: bot,
                    },
                    Corner {
                        point: [x1, y0],
                        label: b,
                    },
                    Corner {
                        point: [x1, y1],
                        label: t,
                    },
                    Corner {
                        point: [x0, y1],
                        label: l,
                    },
                ]);
                candidates.clear();
                for y in gy(cy - range)..=gy(cy + range) {
                    for x in gx(cx - range)..=gx(cx + range) {
                        let mut k = heads[y * cols + x];
                        while k != NONE {
                            let d2 = norm2(sub(points[k], center));
                            if images[k] != Image::new(i) && d2 <= range * range {
                                if d2 < 1e-12 {
                                    return None;
                                }
                                candidates.push((d2, k));
                            }
                            k = next[k];
                        }
                    }
                }
                candidates.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut radius = max_r2(&poly);
                for &(d2, k) in &candidates {
                    if d2 > 4. * radius + 1e-7 {
                        break;
                    }
                    let normal = mul(sub(points[k], center), 1. / d2.sqrt());
                    let rhs = dot(normal, add(center, points[k])) * 0.5;
                    dist.clear();
                    let mut any = false;
                    for v in &poly {
                        let d = dot(normal, v.point) - rhs;
                        any |= d > 1e-9;
                        dist.push(d);
                    }
                    if !any {
                        continue;
                    }
                    scratch.clear();
                    let label = INSTANCE + k;
                    for (idx, &v) in poly.iter().enumerate() {
                        let j = if idx + 1 < poly.len() { idx + 1 } else { 0 };
                        let di = dist[idx];
                        let dj = dist[j];
                        let inside = di <= 1e-9;
                        if inside {
                            if dj > 1e-9 && di > -1e-9 {
                                scratch.push(Corner { label, ..v });
                                continue;
                            }
                            scratch.push(v)
                        }
                        if inside != (dj <= 1e-9) && (inside || dj <= -1e-9) {
                            let point =
                                add(v.point, mul(sub(poly[j].point, v.point), di / (di - dj)));
                            scratch.push(Corner {
                                point,
                                label: if inside { label } else { v.label },
                            })
                        }
                    }
                    if !(3..62).contains(&scratch.len()) {
                        return None;
                    }
                    std::mem::swap(&mut poly, &mut scratch);
                    radius = max_r2(&poly);
                }
                if 4. * radius <= range * range && poly.iter().all(|v| v.label != ARTIFICIAL) {
                    out.push(poly.clone());
                    break;
                }
                range *= 2.;
            }
            if out.len() <= i {
                return None;
            }
        }
        Some((out, images))
    }
}

fn topology(d: Domain, polys: &Polygons, images: &[Image]) -> Option<Graph> {
    let n = polys.len();
    let mut g = Graph {
        d,
        orig: Vec::with_capacity(n * 2),
        vertices: Vec::with_capacity(n * 2),
        cells: Vec::with_capacity(n),
        edges: Vec::with_capacity(n * 3),
        interior: Vec::with_capacity(n * 3),
        neighbors: vec![Vec::new(); n],
    };
    let mut vmap = BTreeMap::new();
    let mut emap = BTreeMap::new();
    let mut frame = Vec::new();
    for (i, poly) in polys.iter().enumerate() {
        let mut cell = Vec::with_capacity(poly.len());
        let mut prev = poly.last()?.label;
        for &v in poly {
            // Shared corners are identified by the sorted incident seeds and frame
            // sides, independent of the periodic image in which the corner was seen.
            let mut seeds = [Image::new(i), Image::new(NONE), Image::new(NONE)];
            let mut sides = [NONE; 2];
            let mut kind = 0;
            let mut ns = 1;
            for label in [prev, v.label] {
                if label >= INSTANCE {
                    seeds[ns] = images[label - INSTANCE];
                    ns += 1
                } else {
                    sides[kind] = label;
                    kind += 1
                }
            }
            prev = v.label;
            seeds.sort_unstable();
            sides.sort_unstable();
            let mut base = seeds[0];
            for s in &mut seeds[..ns] {
                s.x -= base.x;
                s.y -= base.y
            }
            base.id = *vmap.entry((seeds, sides)).or_insert_with(|| {
                let id = g.vertices.len();
                g.vertices.push(Vertex {
                    kind,
                    side: sides[0],
                    adj: Vec::with_capacity(3),
                    cells: Vec::with_capacity(3),
                });
                g.orig.push(base.unshift(v.point, &d));
                id
            });
            cell.push(base);
        }
        for ((&v, &w), p) in cell.iter().zip(cell.iter().cycle().skip(1)).zip(poly) {
            if v.id == w.id {
                return None;
            }
            let fwd = v.id < w.id;
            let (a, b) = if fwd { (v, w) } else { (w, v) };
            let dx = b.x - a.x;
            let dy = b.y - a.y;
            let e = *emap.entry((a.id, b.id, dx, dy)).or_insert_with(|| {
                let e = g.edges.len();
                g.edges.push(Edge {
                    a: a.id,
                    b: b.id,
                    dx,
                    dy,
                    left: NONE,
                    right: NONE,
                });
                frame.push(p.label < INSTANCE);
                e
            });
            let edge = &mut g.edges[e];
            let side = if fwd { &mut edge.left } else { &mut edge.right };
            if *side != NONE {
                return None;
            }
            *side = i;
        }
        g.cells.push(cell);
    }
    for (i, e) in g.edges.iter().enumerate() {
        if frame[i] != (e.left == NONE || e.right == NONE) {
            return None;
        }
        if !frame[i] {
            g.interior.push(i);
            g.neighbors[e.left].push(e.right);
            g.neighbors[e.right].push(e.left);
        }
        for v in [e.a, e.b] {
            let vertex = &mut g.vertices[v];
            vertex.adj.push(i);
            for c in [e.left, e.right] {
                if c != NONE && !vertex.cells.contains(&c) {
                    vertex.cells.push(c)
                }
            }
        }
    }
    for v in &g.vertices {
        let boundary = v.adj.iter().filter(|&&i| frame[i]).count();
        if (v.adj.len() - boundary, boundary) != [(3, 0), (1, 2), (0, 2)][v.kind] {
            return None;
        }
    }
    Some(g)
}
