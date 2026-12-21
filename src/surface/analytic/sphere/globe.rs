//! Build a single spherical network before assigning its openings to extrusions.
use super::*;

mod mesh;

type Polygon = Vec<Vec3>;

fn normal(poly: &[Vec3]) -> Vec3 {
    norm3(poly.iter().copied().fold([0.; 3], add3)).unwrap()
}

fn directions() -> impl Iterator<Item = Vec3> {
    let axes = [
        [0., 0., 1.],
        [0., 0., -1.],
        [1., 0., 0.],
        [-1., 0., 0.],
        [0., 1., 0.],
        [0., -1., 0.],
    ];
    axes.into_iter().chain((-1..=1).flat_map(|x: i32| {
        (-1..=1).flat_map(move |y: i32| {
            (-1..=1)
                .filter(move |z: &i32| x.abs() + y.abs() + z.abs() > 1)
                .map(move |z| norm3([x as f64, y as f64, z as f64]).unwrap())
        })
    }))
}

#[derive(Default)]
struct Batch {
    dir: Vec3,
    openings: Vec<Opening>,
    min_cos: f64,
}

struct Opening {
    outline: Polygon,
    inward_normals: Vec<Vec3>,
}

fn batch_openings(
    openings: Vec<Opening>,
    dirs: &[Vec3],
    min_cos: f64,
    max_batches: usize,
) -> Result<Vec<Batch>> {
    let mut batches: Vec<Batch> = dirs
        .iter()
        .map(|&dir| Batch {
            dir,
            ..Default::default()
        })
        .collect();
    for opening in openings {
        let center = normal(&opening.outline);
        let score = |dir| {
            opening
                .outline
                .iter()
                .map(|&q| dot3(dir, q))
                .fold(1., f64::min)
        };
        // Prefer the six axis-aligned planes. A long opening can cross their
        // boundaries, so group the whole profile in a plane with enough reach.
        let best = |range: std::ops::Range<usize>| {
            range
                .map(|i| (i, score(batches[i].dir)))
                .filter(|&(_, cos)| cos >= min_cos)
                .max_by(|a, b| a.1.total_cmp(&b.1))
        };
        let (index, cos) = best(0..6)
            .or_else(|| best(6..batches.len()))
            .unwrap_or_else(|| {
                let index = batches.len();
                batches.push(Batch {
                    dir: center,
                    ..Default::default()
                });
                (index, score(center))
            });
        if cos < min_cos {
            return Err(invalid(
                "depth",
                "An opening is too wide for this depth on the sphere. Reduce Depth or Cell size.",
            ));
        }
        let batch = &mut batches[index];
        batch.min_cos = if batch.openings.is_empty() {
            cos
        } else {
            batch.min_cos.min(cos)
        };
        batch.openings.push(opening);
    }
    batches.retain(|b| !b.openings.is_empty());
    if batches.len() > max_batches {
        return Err(invalid(
            "depth",
            "This depth needs too many extrusion directions. Reduce Depth or Cell size.",
        ));
    }
    Ok(batches)
}

fn outline(poly: &[Vec3], b: Basis, r: f64, web: f64, min_cos: f64) -> Vec<Vec2> {
    // Bound the chord error before projection. Its surface error grows towards
    // the limb, so use the least alignment of the batch to set the tolerance.
    let tolerance = (web * 0.15 * min_cos).min(0.12);
    let max_step = (8. * tolerance / r).sqrt();
    let mut points = vec![];
    for (a, end) in poly
        .iter()
        .copied()
        .zip(poly.iter().cycle().skip(1).copied())
    {
        let angle = dot3(a, end).clamp(-1., 1.).acos();
        let steps = (angle / max_step).ceil().max(1.) as usize;
        for step in 0..steps {
            let t = step as f64 / steps as f64;
            let q = if step == 0 {
                a
            } else {
                let at = angle * t;
                norm3(add3(scale3(a, (angle - at).sin()), scale3(end, at.sin()))).unwrap()
            };
            points.push([r * dot3(q, b.x), r * dot3(q, b.y)]);
        }
    }
    if poly_area2(&points) < 0. {
        points.reverse();
    }
    points
}

fn clip_floor(
    points: &mut Vec<Vec2>,
    scratch: &mut Vec<Vec2>,
    b: Basis,
    dir: Vec3,
    normals: &[Vec3],
    floor: f64,
    web: f64,
) {
    let gap = (0.15 * web).min(floor * 0.025);
    let floor2 = floor * floor;
    let mut convex = false;
    for &n in normals {
        let tilt = dot3(n, dir);
        if tilt <= 1e-9 {
            // Moving inward along dir brings this wall farther into the cell.
            continue;
        }
        let lateral = [dot3(n, b.x), dot3(n, b.y)];
        let inside = |q| dot2(lateral, q) + tilt * (floor2 - dot2(q, q)).max(0.).sqrt() >= gap;
        if points.iter().copied().all(inside) {
            continue;
        }
        if !convex {
            // Keep a convex subset of the top outline before replacing any
            // boundary spans with chords of the projected floor constraint.
            let top = points.clone();
            for (a, b) in edges2(&top) {
                let delta = sub2(b, a);
                let length = len2(delta);
                if length > 1e-9 {
                    let rhs = [delta[1] / length, -delta[0] / length];
                    clip_in_place(points, scratch, rhs, dot2(rhs, a));
                }
            }
            convex = true;
        }
        scratch.clear();
        for (a, b) in edges2(points) {
            let (a_inside, b_inside) = (inside(a), inside(b));
            if a_inside != b_inside {
                let (mut good, mut bad) = if a_inside { (a, b) } else { (b, a) };
                // The allowed side is convex: the positive height of the
                // projected sphere is concave inside its projection disk.
                for _ in 0..24 {
                    let mid = add2(good, bad).map(|x| x * 0.5);
                    if inside(mid) {
                        good = mid;
                    } else {
                        bad = mid;
                    }
                }
                scratch.push(good);
            }
            if b_inside {
                scratch.push(b);
            }
        }
        std::mem::swap(points, scratch);
    }
    // Remove tiny segments made when the floor crosses a sampled vertex.
    if convex {
        for i in (0..points.len()).rev() {
            if len2(sub2(points[i], points[(i + 1) % points.len()])) < 0.002 {
                points.remove(i);
            }
        }
    }
}

fn fibonacci_openings(r: f64, spec: &GridSpec, cap: usize) -> Result<Vec<Opening>> {
    const MIN_CELLS: usize = 6;
    const SIDES: usize = 16;
    if cap < MIN_CELLS {
        return Err(invalid(
            "max_cells",
            format!("This spherical pattern needs at least {MIN_CELLS} cells."),
        ));
    }
    let c = (spec.size + spec.web) / FIBONACCI_MIN_SPACING;
    let nominal = (4. * (r / c).powi(2)).round() as usize;
    let count = nominal.clamp(MIN_CELLS, cap);
    let phase = spec.angle_deg.to_radians();
    let golden = PI * (3. - 5_f64.sqrt());
    let sites: Vec<Vec3> = (0..count)
        .map(|i| {
            let z = 1. - 2. * (i as f64 + 0.5) / count as f64;
            let (sin, cos) = (phase + i as f64 * golden).sin_cos();
            let xy = (1. - z * z).sqrt();
            [cos * xy, sin * xy, z]
        })
        .collect();
    let half_web = 0.5 * spec.web / r;
    let target = 0.5 * spec.size / r;
    let mut openings = Vec::with_capacity(count);
    let side_sc: [(f64, f64); SIDES] =
        std::array::from_fn(|k| (k as f64 * TAU / SIDES as f64).sin_cos());
    for (i, &site) in sites.iter().enumerate() {
        // Sites are strictly ordered by decreasing z: |z_j - z_i| <= ||site - other|| = sqrt(2 - 2*dot).
        let mut max_dot = -1_f64;
        for j in (0..i).rev() {
            let dz = sites[j][2] - site[2];
            if 1. - 0.5 * dz * dz <= max_dot {
                break;
            }
            max_dot = max_dot.max(dot3(site, sites[j]));
        }
        for &other in &sites[i + 1..] {
            let dz = site[2] - other[2];
            if 1. - 0.5 * dz * dz <= max_dot {
                break;
            }
            max_dot = max_dot.max(dot3(site, other));
        }
        let nearest = max_dot.clamp(-1., 1.).acos();
        let alpha = target.min(0.5 * nearest - half_web).min(0.45 * PI);
        if alpha * r < 0.1 {
            continue;
        }
        let b = ortho_basis(site);
        let (sa, ca) = alpha.sin_cos();
        let center_ca = scale3(site, ca);
        let bx_sa = scale3(b.x, sa);
        let by_sa = scale3(b.y, sa);
        let outline = side_sc
            .iter()
            .map(|&(s, c)| add3(center_ca, add3(scale3(bx_sa, c), scale3(by_sa, s))))
            .collect();
        let cos_limit = (2. * nearest).min(PI).cos();
        let dz_max = (2. * (1. - cos_limit)).max(0.).sqrt() + 1e-12;
        let span = (dz_max * count as f64 * 0.5).ceil() as usize + 1;
        let lo = i.saturating_sub(span);
        let hi = (i + span).min(count - 1);
        let inward_normals = sites[lo..=hi]
            .iter()
            .enumerate()
            .filter(|&(off, &other)| lo + off != i && dot3(site, other) >= cos_limit)
            .filter_map(|(_, &other)| norm3(sub3(site, other)))
            .collect();
        openings.push(Opening {
            outline,
            inward_normals,
        });
    }
    if openings.is_empty() {
        return Err(invalid(
            "size",
            "This cell size and web leave no room for openings on the sphere.",
        ));
    }
    Ok(openings)
}

fn openings(r: f64, spec: &GridSpec, cap: usize) -> Result<Vec<Opening>> {
    if spec.is_fibonacci() {
        return fibonacci_openings(r, spec, cap);
    }
    let raw = mesh::network(r, spec, cap)?;
    Ok(raw
        .iter()
        .filter_map(|poly| {
            mesh::inset(poly, 0.5 * spec.web / r).map(|outline| Opening {
                outline,
                inward_normals: poly
                    .iter()
                    .zip(poly.iter().cycle().skip(1))
                    .filter_map(|(&a, &b)| norm3(cross3(a, b)))
                    .collect(),
            })
        })
        .collect())
}

pub(super) fn layout(
    ctx: &mut Context,
    sphere: SphereInfo,
    convex: bool,
    p: &Params,
    spec: &GridSpec,
) -> Result<Vec<RingOp>> {
    let r = sphere.radius;
    let inward = convex != p.raised;
    if inward && p.depth >= r {
        return Err(invalid(
            "depth",
            "Depth towards the center must be less than the sphere radius.",
        ));
    }
    let limit = if inward {
        (r - p.depth - 0.001).max(0.) / r
    } else {
        1.
    };
    let min_cos = (1. - limit * limit).sqrt().max(0.30);
    let max_batches = p.max_bands.max(6);
    let dirs: Vec<_> = directions().collect();
    ctx.check()?;
    let polygons = openings(r, spec, p.multi_cap())?;
    ctx.check()?;
    let batches = batch_openings(polygons, &dirs, min_cos, max_batches)?;
    let mut scratch = Vec::with_capacity(64);
    batches
        .into_iter()
        .map(|batch| {
            let b = ortho_basis(oriented(batch.dir, convex));
            let height = if inward {
                r + 2.
            } else {
                r * batch.min_cos * 0.9
            };
            let origin = add3(sphere.center, scale3(batch.dir, height));
            let cells = batch
                .openings
                .into_iter()
                .map(|opening| {
                    let mut vertices = outline(&opening.outline, b, r, spec.web, batch.min_cos);
                    if inward {
                        clip_floor(
                            &mut vertices,
                            &mut scratch,
                            b,
                            batch.dir,
                            &opening.inward_normals,
                            r - p.depth,
                            spec.web,
                        );
                    }
                    if poly_area2(&vertices) < 0.0001 {
                        return Err(invalid("depth", "This depth leaves too little room for an opening. Reduce Depth or Web."));
                    }
                    let center = vertices.iter().copied().fold([0.; 2], add2)
                        .map(|x| x / vertices.len() as f64);
                    Ok(CellCandidate {
                        kind: CellKind::FreePoly,
                        diameter: spec.size,
                        center,
                        vertices,
                        ..Default::default()
                    })
                })
                .collect::<Result<Vec<_>>>()?;
            let [x, y] = cells[0].center;
            let z = (r * r - x * x - y * y).max(0.).sqrt();
            let cut_to = add3(sphere.center, add3(add3(scale3(b.x, x), scale3(b.y, y)), scale3(batch.dir, z)));
            Ok(RingOp {
                plane: Plane::rounded(origin, b.x, b.y),
                cells,
                cut_to: Some(round3(cut_to)),
                toward_face_outward: p.raised,
                ..Default::default()
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deep_cuts_keep_the_web_between_projection_directions() {
        let r = 24.;
        let floor = 21.;
        let dirs: Vec<_> = directions().collect();
        let min_cos = (1_f64 - (floor / r) * (floor / r)).sqrt();
        for (shape, dot_grid, cap) in [
            (CellShape::Voronoi, DotGrid::Hexagonal, 12),
            (CellShape::IceRay, DotGrid::Hexagonal, 12),
            (CellShape::Kumiko, DotGrid::Hexagonal, 12),
            (CellShape::Kagome, DotGrid::Hexagonal, 12),
            (CellShape::Circle, DotGrid::Fibonacci, 96),
        ] {
            let spec = GridSpec {
                shape,
                dot_grid,
                ..Default::default()
            };
            let openings = openings(r, &spec, cap).unwrap();
            let mut narrowed = 0;
            for batch in batch_openings(openings, &dirs, min_cos, 14).unwrap() {
                let b = ortho_basis(batch.dir);
                for opening in batch.openings {
                    let mut poly = outline(&opening.outline, b, r, spec.web, batch.min_cos);
                    let old = poly_area2(&poly);
                    clip_floor(
                        &mut poly,
                        &mut Vec::new(),
                        b,
                        batch.dir,
                        &opening.inward_normals,
                        floor,
                        spec.web,
                    );
                    let area = poly_area2(&poly);
                    assert!(area > 1., "{shape:?}: vanished opening");
                    narrowed += usize::from(area < old - 1e-6);
                    for [x, y] in poly {
                        let z = (floor * floor - x * x - y * y).sqrt();
                        let point = add3(add3(scale3(b.x, x), scale3(b.y, y)), scale3(b.z, z));
                        assert!(
                            opening.inward_normals.iter().all(|&n| dot3(n, point) > 0.),
                            "{shape:?}: floor crosses the web"
                        );
                    }
                }
            }
            assert!(narrowed > 0, "{shape:?}: test must exercise trimming");
        }
    }
}
