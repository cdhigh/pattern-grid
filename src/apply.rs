use crate::{
    cells::{CellShape, GridSpec},
    host::*,
    math::{dot3, norm3, round_num, sub3},
    params::Params,
    sketch::{self, Drawing},
    surface::*,
};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
struct Sketch {
    sketch: u64,
}
#[derive(Deserialize)]
struct Feature {
    feature: Option<u64>,
    name: Option<String>,
    error: Option<String>,
}

struct Job {
    op: RingOp,
    drawing: Drawing,
}
impl Job {
    fn fixed(&self) -> usize {
        3 + usize::from(self.op.circular_pattern.is_some())
    }
}

struct FaceJobs {
    data: Prepared,
    jobs: Vec<Job>,
    multi: bool,
}
impl FaceJobs {
    fn new(mut data: Prepared, preview: bool, grid: &GridSpec) -> Self {
        let plan = &mut data.plan;
        let multi = plan.ops.is_some();
        let mut ops = plan.ops.take().unwrap_or_else(|| {
            vec![RingOp {
                plane: plan.plane,
                cells: std::mem::take(&mut plan.cells),
                ..Default::default()
            }]
        });
        if let (true, Some(sphere)) = (preview, plan.sphere_preview)
            && ops.len() > 1
        {
            // Show a representative patch near the pick instead of recalculating the sphere.
            let pick = sub3(plan.face_pick_point, sphere.center);
            let score = |op: &RingOp| {
                dot3(
                    pick,
                    norm3(sub3(op.plane.origin, sphere.center)).unwrap_or([0.; 3]),
                )
            };
            let closest = ops
                .iter()
                .enumerate()
                .max_by(|(_, a), (_, b)| score(a).total_cmp(&score(b)))
                .unwrap()
                .0;
            let sample = ops.swap_remove(closest);
            ops.clear();
            ops.push(sample);
        }
        let jobs = ops
            .into_iter()
            .map(|mut op| {
                let mut cells = std::mem::take(&mut op.cells);
                let sphere_preview = preview && plan.sphere_preview.is_some();
                if sphere_preview && grid.shape == CellShape::Concentric {
                    let drawing = sketch::plan_concentric_preview(&cells, grid.spokes);
                    return Job { op, drawing };
                }
                const SPHERE_PREVIEW_CELLS: usize = 4;
                if sphere_preview && cells.len() > SPHERE_PREVIEW_CELLS {
                    // The plugin viewport shows solid changes, so cut a few cells from this patch.
                    let count = cells.len();
                    let mut sample: Vec<_> = (0..SPHERE_PREVIEW_CELLS)
                        .rev()
                        .map(|i| cells.swap_remove(i * count / SPHERE_PREVIEW_CELLS))
                        .collect();
                    sample.reverse();
                    cells = sample;
                }
                let drawing = sketch::plan(cells, op.uniform_tol, preview);
                Job { op, drawing }
            })
            .filter(|job| job.drawing.calls() > 0)
            .collect();
        Self { data, jobs, multi }
    }
}

fn feature(host: &mut Host, ids: &mut Vec<u64>, cmd: &str, args: Value) -> Result<Option<String>> {
    let f: Feature = host.run(cmd, &args)?;
    if let Some(reason) = f.error.filter(|s| !s.is_empty()) {
        return Err(failure(cmd, reason));
    }
    if let Some(id) = f.feature {
        ids.push(id)
    }
    Ok(f.name)
}
fn apply_feature(
    host: &mut Host,
    p: &Params,
    face: &Prepared,
    sketch: u64,
    ids: &mut Vec<u64>,
    op: Option<&RingOp>,
) -> Result<usize> {
    let plan = &face.plan;
    let (distance, offset) = if let Some(op) = op {
        if p.raised {
            (
                op.raised_distance,
                (op.raised_start_offset > 0.).then_some(-op.raised_start_offset),
            )
        } else {
            (op.cut_distance, None)
        }
    } else if p.straight || plan.kind == Kind::Plane {
        let flat = matches!(plan.kind, Kind::Plane | Kind::Freeform);
        let c = plan.plane_clearance;
        let relief = plan.surface_relief;
        let sweep = plan.extrude_sweep_distance;
        if p.raised {
            let embed = if p.straight {
                1.
            } else {
                (p.depth * 0.2).clamp(0.1, 0.5)
            };
            (
                if flat {
                    p.depth + relief + embed
                } else {
                    p.depth + (sweep * 0.4).max(3.)
                },
                Some(p.depth - c),
            )
        } else {
            (
                if flat {
                    c + relief + p.depth
                } else {
                    (p.depth + c).max(sweep)
                },
                None,
            )
        }
    } else {
        let depth = p.depth.min(plan.max_emboss_depth.unwrap_or(f64::INFINITY));
        if depth < p.depth {
            host.warn(&format!(
                "Clamping emboss depth to {depth:.2}mm to stay below cylinder radius."
            ))
        }
        feature(
            host,
            ids,
            "solid.emboss",
            json!({"sketch":sketch,"depth":round_num(depth),
            "mode":if p.raised{"emboss"}else{"deboss"},"face":plan.face_pick_point,"targets":[face.body]}),
        )?;
        return Ok(1);
    };
    let direction = if op.is_some_and(|op| op.toward_face_outward) {
        "positive"
    } else {
        "negative"
    };
    let mut args = json!({"sketch":sketch,"direction":direction,
        "operation":if p.raised{"join"}else{"cut"},"targets":[face.body]});
    if let Some(to) = op.and_then(|op| op.cut_to).or(plan.cut_to) {
        args["to"] = json!(to);
        args["to_offset"] = json!(round_num(p.depth));
        args["extend_to_face"] = json!(true);
    } else {
        args["distance"] = json!(round_num(distance));
    }
    if let Some(off) = offset {
        args["start_offset"] = json!(round_num(off))
    }
    let name = feature(host, ids, "solid.extrude", args)?;
    if let Some(pat) = op
        .and_then(|op| op.circular_pattern)
        .filter(|c| c.count > 1)
    {
        let name = name
            .ok_or_else(|| failure("solid.extrude", "Missing feature name for circular pattern"))?;
        feature(
            host,
            ids,
            "solid.pattern.circular",
            json!({
                "features":[name],"axis":{"origin":pat.origin,"dir":pat.dir},"count":pat.count,
                "angle":round_num(pat.angle_deg),"alignment":"right"
            }),
        )?;
        return Ok(pat.count);
    }
    Ok(1)
}

// A single linear pass apportions preview calls while reserving all later features.
// Each DXF chunk and preview rectangle is prepared exactly once.
pub fn execute(runtime: &mut dyn Runtime, entry: &str, raw: &str) -> Result<String> {
    if entry != "apply" {
        return Err(invalid("entry", format!("unknown entry \"{entry}\"")));
    }
    let p = Params::parse(raw)?;
    let mut host = Host::new(runtime);
    host.check()?;
    let preview = host.run::<Value>("plugin.preview", &json!({}))?["preview"] == true;
    host.progress(0., "Analyzing selected faces...");
    let faces = prepare(&mut host, &p, preview)?;
    let faces: Vec<_> = faces
        .into_iter()
        .map(|data| FaceJobs::new(data, preview, &p.grid))
        .collect();
    let mut fixed = faces.len() * usize::from(p.group) + 1; // One visibility update for all sketches.
    let mut need = 0;
    for f in &faces {
        for job in &f.jobs {
            fixed += job.fixed();
            need += job.drawing.calls()
        }
    }
    let mut details = vec![];
    let mut total = 0;
    let mut sketches = vec![];
    let mut stopped = false;
    if host.calls + fixed + need < CALL_CAP {
        host.progress(0.35, "Building pattern sketches...")
    }
    for FaceJobs { data, jobs, multi } in faces {
        let mut ids = vec![];
        let mut count = 0;
        let mut done = 0;
        for job in jobs {
            let this_fixed = job.fixed();
            let Job { op, drawing } = job;
            let this_need = drawing.calls();
            let left = CALL_CAP.saturating_sub(host.calls);
            let available = left.saturating_sub(fixed);
            let budget = if preview && available < need {
                (available * this_need / need).max(1)
            } else {
                this_need
            };
            if left < this_fixed + budget {
                stopped = true;
                host.warn("Stopped drawing to stay within SolidCraft's host call limit.");
                break;
            }
            let Sketch { sketch } = host.run("sketch.create", &json!({"plane":op.plane}))?;
            let drawn = drawing.emit(&mut host, budget)?;
            host.send("sketch.finish", &json!({}))?;
            if drawn == 0 {
                return Err(invalid(
                    "faces",
                    format!("Could not draw any cells on face \"{}\".", data.face),
                ));
            }
            sketches.push(sketch);
            ids.push(sketch);
            count += drawn
                * apply_feature(&mut host, &p, &data, sketch, &mut ids, multi.then_some(&op))?;
            done += 1;
            fixed -= this_fixed;
            need -= this_need;
        }
        if p.group {
            if ids.len() >= 2 && host.calls < 253 {
                host.send("timeline.group", &json!({"name":"P","features":ids}))?
            }
            fixed -= 1;
        }
        if done > 0 {
            let free = data.plan.kind == Kind::Freeform;
            let extrude = p.straight || data.plan.kind == Kind::Plane;
            let method = match (multi, free, extrude) {
                (true, true, _) => "banded_extrude",
                (true, false, _) => "multi_ring_extrude",
                (false, _, true) => "extrude",
                _ => "emboss",
            };
            let mut detail = json!({"body":data.body,"face":data.face,"surface_type":data.surface_type,
                "method":method,"cells":count,"wrapped_360":if multi{!free}else{data.plan.wrap_width.is_some()}});
            if multi {
                detail["rings"] = json!(done)
            }
            details.push(detail);
            total += count;
        } else if !stopped {
            return Err(invalid(
                "faces",
                format!("No drawable cells on {}.", data.face),
            ));
        }
        if stopped {
            break;
        }
    }
    if total == 0 {
        return Err(Error::LimitExceeded(
            "Insufficient host calls for the selected faces".into(),
        ));
    }
    if !sketches.is_empty() && host.calls < 254 {
        host.send(
            "browser.visibility",
            &json!({"items":sketches,"visible":false}),
        )?
    }
    host.progress(1., &format!("Done ({total} cells)"));
    Ok(json!({"ok":true,"faces_processed":details.len(),"total_cells":total,"host_calls":host.calls,"details":details}).to_string())
}

#[cfg(test)]
#[path = "apply_tests.rs"]
mod tests;
