//! Arc-length parameterization of the traced cross section.
use super::*;

pub(super) struct Sample {
    pub pos: Vec3,
    pub normal: Vec3,
    pub curvature: f64,
}
pub(super) struct Curve {
    points: Vec<Vec2>,
    normals: Vec<Vec2>,
    curvature: Vec<f64>,
    cumulative: Vec<f64>,
    lengths: Vec<f64>,
    frame: Frame,
    height: f64,
    pub length: f64,
    pub closed: bool,
}

fn choose_arc(
    loops: &[Contour],
    ends: &[Vec2],
    guides: &[Vec2],
    expected: f64,
) -> Option<Vec<Vec2>> {
    if ends.len() < 2 {
        return loops
            .iter()
            .map(|lp| (&lp.poly, dist_to_poly_edges2(&lp.poly, guides[0])))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .filter(|(_, d)| *d <= 3.)
            .map(|(poly, _)| poly.clone());
    }
    let mut best = None;
    let mut score = f64::INFINITY;
    for lp in loops {
        let points = &lp.poly;
        let closest = |p| {
            points
                .iter()
                .enumerate()
                .map(|(i, &q)| (i, dist_sq2(p, q)))
                .min_by(|a, b| a.1.total_cmp(&b.1))
        };
        let (a, da) = closest(ends[0])?;
        let (b, db) = closest(ends[1])?;
        if a == b || da > 9. || db > 9. {
            continue;
        }
        for (from, to, start, end) in [(a, b, ends[0], ends[1]), (b, a, ends[1], ends[0])] {
            let mut arc = vec![points[from]];
            let mut i = from;
            while i != to {
                i = (i + 1) % points.len();
                arc.push(points[i]);
            }
            if dist_sq2(points[from], start) <= 6.25 {
                arc[0] = start
            }
            if dist_sq2(points[to], end) <= 6.25 {
                *arc.last_mut().unwrap() = end
            }
            let guide_err = guides
                .iter()
                .map(|&p| {
                    arc.windows(2)
                        .map(|pair| dist_sq2(p, closest_on_segment2(pair[0], pair[1], p)))
                        .fold(f64::INFINITY, f64::min)
                        .sqrt()
                })
                .sum::<f64>()
                / guides.len() as f64;
            let length = arc
                .windows(2)
                .map(|pair| len2(sub2(pair[1], pair[0])))
                .sum::<f64>();
            let length_err = if expected > 1. {
                (length - expected).abs() / expected
            } else {
                0.
            };
            let cost = 4. * guide_err + 10. * length_err;
            if cost < score {
                score = cost;
                best = Some(arc)
            }
        }
    }
    best
}

fn interpolate(a: Vec2, b: Vec2, t: f64) -> Vec2 {
    add2(a, sub2(b, a).map(|v| v * t))
}
fn normalized(p: Vec2, fallback: Vec2) -> Vec2 {
    let l = len2(p);
    if l > 1e-9 { p.map(|v| v / l) } else { fallback }
}
impl Curve {
    pub(super) fn fit(
        loops: &[Contour],
        ends: &[Vec2],
        guides: &[Vec2],
        expected: f64,
        frame: Frame,
        height: f64,
    ) -> Option<Self> {
        let closed = ends.len() < 2;
        let arc = choose_arc(loops, ends, guides, expected)?;
        let mut points = vec![];
        for (a, b) in edges2(&arc).take(arc.len() - usize::from(!closed)) {
            let len = len2(sub2(b, a));
            if len < 1e-4 {
                continue;
            }
            let divisions = (len / 2.5).ceil() as usize;
            for k in 0..divisions {
                points.push(interpolate(a, b, k as f64 / divisions as f64));
            }
        }
        if !closed {
            points.push(*arc.last()?)
        }
        let m = points.len();
        if m < 3 {
            return None;
        }
        let count = m - usize::from(!closed);
        let mut cumulative = vec![0.];
        let mut lengths = Vec::with_capacity(count);
        let mut tangents = Vec::with_capacity(count);
        let mut length = 0.;
        for (a, b) in edges2(&points).take(count) {
            let d = sub2(b, a);
            let l = len2(d);
            length += l;
            cumulative.push(length);
            lengths.push(l);
            tangents.push(if l > 1e-9 { d.map(|v| v / l) } else { [1., 0.] });
        }
        if length < 2. {
            return None;
        }
        let mut curvature = Vec::with_capacity(m);
        let mut vertex = Vec::with_capacity(m);
        for i in 0..m {
            let prev = (i + count - 1) % count;
            let next = i % count;
            let mut n = [0.; 2];
            // Outward is always the right normal of the oriented contour.
            for (index, valid) in [(prev, i > 0 || closed), (next, i < count || closed)] {
                if valid {
                    let [x, y] = tangents[index];
                    n[0] += y * lengths[index];
                    n[1] -= x * lengths[index];
                }
            }
            vertex.push(normalized(n, [1., 0.]));
            let ds = 0.5 * (lengths[prev] + lengths[next]);
            let k = if (closed || (i > 0 && i < m - 1)) && ds > 1e-4 {
                let a = tangents[prev];
                let b = tangents[next];
                let turn = (a[0] * b[1] - a[1] * b[0]).atan2(dot2(a, b).clamp(-1., 1.));
                turn / ds
            } else {
                0.
            };
            curvature.push(k);
        }
        let normals = vertex
            .iter()
            .enumerate()
            .map(|(i, &n)| {
                if !closed && (i == 0 || i == m - 1) {
                    return n;
                }
                let smoothed = add2(
                    add2(vertex[(i + m - 1) % m], n.map(|v| 2. * v)),
                    vertex[(i + 1) % m],
                );
                normalized(smoothed, n)
            })
            .collect();
        Some(Self {
            points,
            normals,
            curvature,
            cumulative,
            lengths,
            frame,
            height,
            length,
            closed,
        })
    }
    fn locate(&self, [s, h]: Vec2) -> (usize, usize, f64, Vec3) {
        let s = if self.closed {
            ((s % self.length) + self.length) % self.length
        } else {
            s.clamp(0., self.length)
        };
        let i = self.cumulative[..self.lengths.len()]
            .partition_point(|&v| v <= s)
            .saturating_sub(1);
        let j = (i + 1) % self.points.len();
        let len = self.lengths[i];
        let t = if len > 1e-9 {
            ((s - self.cumulative[i]) / len).clamp(0., 1.)
        } else {
            0.
        };
        let p = interpolate(self.points[i], self.points[j], t);
        (i, j, t, self.frame.at(p, self.height + h))
    }
    pub(super) fn position(&self, p: Vec2) -> Vec3 {
        self.locate(p).3
    }
    pub(super) fn sample(&self, p: Vec2) -> Sample {
        let (i, j, t, pos) = self.locate(p);
        let n = interpolate(self.normals[i], self.normals[j], t);
        let [nx, ny] = normalized(n, n);
        let basis = self.frame.basis;
        let normal = norm3(add3(scale3(basis.x, nx), scale3(basis.y, ny))).unwrap_or(basis.x);
        let curvature = self.curvature[i] + (self.curvature[j] - self.curvature[i]) * t;
        Sample {
            pos,
            normal,
            curvature,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn square() -> Contour {
        Contour::new(vec![[0., 0.], [10., 0.], [10., 10.], [0., 10.]])
    }
    fn plane() -> Frame {
        Frame {
            anchor: [0.; 3],
            basis: ortho_basis([0., 0., 1.]),
        }
    }
    #[test]
    fn open_wall_chooses_guided_arc_and_clamps_at_seam() {
        let wall = Curve::fit(
            &[square()],
            &[[10., 0.], [0., 0.]],
            &[[5., 0.]],
            10.,
            plane(),
            3.,
        )
        .unwrap();
        assert_eq!(wall.length, 10.);
        assert_eq!(wall.sample([5., 0.]).normal, [0., -1., 0.]);
        assert_eq!(wall.position([11., 2.]), [10., 0., 5.]);
    }
    #[test]
    fn closed_wall_wraps_both_ways() {
        let wall = Curve::fit(&[square()], &[], &[[5., 0.]], 40., plane(), 0.).unwrap();
        assert_eq!(wall.position([-5., 0.]), [0., 5., 0.]);
        assert_eq!(wall.position([45., 0.]), [5., 0., 0.]);
        assert!(wall.sample([0., 0.]).curvature > 0.);
    }
}
