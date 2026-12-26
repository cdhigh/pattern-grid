//! Closed lofts between two planar end rims. Each angular sector is
//! projected onto its own tangent plane, with room for the cut at both caps.
use super::*;

struct Rim {
    center: Vec3,
    normal: Vec3,
    radius: f64,
    min: f64,
    max: f64,
    points: Vec<Vec3>,
}

impl Rim {
    fn from_loop(points: Vec<Vec3>, normal: Vec3, edges: &[ModelEdge]) -> Option<Self> {
        let count = points.len();
        if count < 3 {
            return None;
        }
        let step = points.windows(2).map(|p| dist3(p[0], p[1])).sum::<f64>() / (count - 1) as f64;
        if edges.len() > 1 && dist3(points[0], points[count - 1]) > (step * 4.).max(1.) {
            // For a large apparent closing gap, check actual endpoint degrees.
            for (i, e) in edges.iter().enumerate() {
                for p in [e.start, e.end] {
                    if !edges.iter().enumerate().any(|(j, other)| {
                        i != j && (dist3(p, other.start) <= 0.08 || dist3(p, other.end) <= 0.08)
                    }) {
                        return None;
                    }
                }
            }
        }
        let center = points
            .iter()
            .copied()
            .fold([0.; 3], add3)
            .map(|v| v / count as f64);
        let (mut min, mut max, mut sum) = (f64::INFINITY, 0_f64, 0.);
        for &p in &points {
            let r = dist3(p, center);
            min = min.min(r);
            max = max.max(r);
            sum += r;
        }
        (max >= 0.5).then_some(Self {
            center,
            normal,
            radius: sum / count as f64,
            min,
            max,
            points,
        })
    }

    /// Analytic circle or first intersection of a radial ray with a split rim.
    fn sampler(&self, u: Vec3, v: Vec3) -> impl Fn(f64) -> Vec3 {
        let pts: Vec<_> = self
            .points
            .iter()
            .map(|&p| {
                let rel = sub3(p, self.center);
                [dot3(rel, u), dot3(rel, v)]
            })
            .collect();
        move |theta: f64| {
            let (dy, dx) = theta.sin_cos();
            let mut best = f64::INFINITY;
            for (a, b) in edges2(&pts) {
                let [ex, ey] = sub2(b, a);
                let denom = dx * ey - dy * ex;
                if denom.abs() < 1e-10 {
                    continue;
                }
                let t = (a[0] * ey - a[1] * ex) / denom;
                let s = (a[0] * dy - a[1] * dx) / denom;
                if t > 1e-4 && (-1e-4..=1.0001).contains(&s) {
                    best = best.min(t);
                }
            }
            let r = if best.is_finite() { best } else { self.radius };
            add3(self.center, add3(scale3(u, r * dx), scale3(v, r * dy)))
        }
    }
}

fn find_rims(input: &FaceInput) -> Option<[Rim; 2]> {
    if input.edges.len() < 2 {
        return None;
    }
    let faces: BTreeMap<_, _> = input
        .all_faces
        .iter()
        .map(|f| (f.name.as_str(), f))
        .collect();
    let mut used = vec![false; input.edges.len()];
    let mut rims = Vec::new();
    for (idx, e) in input.edges.iter().enumerate() {
        if dist3(e.start, e.end) > 0.05 {
            continue;
        }
        let radius = dist3(e.start, e.mid) * 0.5;
        if radius <= 0.05
            || (e.length > 0. && (e.length - TAU * radius).abs() > (0.12 * e.length).max(0.6))
        {
            continue;
        }
        let axis = incident(&e.name)
            .filter(|&s| s != input.face.name)
            .find_map(|name| {
                let f = faces.get(name)?;
                f.plane_normal
                    .or_else(|| f.cylinder.map(|c| c.axis))
                    .or_else(|| f.cone.map(|c| c.axis))
                    .or_else(|| f.torus.map(|t| t.axis))
            });
        let Some(normal) = axis.and_then(norm3) else {
            continue;
        };
        used[idx] = true;
        rims.push(Rim {
            center: scale3(add3(e.start, e.mid), 0.5),
            normal,
            radius,
            min: radius,
            max: radius,
            points: vec![],
        });
        if rims.len() > 2 {
            return None;
        }
    }

    if rims.len() < 2 {
        // Keep insertion order so the angular frame and procedural seed are stable.
        let mut groups: Vec<(&ModelFace, Vec<usize>)> = Vec::new();
        for (idx, e) in input.edges.iter().enumerate() {
            if used[idx] || e.name.is_empty() {
                continue;
            }
            let adj = incident(&e.name)
                .filter(|&s| s != input.face.name)
                .filter_map(|name| faces.get(name).copied())
                .find(|f| f.surface_type == "plane" && f.plane_normal.is_some());
            if let Some(f) = adj {
                if let Some((_, group)) = groups.iter_mut().find(|(cap, _)| cap.name == f.name) {
                    group.push(idx);
                } else {
                    groups.push((f, vec![idx]));
                }
            }
        }
        for (cap, indices) in groups {
            let Some(normal) = cap.plane_normal.and_then(norm3) else {
                continue;
            };
            let edges: Vec<_> = indices.iter().map(|&i| input.edges[i].clone()).collect();
            for pts in chain_edge_loops_3d(&edges, Some(normal), 0.02) {
                if let Some(rim) = Rim::from_loop(pts, normal, &edges) {
                    rims.push(rim);
                    if rims.len() > 2 {
                        return None;
                    }
                    for &idx in &indices {
                        used[idx] = true;
                    }
                }
            }
        }
    }

    for (e, used) in input.edges.iter().zip(used) {
        if !used && !e.name.is_empty() && incident(&e.name).any(|s| s != input.face.name) {
            return None;
        }
    }
    rims.try_into().ok()
}

fn align(n: Vec3, reference: Vec3) -> Vec3 {
    if dot3(n, reference) < 0. {
        scale3(n, -1.)
    } else {
        n
    }
}
fn perpendicular(v: Vec3, axis: Vec3) -> Option<Vec3> {
    norm3(sub3(v, scale3(axis, dot3(v, axis))))
}

struct Sector {
    /// Midpoint and quarter points along the generator, updated by probing.
    anchors: [Vec3; 3],
    basis: Basis,
    rim: [Vec3; 10],
    r_min: f64,
    r_max: f64,
}

impl Sector {
    fn new(
        first: [Vec3; 5],
        second: [Vec3; 5],
        centers: [Vec3; 2],
        mid: Vec3,
        outward: f64,
    ) -> Option<Self> {
        let (a, b) = (first[2], second[2]);
        let generator = sub3(b, a);
        if len3(generator) < 0.5 {
            return None;
        }
        let axis = norm3(generator)?;
        let tangent = perpendicular(
            sub3(add3(first[4], second[4]), add3(first[0], second[0])),
            axis,
        )?;
        let center = scale3(add3(a, b), 0.5);
        let z = align(
            norm3(cross3(tangent, axis))?,
            scale3(sub3(center, mid), outward),
        );
        let x = norm3(cross3(axis, z))?;
        let y = norm3(cross3(z, x))?;
        let (r0, r1) = (dist3(a, centers[0]), dist3(b, centers[1]));
        let anchors = [
            center,
            add3(scale3(a, 0.75), scale3(b, 0.25)),
            add3(scale3(a, 0.25), scale3(b, 0.75)),
        ];
        let rim = std::array::from_fn(|i| if i < 5 { first[i] } else { second[9 - i] });
        Some(Self {
            anchors,
            basis: Basis { x, y, z },
            rim,
            r_min: r0.min(r1).max(0.5),
            r_max: r0.max(r1),
        })
    }

    fn operation(
        &self,
        spec: &GridSpec,
        p: &Params,
        caps: [Vec3; 2],
        half_angle: f64,
        converging: bool,
        cap: usize,
    ) -> Option<RingOp> {
        let Basis { x, y, z } = self.basis;
        let [center, q1, q3] = self.anchors;
        let mut poly = self.rim.map(|point| {
            let rel = sub3(point, center);
            [dot3(rel, x), dot3(rel, y)]
        });

        // The two seam edges stay at indices 4 and 9 after reversing.
        // End rims switch places, so their tilted-cap clearances must switch too.
        let mut insets = caps.map(|n| {
            let toward = (-dot3(z, n)).max(0.);
            let axial = dot3(y, n).abs().max(0.3);
            p.margin
                + if p.raised {
                    0.
                } else {
                    (p.depth * 1.4).min(p.depth * (toward / axial))
                }
        });
        if poly_area2(&poly) < 0. {
            poly.reverse();
            insets.swap(0, 1);
        }
        let seam = (spec.web * 0.5).max(0.5)
            + if converging {
                (p.depth * half_angle.tan() * 0.85).min(self.r_min * 0.16)
            } else {
                0.
            };
        let Domain2D {
            u_min,
            u_max,
            v_min,
            v_max,
        } = crate::cells::bounds(&poly);
        let mut safe = vec![
            [u_min - 1., v_min - 1.],
            [u_max + 1., v_min - 1.],
            [u_max + 1., v_max + 1.],
            [u_min - 1., v_max + 1.],
        ];
        let mut scratch = Vec::with_capacity(12);
        for (idx, (a, b)) in edges2(&poly).enumerate() {
            let [dx, dy] = sub2(b, a);
            let length = len2([dx, dy]);
            if length < 1e-6 {
                continue;
            }
            let normal = [dy / length, -dx / length];
            let inset = match idx {
                0..=3 => insets[0],
                5..=8 => insets[1],
                _ => seam,
            };
            clip_in_place(&mut safe, &mut scratch, normal, dot2(a, normal) - inset);
            if safe.is_empty() {
                return None;
            }
        }
        if poly_area2(&safe).abs() < spec.size * spec.size * 0.25 {
            return None;
        }
        let domain = crate::cells::bounds(&safe);
        let raw = generate_cells(domain, spec, 0.);
        let mut cells = clip_cells_to_boundary(raw, &safe, &[], spec, 0., false);
        if cells.is_empty() {
            return None;
        }
        cap_center(&mut cells, domain, cap);

        let (mut low, mut high) = (0_f64, 0_f64);
        for point in self.rim.into_iter().chain([q1, q3]) {
            let h = dot3(sub3(point, center), z);
            low = low.min(h);
            high = high.max(h);
        }
        low -= self.r_max * (1. - half_angle.cos());
        let plane_w = high
            + if p.raised {
                (p.depth + 0.5).max(2.)
            } else {
                1.5
            };
        Some(RingOp {
            plane: Plane::rounded(add3(center, scale3(z, plane_w)), x, y),
            cells,
            cut_distance: (plane_w + self.r_min * 0.9)
                .min((plane_w - low + p.depth + 0.25).max(0.3)),
            raised_start_offset: (plane_w - (high + p.depth)).max(0.),
            raised_distance: (high + p.depth - low + 2.).max(0.5),
            ..Default::default()
        })
    }
}

/// At most 12 sectors * 3 anchors * 7 levels = 252 points. Keep coarse
/// and fine samples in one call each and omit unbracketed fine samples.
fn refine(ctx: &mut Context, i: &FaceInput, sectors: &mut [Sector], span: f64) -> Result<()> {
    const LEVELS: [f64; 7] = [-1., -0.55, -0.2, 0., 0.2, 0.55, 1.];
    let mut points = Vec::with_capacity(sectors.len() * 3 * LEVELS.len());
    for s in sectors.iter() {
        for a in s.anchors {
            points.extend(LEVELS.map(|f| add3(a, scale3(s.basis.z, f * span))));
        }
    }
    let coarse = ctx.classify(i.body, &points, None)?;
    points.clear();
    let mut brackets = Vec::new();
    let distance = |lo: f64, hi: f64, k: usize| lo + (hi - lo) * (k as f64 + 0.5) / 5.;
    for (idx, results) in coarse.as_chunks::<{ LEVELS.len() }>().0.iter().enumerate() {
        if let Some(j) = results.windows(2).position(|pair| {
            matches!(pair[0].class.as_str(), "inside" | "on") && pair[1].class == "outside"
        }) {
            let lo = LEVELS[j] * span;
            let hi = LEVELS[j + 1] * span;
            let sector = &sectors[idx / 3];
            let anchor = sector.anchors[idx % 3];
            for k in 0..5 {
                points.push(add3(anchor, scale3(sector.basis.z, distance(lo, hi, k))));
            }
            brackets.push((idx, lo, hi));
        }
    }
    let fine = ctx.classify(i.body, &points, Some(&i.face.name))?;
    let mut normals = vec![None; sectors.len()];
    for ((idx, lo, hi), hits) in brackets.into_iter().zip(fine.as_chunks::<5>().0) {
        let s = &mut sectors[idx / 3];
        let mid_normal = &mut normals[idx / 3];
        let (mut last_in, mut first_out) = (lo, hi);
        for (k, hit) in hits.iter().enumerate() {
            let d = distance(lo, hi, k);
            if idx % 3 == 0 && hit.class == "on" && mid_normal.is_none() {
                *mid_normal = hit
                    .normal
                    .and_then(norm3)
                    .filter(|&n| dot3(n, s.basis.z) > 0.7);
            }
            match hit.class.as_str() {
                "inside" | "on" => last_in = d,
                "outside" => {
                    first_out = d;
                    break;
                }
                _ => {}
            }
        }
        s.anchors[idx % 3] = add3(
            s.anchors[idx % 3],
            scale3(s.basis.z, 0.5 * (last_in + first_out)),
        );
    }
    for (s, normal) in sectors.iter_mut().zip(normals) {
        let z = normal.unwrap_or(s.basis.z);
        let y = perpendicular(s.basis.y, z).unwrap_or(s.basis.y);
        let x = norm3(cross3(y, z)).unwrap_or(s.basis.x);
        let y = norm3(cross3(z, x)).unwrap_or(y);
        s.basis = Basis { x, y, z };
    }
    Ok(())
}

pub(super) fn analyze(ctx: &mut Context, i: &FaceInput, p: &Params) -> Result<Option<Plan>> {
    let Some([first, last]) = find_rims(i) else {
        return Ok(None);
    };
    let spine = sub3(last.center, first.center);
    let length = len3(spine);
    if length < 0.5 {
        return Ok(None);
    }
    let Some(axis) = norm3(spine) else {
        return Ok(None);
    };
    let n0 = align(first.normal, axis);
    let n1 = align(last.normal, axis);
    if dot3(n0, n1).abs() > 0.999 && dot3(spine, n0).abs() < 0.25 {
        return Ok(None);
    }

    // Share the hinge of the end planes to avoid twisting a tilted loft.
    let hinge = norm3(cross3(n0, n1));
    let u0 = hinge.unwrap_or_else(|| ortho_basis(n0).x);
    let u1 = hinge.unwrap_or_else(|| ortho_basis(n1).x);
    let (Some(v0), Some(v1)) = (norm3(cross3(n0, u0)), norm3(cross3(n1, u1))) else {
        return Ok(None);
    };
    let sample0 = first.sampler(u0, v0);
    let sample1 = last.sampler(u1, align(v1, v0));
    let radius = 0.5 * (first.radius + last.radius);
    let r_min = first.min.min(last.min).max(0.5);
    let r_max = first.max.max(last.max);

    // Distinguish the outer wall from an inner bore in one body query.
    let mid = scale3(add3(first.center, last.center), 0.5);
    let eps = (r_min * 0.15).clamp(0.35, 2.);
    let mut probes = Vec::with_capacity(16);
    for k in 0..8 {
        let theta = k as f64 * TAU / 8.;
        let (a, b) = (sample0(theta), sample1(theta));
        let center = scale3(add3(a, b), 0.5);
        let generator = norm3(sub3(b, a)).unwrap_or(axis);
        let tangent = perpendicular(sub3(sample0(theta + 0.1), sample0(theta - 0.1)), generator)
            .unwrap_or(u0);
        let radial = sub3(center, mid);
        let normal = norm3(cross3(tangent, generator))
            .or_else(|| norm3(radial))
            .unwrap_or([1., 0., 0.]);
        let shift = scale3(align(normal, radial), eps);
        probes.extend([add3(center, shift), sub3(center, shift)]);
    }
    let results = ctx.classify(i.body, &probes, None)?;
    let votes: i32 = results
        .as_chunks::<2>()
        .0
        .iter()
        .map(
            |pair| match (pair[0].class.as_str(), pair[1].class.as_str()) {
                ("outside", "inside") => 1,
                ("inside", "outside") => -1,
                _ => 0,
            },
        )
        .sum();
    let convex = votes >= 0;
    let outward = if convex { 1. } else { -1. };

    let a = sample0(0.);
    let b = sample1(0.);
    let center = scale3(add3(a, b), 0.5);
    let generator = norm3(sub3(b, a)).unwrap_or(axis);
    let radial = norm3(sub3(center, mid)).unwrap_or(u0);
    let normal = scale3(perpendicular(radial, generator).unwrap_or(radial), outward);
    let x = norm3(cross3(generator, normal)).unwrap_or(v0);
    let plane = Plane::rounded(add3(center, scale3(normal, 2.)), x, generator);
    let spec = p.spec(&plane, None, false);

    let count = ((TAU * radius / ((spec.size + spec.web) * 2.2).max(10.)).round() as usize)
        .clamp(6, p.max_bands.clamp(6, 12));
    let step = TAU / count as f64;
    let mut sectors = Vec::with_capacity(count);
    for k in 0..count {
        let start = k as f64 * step;
        let angles: [f64; 5] = std::array::from_fn(|j| start + step * j as f64 / 4.);
        if let Some(sector) = Sector::new(
            angles.map(&sample0),
            angles.map(&sample1),
            [first.center, last.center],
            mid,
            outward,
        ) {
            sectors.push(sector);
        }
    }
    let mut ops = Vec::with_capacity(sectors.len());
    if !sectors.is_empty() {
        let span = (r_max * 0.45).min((length * 0.18).max(3.));
        refine(ctx, i, &mut sectors, span)?;
        let mut remaining = p.multi_cap();
        let per_sector = (remaining / sectors.len()).max(4);
        let caps = [scale3(n0, -1.), n1];
        for s in sectors {
            if remaining == 0 {
                break;
            }
            if let Some(op) = s.operation(
                &spec,
                p,
                caps,
                step * 0.5,
                convex != p.raised,
                remaining.min(per_sector),
            ) {
                remaining -= op.cells.len();
                ops.push(op);
            }
        }
    }
    Ok(Some(Plan {
        kind: Kind::Revolved,
        plane,
        ops: Some(ops),
        face_pick_point: round3(i.pick_point),
        domain: Domain2D {
            u_min: -radius,
            u_max: radius,
            v_min: -length * 0.5,
            v_max: length * 0.5,
        },
        extrude_sweep_distance: radius * 0.5 + 4.,
        ..Default::default()
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct CylindricalLoft;
    impl Runtime for CylindricalLoft {
        fn run(&mut self, command: &str, args: &str) -> Result<String> {
            assert_eq!(command, "inspect.classify_points");
            let args: serde_json::Value = serde_json::from_str(args).unwrap();
            let points = args["points"].as_array().unwrap();
            assert!(points.len() <= 256);
            let results: Vec<_> = points
                .iter()
                .map(|p| {
                    let r = p[0].as_f64().unwrap().hypot(p[1].as_f64().unwrap());
                    json!({"class":if r>20.00001{"outside"}else if r<19.99999{"inside"}else{"on"}})
                })
                .collect();
            Ok(json!({"results":results}).to_string())
        }
    }

    #[test]
    fn closed_loft_uses_three_probe_batches_and_obeys_budget() {
        let face = ModelFace {
            name: "wall".into(),
            surface_type: "spline".into(),
            ..Default::default()
        };
        let caps = ["start", "end"].map(|name| ModelFace {
            name: name.into(),
            surface_type: "plane".into(),
            plane_normal: Some([0., 0., 1.]),
            ..Default::default()
        });
        let edges = [("start", 0.), ("end", 45.)].map(|(name, z)| ModelEdge {
            index: 0,
            name: format!("wall|{name}"),
            start: [20., 0., z],
            end: [20., 0., z],
            mid: [-20., 0., z],
            length: TAU * 20.,
        });
        let input = FaceInput {
            body: "tube",
            face: &face,
            pick_point: [20., 0., 20.],
            edges: &edges,
            all_faces: &caps,
            all_edges: &edges,
            stitch: None,
        };
        let p =
            Params::parse(r#"{"faces":[{"body":"tube"}],"max_cells":32,"advanced":true}"#).unwrap();
        let mut runtime = CylindricalLoft;
        let mut host = Host::new(&mut runtime);
        let mut ctx = Context {
            host: &mut host,
            slices: vec![],
            refs: Default::default(),
        };
        let plan = analyze(&mut ctx, &input, &p).unwrap().unwrap();
        let ops = plan.ops.unwrap();
        assert_eq!(ctx.calls, 3);
        assert_eq!(ops.len(), 8);
        assert_eq!(ops.iter().map(|op| op.cells.len()).sum::<usize>(), 32);
        for op in ops {
            let n = cross3(op.plane.x_dir, op.plane.y_dir);
            assert!(dot3(n, op.plane.origin) > 20.);
            assert!(op.cut_distance > p.depth);
        }
    }

    #[test]
    fn polygonal_rim_uses_first_positive_ray_intersection() {
        let rim = Rim::from_loop(
            vec![[-3., -2., 0.], [3., -2., 0.], [3., 2., 0.], [-3., 2., 0.]],
            [0., 0., 1.],
            &[],
        )
        .unwrap();
        let sample = rim.sampler([1., 0., 0.], [0., 1., 0.]);
        assert_eq!(sample(0.), [3., 0., 0.]);
        assert!(dist3(sample(PI * 0.25), [2., 2., 0.]) < 1e-12);
    }
}
