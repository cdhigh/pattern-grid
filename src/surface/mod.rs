//! Surface-specific planners. Prepare every sketch on the original topology before editing.
use crate::{cells::*, host::*, math::*, params::Params};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    collections::BTreeMap,
    f64::consts::{FRAC_PI_2, PI},
    ops::{Deref, DerefMut},
};

mod analytic;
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
        Self {
            origin: round3(origin),
            x_dir: round3(x),
            y_dir: round3(y),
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
#[derive(Clone, Debug)]
pub struct RingOp {
    pub plane: Plane,
    pub cells: Vec<CellCandidate>,
    pub cut_distance: f64,
    pub cut_to: Option<Vec3>,
    pub toward_face_outward: bool,
    pub raised_start_offset: f64,
    pub raised_distance: f64,
    pub uniform_tol: f64,
    pub circular_pattern: Option<CircularPattern>,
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
            uniform_tol: 1e-3,
            circular_pattern: None,
        }
    }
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
    pub max_emboss_depth: Option<f64>,
    pub extrude_sweep_distance: f64,
    pub plane_clearance: f64,
    pub surface_relief: f64,
    pub cells: Vec<CellCandidate>,
    pub ops: Option<Vec<RingOp>>,
    pub cut_to: Option<Vec3>,
    pub face_pick_point: Vec3,
    pub sphere_preview: Option<SphereInfo>,
}
impl Default for Plan {
    fn default() -> Self {
        Self {
            plane: Plane::default(),
            kind: Kind::Plane,
            domain: Domain2D::default(),
            wrap_width: None,
            max_emboss_depth: None,
            extrude_sweep_distance: 0.,
            plane_clearance: 2.5,
            surface_relief: 0.,
            cells: vec![],
            ops: None,
            cut_to: None,
            face_pick_point: [0.; 3],
            sphere_preview: None,
        }
    }
}
struct FaceInput<'a> {
    body: &'a str,
    face: &'a ModelFace,
    pick_point: Vec3,
    edges: &'a [ModelEdge],
    all_faces: &'a [ModelFace],
    all_edges: &'a [ModelEdge],
}
struct Context<'a, 'b> {
    host: &'a mut Host<'b>,
    slices: Vec<walls::Slice>,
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
    pub plan: Plan,
}

pub fn prepare(host: &mut Host, params: &Params, preview: bool) -> Result<Vec<Prepared>> {
    #[derive(Deserialize)]
    struct Faces {
        faces: Vec<ModelFace>,
    }
    #[derive(Deserialize)]
    struct Edges {
        #[serde(default)]
        edges: Vec<ModelEdge>,
    }
    let mut ctx = Context {
        host,
        slices: vec![],
    };
    let mut topo = BTreeMap::new();
    let mut prepared = vec![];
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
        let (all_faces, all_edges) = match topo.entry(body) {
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
                let Edges { edges } = ctx.run("model.edges", &args)?;
                v.insert((faces, edges))
            }
        };
        let mut face = sel
            .name
            .as_ref()
            .filter(|s| !s.is_empty())
            .and_then(|s| all_faces.iter().find(|f| f.name == *s))
            .or_else(|| {
                sel.index
                    .and_then(|i| all_faces.iter().find(|f| f.index == i))
            });
        if face.is_none()
            && let Some(pt) = sel.point
        {
            let hit = ctx.classify(body, &[pt], None)?.pop().unwrap();
            if hit.class == "on"
                && let Some(name) = hit.face
            {
                face = all_faces.iter().find(|f| f.name == name)
            }
            face = face.or_else(|| {
                all_faces
                    .iter()
                    .min_by(|a, b| dist3(a.point, pt).total_cmp(&dist3(b.point, pt)))
            });
        }
        let face = face.ok_or_else(|| {
            invalid(
                "faces",
                format!("Could not resolve selected face on body \"{body}\"."),
            )
        })?;
        let edges: Vec<_> = all_edges
            .iter()
            .filter(|e| incident(&e.name).any(|n| n == face.name))
            .cloned()
            .collect();
        let input = FaceInput {
            body,
            face,
            pick_point: sel.point.unwrap_or(face.point),
            edges: &edges,
            all_faces,
            all_edges,
        };
        let mut plan = analyze(&mut ctx, &input, params, preview)?;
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
        prepared.push(Prepared {
            body: body.into(),
            face: face.name.clone(),
            surface_type: face.surface_type.clone(),
            plan,
        });
    }
    Ok(prepared)
}

fn analyze(ctx: &mut Context, input: &FaceInput, p: &Params, preview: bool) -> Result<Plan> {
    let face = input.face;
    match face.surface_type.as_str() {
        "cylinder" if face.cylinder.is_some() && !p.straight => analytic::cylinder(ctx, input, p),
        "cone" if face.cone.is_some() => analytic::cone(ctx, input, p),
        "sphere" if face.sphere.is_some() => analytic::sphere(ctx, input, p, preview),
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

fn incident(name: &str) -> impl Iterator<Item = &str> {
    name.rsplit_once('~')
        .filter(|(_, s)| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        .map_or(name, |(n, _)| n)
        .split('|')
}
fn edge_face_names(name: &str) -> Vec<&str> {
    incident(name).collect()
}
fn edge_sample_points(edges: &[ModelEdge]) -> Vec<Vec3> {
    edges.iter().flat_map(|e| [e.start, e.mid, e.end]).collect()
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
    let whole_seigaiha = spec.shape == CellShape::Seigaiha && spec.clip == CellClip::Whole;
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
        let n = checks.min(c.check_points.len());
        for k in 0..n {
            let mut v = c.check_points[k * c.check_points.len() / n];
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
