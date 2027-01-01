//! Surface-specific planners. Prepare every sketch on the original topology before editing.
use crate::{cells::*, host::*, math::*, params::Params, sketch_refs};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    collections::BTreeMap,
    f64::consts::{FRAC_PI_2, PI},
    ops::{Deref, DerefMut},
};

mod analytic;
mod chain;
mod revolution_axis;
mod revolved;
mod rings;
mod tubular;
mod walls;

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Plane {
    pub origin: Vec3,
    pub x_dir: Vec3,
    pub y_dir: Vec3,
}
impl Plane {
    fn rounded(origin: Vec3, x: Vec3, y: Vec3) -> Self {
        // Keep full f64 precision on unit basis vectors: 1e-6 rounding of
        // x_dir/y_dir breaks orthogonality and tilts extruded cuts enough to
        // cause SMLib certified_vertex_gaps failures during circular patterning.
        Self {
            origin: round3(origin),
            x_dir: x,
            y_dir: y,
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct CircularPattern {
    pub origin: Vec3,
    pub dir: Vec3,
    pub count: usize,
    pub angle_deg: f64,
}
#[derive(Clone, Copy, Debug)]
pub struct RevolveOp {
    pub origin: Vec3,
    pub dir: Vec3,
    pub angle_deg: f64,
    pub surface_area: f64,
}
#[derive(Clone, Debug)]
pub struct RingOp {
    pub plane: Plane,
    pub cells: Vec<CellCandidate>,
    pub cut_distance: f64,
    pub cut_to: Option<Vec3>,
    pub toward_face_outward: bool,
    pub raised_start_offset: f64,
    pub raised_distance: f64,
    pub circular_pattern: Option<CircularPattern>,
    pub revolve: Option<RevolveOp>,
    /// True when this op runs `solid.emboss` (e.g. a split wide-profile cylinder batch).
    pub emboss: bool,
}
impl Default for RingOp {
    fn default() -> Self {
        Self {
            plane: Plane::default(),
            cells: vec![],
            cut_distance: 0.,
            cut_to: None,
            toward_face_outward: false,
            raised_start_offset: 0.,
            raised_distance: 0.,
            circular_pattern: None,
            revolve: None,
            emboss: false,
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct CylEmbossMeta {
    pub origin: Vec3,
    pub axis: Vec3,
    pub radial: Vec3,
    pub tangent: Vec3,
    pub radius: f64,
    pub convex: bool,
    pub full: bool,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Plane,
    Freeform,
    Cylinder,
    Cone,
    Sphere,
    Torus,
    Revolved,
}
#[derive(Debug)]
pub struct Plan {
    pub plane: Plane,
    pub kind: Kind,
    pub domain: Domain2D,
    pub wrap_width: Option<f64>,
    pub full_turn_bands: bool,
    pub max_emboss_depth: Option<f64>,
    pub extrude_sweep_distance: f64,
    pub plane_clearance: f64,
    pub surface_relief: f64,
    pub cells: Vec<CellCandidate>,
    /// Outer/hole frame loops emitted alongside `cells` when `invert = true` on flat faces.
    pub frame_loops: Vec<Vec<Vec2>>,
    pub ops: Option<Vec<RingOp>>,
    pub cut_to: Option<Vec3>,
    pub face_pick_point: Vec3,
    pub cyl_meta: Option<CylEmbossMeta>,
}
impl Plan {
    pub fn is_multi_extrude(&self) -> bool {
        self.ops
            .as_ref()
            .is_some_and(|ops| ops.iter().any(|op| !op.emboss))
    }
}
impl Default for Plan {
    fn default() -> Self {
        Self {
            plane: Plane::default(),
            kind: Kind::Plane,
            domain: Domain2D::default(),
            wrap_width: None,
            full_turn_bands: false,
            max_emboss_depth: None,
            extrude_sweep_distance: 0.,
            plane_clearance: 2.5,
            surface_relief: 0.,
            cells: vec![],
            frame_loops: vec![],
            ops: None,
            cut_to: None,
            face_pick_point: [0.; 3],
            cyl_meta: None,
        }
    }
}
#[derive(Clone, Copy, Debug)]
enum StitchRef {
    Coplanar {
        origin: Vec3,
        basis: Basis,
        union_domain: Domain2D,
    },
    Coaxial {
        origin: Vec3,
        axis: Vec3,
        rad: Vec3,
        tan: Vec3,
        v_mid: f64,
    },
}

struct FaceInput<'a> {
    body: &'a str,
    face: &'a ModelFace,
    pick_point: Vec3,
    edges: &'a [ModelEdge],
    all_faces: &'a [ModelFace],
    all_edges: &'a [ModelEdge],
    stitch: Option<StitchRef>,
}
struct Context<'a, 'b> {
    host: &'a mut Host<'b>,
    slices: Vec<walls::Slice>,
    refs: sketch_refs::ResolvedRefs,
}
impl<'b> Deref for Context<'_, 'b> {
    type Target = Host<'b>;
    fn deref(&self) -> &Self::Target {
        self.host
    }
}
impl DerefMut for Context<'_, '_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.host
    }
}

pub struct Prepared {
    pub body: String,
    pub face: String,
    pub surface_type: String,
    pub face_area: f64,
    pub plan: Plan,
}

pub fn prepare(host: &mut Host, params: &Params) -> Result<Vec<Prepared>> {
    #[derive(Deserialize)]
    struct Faces {
        faces: Vec<ModelFace>,
    }
    #[derive(Deserialize)]
    struct Edges {
        #[serde(default)]
        edges: Vec<ModelEdge>,
    }
    let mut topo: BTreeMap<String, (Vec<ModelFace>, Vec<ModelEdge>)> = BTreeMap::new();
    let mut extra_edges: BTreeMap<String, Vec<ModelEdge>> = BTreeMap::new();
    let refs = sketch_refs::resolve(host, params, &mut extra_edges)?;
    let mut ctx = Context {
        host,
        slices: vec![],
        refs,
    };
    struct ResolvedEntry {
        body: String,
        face_pos: usize,
        pick_point: Vec3,
        edges: Vec<ModelEdge>,
    }
    let mut resolved = Vec::with_capacity(params.faces.len());
    for sel in &params.faces {
        ctx.check()?;
        if ctx.calls + 18 > CALL_CAP {
            ctx.warn("Stopped analyzing faces to stay within host call budget.");
            break;
        }
        let body = sel.body.as_str();
        if body.trim().is_empty() {
            return Err(invalid(
                "faces",
                "Each selected face must belong to a valid body.",
            ));
        }
        let (all_faces, all_edges) = match topo.entry(body.to_string()) {
            std::collections::btree_map::Entry::Occupied(o) => o.into_mut(),
            std::collections::btree_map::Entry::Vacant(v) => {
                let args = json!({"body":body});
                let Faces { faces } = ctx.run("model.faces", &args)?;
                if faces.is_empty() {
                    return Err(invalid(
                        "faces",
                        format!("Body \"{body}\" has no inspectable faces."),
                    ));
                }
                let edges = if let Some(cached) = extra_edges.remove(body) {
                    cached
                } else {
                    let Edges { edges } = ctx.run("model.edges", &args)?;
                    edges
                };
                v.insert((faces, edges))
            }
        };
        let mut face_pos = sel
            .name
            .as_ref()
            .filter(|s| !s.is_empty())
            .and_then(|s| all_faces.iter().position(|f| f.name == *s))
            .or_else(|| {
                sel.index
                    .and_then(|i| all_faces.iter().position(|f| f.index == i))
            });
        if face_pos.is_none()
            && let Some(pt) = sel.point
        {
            let hit = ctx.classify(body, &[pt], None)?.pop().unwrap();
            if hit.class == "on"
                && let Some(name) = hit.face
            {
                face_pos = all_faces.iter().position(|f| f.name == name)
            }
            face_pos = face_pos.or_else(|| {
                all_faces
                    .iter()
                    .enumerate()
                    .min_by(|(_, a), (_, b)| dist3(a.point, pt).total_cmp(&dist3(b.point, pt)))
                    .map(|(i, _)| i)
            });
        }
        let face_pos = face_pos.ok_or_else(|| {
            invalid(
                "faces",
                format!("Could not resolve selected face on body \"{body}\"."),
            )
        })?;
        let face = &all_faces[face_pos];
        let edges: Vec<_> = all_edges
            .iter()
            .filter(|e| incident(&e.name).any(|n| n == face.name))
            .cloned()
            .collect();
        resolved.push(ResolvedEntry {
            body: body.to_string(),
            face_pos,
            pick_point: sel.point.unwrap_or(face.point),
            edges,
        });
    }

    // Group coplanar flat faces and coaxial cylinders so multi-face selections share one
    // consistent coordinate frame, phase origin, and procedural seed.
    let mut stitch_refs: Vec<Option<StitchRef>> = vec![None; resolved.len()];
    if resolved.len() >= 2 {
        let mut visited = vec![false; resolved.len()];
        for i in 0..resolved.len() {
            if visited[i] {
                continue;
            }
            let fi = &topo[&resolved[i].body].0[resolved[i].face_pos];
            if fi.surface_type == "plane"
                && let Some(ni) = fi.plane_normal.and_then(norm3)
            {
                let mut group = vec![i];
                for j in (i + 1)..resolved.len() {
                    if visited[j] {
                        continue;
                    }
                    let fj = &topo[&resolved[j].body].0[resolved[j].face_pos];
                    if fj.surface_type == "plane"
                        && let Some(nj) = fj.plane_normal.and_then(norm3)
                        && dot3(ni, nj) > 0.999
                        && dot3(sub3(fj.point, fi.point), ni).abs() < 0.05
                    {
                        group.push(j);
                    }
                }
                if group.len() >= 2 {
                    for &idx in &group {
                        visited[idx] = true;
                    }
                    let mut basis = ortho_basis(ni);
                    if let Some(dir) = ctx.refs.align_dir_3d {
                        let tangent = sub3(dir, scale3(ni, dot3(dir, ni)));
                        if let Some(x) = norm3(tangent).filter(|_| len3(tangent) > 1e-4)
                            && let Some(y) = norm3(cross3(ni, x))
                        {
                            basis = Basis { x, y, z: ni };
                        }
                    } else {
                        let mut best_len = 1e-3;
                        let mut best = None;
                        for &idx in &group {
                            for e in &resolved[idx].edges {
                                let chord = sub3(e.end, e.start);
                                let tangent = sub3(chord, scale3(ni, dot3(chord, ni)));
                                let l = len3(tangent);
                                if l > best_len {
                                    best_len = l;
                                    best = Some(tangent);
                                }
                            }
                        }
                        if let Some(mut x) = best.and_then(norm3) {
                            if x[0] < -0.5 || (x[0].abs() <= 0.5 && x[1] < -0.5) {
                                x = scale3(x, -1.);
                            }
                            if let Some(y) = norm3(cross3(ni, x)) {
                                basis = Basis { x, y, z: ni };
                            }
                        }
                    }
                    let mean_c = scale3(
                        group
                            .iter()
                            .map(|&idx| {
                                topo[&resolved[idx].body].0[resolved[idx].face_pos].centroid
                            })
                            .fold([0.; 3], add3),
                        1.0 / group.len() as f64,
                    );
                    let offset_n = dot3(sub3(mean_c, fi.point), ni);
                    let origin = sub3(mean_c, scale3(ni, offset_n));
                    let mut union_domain = Domain2D {
                        u_min: f64::INFINITY,
                        u_max: f64::NEG_INFINITY,
                        v_min: f64::INFINITY,
                        v_max: f64::NEG_INFINITY,
                    };
                    for &idx in &group {
                        let f = &topo[&resolved[idx].body].0[resolved[idx].face_pos];
                        let mut pts = edge_sample_points(&resolved[idx].edges);
                        for lp in chain_edge_loops_3d(&resolved[idx].edges, Some(ni), 0.02) {
                            pts.extend(lp);
                        }
                        pts.push(f.point);
                        pts.push(f.centroid);
                        for p in pts {
                            let rel = sub3(p, origin);
                            let u = dot3(rel, basis.x);
                            let v = dot3(rel, basis.y);
                            union_domain.u_min = union_domain.u_min.min(u);
                            union_domain.u_max = union_domain.u_max.max(u);
                            union_domain.v_min = union_domain.v_min.min(v);
                            union_domain.v_max = union_domain.v_max.max(v);
                        }
                    }
                    let sref = StitchRef::Coplanar {
                        origin,
                        basis,
                        union_domain,
                    };
                    for &idx in &group {
                        stitch_refs[idx] = Some(sref);
                    }
                }
            } else if !params.straight
                && fi.surface_type == "cylinder"
                && let Some(ci) = fi.cylinder
                && let Some(axis_i) = norm3(ci.axis)
            {
                let mut group = vec![i];
                for j in (i + 1)..resolved.len() {
                    if visited[j] {
                        continue;
                    }
                    let fj = &topo[&resolved[j].body].0[resolved[j].face_pos];
                    if fj.surface_type == "cylinder"
                        && let Some(cj) = fj.cylinder
                        && let Some(axis_j) = norm3(cj.axis)
                        && dot3(axis_i, axis_j).abs() > 0.999
                        && (ci.radius - cj.radius).abs() < 0.05
                    {
                        let d = sub3(cj.origin, ci.origin);
                        let perp = sub3(d, scale3(axis_i, dot3(d, axis_i)));
                        if len3(perp) < 0.05 {
                            group.push(j);
                        }
                    }
                }
                if group.len() >= 2 {
                    for &idx in &group {
                        visited[idx] = true;
                    }
                    let b = ortho_basis(axis_i);
                    let r_vec = sub3(fi.point, ci.origin);
                    let r_perp = sub3(r_vec, scale3(axis_i, dot3(r_vec, axis_i)));
                    let rad = norm3(r_perp).unwrap_or(b.x);
                    let tan = norm3(cross3(axis_i, rad)).unwrap_or(b.y);
                    let (mut v_lo, mut v_hi) = (f64::INFINITY, f64::NEG_INFINITY);
                    for &idx in &group {
                        let f = &topo[&resolved[idx].body].0[resolved[idx].face_pos];
                        let mut pts = edge_sample_points(&resolved[idx].edges);
                        pts.push(f.point);
                        for p in pts {
                            let v = dot3(sub3(p, ci.origin), axis_i);
                            v_lo = v_lo.min(v);
                            v_hi = v_hi.max(v);
                        }
                    }
                    let v_mid = if v_lo.is_finite() && v_hi.is_finite() {
                        0.5 * (v_lo + v_hi)
                    } else {
                        0.0
                    };
                    let sref = StitchRef::Coaxial {
                        origin: ci.origin,
                        axis: axis_i,
                        rad,
                        tan,
                        v_mid,
                    };
                    for &idx in &group {
                        stitch_refs[idx] = Some(sref);
                    }
                }
            }
        }
    }

    // Optional developable bend-chain unwrap (flat + chamfer/fillet faces sharing parallel edges).
    let mut chain_plans = if params.unwrap_bends && !params.straight && resolved.len() >= 2 {
        let entries: Vec<chain::ChainEntry<'_>> = resolved
            .iter()
            .map(|r| {
                let (all_faces, _) = &topo[&r.body];
                chain::ChainEntry {
                    body: &r.body,
                    face: &all_faces[r.face_pos],
                    pick_point: r.pick_point,
                    edges: &r.edges,
                }
            })
            .collect();
        chain::plan_chains(&mut ctx, &entries, params)?
    } else {
        BTreeMap::new()
    };
    let has_chain = !chain_plans.is_empty();

    let mut prepared = Vec::with_capacity(resolved.len());
    for (idx, entry) in resolved.into_iter().enumerate() {
        let body = entry.body.as_str();
        let (all_faces, all_edges) = &topo[body];
        let face = &all_faces[entry.face_pos];
        let from_chain = chain_plans.contains_key(&idx);
        let mut plan = match chain_plans.remove(&idx) {
            Some(Some(p)) => p,
            Some(None) => continue,
            None => {
                let input = FaceInput {
                    body,
                    face,
                    pick_point: entry.pick_point,
                    edges: &entry.edges,
                    all_faces,
                    all_edges,
                    stitch: stitch_refs[idx],
                };
                analyze(&mut ctx, &input, params)?
            }
        };
        // Apply region/keep-out profile filters to multi-ring curved ops as well.
        if let Some(ops) = plan.ops.as_mut()
            && (!ctx.refs.regions.is_empty() || !ctx.refs.keepouts.is_empty())
        {
            for op in ops.iter_mut() {
                let pl = op.plane;
                op.cells.retain(|c| {
                    let p3 = add3(
                        pl.origin,
                        add3(scale3(pl.x_dir, c.center[0]), scale3(pl.y_dir, c.center[1])),
                    );
                    let in_region = ctx.refs.regions.is_empty()
                        || ctx.refs.regions.iter().any(|r| r.contains_3d(p3));
                    let clear_keepout = ctx.refs.keepouts.iter().all(|k| !k.contains_3d(p3));
                    in_region && clear_keepout
                });
            }
            ops.retain(|op| !op.cells.is_empty());
        }
        if plan
            .ops
            .as_ref()
            .map_or(plan.cells.is_empty(), Vec::is_empty)
        {
            if params.grid.shape == CellShape::Concentric {
                return Err(invalid(
                    "ring_spacing",
                    format!(
                        "No concentric cells fit on face \"{}\". Reduce ring spacing, hub diameter, Web, or margin.",
                        face.name
                    ),
                ));
            }
            return Err(invalid(
                "size",
                format!(
                    "No {} cells fit on face \"{}\" ({}) with size={}mm, web={}mm, margin={}mm. Reduce cell size or margin.",
                    params.shape_name,
                    face.name,
                    face.surface_type,
                    params.grid.size,
                    params.grid.web,
                    params.margin
                ),
            ));
        }
        if plan.cells.len() > params.max_cells {
            ctx.warn(&format!(
                "Capped {} from {} to {} cells.",
                face.name,
                plan.cells.len(),
                params.max_cells
            ));
            cap_center(&mut plan.cells, plan.domain, params.max_cells);
        }
        if !from_chain && !plan.full_turn_bands {
            apply_corner_radius(&mut plan.cells, &params.grid);
            if let Some(ops) = plan.ops.as_mut() {
                for op in ops {
                    if op.revolve.is_none() {
                        apply_corner_radius(&mut op.cells, &params.grid);
                    }
                }
            }
        }
        if plan.kind == Kind::Cylinder
            && !params.straight
            && !plan.full_turn_bands
            && plan.ops.is_none()
        {
            analytic::split_wide_cylinder_emboss(&mut plan, params);
        }
        let region_area: f64 = ctx.refs.regions.iter().map(|r| r.area_mm2).sum();
        let keepout_area: f64 = ctx.refs.keepouts.iter().map(|k| k.area_mm2).sum();
        let effective_area = if !ctx.refs.regions.is_empty() && region_area > 1e-3 {
            region_area.min(face.area.max(region_area))
        } else {
            (face.area - keepout_area).max(face.area * 0.05).max(1e-3)
        };
        prepared.push(Prepared {
            body: body.into(),
            face: face.name.clone(),
            surface_type: face.surface_type.clone(),
            face_area: effective_area,
            plan,
        });
    }
    // When unwrapping bend chains, run curved emboss faces before adjacent planar extrudes so
    // `solid.emboss` always wraps onto pristine un-chopped fillet faces before tangent cuts overlap.
    if has_chain && prepared.len() >= 2 {
        prepared.sort_by_key(|p| usize::from(p.plan.kind != Kind::Cylinder));
    }
    Ok(prepared)
}

fn analyze(ctx: &mut Context, input: &FaceInput, p: &Params) -> Result<Plan> {
    let face = input.face;
    match face.surface_type.as_str() {
        "cylinder" if face.cylinder.is_some() && !p.straight => analytic::cylinder(ctx, input, p),
        "cone" if face.cone.is_some() => analytic::cone(ctx, input, p),
        "sphere" if face.sphere.is_some() => analytic::sphere(ctx, input, p),
        "torus" if face.torus.is_some() => analytic::torus(ctx, input, p),
        _ => {
            if face.surface_type != "plane" && !p.straight {
                if let Some(plan) = revolved::analyze(ctx, input, p)? {
                    return Ok(plan);
                }
                if let Some(plan) = tubular::analyze(ctx, input, p)? {
                    return Ok(plan);
                }
                if let Some(plan) = walls::extruded(ctx, input, p)? {
                    return Ok(plan);
                }
            }
            walls::general(ctx, input, p)
        }
    }
}

/// Split a SolidCraft edge name (`<face A>|<face B>`, optionally ending with `~k`)
/// into its incident face names without breaking `|` inside nested `blend(...)` qualifiers.
fn incident(name: &str) -> impl Iterator<Item = &str> {
    let base = name
        .rsplit_once('~')
        .filter(|(_, s)| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        .map_or(name, |(n, _)| n);
    let mut depth = 0usize;
    base.split(move |c| match c {
        '(' => {
            depth += 1;
            false
        }
        ')' => {
            depth = depth.saturating_sub(1);
            false
        }
        '|' if depth == 0 => true,
        _ => false,
    })
}
fn edge_face_names(name: &str) -> Vec<&str> {
    incident(name).collect()
}
fn edge_sample_points(edges: &[ModelEdge]) -> Vec<Vec3> {
    edges.iter().flat_map(|e| [e.start, e.mid, e.end]).collect()
}

fn cell_outline_points(cell: &CellCandidate) -> &[Vec2] {
    cell.check_points()
}

fn point_in_cell(cell: &CellCandidate, p: Vec2) -> bool {
    if cell.kind == CellKind::Circle {
        let r = cell.diameter * 0.5;
        dist_sq2(cell.center, p) < (r - 1e-4).max(0.).powi(2)
    } else {
        let poly = cell_outline_points(cell);
        poly.len() >= 3 && point_in_poly2(poly, p)
    }
}

fn segs_cross2(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> bool {
    let orient =
        |p: Vec2, q: Vec2, r: Vec2| (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
    let o1 = orient(a, b, c);
    let o2 = orient(a, b, d);
    let o3 = orient(c, d, a);
    let o4 = orient(c, d, b);
    o1 * o2 < -1e-9 && o3 * o4 < -1e-9
}

pub(super) fn cells_overlap(a: &CellCandidate, b: &CellCandidate, wrap_width: Option<f64>) -> bool {
    let raw_dx = a.center[0] - b.center[0];
    let dx = if let Some(w) = wrap_width.filter(|&w| w > 1e-3) {
        let half = 0.5 * w;
        (raw_dx + half).rem_euclid(w) - half
    } else {
        raw_dx
    };
    let shift_x = dx - raw_dx; // add to a to bring into b's unwrapped frame
    let dy = a.center[1] - b.center[1];
    let r_sum = a.outer_radius + b.outer_radius;
    let d2 = dx * dx + dy * dy;
    if d2 >= r_sum * r_sum - 1e-6 {
        return false;
    }
    if d2 <= 1e-4 {
        return true;
    }
    if a.kind == CellKind::Circle && b.kind == CellKind::Circle {
        let rr = (0.5 * (a.diameter + b.diameter) - 1e-4).max(0.);
        return d2 < rr * rr;
    }
    let a_center = [a.center[0] + shift_x, a.center[1]];
    if point_in_cell(b, a_center) || point_in_cell(a, [b.center[0] - shift_x, b.center[1]]) {
        return true;
    }
    let pa = cell_outline_points(a);
    let pb = cell_outline_points(b);
    if pa.iter().any(|&p| point_in_cell(b, [p[0] + shift_x, p[1]]))
        || pb.iter().any(|&p| point_in_cell(a, [p[0] - shift_x, p[1]]))
    {
        return true;
    }
    if pa.len() >= 3 && pb.len() >= 3 {
        for (a0, a1) in edges2(pa) {
            let sa0 = [a0[0] + shift_x, a0[1]];
            let sa1 = [a1[0] + shift_x, a1[1]];
            for (b0, b1) in edges2(pb) {
                if segs_cross2(sa0, sa1, b0, b1) {
                    return true;
                }
            }
        }
    }
    false
}

/// Clip cells to one or more sketch region profiles without emitting duplicate or overlapping
/// cells when regions intersect (or when a full-cylinder region wraps across the ±π seam).
pub(super) fn clip_to_regions(
    cells: Vec<CellCandidate>,
    regions: &[(Vec<Vec2>, Vec<Vec<Vec2>>)],
    spec: &GridSpec,
    margin: f64,
    wrap_x: bool,
) -> Vec<CellCandidate> {
    if regions.is_empty() {
        return cells;
    }
    if regions.len() == 1 {
        return clip_cells_to_boundary(cells, &regions[0].0, &regions[0].1, spec, margin, wrap_x);
    }
    let mut combined: Vec<CellCandidate> = Vec::new();
    let mut areas: Vec<f64> = Vec::new();
    for (outer, holes) in regions {
        let clipped = clip_cells_to_boundary(cells.clone(), outer, holes, spec, margin, wrap_x);
        for cand in clipped {
            let cand_area = cell_area(&cand);
            let mut overlapping = Vec::new();
            let mut max_existing = 0.0_f64;
            for (idx, existing) in combined.iter().enumerate() {
                if cells_overlap(&cand, existing, spec.wrap_width) {
                    overlapping.push(idx);
                    max_existing = max_existing.max(areas[idx]);
                }
            }
            if overlapping.is_empty() {
                combined.push(cand);
                areas.push(cand_area);
            } else if cand_area > max_existing + 1e-3 {
                for idx in overlapping.into_iter().rev() {
                    combined.swap_remove(idx);
                    areas.swap_remove(idx);
                }
                combined.push(cand);
                areas.push(cand_area);
            }
        }
    }
    combined
}

/// Apply annular (donut-shaped) keep-out profiles that carry interior holes: cells outside the
/// keep-out outer loop are clipped against it, while cells inside an interior hole of the keep-out
/// are clipped to that hole and preserved.
pub(super) fn apply_hollow_keepouts(
    mut cells: Vec<CellCandidate>,
    outer_frame: &[Vec2],
    hollow_keepouts: &[(Vec<Vec2>, Vec<Vec<Vec2>>)],
    spec: &GridSpec,
    margin: f64,
    wrap_x: bool,
) -> Vec<CellCandidate> {
    for (ko_outer, ko_holes) in hollow_keepouts {
        let outside = clip_cells_to_boundary(
            cells.clone(),
            outer_frame,
            std::slice::from_ref(ko_outer),
            spec,
            margin,
            wrap_x,
        );
        let hole_regions: Vec<(Vec<Vec2>, Vec<Vec<Vec2>>)> =
            ko_holes.iter().map(|h| (h.clone(), vec![])).collect();
        let inside_holes = clip_to_regions(cells, &hole_regions, spec, margin, wrap_x);
        cells = outside;
        for c in inside_holes {
            if !cells.iter().any(|e| cells_overlap(&c, e, spec.wrap_width)) {
                cells.push(c);
            }
        }
    }
    cells
}

fn cap_center(cells: &mut Vec<CellCandidate>, d: Domain2D, cap: usize) {
    if cells.len() <= cap {
        return;
    }
    let mid = [(d.u_min + d.u_max) * 0.5, (d.v_min + d.v_max) * 0.5];
    let dist = |c: &CellCandidate| {
        let v = sub2(c.center, mid);
        dot2(v, v)
    };
    cells.sort_by(|a, b| dist(a).total_cmp(&dist(b)));
    cells.truncate(cap);
}

#[allow(clippy::too_many_arguments)]
fn filter_cells_by_classify(
    ctx: &mut Context,
    input: &FaceInput,
    domain: Domain2D,
    spec: &GridSpec,
    cap: usize,
    mut candidates: Vec<CellCandidate>,
    map: impl Fn(Vec2) -> Option<Vec3>,
    margin: f64,
) -> Result<Vec<CellCandidate>> {
    let whole_seigaiha = spec.shape == CellShape::Seigaiha
        && !spec.is_flame_seigaiha()
        && spec.clip == CellClip::Whole;
    let seigaiha_expected = if whole_seigaiha {
        seigaiha_fan_count(&candidates)
    } else {
        0
    };
    let name = &input.face.name;
    if candidates.len() <= 240 || candidates.len() <= cap {
        let mut kept = filter_probes(
            ctx,
            input.body,
            name,
            candidates,
            map,
            margin,
            cap.max(1024),
        )?;
        if whole_seigaiha {
            retain_whole_seigaiha_fans(&mut kept, seigaiha_expected);
        }
        return Ok(kept);
    }

    // Dense grids only probe centers. Visit the same stable distance order as
    // cap_center, so a rejected center can be replaced from any part of the grid.
    use std::{cmp::Reverse, collections::BinaryHeap};
    let mid = [
        (domain.u_min + domain.u_max) * 0.5,
        (domain.v_min + domain.v_max) * 0.5,
    ];
    let mut queue: BinaryHeap<_> = candidates
        .iter()
        .enumerate()
        .map(|(k, cell)| {
            let v = sub2(cell.center, mid);
            // Nonnegative squared distances have the same order as their bits.
            Reverse((dot2(v, v).to_bits(), k))
        })
        .collect();
    let mut accepted = Vec::with_capacity(cap + 1);
    let mut points = Vec::with_capacity(256);
    let mut indices = Vec::with_capacity(256);
    let mut batch = (cap + 1).min(256);
    while !queue.is_empty() && accepted.len() <= cap {
        points.clear();
        indices.clear();
        while points.len() < batch {
            let Some(Reverse((_, k))) = queue.pop() else {
                break;
            };
            if let Some(pt) = map(candidates[k].center) {
                points.push(pt);
                indices.push(k);
            }
        }
        batch = 256;
        let hits = ctx.classify(input.body, &points, Some(name))?;
        for (&k, hit) in indices.iter().zip(hits) {
            if hit.class == "on" {
                accepted.push(k);
                if accepted.len() > cap {
                    break;
                }
            }
        }
    }
    if accepted.len() > cap {
        ctx.warn(&format!("Capped {name} at {cap} cells."));
        accepted.truncate(cap);
    } else {
        // As with the sparse path, preserve generation order when no cap applies.
        accepted.sort_unstable();
    }
    let mut kept: Vec<_> = accepted
        .into_iter()
        .map(|k| std::mem::take(&mut candidates[k]))
        .collect();
    if whole_seigaiha {
        retain_whole_seigaiha_fans(&mut kept, seigaiha_expected);
    }
    Ok(kept)
}
fn filter_probes(
    ctx: &mut Context,
    body: &str,
    face_name: &str,
    mut candidates: Vec<CellCandidate>,
    map: impl Fn(Vec2) -> Option<Vec3>,
    margin: f64,
    budget: usize,
) -> Result<Vec<CellCandidate>> {
    let checks = match candidates.len() {
        0..=120 => 4,
        121..=240 => 2,
        _ => 0,
    };
    let mut points = Vec::with_capacity((budget + 256).min(candidates.len() * (checks + 1)));
    let mut ends = Vec::new();
    candidates.retain(|c| {
        if points.len() >= budget + 256 {
            return false;
        }
        let Some(center) = map(c.center) else {
            return false;
        };
        let start = points.len();
        points.push(center);
        let cp = c.check_points();
        let n = checks.min(cp.len());
        for k in 0..n {
            let mut v = cp[k * cp.len() / n];
            if margin > 0. {
                let delta = sub2(v, c.center);
                let d = len2(delta);
                if d > 1e-6 {
                    v = add2(v, delta.map(|a| a / d * margin));
                }
            }
            let Some(pt) = map(v) else {
                points.truncate(start);
                return false;
            };
            points.push(pt)
        }
        if points.len() > budget {
            points.truncate(start + 1)
        }
        ends.push(start..points.len());
        true
    });
    let hits = ctx.classify(body, &points, Some(face_name))?;
    let mut ranges = ends.into_iter();
    candidates.retain(|_| hits[ranges.next().unwrap()].iter().all(|r| r.class == "on"));
    Ok(candidates)
}

#[cfg(test)]
mod incident_tests {
    use super::edge_face_names;

    #[test]
    fn splits_edge_names_without_breaking_nested_blend_qualifiers() {
        assert_eq!(edge_face_names("F1:+z|F1:-y"), vec!["F1:+z", "F1:-y"]);
        assert_eq!(edge_face_names("F1:+z|F1:-y~2"), vec!["F1:+z", "F1:-y"]);
        assert_eq!(
            edge_face_names("F1:+z|F2:blend(F1:+z|F1:-y)"),
            vec!["F1:+z", "F2:blend(F1:+z|F1:-y)"]
        );
        assert_eq!(
            edge_face_names("F2:blend(F1:+z|F1:-y)|F3:blend(F1:+x|F2:blend(F1:+z|F1:-y))~0"),
            vec![
                "F2:blend(F1:+z|F1:-y)",
                "F3:blend(F1:+x|F2:blend(F1:+z|F1:-y))"
            ]
        );
    }

    #[test]
    fn clip_to_regions_deduplicates_overlapping_regions_and_prefers_unclipped_cell() {
        use super::*;
        let domain = Domain2D {
            u_min: -30.,
            u_max: 30.,
            v_min: -20.,
            v_max: 20.,
        };
        let spec = GridSpec {
            shape: CellShape::Circle,
            dot_grid: DotGrid::Square,
            size: 6.,
            web: 2.,
            clip: CellClip::Free,
            ..Default::default()
        };
        let raw = generate_cells(domain, &spec, 1.0);
        // Two overlapping rectangles: [-25..5] and [-5..25], overlapping across x in [-5..5].
        let r1 = vec![[-25., -15.], [5., -15.], [5., 15.], [-25., 15.]];
        let r2 = vec![[-5., -15.], [25., -15.], [25., 15.], [-5., 15.]];
        let kept = clip_to_regions(raw, &[(r1, vec![]), (r2, vec![])], &spec, 1.0, false);
        assert!(kept.len() >= 10);
        // Zero overlapping / duplicate cells anywhere in the result.
        for (i, a) in kept.iter().enumerate() {
            for b in &kept[i + 1..] {
                assert!(
                    !cells_overlap(a, b, None),
                    "found overlapping duplicate cells at {:?} and {:?}",
                    a.center,
                    b.center
                );
            }
        }
        // A cell centered right on x=0 (strictly inside the overlap) should be full-area circle.
        let center_cell = kept
            .iter()
            .min_by(|a, b| len2(a.center).total_cmp(&len2(b.center)))
            .unwrap();
        assert_eq!(center_cell.kind, CellKind::Circle);
    }

    #[test]
    fn apply_hollow_keepouts_excludes_ring_but_keeps_inner_hole_cells() {
        use super::*;
        let outer = vec![[-30., -30.], [30., -30.], [30., 30.], [-30., 30.]];
        let ko_outer = vec![[-16., -16.], [16., -16.], [16., 16.], [-16., 16.]];
        let ko_inner = vec![[-8., -8.], [8., -8.], [8., 8.], [-8., 8.]];
        let spec = GridSpec {
            shape: CellShape::Circle,
            dot_grid: DotGrid::Square,
            size: 4.0,
            web: 1.5,
            clip: CellClip::Whole,
            ..Default::default()
        };
        let raw = generate_cells(bounds(&outer), &spec, 1.0);
        let kept = apply_hollow_keepouts(
            raw,
            &outer,
            &[(ko_outer, vec![ko_inner])],
            &spec,
            1.0,
            false,
        );
        let has_inner = kept
            .iter()
            .any(|c| c.center[0].abs() < 6. && c.center[1].abs() < 6.);
        let has_outside = kept
            .iter()
            .any(|c| c.center[0].abs() > 18. || c.center[1].abs() > 18.);
        let in_ring = kept.iter().any(|c| {
            let m = c.center[0].abs().max(c.center[1].abs());
            m > 8.5 && m < 15.5
        });
        assert!(has_inner, "cells inside keepout inner hole should survive");
        assert!(has_outside, "cells outside keepout should survive");
        assert!(!in_ring, "cells in annular keepout ring must be excluded");
    }
}
