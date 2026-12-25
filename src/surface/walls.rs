//! Projection and trim handling for planar, ruled, spline and swept faces.
use super::*;
use trace::{Contour, trace};
mod bands;
mod sweep;
#[cfg(test)]
mod tests;
mod trace;
pub(super) use sweep::{Slice, extruded};

fn solid(c: &ClassifyItem) -> bool {
    matches!(c.class.as_str(), "inside" | "on")
}
fn empty_box() -> Domain2D {
    Domain2D {
        u_min: f64::INFINITY,
        u_max: f64::NEG_INFINITY,
        v_min: f64::INFINITY,
        v_max: f64::NEG_INFINITY,
    }
}
fn include_point(b: &mut Domain2D, [u, v]: Vec2, r: f64) {
    b.u_min = b.u_min.min(u - r);
    b.u_max = b.u_max.max(u + r);
    b.v_min = b.v_min.min(v - r);
    b.v_max = b.v_max.max(v + r);
}
fn midpoint(b: Domain2D) -> Vec2 {
    [(b.u_min + b.u_max) * 0.5, (b.v_min + b.v_max) * 0.5]
}
fn mean(pts: &[Vec3]) -> Vec3 {
    scale3(
        pts.iter().copied().fold([0.; 3], add3),
        1. / pts.len() as f64,
    )
}
fn closed_edge(e: &ModelEdge) -> bool {
    dist3(e.start, e.end) <= 0.05 && dist3(e.start, e.mid) > 0.1
}
fn samples(e: &ModelEdge) -> [Vec3; 3] {
    [e.start, e.mid, e.end]
}
fn adjacent<'a>(input: &'a FaceInput) -> impl Iterator<Item = &'a ModelFace> {
    let names: std::collections::BTreeSet<_> =
        input.edges.iter().flat_map(|e| incident(&e.name)).collect();
    input
        .all_faces
        .iter()
        .filter(move |f| f.name != input.face.name && names.contains(f.name.as_str()))
}

#[derive(Clone, Copy)]
struct Frame {
    anchor: Vec3,
    basis: Basis,
}
impl Frame {
    // Keep lattice rows parallel to the longest projected boundary chord.
    fn aligned(anchor: Vec3, n: Vec3, edges: &[ModelEdge]) -> Self {
        let mut basis = ortho_basis(n);
        let mut best_len = 1e-3;
        let mut best = None;
        for e in edges {
            let chord = sub3(e.end, e.start);
            let tangent = sub3(chord, scale3(n, dot3(chord, n)));
            let l = len3(tangent);
            if l > best_len {
                best_len = l;
                best = Some(tangent)
            }
        }
        if let Some(mut x) = best.and_then(norm3) {
            if x[0] < -0.5 || (x[0].abs() <= 0.5 && x[1] < -0.5) {
                x = scale3(x, -1.)
            }
            if let Some(y) = norm3(cross3(n, x)) {
                basis = Basis { x, y, z: n }
            }
        }
        Self { anchor, basis }
    }
    fn project(&self, p: Vec3) -> Vec2 {
        let rel = sub3(p, self.anchor);
        [dot3(rel, self.basis.x), dot3(rel, self.basis.y)]
    }
    fn height(&self, p: Vec3) -> f64 {
        dot3(sub3(p, self.anchor), self.basis.z)
    }
    fn at(&self, [u, v]: Vec2, w: f64) -> Vec3 {
        add3(
            self.anchor,
            add3(
                add3(scale3(self.basis.x, u), scale3(self.basis.y, v)),
                scale3(self.basis.z, w),
            ),
        )
    }
    fn plane(&self, w: f64) -> Plane {
        Plane {
            origin: round3(add3(self.anchor, scale3(self.basis.z, w))),
            x_dir: round3(self.basis.x),
            y_dir: round3(self.basis.y),
        }
    }
    fn bounds(&self, points: &[Vec3]) -> (Domain2D, f64, f64) {
        let mut b = empty_box();
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        for &p in points {
            include_point(&mut b, self.project(p), 0.);
            let w = self.height(p);
            lo = lo.min(w);
            hi = hi.max(w);
        }
        (b, lo, hi)
    }
    // Three edge samples underrepresent spline bulges. Bound the extra
    // displacement by the triangle inequality using the actual arc length.
    fn padded<'a>(
        &self,
        mut b: Domain2D,
        edges: impl IntoIterator<Item = &'a ModelEdge>,
        pad: f64,
    ) -> Domain2D {
        for e in edges {
            let chord = dist3(e.start, e.end);
            if e.length <= 1e-3 || e.length <= chord * 1.03 {
                continue;
            }
            let bulge =
                (e.length * 0.45).min(0.5 * (e.length * e.length - chord * chord).max(0.).sqrt());
            for p in samples(e) {
                include_point(&mut b, self.project(p), bulge)
            }
        }
        b.u_min -= pad;
        b.u_max += pad;
        b.v_min -= pad;
        b.v_max += pad;
        b
    }
    fn slice(
        &self,
        ctx: &mut Context,
        body: &str,
        w: f64,
        bounds: Domain2D,
        eps: f64,
    ) -> Result<Vec<Contour>> {
        trace(bounds, eps, |pts| {
            let coords: Vec<_> = pts.iter().map(|&p| self.at(p, w)).collect();
            Ok(ctx
                .classify(body, &coords, None)?
                .iter()
                .map(solid)
                .collect())
        })
    }
}

struct Boundary {
    outer: Vec<Vec2>,
    holes: Vec<Vec<Vec2>>,
}
impl Boundary {
    fn from_loops(frame: Frame, refs: &[Vec3], loops: &[(Vec<Vec3>, f64)]) -> Self {
        let project = |pts: &[Vec3]| pts.iter().map(|&p| frame.project(p)).collect::<Vec<_>>();
        let outer = if loops.is_empty() {
            convex_hull2(&project(refs))
        } else {
            project(&loops[0].0)
        };
        let holes = loops
            .iter()
            .skip(1)
            .map(|(pts, _)| Contour::new(project(pts)).ccw())
            .collect();
        Self {
            outer: Contour::new(outer).ccw(),
            holes,
        }
    }
    fn traced(mut loops: Vec<Contour>, pick: Option<Vec2>) -> Option<Self> {
        if loops.is_empty() {
            return None;
        }
        let chosen = pick
            .and_then(|p| loops.iter().position(|lp| point_in_poly2(&lp.poly, p)))
            .unwrap_or(0);
        let contour = loops.remove(chosen);
        let threshold = (contour.area.abs() * 0.005).max(1.5);
        let outer = contour.ccw();
        let holes = loops
            .into_iter()
            .filter(|lp| lp.area.abs() >= threshold)
            .map(Contour::ccw)
            .filter(|poly| {
                let centroid = poly
                    .iter()
                    .copied()
                    .fold([0.; 2], add2)
                    .map(|v| v / poly.len() as f64);
                point_in_poly2(&outer, centroid)
            })
            .collect();
        Some(Self { outer, holes })
    }
    fn bounds(&self) -> Domain2D {
        let mut b = empty_box();
        for &p in &self.outer {
            include_point(&mut b, p, 0.)
        }
        b
    }
    fn circular(&self, domain: Domain2D) -> bool {
        if self.outer.len() < 16 {
            return false;
        }
        let center = midpoint(domain);
        let (mut low, mut high) = (f64::INFINITY, 0.0_f64);
        for &p in &self.outer {
            let r = len2(sub2(p, center));
            low = low.min(r);
            high = high.max(r);
        }
        high > 1e-3 && (high - low) / high < 0.04
    }
}

fn trace_flat(
    ctx: &mut Context,
    input: &FaceInput,
    frame: Frame,
    domain: Domain2D,
    w: f64,
    plane: bool,
) -> Result<Option<Boundary>> {
    let body = input.body;
    let name = Some(input.face.name.as_str());
    let bounds = frame.padded(domain, input.edges, 2.5);
    let mut use_name = plane;
    if !use_name {
        let mut check = vec![frame.at(frame.project(input.face.point), w)];
        if let Some(e) = input.edges.first() {
            check.push(frame.at(frame.project(e.mid), w))
        }
        let items = ctx.classify(body, &check, name)?;
        use_name = items.len() == check.len() && items.iter().all(|r| r.class == "on");
    }
    let contours = trace(bounds, 0.22, |pts| {
        let mut coords: Vec<_> = pts
            .iter()
            .map(|&p| frame.at(p, if use_name { w } else { w - 0.12 }))
            .collect();
        if use_name {
            return Ok(ctx
                .classify(body, &coords, name)?
                .iter()
                .map(|r| r.class == "on")
                .collect());
        }
        let inside = ctx.classify(body, &coords, None)?;
        let mut mask = vec![false; pts.len()];
        coords.clear();
        let mut hits = vec![];
        for (i, (&p, c)) in pts.iter().zip(inside).enumerate() {
            if solid(&c) {
                hits.push(i);
                coords.push(frame.at(p, w + 0.12))
            }
        }
        if !hits.is_empty() {
            for (i, c) in hits.into_iter().zip(ctx.classify(body, &coords, None)?) {
                mask[i] = c.class == "outside";
            }
        }
        Ok(mask)
    })?;
    Ok(Boundary::traced(contours, None))
}

// Shared normal equations for base-seam plane and local height gradients.
#[derive(Default)]
struct Fit {
    uu: f64,
    uv: f64,
    vv: f64,
    uw: f64,
    vw: f64,
}
impl Fit {
    fn add(&mut self, [u, v]: Vec2, w: f64, weight: f64) {
        self.uu += weight * u * u;
        self.uv += weight * u * v;
        self.vv += weight * v * v;
        self.uw += weight * u * w;
        self.vw += weight * v * w;
    }
    fn solve(&self, eps: f64) -> Option<Vec2> {
        let det = self.uu * self.vv - self.uv * self.uv;
        (det > eps).then(|| {
            [
                (self.vv * self.uw - self.uv * self.vw) / det,
                (self.uu * self.vw - self.uv * self.uw) / det,
            ]
        })
    }
}

fn seam_frame(input: &FaceInput, frame: Frame, relief: f64) -> Option<(Frame, f64)> {
    let mut points = vec![];
    let mut insert = |p| {
        if !points.iter().any(|&q| dist3(q, p) < 0.25) {
            points.push(p)
        }
    };
    for e in input.edges {
        insert(e.start);
        insert(e.end);
        let mid = scale3(add3(e.start, e.end), 0.5);
        if dot3(sub3(e.mid, mid), frame.basis.z) <= (relief * 0.25).max(0.5) {
            insert(e.mid)
        }
    }
    if points.len() < 3 {
        return None;
    }
    let local = Frame {
        anchor: mean(&points),
        ..frame
    };
    let mut fit = Fit::default();
    for &p in &points {
        fit.add(local.project(p), local.height(p), 1.)
    }
    let [u, v] = fit.solve(1e-6)?;
    let Basis { x, y, z } = frame.basis;
    let normal = norm3(sub3(z, add3(scale3(x, u), scale3(y, v))))?;
    if dot3(normal, z) <= 0.85 {
        return None;
    }
    let height = |p| dot3(sub3(p, local.anchor), normal);
    let resid = points.iter().map(|&p| height(p).abs()).fold(0., f64::max);
    let above = height(input.face.point);
    if resid > (relief * 0.12).max(1.) || above < (resid + 0.8).max(1.5) {
        return None;
    }
    let next = Frame::aligned(frame.anchor, normal, input.edges);
    let max_w = points
        .iter()
        .map(|&p| next.height(p))
        .fold(f64::NEG_INFINITY, f64::max);
    Some((next, max_w + ((above - resid) * 0.08).clamp(0.25, 0.45)))
}

fn rim_normal(input: &FaceInput) -> Option<Vec3> {
    for e in input.edges.iter().filter(|e| closed_edge(e)) {
        for part in edge_face_names(&e.name) {
            if part == input.face.name {
                continue;
            }
            if let Some(f) = input.all_faces.iter().find(|f| f.name == part) {
                let axis = f
                    .plane_normal
                    .or_else(|| f.cylinder.as_ref().map(|c| c.axis))
                    .or_else(|| f.cone.as_ref().map(|c| c.axis))
                    .or_else(|| f.torus.as_ref().map(|t| t.axis));
                if let Some(n) = axis.and_then(norm3) {
                    return Some(n);
                }
            }
        }
    }
    None
}

fn outward(ctx: &mut Context, input: &FaceInput, avg: Option<Vec3>) -> Result<Vec3> {
    let face = input.face;
    let mut coords = vec![face.point, input.pick_point];
    if let Some(n) = avg {
        for (p, steps) in [
            (face.point, &[0.15, 0.6, 2.][..]),
            (face.centroid, &[0.5, 2.][..]),
        ] {
            for &eps in steps {
                coords.push(add3(p, scale3(n, eps)));
                coords.push(add3(p, scale3(n, -eps)));
            }
        }
    }
    let hits = ctx.classify(input.body, &coords, Some(&face.name))?;
    let pick = hits
        .iter()
        .take(2)
        .find(|c| c.class == "on" && c.normal.is_some())
        .and_then(|c| c.normal)
        .and_then(norm3);
    let Some(n) = avg else {
        return Ok(pick.unwrap_or([0., 0., 1.]));
    };
    if let Some(d) = pick.map(|v| dot3(n, v)).filter(|v| v.abs() > 0.15) {
        return Ok(if d >= 0. { n } else { scale3(n, -1.) });
    }
    for pair in hits.get(2..).unwrap_or_default().as_chunks::<2>().0 {
        match (pair[0].class.as_str(), pair[1].class.as_str()) {
            ("outside", "inside") => return Ok(n),
            ("inside", "outside") => return Ok(scale3(n, -1.)),
            _ => {}
        }
    }
    Ok(n)
}

pub(super) fn general(ctx: &mut Context, input: &FaceInput, params: &Params) -> Result<Plan> {
    let face = input.face;
    let edges = input.edges;
    let plane_normal = face
        .plane_normal
        .filter(|_| face.surface_type == "plane")
        .map(|n| norm3(n).unwrap_or([0., 0., 1.]));
    let is_plane = plane_normal.is_some();
    let circle_normal = plane_normal.or_else(|| rim_normal(input));
    let mut loops: Vec<_> = chain_edge_loops_3d(edges, circle_normal, 0.02)
        .into_iter()
        .map(|lp| {
            let perimeter = lp
                .iter()
                .zip(lp.iter().cycle().skip(1))
                .map(|(&p, &q)| dist3(p, q))
                .sum::<f64>();
            (lp, perimeter)
        })
        .collect();
    loops.sort_by(|a, b| b.1.total_cmp(&a.1));
    let normal = if let Some(n) = plane_normal {
        n
    } else {
        outward(
            ctx,
            input,
            loops.first().and_then(|(lp, _)| newell_normal(lp)),
        )?
    };
    let edge_pts = edge_sample_points(edges);
    let fallback = [face.point, face.centroid];
    let refs = loops
        .first()
        .map(|(lp, _)| lp.as_slice())
        .unwrap_or(if edge_pts.is_empty() {
            &fallback
        } else {
            &edge_pts
        });
    let mut frame = Frame::aligned(mean(refs), normal, edges);
    let points: Vec<_> = refs
        .iter()
        .chain(&edge_pts)
        .chain([&face.point])
        .copied()
        .collect();
    let (mut domain, mut lo, mut hi) = frame.bounds(&points);
    if !domain.u_min.is_finite()
        || domain.u_max - domain.u_min < 0.5
        || domain.v_max - domain.v_min < 0.5
    {
        let h = face.area.max(1.).sqrt() * 0.5;
        domain = Domain2D {
            u_min: -h,
            u_max: h,
            v_min: -h,
            v_max: h,
        };
        lo = -1.;
        hi = 1.;
    }
    let mut boundary = Boundary::from_loops(frame, refs, &loops);
    let mut relief = if is_plane { 0. } else { (hi - lo).max(0.) };
    let mut seam = None;
    let edge_len = edges.iter().map(|e| e.length.max(0.)).sum::<f64>();
    let perimeter = loops.iter().map(|(_, p)| p).sum::<f64>();
    if relief <= 0.5 && !edges.is_empty() {
        if (edge_len > 1. && edge_len > perimeter * 1.08)
            || (face.area > 1.
                && poly_area2(&boundary.outer).abs() < face.area * 0.8
                && !edges.iter().any(closed_edge))
        {
            let w = if edge_pts.is_empty() {
                frame.height(face.point)
            } else {
                edge_pts.iter().map(|&p| frame.height(p)).sum::<f64>() / edge_pts.len() as f64
            };
            if let Some(b) = trace_flat(ctx, input, frame, domain, w, is_plane)? {
                boundary = b;
                domain = boundary.bounds();
            }
        }
    } else if edges.len() >= 2
        && edge_len > perimeter * 1.08
        && edges.iter().any(|e| {
            let chord = dist3(e.start, e.end);
            e.length > 10. && chord > 1. && e.length > chord * 1.18
        })
        && let Some((aligned, w)) = seam_frame(input, frame, relief)
    {
        let (b, min, max) = aligned.bounds(&points);
        let traced = aligned.slice(ctx, input.body, w, aligned.padded(b, edges, 2.5), 0.22)?;
        // Commit the new basis only together with a matching silhouette.
        if let Some(result) = Boundary::traced(traced, Some(aligned.project(face.point))) {
            frame = aligned;
            lo = min;
            hi = max;
            relief = (hi - lo).max(0.);
            domain = result.bounds();
            boundary = result;
            seam = Some(w);
        }
    }
    let planar_motif = is_plane
        && (params.grid.is_fibonacci()
            || params.grid.is_radial_gradient()
            || matches!(
                params.grid.shape,
                CellShape::Kumiko | CellShape::Kagome | CellShape::Seigaiha
            ));
    if planar_motif && boundary.outer.len() >= 3 {
        domain = boundary.bounds();
    }
    let clearance = if is_plane { 0.5 } else { 2.5 };
    let plane = frame.plane(hi + clearance);
    let spec = params.spec(
        &plane,
        None,
        is_plane && (planar_motif || boundary.circular(domain)),
    );
    let candidates = if spec.shape == CellShape::LeafVein && boundary.outer.len() >= 3 {
        generate_leaf_vein_bounded(
            domain,
            &boundary.outer,
            &boundary.holes,
            &spec,
            params.margin,
        )
    } else {
        generate_cells(domain, &spec, params.margin)
    };
    let kept = clip_cells_to_boundary(
        candidates,
        &boundary.outer,
        &boundary.holes,
        &spec,
        params.margin,
        false,
    );
    let mut plan = Plan {
        face_pick_point: round3(input.pick_point),
        plane,
        domain,
        kind: if is_plane {
            Kind::Plane
        } else {
            Kind::Freeform
        },
        extrude_sweep_distance: clearance + relief,
        plane_clearance: clearance,
        surface_relief: relief,
        ..Default::default()
    };
    if is_plane {
        let w = frame.height(face.point);
        plan.cells = filter_cells_by_classify(
            ctx,
            input,
            domain,
            &spec,
            params.max_cells,
            kept,
            |p| Some(frame.at(p, w)),
            0.,
        )?;
    } else if params.straight {
        plan.cells = kept;
    } else {
        let mut measured: Vec<_> = points
            .iter()
            .map(|&p| (frame.project(p), frame.height(p)))
            .collect();
        if let Some(w) = if relief <= 0.5 {
            Some(0.5 * (lo + hi))
        } else {
            seam
        } {
            measured.extend(boundary.outer.iter().map(|&p| (p, w)));
        }
        let surface = bands::Surface {
            frame,
            lo,
            hi,
            measured,
            refs,
            domain,
            spec,
        };
        plan.ops = Some(surface.build(ctx, input, params, kept)?);
    }
    Ok(plan)
}
