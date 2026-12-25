use crate::{
    host::*,
    math::round_num,
    params::Params,
    sketch,
    store::{self, PatternOp},
    surface::*,
};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
struct Feature {
    feature: Option<u64>,
    name: Option<String>,
    error: Option<String>,
}

#[derive(Deserialize)]
struct GroupMade {
    group: Option<u64>,
}

struct Generated {
    details: Vec<Value>,
    total_cells: usize,
    resolved_faces: Vec<SelectionFace>,
    group_ids: Vec<u64>,
    feature_ids: Vec<u64>,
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

fn generate_pattern(host: &mut Host, p: &Params) -> Result<Generated> {
    host.progress(0., "Analyzing selected faces...");
    let faces = prepare(host, p)?;
    let mut details = vec![];
    let mut total = 0;
    let mut sketches = vec![];
    let mut resolved_faces = vec![];
    let mut group_ids = vec![];
    let mut all_feature_ids = vec![];
    let mut stopped = false;
    if host.calls + 4 < CALL_CAP {
        host.progress(0.35, "Building pattern sketches...")
    }
    for mut data in faces {
        let face_ref = SelectionFace {
            body: data.body.clone(),
            index: None,
            point: Some(data.plan.face_pick_point),
            name: Some(data.face.clone()),
        };
        let multi = data.plan.ops.is_some();
        let ops = data.plan.ops.take().unwrap_or_else(|| {
            vec![RingOp {
                plane: data.plan.plane,
                cells: std::mem::take(&mut data.plan.cells),
                ..Default::default()
            }]
        });
        let mut ids = vec![];
        let mut count = 0;
        let mut done = 0;
        for mut op in ops {
            let chunks = sketch::plan(std::mem::take(&mut op.cells));
            if chunks.is_empty() {
                continue;
            }
            let job_fixed = 2 + usize::from(op.circular_pattern.is_some());
            if host.calls + chunks.len() + job_fixed > CALL_CAP {
                stopped = true;
                host.warn("Stopped drawing to stay within SolidCraft's host call limit.");
                break;
            }
            let (sketch, drawn) = sketch::emit(host, chunks, op.plane)?;
            host.send("sketch.finish", &json!({}))?;
            if drawn == 0 {
                return Err(invalid(
                    "faces",
                    format!("Could not draw any cells on face \"{}\".", data.face),
                ));
            }
            sketches.push(sketch);
            ids.push(sketch);
            count += drawn * apply_feature(host, p, &data, sketch, &mut ids, multi.then_some(&op))?;
            done += 1;
        }
        if p.group && ids.len() >= 2 && host.calls < 250 {
            let made: GroupMade =
                host.run("timeline.group", &json!({"name":"PG","features":ids}))?;
            if let Some(gid) = made.group {
                group_ids.push(gid);
            }
        }
        all_feature_ids.extend(ids);
        if done > 0 {
            resolved_faces.push(face_ref);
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
    if !sketches.is_empty() && host.calls < 251 {
        host.send(
            "browser.visibility",
            &json!({"items":sketches,"visible":false}),
        )?
    }
    host.progress(1., &format!("Done ({total} cells)"));
    Ok(Generated {
        details,
        total_cells: total,
        resolved_faces,
        group_ids,
        feature_ids: all_feature_ids,
    })
}

fn handle_apply(host: &mut Host, raw: &str) -> Result<String> {
    let p = Params::parse(raw)?;
    host.check()?;
    let preview = store::is_preview(host)?;
    let built = generate_pattern(host, &p)?;
    let mut op_id = None;
    if !preview && host.calls + 2 < 255 {
        let mut st = store::load_store(host)?;
        st.next_id += 1;
        let id = format!("pg-{}", st.next_id);
        let op = PatternOp {
            id: id.clone(),
            name: store::display_name(st.next_id, &p),
            params: p.to_form_map(),
            faces: built.resolved_faces,
            group_ids: built.group_ids,
            feature_ids: built.feature_ids,
            total_cells: built.total_cells,
        };
        st.ops.push(op);
        store::save_store(host, &st)?;
        let state = if st.ops.len() > 1 && host.calls + 1 < 255 {
            Some(store::inspect_timeline(host)?)
        } else {
            None
        };
        store::sync_panel(host, &st, state.as_ref(), true)?;
        op_id = Some(id);
    }
    let mut out = json!({
        "ok": true,
        "faces_processed": built.details.len(),
        "total_cells": built.total_cells,
        "host_calls": host.calls,
        "details": built.details
    });
    if let Some(id) = op_id {
        out["id"] = json!(id);
    }
    Ok(out.to_string())
}

fn handle_update(host: &mut Host, raw: &str) -> Result<String> {
    let mut v: Value = serde_json::from_str(if raw.is_empty() { "{}" } else { raw })
        .map_err(|_| invalid("params", "invalid JSON parameters"))?;
    let id = v
        .get("_op_id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            invalid(
                "_op_id",
                "Missing pattern id; open Edit from the Pattern Grid panel.",
            )
        })?
        .to_string();
    host.check()?;
    let preview = store::is_preview(host)?;
    let mut st = store::load_store(host)?;
    let pos = st
        .ops
        .iter()
        .position(|op| op.id == id)
        .ok_or_else(|| invalid("_op_id", format!("Pattern \"{id}\" was not found.")))?;
    v["faces"] = store::resolve_update_faces(&v, &st.ops[pos])?;
    let p = Params::parse_value(v)?;
    let restore = store::prepare_inplace_replace(host, &st.ops[pos])?;
    let built = generate_pattern(host, &p)?;
    store::restore_marker(host, restore, built.feature_ids.len())?;

    if !preview {
        let index = id
            .strip_prefix("pg-")
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or((pos + 1) as u64);
        let op = &mut st.ops[pos];
        op.name = store::display_name(index, &p);
        op.params = p.to_form_map();
        op.faces = built.resolved_faces;
        op.group_ids = built.group_ids;
        op.feature_ids = built.feature_ids;
        op.total_cells = built.total_cells;
        store::save_store(host, &st)?;
        let state = if st.ops.len() > 1 && host.calls + 1 < 255 {
            Some(store::inspect_timeline(host)?)
        } else {
            None
        };
        store::sync_panel(host, &st, state.as_ref(), true)?;
    }
    Ok(json!({
        "ok": true,
        "id": id,
        "faces_processed": built.details.len(),
        "total_cells": built.total_cells,
        "host_calls": host.calls,
        "details": built.details
    })
    .to_string())
}

fn handle_rebuild(host: &mut Host, raw: &str) -> Result<String> {
    let id = store::row_id_from_params(raw)?;
    host.check()?;
    let mut st = store::load_store(host)?;
    let pos = st
        .ops
        .iter()
        .position(|op| op.id == id)
        .ok_or_else(|| invalid("row", format!("Pattern \"{id}\" was not found.")))?;
    let mut v = Value::Object(st.ops[pos].params.clone());
    v["faces"] =
        serde_json::to_value(&st.ops[pos].faces).map_err(|e| failure("rebuild", e.to_string()))?;
    let p = Params::parse_value(v)?;
    let restore = store::prepare_inplace_replace(host, &st.ops[pos])?;
    let built = generate_pattern(host, &p)?;
    store::restore_marker(host, restore, built.feature_ids.len())?;

    let op = &mut st.ops[pos];
    op.faces = built.resolved_faces;
    op.group_ids = built.group_ids;
    op.feature_ids = built.feature_ids;
    op.total_cells = built.total_cells;
    store::save_store(host, &st)?;
    let state = store::inspect_timeline(host)?;
    store::sync_panel(host, &st, Some(&state), true)?;
    Ok(json!({
        "ok": true,
        "id": id,
        "faces_processed": built.details.len(),
        "total_cells": built.total_cells,
        "host_calls": host.calls,
        "details": built.details
    })
    .to_string())
}

// Both live preview and Run emit identical inline DXF sketches (WYSIWYG), streaming
// one sketch at a time to minimize peak guest memory and host call count.
pub fn execute(runtime: &mut dyn Runtime, entry: &str, raw: &str) -> Result<String> {
    let mut host = Host::new(runtime);
    match entry {
        "apply" => handle_apply(&mut host, raw),
        "manage" => store::handle_manage(&mut host),
        "close" => store::handle_close(&mut host),
        "select" => store::handle_select(&mut host, raw),
        "edit" => store::handle_edit(&mut host, raw),
        "update" => handle_update(&mut host, raw),
        "rebuild" => handle_rebuild(&mut host, raw),
        "remove" => store::handle_remove(&mut host, raw),
        "refresh" => store::handle_refresh(&mut host, raw),
        _ => Err(invalid("entry", format!("unknown entry \"{entry}\""))),
    }
}

#[cfg(test)]
#[path = "apply_tests.rs"]
mod tests;
