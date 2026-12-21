//! Infer a full revolution axis from circular boundaries and sampled symmetry.
use super::*;

pub(super) struct Axis {
    pub origin: Vec3,
    pub dir: Vec3,
    pub radial: Vec3,
    pub reference: Vec3,
    pub normal: Option<Vec3>,
    pub rims: Vec<(Vec3, f64)>,
}

struct Rim {
    center: Vec3,
    radius: f64,
    sample: Vec3,
    adjacent: Option<Vec3>,
}
fn rims(input: &FaceInput) -> Vec<Rim> {
    let mut rims = vec![];
    for e in input.edges {
        if dist3(e.start, e.end) > 0.05 {
            continue;
        }
        let radius = 0.5 * dist3(e.start, e.mid);
        if radius <= 0.05
            || (e.length > 0. && (e.length - TAU * radius).abs() > (0.12 * e.length).max(0.6))
        {
            continue;
        }
        let center = scale3(add3(e.start, e.mid), 0.5);
        let sample = norm3(sub3(e.start, center)).unwrap_or([1., 0., 0.]);
        let adjacent = incident(&e.name)
            .filter(|&part| part != input.face.name)
            .find_map(|part| {
                let f = input.all_faces.iter().find(|f| f.name == part)?;
                f.plane_normal
                    .or_else(|| f.cylinder.map(|c| c.axis))
                    .or_else(|| f.cone.map(|c| c.axis))
                    .or_else(|| f.torus.map(|c| c.axis))
            })
            .and_then(norm3);
        rims.push(Rim {
            center,
            radius,
            sample,
            adjacent,
        })
    }
    rims
}

fn radial(v: Vec3, dir: Vec3) -> Vec3 {
    sub3(v, scale3(dir, dot3(v, dir)))
}

fn candidates(input: &FaceInput, rims: &[Rim]) -> Vec<(Vec3, Vec3)> {
    const WORLD: [Vec3; 3] = [[0., 0., 1.], [0., 1., 0.], [1., 0., 0.]];
    let center = input.face.centroid;
    let mut list = Vec::with_capacity(12);
    let mut add = |origin, raw| {
        if list.len() >= 12 {
            return;
        }
        let Some(dir) = norm3(raw) else { return };
        if !list
            .iter()
            .any(|&(o, d)| dot3(d, dir).abs() > 0.998 && len3(radial(sub3(origin, o), d)) < 0.25)
        {
            list.push((origin, dir))
        }
    };
    for rim in rims {
        if let Some(n) = rim.adjacent {
            add(rim.center, n)
        }
    }
    for (i, a) in rims.iter().enumerate() {
        for b in &rims[i + 1..] {
            let d = sub3(b.center, a.center);
            if len3(d) > 0.2 {
                add(a.center, d)
            }
        }
    }
    for face in input.all_faces {
        if let Some(c) = face.cylinder {
            add(c.origin, c.axis)
        }
        if let Some(c) = face.cone {
            add(c.apex, c.axis)
        }
        if let Some(c) = face.torus {
            add(c.center, c.axis)
        }
    }
    for rim in rims {
        for axis in WORLD {
            if dot3(rim.sample, axis).abs() < 0.05 {
                add(rim.center, axis)
            }
        }
        let toward = sub3(center, rim.center);
        if len3(toward) > 0.2 {
            add(rim.center, toward)
        }
    }
    for axis in WORLD {
        add([0.; 3], axis)
    }
    for n in input.all_faces.iter().filter_map(|f| f.plane_normal) {
        add(center, n)
    }
    for axis in WORLD {
        add(center, axis)
    }
    list
}

fn inside(item: &ClassifyItem) -> bool {
    matches!(item.class.as_str(), "inside" | "on")
}

struct Trial {
    origin: Vec3,
    dir: Vec3,
    reference: Vec3,
    normal: Option<Vec3>,
    radial: Vec3,
}
struct Ray {
    trial: usize,
    toward: Vec3,
    low: f64,
    high: f64,
    outer: bool,
}
impl Ray {
    fn at(&self, t: f64) -> f64 {
        self.low + (self.high - self.low) * t
    }
    fn transition(&self, a: &ClassifyItem, b: &ClassifyItem) -> bool {
        inside(a) == self.outer && inside(b) != self.outer
    }
}

// Refine rough axes through the centroid by scanning a diameter in the
// normal section. Select the last outer exit or the first inner entry.
fn refine(ctx: &mut Context, body: &str, center: Vec3, trials: &mut [Trial]) -> Result<()> {
    let mut rays = vec![];
    let mut points = vec![];
    for (i, t) in trials.iter_mut().enumerate() {
        if dist3(t.origin, center) >= 1e-4 {
            continue;
        }
        let delta = sub3(t.origin, t.reference);
        let Some(n) = t
            .normal
            .and_then(|n| norm3(radial(n, t.dir)))
            .or_else(|| norm3(radial(sub3(t.reference, t.origin), t.dir)))
        else {
            continue;
        };
        let distance = dot3(delta, n);
        t.origin = add3(
            t.reference,
            add3(scale3(n, distance), scale3(t.dir, dot3(delta, t.dir))),
        );
        let toward = if distance >= 0. { n } else { scale3(n, -1.) };
        let estimate = distance.abs().max(2.);
        let ray = Ray {
            trial: i,
            toward,
            low: estimate * 0.4,
            high: estimate * 3.4 + 4.,
            outer: false,
        };
        points.push(add3(t.reference, scale3(toward, 0.35)));
        for k in 0..48 {
            let d = ray.low + (ray.high - ray.low) * k as f64 / 47.;
            points.push(add3(t.reference, scale3(toward, d)));
        }
        rays.push(ray);
    }
    if rays.is_empty() {
        return Ok(());
    }
    let coarse = ctx.classify(body, &points, None)?;
    points.clear();
    let mut fine = vec![];
    for (mut ray, res) in rays.into_iter().zip(coarse.as_chunks::<49>().0) {
        let t = &trials[ray.trial];
        ray.outer = t
            .normal
            .map_or_else(|| inside(&res[0]), |n| dot3(n, ray.toward) < 0.);
        let mut pairs = res[1..].windows(2);
        let crossing = |p: &[ClassifyItem]| ray.transition(&p[0], &p[1]);
        let index = if ray.outer {
            pairs.rposition(crossing)
        } else {
            pairs.position(crossing)
        };
        if let Some(i) = index {
            let step = ray.high - ray.low;
            ray.high = ray.low + step * (i + 1) as f64 / 47.;
            ray.low += step * i as f64 / 47.;
            for k in 0..16 {
                let d = ray.low + (ray.high - ray.low) * k as f64 / 15.;
                points.push(add3(t.reference, scale3(ray.toward, d)));
            }
            fine.push(ray);
        }
    }
    if fine.is_empty() {
        return Ok(());
    }
    let hits = ctx.classify(body, &points, None)?;
    for (ray, res) in fine.into_iter().zip(hits.as_chunks::<16>().0) {
        let t = &mut trials[ray.trial];
        let d = res
            .windows(2)
            .position(|p| ray.transition(&p[0], &p[1]))
            .map_or(0.5 * (ray.low + ray.high), |i| {
                ray.at((i as f64 + 0.5) / 15.)
            });
        t.origin = add3(t.reference, scale3(ray.toward, 0.5 * d));
    }
    Ok(())
}

impl Trial {
    fn probe(&mut self, points: &mut Vec<Vec3>) -> bool {
        let rel = sub3(self.reference, self.origin);
        let z = dot3(rel, self.dir);
        let radius = radial(rel, self.dir);
        let r = len3(radius);
        if r < 0.5 {
            return false;
        }
        self.radial = scale3(radius, 1. / r);
        let Some(v) = norm3(cross3(self.dir, self.radial)) else {
            return false;
        };
        let eps = (r * 0.015).clamp(0.25, 0.45);
        let center = add3(self.origin, scale3(self.dir, z));
        let dz = scale3(self.dir, eps);
        for k in 0..12 {
            let (s, c) = (k as f64 * TAU / 12.).sin_cos();
            let dir = add3(scale3(self.radial, c), scale3(v, s));
            let p = add3(center, scale3(dir, r));
            let dr = scale3(dir, eps);
            points.extend([add3(p, dr), sub3(p, dr), add3(p, dz), sub3(p, dz)]);
        }
        true
    }
    fn symmetric(&mut self, items: &[ClassifyItem]) -> bool {
        let mut counts = [0; 4];
        for group in items.as_chunks::<4>().0 {
            for k in [0, 2] {
                let plus = inside(&group[k]);
                let minus = inside(&group[k + 1]);
                if plus != minus {
                    counts[k + usize::from(plus)] += 1
                }
            }
        }
        if counts.iter().all(|&n| n < 11) {
            return false;
        }
        if self.normal.is_none() {
            let [rp, rm, zp, zm] = counts.map(|n| if n >= 11 { 1. } else { 0. });
            self.normal = norm3(add3(
                scale3(self.radial, rp - rm),
                scale3(self.dir, zp - zm),
            ));
        }
        true
    }
}

pub(super) fn detect(ctx: &mut Context, i: &FaceInput) -> Result<Option<Axis>> {
    let rims = rims(i);
    if rims.is_empty() && i.edges.len() >= 4 && chain_edge_loops_3d(i.edges, None, 0.02).len() <= 1
    {
        let samples = edge_sample_points(i.edges);
        let mean = scale3(
            samples.iter().copied().fold([0.; 3], add3),
            1. / samples.len() as f64,
        );
        let mut lo = f64::INFINITY;
        let mut hi = 0.0_f64;
        for p in samples {
            let r = dist3(p, mean);
            lo = lo.min(r);
            hi = hi.max(r)
        }
        if hi <= 0.5 || (hi - lo) / hi >= 0.12 {
            return Ok(None);
        }
    }
    let face = i.face;
    let initial = ctx.classify(i.body, &[face.point, i.pick_point], Some(&face.name))?;
    let normal = |hit: &ClassifyItem| hit.normal.filter(|_| hit.class == "on").and_then(norm3);
    let (at_face, at_pick) = (normal(&initial[0]), normal(&initial[1]));
    let candidates = candidates(i, &rims);
    // Rims often give an exact axis on the first try. Keep this fast path
    // and batch up to five remaining trials per 256-point command.
    let mut probes = Vec::new();
    let mut first = 0;
    while first < candidates.len() {
        let count = if first == 0 && !rims.is_empty() { 1 } else { 5 };
        let end = (first + count).min(candidates.len());
        let mut trials: Vec<_> = candidates[first..end]
            .iter()
            .map(|&(origin, dir)| {
                let r = len3(radial(sub3(face.point, origin), dir));
                let user = r < 1. && len3(radial(sub3(i.pick_point, origin), dir)) > r;
                let reference = if user { i.pick_point } else { face.point };
                let normal = if user {
                    at_pick.or(at_face)
                } else {
                    at_face.or(at_pick)
                };
                Trial {
                    origin,
                    dir,
                    reference,
                    normal,
                    radial: [0.; 3],
                }
            })
            .collect();
        first = end;
        refine(ctx, i.body, face.centroid, &mut trials)?;
        probes.clear();
        trials.retain_mut(|t| t.probe(&mut probes));
        if probes.is_empty() {
            continue;
        }
        let hits = ctx.classify(i.body, &probes, None)?;
        for (mut trial, res) in trials.into_iter().zip(hits.as_chunks::<48>().0) {
            if !trial.symmetric(res) {
                continue;
            }
            let Trial {
                origin,
                mut dir,
                radial,
                reference,
                normal,
            } = trial;
            let reverse = if let Some(rim) = rims.first() {
                dot3(sub3(face.centroid, origin), dir) < dot3(sub3(rim.center, origin), dir) - 0.1
            } else {
                dir[2] < -0.5
            };
            if reverse {
                dir = scale3(dir, -1.)
            }
            return Ok(Some(Axis {
                origin,
                dir,
                radial,
                reference,
                normal,
                rims: rims.into_iter().map(|r| (r.center, r.radius)).collect(),
            }));
        }
    }
    Ok(None)
}
