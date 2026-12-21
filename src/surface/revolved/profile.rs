//! Recover the meridian of a surface of revolution by marching squares in (radius, z).
use super::*;

#[derive(Clone, Copy)]
struct Vertex {
    pos: Vec2,
    out: Vec2,
}
struct Edge {
    inside: Vec2,
    outside: Vec2,
    out: Vec2,
}
impl Edge {
    fn mid(&self) -> Vec2 {
        add2(self.inside, self.outside).map(|v| v * 0.5)
    }
}
fn inside(hit: &ClassifyItem) -> bool {
    matches!(hit.class.as_str(), "inside" | "on")
}
fn unit(v: Vec2) -> Vec2 {
    let n = len2(v);
    if n == 0. { v } else { v.map(|x| x / n) }
}
fn normal(points: &[Vertex], k: usize) -> Vec2 {
    let [x, y] = unit(sub2(
        points[(k + 1).min(points.len() - 1)].pos,
        points[k.saturating_sub(1)].pos,
    ));
    [-y, x]
}
pub(super) fn trace(ctx: &mut Context, i: &FaceInput, a: &Axis) -> Result<Option<Profile>> {
    let rz = |p| {
        let v = sub3(p, a.origin);
        let z = dot3(v, a.dir);
        [len3(sub3(v, scale3(a.dir, z))), z]
    };
    let xyz = |[r, z]: Vec2| add3(a.origin, add3(scale3(a.radial, r), scale3(a.dir, z)));
    let (mut max_r, mut min_z, mut max_z) = (1_f64, f64::INFINITY, f64::NEG_INFINITY);
    for pt in std::iter::once(i.pick_point)
        .chain(i.all_faces.iter().flat_map(|f| [f.point, f.centroid]))
        .chain(edge_sample_points(i.edges))
    {
        let [r, z] = rz(pt);
        max_r = max_r.max(r);
        min_z = min_z.min(z);
        max_z = max_z.max(z);
    }
    let area = (i.face.area.max(1.) / PI).sqrt().max(8.);
    let span = area.max(max_z - min_z);
    let (r_max, lo, hi) = if a.rims.len() >= 2 && max_z - min_z > 1. {
        (
            (max_r * 1.7 + 4.).max(area * 1.1),
            min_z - span * 0.45,
            max_z + span * 0.45,
        )
    } else {
        (
            (max_r * 2. + 4.).max(area * 1.5),
            min_z - span * 1.5,
            max_z + span * 1.8,
        )
    };
    let coarse = |k: usize| {
        [
            (k / 18) as f64 / 13. * r_max,
            lo + (k % 18) as f64 / 17. * (hi - lo),
        ]
    };
    let mut probes: Vec<_> = (0..252).map(|k| xyz(coarse(k))).collect();
    for (k, h) in ctx.classify(i.body, &probes, None)?.iter().enumerate() {
        if !inside(h) {
            continue;
        }
        let [r, z] = coarse(k);
        max_r = max_r.max(r + r_max / 13.);
        min_z = min_z.min(z - (hi - lo) / 17.);
        max_z = max_z.max(z + (hi - lo) / 17.);
    }
    let pad = ((max_z - min_z) * 0.1).max(1.5);
    let (hi, lo) = (max_z + pad, min_z - pad);
    let r_max = max_r + (max_r * 0.1).max(1.5);
    let step = len2([r_max / 31., (hi - lo) / 31.]);
    let grid = |k: usize| {
        [
            (k / 32) as f64 / 31. * r_max,
            lo + (k % 32) as f64 / 31. * (hi - lo),
        ]
    };
    probes.clear();
    probes.extend((0..1024).map(|k| xyz(grid(k))));
    let occ: Vec<_> = ctx
        .classify(i.body, &probes, None)?
        .iter()
        .map(inside)
        .collect();
    // Key a crossing by its lower vertex and edge orientation. Adjacent squares
    // share both its refinement probes and the resulting chain vertex.
    let mut indices = vec![usize::MAX; 2048];
    let mut edges = vec![];
    let mut segments = vec![];
    const TABLE: [&[(usize, usize)]; 16] = [
        &[],
        &[(3, 0)],
        &[(0, 1)],
        &[(3, 1)],
        &[(1, 2)],
        &[(3, 2), (1, 0)],
        &[(0, 2)],
        &[(3, 2)],
        &[(2, 3)],
        &[(2, 0)],
        &[(0, 3), (2, 1)],
        &[(2, 1)],
        &[(1, 3)],
        &[(1, 0)],
        &[(0, 3)],
        &[],
    ];
    for x in 0..31 {
        for y in 0..31 {
            let k = x * 32 + y;
            let mask = occ[k] as usize
                + 2 * occ[k + 32] as usize
                + 4 * occ[k + 33] as usize
                + 8 * occ[k + 1] as usize;
            let mut crossing = |code: usize| {
                let (from, delta) = [(k, 32), (k + 32, 1), (k + 1, 32), (k, 1)][code];
                let idx = &mut indices[from * 2 + usize::from(delta == 1)];
                if *idx == usize::MAX {
                    let (u, v) = (grid(from), grid(from + delta));
                    let (inside, outside) = if occ[from] { (u, v) } else { (v, u) };
                    *idx = edges.len();
                    edges.push(Edge {
                        inside,
                        outside,
                        out: sub2(outside, inside),
                    });
                }
                *idx
            };
            for &(l, r) in TABLE[mask] {
                segments.push((crossing(l), crossing(r)))
            }
        }
    }
    if segments.len() < 2 {
        return Ok(None);
    }
    for _ in 0..5 {
        probes.clear();
        probes.extend(edges.iter().map(|e| xyz(e.mid())));
        for (e, hit) in edges.iter_mut().zip(ctx.classify(i.body, &probes, None)?) {
            if inside(&hit) {
                e.inside = e.mid()
            } else {
                e.outside = e.mid()
            }
        }
    }
    let mut next = vec![None; edges.len()];
    let mut incoming = vec![false; edges.len()];
    let mut visited = vec![false; edges.len()];
    for &(l, r) in &segments {
        next[l] = Some(r);
        incoming[r] = true
    }
    let rims: Vec<_> = a.rims.iter().map(|&(c, r)| [r, rz(c)[1]]).collect();
    let reference = rz(a.reference);
    let picked = a.normal.map(|n| [dot3(n, a.radial), dot3(n, a.dir)]);
    let mut best = f64::INFINITY;
    let mut chosen = None;
    for closed in [false, true] {
        for &(start, _) in &segments {
            if visited[start] || (!closed && incoming[start]) {
                continue;
            }
            let mut pts = vec![];
            let mut cur = Some(start);
            while let Some(k) = cur {
                if visited[k] {
                    break;
                }
                visited[k] = true;
                pts.push(Vertex {
                    pos: edges[k].mid(),
                    out: edges[k].out,
                });
                cur = next[k]
            }
            if pts.len() < 2 + usize::from(closed) {
                continue;
            }
            for (arc, first, last) in split(pts, closed, &rims, step) {
                let (idx, mut score) = nearest(&arc, reference);
                if let Some(n) = picked {
                    let mut dir = normal(&arc, idx);
                    if dot2(dir, arc[idx].out) < 0. {
                        dir = dir.map(|x| -x)
                    }
                    if dot2(dir, n) < 0. {
                        score += 100.
                    }
                }
                if score < best {
                    best = score;
                    chosen = Some((arc, first, last))
                }
            }
        }
    }
    let Some((mut pts, first, last)) = chosen else {
        return Ok(None);
    };
    if best > step * 3. {
        return Ok(None);
    }
    pts.dedup_by(|a, b| len2(sub2(a.pos, b.pos)) <= 0.05);
    if pts.len() < 3 {
        return Ok(None);
    }
    let mut lengths = vec![0.];
    for pair in pts.windows(2) {
        lengths.push(lengths.last().unwrap() + len2(sub2(pair[1].pos, pair[0].pos)))
    }
    let length = *lengths.last().unwrap();
    if length < 1. {
        return Ok(None);
    }
    let mut normals: Vec<_> = (0..pts.len()).map(|k| normal(&pts, k)).collect();
    let vote: f64 = normals.iter().zip(&pts).map(|(&n, p)| dot2(n, p.out)).sum();
    if vote < 0. {
        for n in &mut normals {
            *n = n.map(|x| -x)
        }
    }
    let mut smooth = normals.clone();
    for (k, w) in normals.windows(3).enumerate() {
        smooth[k + 1] = unit(add2(add2(w[0], w[1].map(|x| 2. * x)), w[2]))
    }
    Ok(Some(Profile {
        length,
        first: first || pts[0].pos[0] > 0.8,
        last: last || pts.last().unwrap().pos[0] > 0.8,
        lengths,
        points: pts.into_iter().map(|p| p.pos).collect(),
        normals: smooth,
    }))
}

fn nearest(pts: &[Vertex], target: Vec2) -> (usize, f64) {
    pts.iter()
        .enumerate()
        .map(|(k, p)| (k, len2(sub2(p.pos, target))))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap()
}
fn split(
    pts: Vec<Vertex>,
    closed: bool,
    rims: &[Vec2],
    step: f64,
) -> Vec<(Vec<Vertex>, bool, bool)> {
    let mut cuts = BTreeMap::new();
    for &p in rims {
        let (k, d) = nearest(&pts, p);
        if d < step * 1.5 {
            cuts.insert(k, p);
        }
    }
    if cuts.len() <= usize::from(closed) {
        return vec![(pts, false, false)];
    }
    let mut bounds: Vec<_> = cuts.keys().copied().collect();
    if closed {
        bounds.push(bounds[0] + pts.len())
    } else {
        bounds.insert(0, 0);
        bounds.push(pts.len() - 1)
    }
    let mut result = vec![];
    for pair in bounds.windows(2) {
        if pair[0] == pair[1] {
            continue;
        }
        let start = pair[0];
        let end = pair[1] % pts.len();
        let mut arc = vec![];
        let snap = |k: usize| {
            cuts.get(&k)
                .filter(|&&p| len2(sub2(pts[k].pos, p)) > 0.05)
                .map(|&pos| Vertex { pos, ..pts[k] })
        };
        arc.extend(snap(start));
        arc.extend((start..=pair[1]).map(|k| pts[k % pts.len()]));
        arc.extend(snap(end));
        result.push((arc, cuts.contains_key(&start), cuts.contains_key(&end)));
    }
    result
}

pub(super) struct Profile {
    pub length: f64,
    pub first: bool,
    pub last: bool,
    pub points: Vec<Vec2>,
    lengths: Vec<f64>,
    normals: Vec<Vec2>,
}
impl Profile {
    pub fn sample(&self, s: f64) -> Sample {
        let s = s.clamp(0., self.length);
        let hi = self
            .lengths
            .partition_point(|&v| v <= s)
            .min(self.points.len() - 1);
        let lo = hi - 1;
        let t = (s - self.lengths[lo]) / (self.lengths[hi] - self.lengths[lo]).max(1e-9);
        let interpolate = |p: &[Vec2]| add2(p[lo], sub2(p[hi], p[lo]).map(|v| v * t));
        Sample {
            pos: interpolate(&self.points),
            n: unit(interpolate(&self.normals)),
            t: unit(sub2(self.points[hi], self.points[lo])),
        }
    }
}
