//! Resolve optional sketch profiles (region masks & keep-out zones), origin anchor points,
//! and reference alignment edges into 3D geometry usable by all surface planners.
use crate::{
    host::{Host, ModelEdge, Result, invalid},
    math::*,
    params::Params,
    surface::Plane,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::BTreeMap, f64::consts::TAU};

#[derive(Clone, Debug)]
pub struct ResolvedProfile {
    pub plane: Plane,
    pub outer_2d: Vec<Vec2>,
    pub holes_2d: Vec<Vec<Vec2>>,
    pub outer_3d: Vec<Vec3>,
    pub holes_3d: Vec<Vec<Vec3>>,
    pub area_mm2: f64,
}

impl ResolvedProfile {
    /// Test whether a 3D point projects inside this profile's outer loop and outside its holes.
    pub fn contains_3d(&self, p: Vec3) -> bool {
        let rel = sub3(p, self.plane.origin);
        let uv = [dot3(rel, self.plane.x_dir), dot3(rel, self.plane.y_dir)];
        point_in_poly2(&self.outer_2d, uv) && self.holes_2d.iter().all(|h| !point_in_poly2(h, uv))
    }
}

#[derive(Clone, Debug, Default)]
pub struct ResolvedRefs {
    pub regions: Vec<ResolvedProfile>,
    pub keepouts: Vec<ResolvedProfile>,
    pub anchor_3d: Option<Vec3>,
    pub align_dir_3d: Option<Vec3>,
}

#[derive(Deserialize)]
struct SketchPlane {
    origin: Vec3,
    x_dir: Vec3,
    y_dir: Vec3,
}

#[derive(Deserialize)]
struct SketchPoint {
    id: String,
    world: Vec3,
}

#[derive(Deserialize)]
struct SketchProfile {
    index: usize,
    #[serde(default)]
    area_mm2: f64,
    #[serde(default)]
    curves: Vec<String>,
    #[serde(default)]
    holes: Vec<Vec<String>>,
}

#[derive(Deserialize)]
struct SketchCurve {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    start_at: Option<Vec2>,
    end_at: Option<Vec2>,
    center_at: Option<Vec2>,
    radius: Option<f64>,
    major_at: Option<Vec2>,
    minor_radius: Option<f64>,
    #[serde(default)]
    points_at: Vec<Option<Vec2>>,
    apex_at: Option<Vec2>,
    rho: Option<f64>,
}

#[derive(Deserialize)]
struct SketchInspected {
    world_plane: SketchPlane,
    #[serde(default)]
    points: Vec<SketchPoint>,
    #[serde(default)]
    curves: Vec<SketchCurve>,
    #[serde(default)]
    profiles: Vec<SketchProfile>,
}

fn sample_curve(curve: &SketchCurve) -> Vec<Vec2> {
    match curve.kind.as_str() {
        "line" => match (curve.start_at, curve.end_at) {
            (Some(a), Some(b)) => vec![a, b],
            _ => vec![],
        },
        "circle" => match (curve.center_at, curve.radius) {
            (Some(c), Some(r)) if r > 1e-6 => {
                const N: usize = 32;
                (0..N)
                    .map(|i| {
                        let (s, co) = (i as f64 * TAU / N as f64).sin_cos();
                        [c[0] + r * co, c[1] + r * s]
                    })
                    .collect()
            }
            _ => vec![],
        },
        "arc" => match (curve.center_at, curve.start_at, curve.end_at) {
            (Some(c), Some(a), Some(b)) => {
                let r = curve
                    .radius
                    .filter(|&r| r > 1e-6)
                    .unwrap_or_else(|| len2(sub2(a, c)));
                if r <= 1e-6 {
                    return vec![a, b];
                }
                let a0 = (a[1] - c[1]).atan2(a[0] - c[0]);
                let a1 = (b[1] - c[1]).atan2(b[0] - c[0]);
                let mut sweep = (a1 - a0).rem_euclid(TAU);
                if sweep < 1e-6 {
                    sweep = TAU;
                }
                let steps = ((sweep / (TAU / 32.0)).ceil() as usize).clamp(4, 32);
                let mut pts = Vec::with_capacity(steps + 1);
                pts.push(a);
                for k in 1..steps {
                    let ang = a0 + sweep * (k as f64 / steps as f64);
                    let (s, co) = ang.sin_cos();
                    pts.push([c[0] + r * co, c[1] + r * s]);
                }
                pts.push(b);
                pts
            }
            _ => vec![],
        },
        "ellipse" => match (curve.center_at, curve.major_at, curve.minor_radius) {
            (Some(c), Some(m), Some(b)) if b > 1e-6 => {
                let major = sub2(m, c);
                let a = len2(major);
                if a <= 1e-6 {
                    return vec![];
                }
                let ux = [major[0] / a, major[1] / a];
                let uy = [-ux[1], ux[0]];
                const N: usize = 32;
                (0..N)
                    .map(|i| {
                        let (s, co) = (i as f64 * TAU / N as f64).sin_cos();
                        [
                            c[0] + a * co * ux[0] + b * s * uy[0],
                            c[1] + a * co * ux[1] + b * s * uy[1],
                        ]
                    })
                    .collect()
            }
            _ => vec![],
        },
        "conic" => match (curve.start_at, curve.end_at, curve.apex_at) {
            (Some(a), Some(b), Some(apex)) => {
                let rho = curve.rho.unwrap_or(0.5).clamp(0.05, 0.95);
                let w = rho / (1.0 - rho);
                const STEPS: usize = 8;
                (0..=STEPS)
                    .map(|i| {
                        let t = i as f64 / STEPS as f64;
                        let u = 1.0 - t;
                        let wa = u * u;
                        let wm = 2.0 * u * t * w;
                        let wb = t * t;
                        let denom = wa + wm + wb;
                        [
                            (wa * a[0] + wm * apex[0] + wb * b[0]) / denom,
                            (wa * a[1] + wm * apex[1] + wb * b[1]) / denom,
                        ]
                    })
                    .collect()
            }
            _ => vec![],
        },
        "spline" => curve.points_at.iter().filter_map(|p| *p).collect(),
        _ => vec![],
    }
}

fn chain_loop(curve_ids: &[String], by_id: &BTreeMap<&str, &SketchCurve>) -> Vec<Vec2> {
    if curve_ids.is_empty() {
        return vec![];
    }
    let pieces: Vec<Vec<Vec2>> = curve_ids
        .iter()
        .filter_map(|id| by_id.get(id.as_str()).map(|c| sample_curve(c)))
        .filter(|pts| !pts.is_empty())
        .collect();
    if pieces.is_empty() {
        return vec![];
    }
    if pieces.len() == 1 {
        return pieces.into_iter().next().unwrap();
    }
    // Orient the first curve so its end meets the second curve cleanly.
    let mut out = pieces[0].clone();
    if let (Some(&first_start), Some(&first_end), Some(second)) =
        (out.first(), out.last(), pieces.get(1))
        && let (Some(&s0), Some(&s1)) = (second.first(), second.last())
    {
        let end_dist = dist_sq2(first_end, s0).min(dist_sq2(first_end, s1));
        let start_dist = dist_sq2(first_start, s0).min(dist_sq2(first_start, s1));
        if start_dist < end_dist {
            out.reverse();
        }
    }
    for piece in &pieces[1..] {
        let Some(&tail) = out.last() else {
            out.extend_from_slice(piece);
            continue;
        };
        let d_start = dist_sq2(tail, piece[0]);
        let d_end = dist_sq2(tail, *piece.last().unwrap());
        let iter: Box<dyn Iterator<Item = Vec2>> = if d_end < d_start {
            Box::new(piece.iter().rev().copied())
        } else {
            Box::new(piece.iter().copied())
        };
        for p in iter {
            if out.last().is_none_or(|&q| dist_sq2(p, q) > 1e-8) {
                out.push(p);
            }
        }
    }
    if out.len() > 2 && dist_sq2(out[0], *out.last().unwrap()) <= 1e-8 {
        out.pop();
    }
    out
}

fn to_world(plane: &Plane, uv: Vec2) -> Vec3 {
    add3(
        plane.origin,
        add3(scale3(plane.x_dir, uv[0]), scale3(plane.y_dir, uv[1])),
    )
}

fn inspect_sketch<'a>(
    host: &mut Host,
    cache: &'a mut BTreeMap<u64, SketchInspected>,
    sketch_id: u64,
    field: &str,
) -> Result<&'a SketchInspected> {
    match cache.entry(sketch_id) {
        std::collections::btree_map::Entry::Occupied(o) => Ok(o.into_mut()),
        std::collections::btree_map::Entry::Vacant(v) => {
            let inspected: SketchInspected = host
                .run("sketch.inspect", &json!({ "sketch": sketch_id }))
                .map_err(|_| {
                    invalid(
                        field,
                        format!("Could not inspect sketch {sketch_id}; ensure it is evaluated before this pattern."),
                    )
                })?;
            Ok(v.insert(inspected))
        }
    }
}

fn resolve_profile_list(
    host: &mut Host,
    cache: &mut BTreeMap<u64, SketchInspected>,
    picks: &[Value],
    field: &str,
) -> Result<Vec<ResolvedProfile>> {
    let mut out = Vec::with_capacity(picks.len());
    for pick in picks {
        let sketch_id = pick
            .get("sketch")
            .and_then(Value::as_u64)
            .ok_or_else(|| invalid(field, "Each profile selection must reference a sketch id."))?;
        let index = pick.get("index").and_then(Value::as_u64).ok_or_else(|| {
            invalid(
                field,
                "Each profile selection must reference a profile index.",
            )
        })? as usize;
        let sk = inspect_sketch(host, cache, sketch_id, field)?;
        let prof = sk
            .profiles
            .iter()
            .find(|p| p.index == index)
            .ok_or_else(|| {
                invalid(
                    field,
                    format!("Profile {index} was not found in sketch {sketch_id}."),
                )
            })?;
        let plane = Plane {
            origin: sk.world_plane.origin,
            x_dir: norm3(sk.world_plane.x_dir).unwrap_or([1., 0., 0.]),
            y_dir: norm3(sk.world_plane.y_dir).unwrap_or([0., 1., 0.]),
        };
        let by_id: BTreeMap<&str, &SketchCurve> =
            sk.curves.iter().map(|c| (c.id.as_str(), c)).collect();
        let outer_2d = chain_loop(&prof.curves, &by_id);
        if outer_2d.len() < 3 {
            return Err(invalid(
                field,
                format!("Profile {index} in sketch {sketch_id} has no usable closed loop."),
            ));
        }
        let holes_2d: Vec<Vec<Vec2>> = prof
            .holes
            .iter()
            .map(|h| chain_loop(h, &by_id))
            .filter(|h| h.len() >= 3)
            .collect();
        let outer_3d = outer_2d.iter().map(|&p| to_world(&plane, p)).collect();
        let holes_3d = holes_2d
            .iter()
            .map(|h| h.iter().map(|&p| to_world(&plane, p)).collect())
            .collect();
        let area_mm2 = if prof.area_mm2 > 0. {
            prof.area_mm2
        } else {
            let outer_a = poly_area2(&outer_2d).abs();
            let holes_a: f64 = holes_2d.iter().map(|h| poly_area2(h).abs()).sum();
            (outer_a - holes_a).max(0.)
        };
        out.push(ResolvedProfile {
            plane,
            outer_2d,
            holes_2d,
            outer_3d,
            holes_3d,
            area_mm2,
        });
    }
    Ok(out)
}

fn parse_vec3(v: Option<&Value>) -> Option<Vec3> {
    let a = v?.as_array()?;
    if a.len() < 3 {
        return None;
    }
    let pt = [a[0].as_f64()?, a[1].as_f64()?, a[2].as_f64()?];
    pt.iter().all(|x| x.is_finite()).then_some(pt)
}

pub fn resolve(
    host: &mut Host,
    p: &Params,
    body_edges: &mut BTreeMap<String, Vec<ModelEdge>>,
) -> Result<ResolvedRefs> {
    if p.region_profiles.is_empty()
        && p.keepout_profiles.is_empty()
        && p.anchor.is_none()
        && p.align_edge.is_none()
    {
        return Ok(ResolvedRefs::default());
    }
    let mut sketch_cache: BTreeMap<u64, SketchInspected> = BTreeMap::new();
    let regions = resolve_profile_list(
        host,
        &mut sketch_cache,
        &p.region_profiles,
        "region_profiles",
    )?;
    let keepouts = resolve_profile_list(
        host,
        &mut sketch_cache,
        &p.keepout_profiles,
        "keepout_profiles",
    )?;

    let anchor_3d = if let Some(pick) = &p.anchor {
        if let Some(pt) = parse_vec3(pick.get("point")) {
            Some(pt)
        } else if let (Some(sk_id), Some(pt_id)) = (
            pick.get("sketch").and_then(Value::as_u64),
            pick.get("id").and_then(Value::as_str),
        ) {
            let sk = inspect_sketch(host, &mut sketch_cache, sk_id, "anchor")?;
            let pt = sk.points.iter().find(|pt| pt.id == pt_id).ok_or_else(|| {
                invalid(
                    "anchor",
                    format!("Sketch point \"{pt_id}\" was not found in sketch {sk_id}."),
                )
            })?;
            Some(pt.world)
        } else {
            return Err(invalid(
                "anchor",
                "Origin anchor must be a vertex or sketch point.",
            ));
        }
    } else {
        None
    };

    let align_dir_3d = if let Some(pick) = &p.align_edge {
        let body = pick
            .get("body")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| invalid("align_edge", "Align edge must belong to a valid body."))?;
        let edges = match body_edges.entry(body.to_string()) {
            std::collections::btree_map::Entry::Occupied(o) => o.into_mut(),
            std::collections::btree_map::Entry::Vacant(v) => {
                #[derive(Deserialize)]
                struct Edges {
                    #[serde(default)]
                    edges: Vec<ModelEdge>,
                }
                let reply: Edges = host.run("model.edges", &json!({ "body": body }))?;
                v.insert(reply.edges)
            }
        };
        let pick_pt = parse_vec3(pick.get("point"));
        let edge = pick
            .get("index")
            .and_then(Value::as_u64)
            .and_then(|idx| edges.iter().find(|e| e.index == idx as usize))
            .or_else(|| {
                let target = pick_pt?;
                edges
                    .iter()
                    .min_by(|a, b| dist3(a.mid, target).total_cmp(&dist3(b.mid, target)))
            })
            .ok_or_else(|| {
                invalid(
                    "align_edge",
                    format!("Could not resolve selected align edge on body \"{body}\"."),
                )
            })?;
        let dir = norm3(sub3(edge.end, edge.start))
            .or_else(|| norm3(sub3(edge.mid, edge.start)))
            .ok_or_else(|| invalid("align_edge", "Selected edge has zero length."))?;
        Some(dir)
    } else {
        None
    };

    Ok(ResolvedRefs {
        regions,
        keepouts,
        anchor_3d,
        align_dir_3d,
    })
}
