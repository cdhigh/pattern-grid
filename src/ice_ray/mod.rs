//! Ice Ray lattice. A labelled Voronoi graph supplies the topology, then each
//! interior junction picks a terminating edge (stem) and two through edges.
//! Fit the resulting straight lines and intersect them to get the final cells.
use crate::math::{Vec2, add2 as add, dot2 as dot, sub2 as sub};
use std::f64::consts::PI;
mod fit;
mod stems;
mod voronoi;

const SPACING: f64 = 1.08;
const MAX_SEEDS: usize = 750;
const BOTTOM: usize = 0;
const RIGHT: usize = 1;
const TOP: usize = 2;
const LEFT: usize = 3;
const NONE: usize = usize::MAX;
const MAX_SEGMENTS: usize = 3;
const MAX_SIDE: usize = 1;

#[derive(Clone, Copy)]
pub struct IceRayParams {
    pub x0: f64,
    pub x1: f64,
    pub y0: f64,
    pub y1: f64,
    pub wrap_w: f64,
    pub size: f64,
    pub web: f64,
    pub irr: f64,
}

#[derive(Default)]
pub struct IceRayNetwork {
    pub cells: Vec<Vec<Vec2>>,
    // Only these diagnostics affect the choice of solution. Avoid materializing
    // the debug line segments (and their clipped tile copies) in the plugin.
    violations: usize,
    unions: usize,
    invalid: usize,
}
impl IceRayNetwork {
    fn score(&self) -> usize {
        self.violations + self.unions + self.invalid
    }
}

fn mul(a: Vec2, s: f64) -> Vec2 {
    [a[0] * s, a[1] * s]
}
fn cross(a: Vec2, b: Vec2) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}
fn norm2(a: Vec2) -> f64 {
    dot(a, a)
}
fn unit(a: Vec2) -> Vec2 {
    let d = norm2(a).sqrt();
    let d = if d == 0. { 1e-12 } else { d };
    [a[0] / d, a[1] / d]
}

#[derive(Clone, Copy)]
struct Domain {
    x0: f64,
    x1: f64,
    y0: f64,
    y1: f64,
    w: f64,
    h: f64,
    shift: f64,
    spacing: f64,
    inv: f64,
    min_edge: f64,
    max_len: f64,
    forbid_opposite: bool,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
struct Image {
    id: usize,
    x: i32,
    y: i32,
}
impl Image {
    fn new(id: usize) -> Self {
        Self { id, x: 0, y: 0 }
    }
    #[inline]
    fn at(self, p: &[Vec2], d: &Domain) -> Vec2 {
        let [x, y] = p[self.id];
        if self.x == 0 && self.y == 0 {
            return [x, y];
        }
        [
            x + self.x as f64 * d.w + self.y as f64 * d.shift,
            y + self.y as f64 * d.h,
        ]
    }
    fn unshift(self, [x, y]: Vec2, d: &Domain) -> Vec2 {
        [
            x - self.x as f64 * d.w - self.y as f64 * d.shift,
            y - self.y as f64 * d.h,
        ]
    }
}
#[derive(Default)]
struct Vertex {
    // 0 interior, 1 terminates at frame, 2 corner.
    kind: usize,
    side: usize,
    adj: Vec<usize>,
    cells: Vec<usize>,
}
#[derive(Clone, Copy)]
struct Edge {
    a: usize,
    b: usize,
    dx: i32,
    dy: i32,
    left: usize,
    right: usize,
}
impl Edge {
    fn other(self, from: Image) -> Image {
        if from.id == self.a {
            Image {
                id: self.b,
                x: from.x + self.dx,
                y: from.y + self.dy,
            }
        } else {
            Image {
                id: self.a,
                x: from.x - self.dx,
                y: from.y - self.dy,
            }
        }
    }
}
struct Graph {
    d: Domain,
    orig: Vec<Vec2>,
    vertices: Vec<Vertex>,
    cells: Vec<Vec<Image>>,
    edges: Vec<Edge>,
    interior: Vec<usize>,
    neighbors: Vec<Vec<usize>>,
}

impl Graph {
    fn opposite(&self, v: usize, w: usize) -> bool {
        let a = &self.vertices[v];
        let b = &self.vertices[w];
        self.d.forbid_opposite && a.kind == 1 && b.kind == 1 && a.side.abs_diff(b.side) == 2
    }
}

fn solve(
    p: IceRayParams,
    h: f64,
    shift: f64,
    rand: &mut dyn FnMut() -> f64,
) -> Option<IceRayNetwork> {
    let g = voronoi::build(p, h, shift, rand)?;
    let (lines, unions) = stems::solve(&g, rand)?;
    let mut net = fit::solve(&g, lines)?;
    net.unions = unions;
    Some(net)
}

pub fn build_ice_ray_network(p: IceRayParams, rand: &mut dyn FnMut() -> f64) -> IceRayNetwork {
    let wrap = p.wrap_w > 1e-6;
    let width = if wrap { p.wrap_w } else { p.x1 - p.x0 };
    let height = p.y1 - p.y0;
    let a = (p.size + p.web) * SPACING;
    if !(width > 1e-6 && height > 1e-6 && a > 1e-6) {
        return IceRayNetwork::default();
    }
    let n = width * height / (a * a * 0.866);

    // Bound the combinatorial solve to a single repeating torus on large panels.
    if n > 140. {
        let k = (width / (8. * a)).round().max(1.) as i32;
        let (w, h, shift) = if wrap {
            let w = width / k as f64;
            (w, (64. / (w / a).max(3.)).round().clamp(6., 10.) * a, 0.)
        } else {
            (8. * a, 8. * a, 4. * a)
        };
        let tile = IceRayParams {
            x0: 0.,
            x1: w,
            y0: 0.,
            y1: h,
            wrap_w: w,
            ..p
        };
        let mut best: Option<IceRayNetwork> = None;
        for attempt in 0..6 {
            if let Some(net) = solve(tile, h, shift, rand) {
                let better = best
                    .as_ref()
                    .is_none_or(|b| (net.invalid, net.score()) < (b.invalid, b.score()));
                if better {
                    best = Some(net);
                }
                let cur = best.as_ref().unwrap();
                if cur.invalid == 0 && (cur.violations <= 4 && cur.unions <= 1 || attempt >= 1) {
                    break;
                }
            }
        }
        if let Some(mut net) = best {
            let phase = [rand() * w, rand() * h];
            net.cells = repeat_tile(&net.cells, p, [w, h], shift, phase, k);
            return net;
        }
    }

    let mut best = None;
    for _ in 0..if n > 85. { 1 } else { 2 } {
        if let Some(net) = solve(p, 0., 0., rand) {
            if net.score() == 0 {
                return net;
            }
            if best
                .as_ref()
                .is_none_or(|b: &IceRayNetwork| net.score() < b.score())
            {
                best = Some(net)
            }
        }
    }
    best.unwrap_or_default()
}

fn repeat_tile(
    cells: &[Vec<Vec2>],
    p: IceRayParams,
    [w, h]: Vec2,
    shift: f64,
    [ox, oy]: Vec2,
    k: i32,
) -> Vec<Vec<Vec2>> {
    let wrap = p.wrap_w > 1e-6;
    let pad = 2.5 * ((p.size + p.web) * SPACING);
    let bounds: Vec<_> = cells
        .iter()
        .map(|poly| {
            poly.iter().fold(
                [
                    f64::INFINITY,
                    f64::NEG_INFINITY,
                    f64::INFINITY,
                    f64::NEG_INFINITY,
                ],
                |[l, r, b, t], &[x, y]| [l.min(x), r.max(x), b.min(y), t.max(y)],
            )
        })
        .collect();
    let mut out = Vec::new();
    let mut scratch = Vec::new();
    for ty in ((p.y0 - oy - pad) / h).floor() as i32..=((p.y1 - oy + pad) / h).ceil() as i32 {
        let dy = oy + ty as f64 * h;
        let sx = ty as f64 * shift;
        let cols = if wrap {
            0..=k - 1
        } else {
            ((p.x0 - ox - sx - pad) / w).floor() as i32..=((p.x1 - ox - sx + pad) / w).ceil() as i32
        };
        for tx in cols {
            let dx = if wrap { p.x0 } else { ox } + tx as f64 * w + sx;
            for (poly, &[l, r, b, t]) in cells.iter().zip(&bounds) {
                if t + dy <= p.y0 + 1e-6
                    || b + dy >= p.y1 - 1e-6
                    || (!wrap && (r + dx <= p.x0 + 1e-6 || l + dx >= p.x1 - 1e-6))
                {
                    continue;
                }
                let mut pts: Vec<_> = poly.iter().map(|&v| add(v, [dx, dy])).collect();
                for (axis, sign, bound, clip) in [
                    (1, -1., p.y0, b + dy < p.y0),
                    (1, 1., p.y1, t + dy > p.y1),
                    (0, -1., p.x0, !wrap && l + dx < p.x0),
                    (0, 1., p.x1, !wrap && r + dx > p.x1),
                ] {
                    if !clip || pts.len() < 3 {
                        continue;
                    }
                    scratch.clear();
                    for (&a, &b) in pts.iter().zip(pts.iter().cycle().skip(1)) {
                        let da = sign * (a[axis] - bound);
                        let db = sign * (b[axis] - bound);
                        if da <= 1e-9 {
                            scratch.push(a)
                        }
                        if (da <= 1e-9) != (db <= 1e-9) {
                            scratch.push(add(a, mul(sub(b, a), da / (da - db))))
                        }
                    }
                    std::mem::swap(&mut pts, &mut scratch);
                }
                if pts.len() >= 3 {
                    out.push(pts)
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::{mulberry32, poly_area2};

    fn generate(width: f64, height: f64, wrap: bool, irr: f64) -> Vec<Vec<Vec2>> {
        let p = IceRayParams {
            x0: -width / 2.,
            x1: width / 2.,
            y0: -height / 2.,
            y1: height / 2.,
            wrap_w: if wrap { width } else { 0. },
            size: 6.,
            web: 1.5,
            irr,
        };
        build_ice_ray_network(p, &mut mulberry32(42)).cells
    }

    #[test]
    fn single_seed_and_empty_domain() {
        assert!(generate(0., 5., false, 0.7).is_empty());
        assert_eq!(
            generate(5., 5., false, 0.7),
            vec![vec![[-2.5, -2.5], [2.5, -2.5], [2.5, 2.5], [-2.5, 2.5]]]
        );
    }

    #[test]
    fn partitions_match_typescript() {
        // Weighted coordinate sums from the TS solver check both ordering and geometry.
        for (width, height, wrap, irr, count, checksum) in [
            (30., 20., false, 0.7, 8, 522.6931662397247),
            (50., 50., false, 0.3, 36, 1230.1523804197645),
            (100., 50., true, 0.9, 72, 4037.7434963691385),
            (150., 120., false, 0.7, 320, 2051.385661915847),
            (200., 200., true, 0.5, 624, 900.4371708242238),
        ] {
            let cells = generate(width, height, wrap, irr);
            assert_eq!(cells.len(), count);
            let sum: f64 = cells
                .iter()
                .flatten()
                .flatten()
                .enumerate()
                .map(|(i, v)| v * (1 + i % 19) as f64)
                .sum();
            assert!((sum - checksum).abs() < 1e-6, "{width}x{height} sum {sum}");
            let area: f64 = cells.iter().map(|p| poly_area2(p)).sum();
            assert!(
                (area - width * height).abs() < 1e-6,
                "{width}x{height} area {area}"
            );
        }
    }
}
