use super::*;

struct Chart(Basis);

impl Chart {
    fn new(center: Vec3) -> Self {
        Self(ortho_basis(center))
    }

    fn project(&self, p: Vec3) -> Vec2 {
        let Basis { x, y, z } = self.0;
        let height = dot3(p, z);
        [dot3(p, x) / height, dot3(p, y) / height]
    }

    fn lift(&self, [u, v]: Vec2) -> Vec3 {
        let Basis { x, y, z } = self.0;
        norm3(add3(z, add3(scale3(x, u), scale3(y, v)))).unwrap()
    }
}

pub(super) fn network(r: f64, spec: &GridSpec, cap: usize) -> Result<Vec<Polygon>> {
    let pitch = (spec.size + spec.web)
        * if spec.shape == CellShape::IceRay {
            1.08
        } else {
            1.
        };
    let (min, area_per_cell) = match spec.shape {
        CellShape::Kumiko => (12, 3_f64.sqrt() * 0.25),
        CellShape::Kagome => (8, 2. * 3_f64.sqrt() / 3.),
        _ => (6, 3_f64.sqrt() * 0.5),
    };
    let nominal = (4. * PI / area_per_cell * (r / pitch).powi(2)).round() as usize;
    if cap < min {
        return Err(invalid(
            "max_cells",
            format!("This spherical pattern needs at least {min} cells."),
        ));
    }
    let count = nominal.clamp(min, cap);
    let angle = spec.angle_deg.to_radians();
    let mut random = mulberry32(spec.seed);
    let cells = match spec.shape {
        CellShape::Voronoi => voronoi(count, angle, 0.42 * spec.irregularity, &mut random),
        CellShape::IceRay => {
            let cells = voronoi(
                (count / 6).max(6),
                angle,
                0.30 * spec.irregularity,
                &mut random,
            );
            split_cells(
                cells,
                count,
                0.5 * spec.web / r,
                spec.irregularity,
                &mut random,
            )
        }
        CellShape::Kumiko => kumiko(count, cap, angle),
        CellShape::Kagome => kagome(count, cap, angle),
        _ => unreachable!(),
    };
    Ok(cells)
}

fn voronoi(
    count: usize,
    angle: f64,
    jitter: f64,
    random: &mut impl FnMut() -> f64,
) -> Vec<Polygon> {
    let phase = angle + TAU * random();
    let spacing = (4. * PI / count as f64).sqrt();
    let jitter = if count < 12 { jitter.min(0.24) } else { jitter };
    let sites: Vec<_> = (0..count)
        .map(|i| {
            let z = 1. - 2. * (i as f64 + 0.5) / count as f64;
            let (sin, cos) = (phase + i as f64 * PI * (3. - 5_f64.sqrt())).sin_cos();
            let xy = (1. - z * z).sqrt();
            let chart = Chart::new([cos * xy, sin * xy, z]);
            let (dy, dx) = (TAU * random()).sin_cos();
            let offset = spacing * jitter * random().sqrt();
            chart.lift([dx * offset, dy * offset])
        })
        .collect();
    // Sort sites by z so each cell visits nearby sites first and breaks once
    // no remaining z-band can intersect the current gnomonic bounding circle.
    let mut by_z: Vec<usize> = (0..sites.len()).collect();
    by_z.sort_unstable_by(|&a, &b| sites[a][2].total_cmp(&sites[b][2]));
    let mut rank = vec![0usize; sites.len()];
    for (pos, &idx) in by_z.iter().enumerate() {
        rank[idx] = pos;
    }
    let sorted: Vec<Vec3> = by_z.iter().map(|&idx| sites[idx]).collect();
    let mut poly = Vec::with_capacity(16);
    let mut scratch = Vec::with_capacity(16);
    sites
        .iter()
        .enumerate()
        .map(|(i, &site)| {
            let chart = Chart::new(site);
            // Great-circle bisectors become straight half-planes in this chart.
            // Every site participates, including neighbors across any modeling seam.
            let bound = 8.;
            poly.clear();
            poly.extend([
                [-bound, -bound],
                [bound, -bound],
                [bound, bound],
                [-bound, bound],
            ]);
            let mut r2 = 2. * bound * bound;
            let mut c_limit = (1. - r2) / (1. + r2) - 1e-6;
            let pos = rank[i];
            let mut left = pos;
            let mut right = pos + 1;
            let n = sorted.len();
            loop {
                let l_ok = left > 0 && {
                    let dz = site[2] - sorted[left - 1][2];
                    1. - 0.5 * dz * dz >= c_limit
                };
                let r_ok = right < n && {
                    let dz = sorted[right][2] - site[2];
                    1. - 0.5 * dz * dz >= c_limit
                };
                let other = match (l_ok, r_ok) {
                    (true, true) => {
                        if site[2] - sorted[left - 1][2] <= sorted[right][2] - site[2] {
                            left -= 1;
                            sorted[left]
                        } else {
                            let o = sorted[right];
                            right += 1;
                            o
                        }
                    }
                    (true, false) => {
                        left -= 1;
                        sorted[left]
                    }
                    (false, true) => {
                        let o = sorted[right];
                        right += 1;
                        o
                    }
                    (false, false) => break,
                };
                let c = dot3(other, site);
                if c < c_limit {
                    continue;
                }
                let d = sub3(other, site);
                if clip_in_place(
                    &mut poly,
                    &mut scratch,
                    [dot3(d, chart.0.x), dot3(d, chart.0.y)],
                    -dot3(d, site),
                ) {
                    r2 = poly.iter().map(|&p| dot2(p, p)).fold(0., f64::max);
                    // Add a tiny margin so dot(p, n) <= rhs - 1e-8 for any skipped site.
                    let r2_pad = r2 + 1e-5;
                    c_limit = (1. - r2_pad) / (1. + r2_pad) - 1e-6;
                }
            }
            poly.iter().map(|&p| chart.lift(p)).collect()
        })
        .collect()
}

fn inset_in_chart(poly: &[Vec2], half_web: f64, scratch: &mut Vec<Vec2>) -> Vec<Vec2> {
    let mut result = poly.to_vec();
    for (a, b) in edges2(poly) {
        let [dx, dy] = sub2(b, a);
        let length = dx.hypot(dy);
        if length <= 1e-8 {
            continue;
        }
        let dir = [dy / length, -dx / length];
        let mid = add2(a, b).map(|k| k * 0.5);
        let rhs = dot2(a, dir);
        // Scale the local offset to match spherical distance at the edge midpoint.
        let scale = ((1. + dot2(mid, mid)) * (1. + rhs * rhs)).sqrt();
        clip_in_place(&mut result, scratch, dir, rhs - half_web * scale);
    }
    result
}

pub(super) fn inset(poly: &[Vec3], half_web: f64) -> Option<Polygon> {
    let chart = Chart::new(normal(poly));
    let points: Vec<_> = poly.iter().map(|&q| chart.project(q)).collect();
    let mut scratch = Vec::with_capacity(points.len() + 4);
    let mut result = inset_in_chart(&points, half_web, &mut scratch);
    // Drop microscopic edges left when an offset passes through a vertex.
    let min_edge = half_web * 0.06;
    for i in (0..result.len()).rev() {
        if result.len() < 3 {
            return None;
        }
        if len2(sub2(result[i], result[(i + 1) % result.len()])) < min_edge {
            result.remove(i);
        }
    }
    (poly_area2(&result) > half_web * half_web * 0.1)
        .then(|| result.into_iter().map(|q| chart.lift(q)).collect())
}

fn solid_angle(poly: &[Vec3]) -> f64 {
    poly[1..]
        .windows(2)
        .map(|e| {
            let a = poly[0];
            let (b, c) = (e[0], e[1]);
            2. * dot3(a, cross3(b, c)).atan2(1. + dot3(a, b) + dot3(b, c) + dot3(c, a))
        })
        .sum()
}

// A split is a single great-circle segment. It terminates at the existing
// edges of its parent, which remain the through-lines of the two T-junctions.
fn split(
    poly: &[Vec3],
    half_web: f64,
    irregularity: f64,
    random: &mut impl FnMut() -> f64,
) -> Option<[Polygon; 2]> {
    let chart = Chart::new(normal(poly));
    let points: Vec<_> = poly.iter().map(|&q| chart.project(q)).collect();
    let axis = points
        .iter()
        .enumerate()
        .flat_map(|(i, &p)| points[i + 1..].iter().map(move |&q| sub2(q, p)))
        .max_by(|a, b| dot2(*a, *a).total_cmp(&dot2(*b, *b)))?;
    let axis = axis.map(|x| x / len2(axis));
    let area = poly_area2(&points);
    let swing = (random() - 0.5) * irregularity;
    let offset = (random() - 0.5) * irregularity;
    let mut scratch = Vec::with_capacity(points.len() + 4);
    for (turn, shift) in [
        (0.9 * swing, 0.28 * offset),
        (-0.6 * swing, -0.18 * offset),
        (0.22, 0.),
        (-0.22, 0.),
        (0., 0.),
    ] {
        let dir = rot2(axis, turn);
        let (lo, hi) = points
            .iter()
            .map(|&q| dot2(dir, q))
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
                (lo.min(v), hi.max(v))
            });
        let rhs = lo + (hi - lo) * (0.5 + shift);
        let kids = [1., -1.].map(|sign| {
            let mut child = points.clone();
            clip_in_place(&mut child, &mut scratch, dir.map(|x| x * sign), rhs * sign);
            child
        });
        if kids.iter().all(|kid| {
            poly_area2(kid) > area * 0.22
                && edges2(kid).all(|(a, b)| len2(sub2(b, a)) > half_web * 0.8)
                && poly_area2(&inset_in_chart(kid, half_web, &mut scratch)) > area * 0.045
        }) {
            return Some(kids.map(|kid| kid.into_iter().map(|q| chart.lift(q)).collect()));
        }
    }
    None
}

fn split_cells(
    mut cells: Vec<Polygon>,
    count: usize,
    web: f64,
    irregularity: f64,
    random: &mut impl FnMut() -> f64,
) -> Vec<Polygon> {
    use std::collections::BinaryHeap;
    // Non-negative solid angles share the exact order of their IEEE-754 bits,
    // and comparing index second preserves max_by's last-maximum tie-break.
    let mut heap: BinaryHeap<(u64, usize)> = cells
        .iter()
        .enumerate()
        .map(|(i, q)| (solid_angle(q).max(0.).to_bits(), i))
        .collect();
    while cells.len() < count {
        let Some((bits, index)) = heap.pop() else {
            break;
        };
        if bits == 0 {
            break;
        }
        if let Some([a, b]) = split(&cells[index], web, irregularity, random) {
            let area_a = solid_angle(&a).max(0.).to_bits();
            let area_b = solid_angle(&b).max(0.).to_bits();
            let next_idx = cells.len();
            cells[index] = a;
            cells.push(b);
            heap.push((area_a, index));
            heap.push((area_b, next_idx));
        }
    }
    cells
}

fn platonic_vertices(solid: u8, angle: f64) -> Vec<Vec3> {
    let raw = match solid {
        0 => vec![[1., 1., 1.], [1., -1., -1.], [-1., 1., -1.], [-1., -1., 1.]],
        1 => directions().take(6).collect(),
        _ => {
            let phi = (1. + 5_f64.sqrt()) * 0.5;
            [-1., 1.]
                .into_iter()
                .flat_map(|a| {
                    [-phi, phi]
                        .into_iter()
                        .flat_map(move |b| [[0., a, b], [b, 0., a], [a, b, 0.]])
                })
                .collect()
        }
    };
    let (s, c) = angle.sin_cos();
    raw.into_iter()
        .map(|[x, y, z]| norm3([c * x - s * y, s * x + c * y, z]).unwrap())
        .collect()
}

fn geodesic_triangles(points: &[Vec3], n: usize, mut visit: impl FnMut([Vec3; 3])) {
    let edge = points[1..]
        .iter()
        .map(|&v| dist3(v, points[0]))
        .fold(2., f64::min);
    let touches = |a, b| (dist3(a, b) - edge).abs() < 1e-8;
    for (i, &a) in points.iter().enumerate() {
        for (j, &b) in points
            .iter()
            .enumerate()
            .skip(i + 1)
            .filter(|&(_, &v)| touches(a, v))
        {
            for &c in points[j + 1..]
                .iter()
                .filter(|&&v| touches(a, v) && touches(b, v))
            {
                let (b, c) = if dot3(a, cross3(b, c)) > 0. {
                    (b, c)
                } else {
                    (c, b)
                };
                let vertex = |u, v| {
                    norm3(add3(
                        add3(scale3(a, (n - u - v) as f64), scale3(b, u as f64)),
                        scale3(c, v as f64),
                    ))
                    .unwrap()
                };
                for u in 0..n {
                    for v in 0..n - u {
                        visit([vertex(u, v), vertex(u + 1, v), vertex(u, v + 1)]);
                        if u + v + 1 < n {
                            visit([vertex(u + 1, v), vertex(u + 1, v + 1), vertex(u, v + 1)]);
                        }
                    }
                }
            }
        }
    }
}

fn kumiko(target: usize, cap: usize, angle: f64) -> Vec<Polygon> {
    // All faces share the same subdivision along their edges. A radial spoke
    // goes from each triangle vertex to its center, as in the planar motif.
    let solid = if target < 18 || cap < 24 {
        0
    } else if target < 46 || cap < 60 {
        1
    } else {
        2
    };
    let points = platonic_vertices(solid, angle);
    let base = 6 * points.len() - 12;
    let n = ((target as f64 / base as f64).sqrt().round() as usize)
        .min(((cap / base) as f64).sqrt() as usize)
        .max(1);
    let mut openings = Vec::with_capacity(base * n * n);
    geodesic_triangles(&points, n, |triangle| {
        let center = normal(&triangle);
        openings.extend((0..3).map(|k| vec![triangle[k], triangle[(k + 1) % 3], center]));
    });
    openings
}

fn kagome(target: usize, cap: usize, angle: f64) -> Vec<Polygon> {
    // Rectify a subdivided Platonic solid: each triangle yields one inner
    // midpoint triangle and each geodesic vertex yields one surrounding polygon.
    let solid = if target < 11 || cap < 14 {
        0
    } else if target < 23 || cap < 32 {
        1
    } else {
        2
    };
    let points = platonic_vertices(solid, angle);
    let base = 3 * points.len() - 6;
    let n = (((target.saturating_sub(2)) as f64 / base as f64)
        .sqrt()
        .round() as usize)
        .min((((cap.saturating_sub(2)) / base) as f64).sqrt() as usize)
        .max(1);
    let key = |p: Vec3| p.map(|x| (x * 1e7).round() as i64);
    let mut midpoints = BTreeMap::<[i64; 3], Vec3>::new();
    let mut around = BTreeMap::<[i64; 3], BTreeMap<[i64; 3], [i64; 3]>>::new();
    let mut openings = Vec::with_capacity(base * n * n + 2);
    geodesic_triangles(&points, n, |[a, b, c]| {
        let mut mid = |u, v| {
            let m = norm3(add3(u, v)).unwrap();
            let k = key(m);
            let p = *midpoints.entry(k).or_insert(m);
            (k, p)
        };
        let (kab, mab) = mid(a, b);
        let (kbc, mbc) = mid(b, c);
        let (kca, mca) = mid(c, a);
        openings.push(vec![mab, mbc, mca]);
        around.entry(key(a)).or_default().insert(kab, kca);
        around.entry(key(b)).or_default().insert(kbc, kab);
        around.entry(key(c)).or_default().insert(kca, kbc);
    });
    for next in around.values() {
        let mut cur = *next.keys().next().unwrap();
        let mut poly = Vec::with_capacity(next.len());
        for _ in 0..next.len() {
            poly.push(midpoints[&cur]);
            cur = next[&cur];
        }
        openings.push(poly);
    }
    openings
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn networks_close_at_every_shared_edge_including_ice_ray_t_junctions() {
        for shape in [
            CellShape::Voronoi,
            CellShape::IceRay,
            CellShape::Kumiko,
            CellShape::Kagome,
        ] {
            let min = match shape {
                CellShape::Kumiko => 12,
                CellShape::Kagome => 8,
                _ => 6,
            };
            for cap in [min, 12, 24, 60, 1000] {
                for seed in [-27, 0, 82] {
                    let spec = GridSpec {
                        shape,
                        seed,
                        irregularity: 1.,
                        angle_deg: 17.,
                        ..GridSpec::default()
                    };
                    let cells = network(24., &spec, cap).unwrap();
                    assert!((6..=cap).contains(&cells.len()), "{shape:?} {cap}");
                    assert!(
                        (cells.iter().map(|p| solid_angle(p)).sum::<f64>() - 4. * PI).abs() < 1e-8
                    );
                    let mut ends = BTreeMap::<_, i32>::new();
                    let mut segments = BTreeMap::<_, usize>::new();
                    let key = |p: Vec3| p.map(|x| (x * 1e7).round() as i64);
                    for poly in &cells {
                        assert!(solid_angle(poly) > 0.);
                        for (&a, &b) in poly.iter().zip(poly.iter().cycle().skip(1)) {
                            let plane = key(norm3(cross3(a, b)).unwrap());
                            let plane = plane.max(plane.map(|v| -v));
                            *segments.entry(plane).or_default() += 1;
                            *ends.entry((plane, key(a))).or_default() += 1;
                            *ends.entry((plane, key(b))).or_default() -= 1;
                        }
                    }
                    assert!(ends.values().all(|&n| n == 0), "{shape:?} {cap} {seed}");
                    if shape == CellShape::IceRay && cap >= 12 {
                        assert!(segments.values().any(|&count| count > 2), "{cap} {seed}");
                    }
                }
            }
        }
    }
}
