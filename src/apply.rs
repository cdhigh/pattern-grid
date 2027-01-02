use crate::{
    cells::{CellCandidate, CellKind, cell_area},
    host::*,
    math::{add3, round_num, scale3},
    params::{DepthExtent, Params, PatternMode},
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
    #[serde(default)]
    created_bodies: Vec<String>,
}

#[derive(Deserialize)]
struct GroupMade {
    group: Option<u64>,
}

struct Generated {
    details: Vec<Value>,
    total_cells: usize,
    cell_area_mm2: f64,
    open_area_pct: f64,
    resolved_faces: Vec<SelectionFace>,
    group_ids: Vec<u64>,
    feature_ids: Vec<u64>,
}

fn feature(
    host: &mut Host,
    ids: &mut Vec<u64>,
    created_bodies: &mut Vec<String>,
    cmd: &str,
    args: Value,
) -> Result<Option<String>> {
    let f: Feature = host.run(cmd, &args)?;
    if let Some(id) = f.feature {
        ids.push(id)
    }
    if let Some(reason) = f.error.filter(|s| !s.is_empty()) {
        return Err(failure(cmd, reason));
    }
    created_bodies.extend(f.created_bodies);
    Ok(f.name)
}

fn is_boolean_failure(err: &Error) -> bool {
    matches!(
        err,
        Error::CommandFailed(f)
            if matches!(f.command.as_str(), "solid.extrude" | "solid.emboss")
                && (f.reason.contains("SMLib boolean")
                    || f.reason.contains("SmApiBoolean")
                    || f.reason.contains("manifold_boolean")
                    || f.reason.contains("certified_vertex_gaps")
                    || f.reason.contains("stage_failed")
                    || f.reason.contains("a profile could not be applied to the face"))
    )
}

fn cleanup_failed_features(host: &mut Host, failed: &[u64]) {
    if failed.is_empty() || host.calls + 1 >= CALL_CAP {
        return;
    }
    let _ = host.send("timeline.delete", &json!({ "features": failed }));
}

fn nudge_plane(plane: Plane, du: f64, dv: f64) -> Plane {
    Plane {
        origin: add3(
            add3(plane.origin, scale3(plane.x_dir, du)),
            scale3(plane.y_dir, dv),
        ),
        ..plane
    }
}

fn validate_surface_options(p: &Params, faces: &[Prepared]) -> Result<()> {
    let has_taper = p.taper_deg.abs() > 1e-9;
    for data in faces {
        let plan = &data.plan;
        let multi = plan.is_multi_extrude();
        if p.invert && (multi || plan.kind != Kind::Plane) {
            return Err(invalid(
                "invert",
                "Invert (keep frame) is only supported on flat faces.",
            ));
        }
        if p.mode == PatternMode::NewBody {
            if !multi && !p.straight && plan.kind != Kind::Plane {
                return Err(invalid(
                    "mode",
                    "New body mode is not supported with Conformal wrap on cylinders; switch Projection to Straight cut.",
                ));
            }
            let has_cut_to = plan.cut_to.is_some()
                || plan
                    .ops
                    .as_ref()
                    .is_some_and(|ops| ops.iter().any(|op| op.cut_to.is_some()));
            if has_cut_to {
                return Err(invalid(
                    "mode",
                    "New body mode is not supported with Conformal wrap on spheres; switch Projection to Straight cut.",
                ));
            }
        }
        if !p.raised {
            match p.extent {
                DepthExtent::Distance => {}
                DepthExtent::ToNext => {
                    if multi || plan.kind != Kind::Plane {
                        return Err(invalid(
                            "extent",
                            "To Next is only supported on flat faces; use Distance or Through All on curved faces.",
                        ));
                    }
                }
                DepthExtent::ThroughAll => {
                    if multi || (!p.straight && plan.kind != Kind::Plane) {
                        return Err(invalid(
                            "extent",
                            "Through All is only supported on flat faces or with Straight cut projection.",
                        ));
                    }
                }
            }
        }
        if has_taper {
            if !multi && !p.straight && plan.kind != Kind::Plane {
                return Err(invalid(
                    "taper",
                    "Taper angle is not supported with Conformal wrap on cylinders; switch Projection to Straight cut or set Taper angle to 0°.",
                ));
            }
            let has_cut_to = plan.cut_to.is_some()
                || plan
                    .ops
                    .as_ref()
                    .is_some_and(|ops| ops.iter().any(|op| op.cut_to.is_some()));
            if has_cut_to {
                return Err(invalid(
                    "taper",
                    "Taper angle is not supported with Conformal wrap on spheres; switch Projection to Straight cut or set Taper angle to 0°.",
                ));
            }
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn apply_feature(
    host: &mut Host,
    p: &Params,
    face: &Prepared,
    sketch: u64,
    ids: &mut Vec<u64>,
    created_bodies: &mut Vec<String>,
    op: Option<&RingOp>,
    depth_nudge: f64,
) -> Result<usize> {
    let plan = &face.plan;
    let has_taper = p.taper_deg.abs() > 1e-9;
    let mut direction = if op.is_some_and(|op| op.toward_face_outward) {
        "positive"
    } else {
        "negative"
    };
    let mut distance: Option<f64> = None;
    let mut offset: Option<f64> = None;
    let mut taper: Option<f64> = None;
    let mut through_all = false;
    let mut to_next = false;

    if let Some(op) = op.filter(|op| !op.emboss) {
        if let Some(rev) = op.revolve {
            let operation = match p.mode {
                PatternMode::Cut => "cut",
                PatternMode::Raised => "join",
                PatternMode::NewBody => "new_body",
            };
            let mut args = json!({
                "sketch": sketch,
                "axis": { "origin": rev.origin, "dir": rev.dir },
                "angle": round_num(rev.angle_deg),
                "operation": operation,
            });
            if p.mode != PatternMode::NewBody {
                args["targets"] = json!([face.body]);
            }
            feature(host, ids, created_bodies, "solid.revolve", args)?;
            return Ok(1);
        }
        if p.raised {
            distance = Some(op.raised_distance);
            offset = (op.raised_start_offset > 0.).then_some(-op.raised_start_offset);
            if has_taper {
                taper = Some(-p.taper_deg);
            }
        } else {
            distance = Some(op.cut_distance);
            if has_taper {
                taper = Some(p.taper_deg);
            }
        }
    } else if p.straight || plan.kind == Kind::Plane {
        let flat = matches!(plan.kind, Kind::Plane | Kind::Freeform);
        let c = plan.plane_clearance;
        let relief = plan.surface_relief;
        let sweep = plan.extrude_sweep_distance;
        if p.raised {
            if (p.mode == PatternMode::NewBody || has_taper) && plan.kind == Kind::Plane {
                direction = "positive";
                offset = Some(-c);
                distance = Some(p.depth);
                if has_taper {
                    taper = Some(p.taper_deg);
                }
            } else {
                let embed = if p.straight {
                    1.
                } else {
                    (p.depth * 0.2).clamp(0.1, 0.5)
                };
                distance = Some(if flat {
                    p.depth + relief + embed
                } else {
                    p.depth + (sweep * 0.4).max(3.)
                });
                offset = Some(p.depth - c);
                if has_taper {
                    taper = Some(-p.taper_deg);
                }
            }
        } else {
            match p.extent {
                DepthExtent::ToNext => {
                    to_next = true;
                    offset = Some(-c);
                }
                DepthExtent::ThroughAll => {
                    through_all = true;
                    if has_taper {
                        if plan.kind == Kind::Plane {
                            offset = Some(-c);
                        }
                        taper = Some(p.taper_deg);
                    }
                }
                DepthExtent::Distance => {
                    if has_taper && plan.kind == Kind::Plane {
                        distance = Some(p.depth);
                        offset = Some(-c);
                        taper = Some(p.taper_deg);
                    } else {
                        distance = Some(if flat {
                            c + relief + p.depth
                        } else {
                            (p.depth + c).max(sweep)
                        });
                        if has_taper {
                            taper = Some(p.taper_deg);
                        }
                    }
                }
            }
        }
    } else {
        let max_d = plan.max_emboss_depth.unwrap_or(f64::INFINITY);
        let base_depth = p.depth.min(max_d);
        if base_depth < p.depth {
            host.warn(&format!(
                "Clamping emboss depth to {base_depth:.2}mm to stay below cylinder radius."
            ))
        }
        let depth = (base_depth + depth_nudge).min(max_d);
        feature(
            host,
            ids,
            created_bodies,
            "solid.emboss",
            json!({"sketch":sketch,"depth":round_num(depth),
            "mode":if p.raised{"emboss"}else{"deboss"},"face":plan.face_pick_point,"targets":[face.body]}),
        )?;
        return Ok(1);
    }

    let operation = match p.mode {
        PatternMode::Cut => "cut",
        PatternMode::Raised => "join",
        PatternMode::NewBody => "new_body",
    };
    let mut args = json!({"sketch":sketch,"direction":direction,"operation":operation});
    if p.mode != PatternMode::NewBody {
        args["targets"] = json!([face.body]);
    }
    if to_next {
        args["to_next"] = json!(true);
    } else if through_all {
        args["through_all"] = json!(true);
    } else if let Some(to) = op.and_then(|op| op.cut_to).or(plan.cut_to) {
        args["to"] = json!(to);
        args["to_offset"] = json!(round_num(p.depth));
        args["extend_to_face"] = json!(true);
    } else if let Some(dist) = distance {
        args["distance"] = json!(round_num(dist + depth_nudge));
    }
    if let Some(off) = offset {
        args["start_offset"] = json!(round_num(off));
    }
    if let Some(tp) = taper {
        args["taper"] = json!(round_num(tp));
    }
    let name = feature(host, ids, created_bodies, "solid.extrude", args)?;
    if let Some(pat) = op
        .and_then(|op| op.circular_pattern)
        .filter(|c| c.count > 1)
    {
        let name = name
            .ok_or_else(|| failure("solid.extrude", "Missing feature name for circular pattern"))?;
        feature(
            host,
            ids,
            created_bodies,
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

struct BatchResult {
    drawn: usize,
    area: f64,
    skipped: usize,
    stopped: bool,
}

#[allow(clippy::too_many_arguments)]
fn try_emit_batch(
    host: &mut Host,
    p: &Params,
    data: &Prepared,
    op_ref: Option<&RingOp>,
    plane: Plane,
    cells: &[CellCandidate],
    prefix: &[CellCandidate],
    depth_nudge: f64,
    sketches: &mut Vec<u64>,
    ids: &mut Vec<u64>,
    created_bodies: &mut Vec<String>,
) -> Result<Option<(usize, f64)>> {
    let mut draw_items = Vec::with_capacity(prefix.len() + cells.len());
    draw_items.extend_from_slice(prefix);
    draw_items.extend_from_slice(cells);
    let chunks = sketch::plan(draw_items);
    if chunks.is_empty() {
        return Ok(Some((0, 0.0)));
    }
    let job_fixed = 2 + usize::from(op_ref.is_some_and(|o| o.circular_pattern.is_some()));
    if host.calls + chunks.len() + job_fixed > CALL_CAP {
        return Ok(None);
    }
    let id_mark = ids.len();
    let sk_mark = sketches.len();
    let body_mark = created_bodies.len();
    let (sketch, drawn) = sketch::emit(host, chunks, plane)?;
    host.send("sketch.finish", &json!({}))?;
    if drawn == 0 {
        cleanup_failed_features(host, &[sketch]);
        return Err(invalid(
            "faces",
            format!("Could not draw any cells on face \"{}\".", data.face),
        ));
    }
    sketches.push(sketch);
    ids.push(sketch);
    match apply_feature(
        host,
        p,
        data,
        sketch,
        ids,
        created_bodies,
        op_ref,
        depth_nudge,
    ) {
        Ok(repeat) => {
            let area = if let Some(rev) = op_ref.and_then(|o| o.revolve) {
                rev.surface_area
            } else {
                cells.iter().map(cell_area).sum::<f64>() * repeat as f64
            };
            Ok(Some((cells.len().min(drawn) * repeat, area)))
        }
        Err(err) => {
            sketches.truncate(sk_mark);
            created_bodies.truncate(body_mark);
            let failed: Vec<u64> = ids.drain(id_mark..).collect();
            if is_boolean_failure(&err) {
                cleanup_failed_features(host, &failed);
            }
            Err(err)
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn split_boolean_batch(
    host: &mut Host,
    p: &Params,
    data: &Prepared,
    op_ref: Option<&RingOp>,
    plane: Plane,
    cells: &[CellCandidate],
    depth_nudge: f64,
    sketches: &mut Vec<u64>,
    ids: &mut Vec<u64>,
    created_bodies: &mut Vec<String>,
) -> Result<BatchResult> {
    if cells.is_empty() {
        return Ok(BatchResult {
            drawn: 0,
            area: 0.0,
            skipped: 0,
            stopped: false,
        });
    }
    match try_emit_batch(
        host,
        p,
        data,
        op_ref,
        plane,
        cells,
        &[],
        depth_nudge,
        sketches,
        ids,
        created_bodies,
    ) {
        Ok(Some((drawn, area))) => Ok(BatchResult {
            drawn,
            area,
            skipped: 0,
            stopped: false,
        }),
        Ok(None) => Ok(BatchResult {
            drawn: 0,
            area: 0.0,
            skipped: cells.len(),
            stopped: true,
        }),
        Err(err) if is_boolean_failure(&err) => {
            if cells.len() <= 1 || host.calls + 12 >= CALL_CAP {
                return Ok(BatchResult {
                    drawn: 0,
                    area: 0.0,
                    skipped: cells.len(),
                    stopped: false,
                });
            }
            let mid = cells.len() / 2;
            let left = split_boolean_batch(
                host,
                p,
                data,
                op_ref,
                plane,
                &cells[..mid],
                depth_nudge,
                sketches,
                ids,
                created_bodies,
            )?;
            let right = split_boolean_batch(
                host,
                p,
                data,
                op_ref,
                plane,
                &cells[mid..],
                depth_nudge,
                sketches,
                ids,
                created_bodies,
            )?;
            Ok(BatchResult {
                drawn: left.drawn + right.drawn,
                area: left.area + right.area,
                skipped: left.skipped + right.skipped,
                stopped: left.stopped || right.stopped,
            })
        }
        Err(err) => Err(err),
    }
}

fn generate_pattern(host: &mut Host, p: &Params) -> Result<Generated> {
    host.progress(0., "Analyzing selected faces...");
    let faces = prepare(host, p)?;
    validate_surface_options(p, &faces)?;
    let mut details = vec![];
    let mut total = 0;
    let mut total_cell_area = 0.0;
    let mut total_face_area = 0.0;
    let mut sketches = vec![];
    let mut resolved_faces = vec![];
    let mut group_ids = vec![];
    let mut all_feature_ids = vec![];
    let mut created_bodies = vec![];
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
        let multi = data.plan.is_multi_extrude();
        let ops = data.plan.ops.take().unwrap_or_else(|| {
            vec![RingOp {
                plane: data.plan.plane,
                cells: std::mem::take(&mut data.plan.cells),
                ..Default::default()
            }]
        });
        let mut ids = vec![];
        let mut count = 0;
        let mut face_cell_area = 0.0;
        let mut done = 0;
        for mut op in ops {
            let cells = std::mem::take(&mut op.cells);
            if cells.is_empty() {
                continue;
            }
            let mut prefix = Vec::new();
            if !multi && p.invert {
                for loop_pts in &data.plan.frame_loops {
                    if loop_pts.len() >= 3 {
                        prefix.push(CellCandidate {
                            kind: CellKind::FreePoly,
                            vertices: loop_pts.clone(),
                            ..Default::default()
                        });
                    }
                }
            }
            let op_ref = (multi && !op.emboss).then_some(&op);
            let is_extrude = (multi && !op.emboss) || p.straight || data.plan.kind == Kind::Plane;
            let is_cyl_emboss =
                !is_extrude && !data.plan.full_turn_bands && data.plan.kind == Kind::Cylinder;
            let can_recover = (is_extrude || is_cyl_emboss)
                && !p.invert
                && p.mode != PatternMode::NewBody
                && op_ref.is_none_or(|o| o.circular_pattern.is_none() && o.revolve.is_none());
            match try_emit_batch(
                host,
                p,
                &data,
                op_ref,
                op.plane,
                &cells,
                &prefix,
                0.0,
                &mut sketches,
                &mut ids,
                &mut created_bodies,
            ) {
                Ok(Some((drawn, area))) => {
                    if drawn > 0 {
                        count += drawn;
                        face_cell_area += area;
                        done += 1;
                    }
                }
                Ok(None) => {
                    stopped = true;
                    host.warn("Stopped drawing to stay within SolidCraft's host call limit.");
                    break;
                }
                Err(first_err) if can_recover && is_boolean_failure(&first_err) => {
                    // Adjacent faces meeting at acute edges can produce 1e-5 mm coplanar
                    // walls or grazing vertices in SMLib booleans. Retry once with an
                    // imperceptible 23 um plane shift + 13 um depth nudge, then fall back
                    // to binary splitting if individual cells still collide.
                    let nudged_plane = nudge_plane(op.plane, 0.023, 0.017);
                    let depth_nudge =
                        if is_cyl_emboss || (!p.raised && p.extent == DepthExtent::Distance) {
                            0.013
                        } else {
                            0.0
                        };
                    let recovered = match try_emit_batch(
                        host,
                        p,
                        &data,
                        op_ref,
                        nudged_plane,
                        &cells,
                        &[],
                        depth_nudge,
                        &mut sketches,
                        &mut ids,
                        &mut created_bodies,
                    ) {
                        Ok(Some((drawn, area))) => BatchResult {
                            drawn,
                            area,
                            skipped: 0,
                            stopped: false,
                        },
                        Ok(None) => {
                            stopped = true;
                            host.warn(
                                "Stopped drawing to stay within SolidCraft's host call limit.",
                            );
                            break;
                        }
                        Err(e2) if is_boolean_failure(&e2) && cells.len() > 1 => {
                            let mid = cells.len() / 2;
                            let left = split_boolean_batch(
                                host,
                                p,
                                &data,
                                op_ref,
                                nudged_plane,
                                &cells[..mid],
                                depth_nudge,
                                &mut sketches,
                                &mut ids,
                                &mut created_bodies,
                            )?;
                            let right = split_boolean_batch(
                                host,
                                p,
                                &data,
                                op_ref,
                                nudged_plane,
                                &cells[mid..],
                                depth_nudge,
                                &mut sketches,
                                &mut ids,
                                &mut created_bodies,
                            )?;
                            BatchResult {
                                drawn: left.drawn + right.drawn,
                                area: left.area + right.area,
                                skipped: left.skipped + right.skipped,
                                stopped: left.stopped || right.stopped,
                            }
                        }
                        Err(_) => return Err(first_err),
                    };
                    if recovered.drawn == 0 {
                        return Err(first_err);
                    }
                    if recovered.skipped > 0 {
                        host.warn(&format!(
                            "Skipped {} cell(s) on \"{}\" where adjacent cuts collided in the boolean kernel.",
                            recovered.skipped, data.face
                        ));
                    }
                    count += recovered.drawn;
                    face_cell_area += recovered.area;
                    done += 1;
                    if recovered.stopped {
                        stopped = true;
                        break;
                    }
                }
                Err(err) => return Err(err),
            }
        }
        all_feature_ids.extend(ids);
        if done > 0 {
            resolved_faces.push(face_ref);
            let free = data.plan.kind == Kind::Freeform;
            let extrude = p.straight || data.plan.kind == Kind::Plane;
            let is_revolve = data
                .plan
                .ops
                .as_ref()
                .is_some_and(|ops| ops.iter().any(|o| o.revolve.is_some()));
            let method = match (is_revolve, multi, free, extrude) {
                (true, _, _, _) => "revolve",
                (false, true, true, _) => "banded_extrude",
                (false, true, false, _) => "multi_ring_extrude",
                (false, false, _, true) => "extrude",
                _ => "emboss",
            };
            let face_open_pct = if data.face_area > 1e-6 {
                ((face_cell_area / data.face_area) * 100.0).clamp(0.0, 100.0)
            } else {
                0.0
            };
            let face_open_pct_rounded = (face_open_pct * 10.0).round() / 10.0;
            let mut detail = json!({
                "body": data.body,
                "face": data.face,
                "surface_type": data.surface_type,
                "method": method,
                "cells": count,
                "cell_area_mm2": round_num(face_cell_area),
                "face_area_mm2": round_num(data.face_area),
                "open_area_pct": face_open_pct_rounded,
                "wrapped_360": if multi { !free } else { data.plan.wrap_width.is_some() }
            });
            if multi {
                detail["rings"] = json!(done)
            }
            details.push(detail);
            total += count;
            total_cell_area += face_cell_area;
            total_face_area += data.face_area;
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
    if p.group && all_feature_ids.len() >= 2 && host.calls < 250 {
        let made: GroupMade = host.run(
            "timeline.group",
            &json!({"name":"PG","features":all_feature_ids}),
        )?;
        if let Some(gid) = made.group {
            group_ids.push(gid);
        }
    }
    if p.mode == PatternMode::NewBody && created_bodies.len() > 1 && host.calls < 252 {
        let mut unique_bodies = Vec::with_capacity(created_bodies.len());
        for b in created_bodies {
            if !unique_bodies.contains(&b) {
                unique_bodies.push(b);
            }
        }
        if unique_bodies.len() > 1
            && let Err(e) = host.send(
                "browser.group",
                &json!({"folder":"bodies","name":"PG","items":unique_bodies}),
            )
        {
            host.warn(&format!("Could not group created bodies: {e:?}"));
        }
    }
    if !sketches.is_empty() && host.calls < 251 {
        host.send(
            "browser.visibility",
            &json!({"items":sketches,"visible":false}),
        )?
    }
    let open_area_pct = if total_face_area > 1e-6 {
        (((total_cell_area / total_face_area) * 100.0).clamp(0.0, 100.0) * 10.0).round() / 10.0
    } else {
        0.0
    };
    let ratio_label = if p.raised { "coverage" } else { "open" };
    host.progress(
        1.,
        &format!(
            "Done ({total} cells, {:.0}% {ratio_label})",
            open_area_pct.round()
        ),
    );
    Ok(Generated {
        details,
        total_cells: total,
        cell_area_mm2: round_num(total_cell_area),
        open_area_pct,
        resolved_faces,
        group_ids,
        feature_ids: all_feature_ids,
    })
}

const PREVIEW_MAX_BANDS: usize = 5;

fn handle_apply(host: &mut Host, raw: &str) -> Result<String> {
    let mut p = Params::parse(raw)?;
    host.check()?;
    let preview = store::is_preview(host)?;
    if preview {
        p.max_bands = p.max_bands.min(PREVIEW_MAX_BANDS);
    }
    let built = generate_pattern(host, &p)?;
    let mut op_id = None;
    if !preview && host.calls + 2 < 255 {
        let fingerprints = if host.calls + 4 < 255 {
            store::capture_post_fingerprints(host, &built.resolved_faces)
        } else {
            vec![]
        };
        let mut st = store::load_store(host)?;
        st.next_id += 1;
        let id = format!("pg-{}", st.next_id);
        let op = PatternOp {
            id: id.clone(),
            name: store::display_name(st.next_id, &p),
            params: p.to_form_map(),
            faces: built.resolved_faces,
            region_profiles: p.region_profiles.clone(),
            keepout_profiles: p.keepout_profiles.clone(),
            anchor: p.anchor.clone(),
            align_edge: p.align_edge.clone(),
            group_ids: built.group_ids,
            feature_ids: built.feature_ids,
            total_cells: built.total_cells,
            open_area_pct: Some(built.open_area_pct),
            face_fingerprints: fingerprints,
        };
        st.ops.push(op);
        store::save_store(host, &st)?;
        let state = if st.ops.len() > 1 && host.calls + 1 < 255 {
            Some(store::inspect_timeline(host)?)
        } else {
            None
        };
        let outdated = state.as_ref().map(|s| store::find_outdated(host, &st, s));
        store::sync_panel(host, &st, state.as_ref(), outdated.as_ref(), true)?;
        op_id = Some(id);
    }
    let mut out = json!({
        "ok": true,
        "faces_processed": built.details.len(),
        "total_cells": built.total_cells,
        "cell_area_mm2": built.cell_area_mm2,
        "open_area_pct": built.open_area_pct,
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
    let mut p = Params::parse_value(v)?;
    if preview {
        p.max_bands = p.max_bands.min(PREVIEW_MAX_BANDS);
    }
    let restore = store::prepare_inplace_replace(host, &st.ops[pos])?;
    let built = generate_pattern(host, &p)?;
    store::restore_marker(host, restore, built.feature_ids.len())?;

    if !preview {
        let fingerprints = if host.calls + 4 < 255 {
            store::capture_post_fingerprints(host, &built.resolved_faces)
        } else {
            vec![]
        };
        let index = id
            .strip_prefix("pg-")
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or((pos + 1) as u64);
        let op = &mut st.ops[pos];
        op.name = store::display_name(index, &p);
        op.params = p.to_form_map();
        op.faces = built.resolved_faces;
        op.region_profiles = p.region_profiles.clone();
        op.keepout_profiles = p.keepout_profiles.clone();
        op.anchor = p.anchor.clone();
        op.align_edge = p.align_edge.clone();
        op.group_ids = built.group_ids;
        op.feature_ids = built.feature_ids;
        op.total_cells = built.total_cells;
        op.open_area_pct = Some(built.open_area_pct);
        op.face_fingerprints = fingerprints;
        store::save_store(host, &st)?;
        let state = if st.ops.len() > 1 && host.calls + 1 < 255 {
            Some(store::inspect_timeline(host)?)
        } else {
            None
        };
        let outdated = state.as_ref().map(|s| store::find_outdated(host, &st, s));
        store::sync_panel(host, &st, state.as_ref(), outdated.as_ref(), true)?;
    }
    Ok(json!({
        "ok": true,
        "id": id,
        "faces_processed": built.details.len(),
        "total_cells": built.total_cells,
        "cell_area_mm2": built.cell_area_mm2,
        "open_area_pct": built.open_area_pct,
        "host_calls": host.calls,
        "details": built.details
    })
    .to_string())
}

fn op_to_params(op: &PatternOp) -> Result<Params> {
    let mut v = Value::Object(op.params.clone());
    v["faces"] = serde_json::to_value(&op.faces).map_err(|e| failure("rebuild", e.to_string()))?;
    if !op.region_profiles.is_empty() {
        v["region_profiles"] = Value::Array(op.region_profiles.clone());
    }
    if !op.keepout_profiles.is_empty() {
        v["keepout_profiles"] = Value::Array(op.keepout_profiles.clone());
    }
    if let Some(anchor) = &op.anchor {
        v["anchor"] = Value::Array(vec![anchor.clone()]);
    }
    if let Some(edge) = &op.align_edge {
        v["align_edge"] = Value::Array(vec![edge.clone()]);
    }
    Params::parse_value(v)
}

fn rebuild_op_in_place(host: &mut Host, op: &mut PatternOp) -> Result<Generated> {
    let p = op_to_params(op)?;
    let restore = store::prepare_inplace_replace(host, op)?;
    let built = generate_pattern(host, &p)?;
    store::restore_marker(host, restore, built.feature_ids.len())?;
    let fingerprints = if host.calls + 4 < 255 {
        store::capture_post_fingerprints(host, &built.resolved_faces)
    } else {
        vec![]
    };
    op.faces = built.resolved_faces.clone();
    op.group_ids = built.group_ids.clone();
    op.feature_ids = built.feature_ids.clone();
    op.total_cells = built.total_cells;
    op.open_area_pct = Some(built.open_area_pct);
    op.face_fingerprints = fingerprints;
    Ok(built)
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
    let built = rebuild_op_in_place(host, &mut st.ops[pos])?;
    store::save_store(host, &st)?;
    let state = store::inspect_timeline(host)?;
    let outdated = store::find_outdated(host, &st, &state);
    store::sync_panel(host, &st, Some(&state), Some(&outdated), true)?;
    Ok(json!({
        "ok": true,
        "id": id,
        "faces_processed": built.details.len(),
        "total_cells": built.total_cells,
        "cell_area_mm2": built.cell_area_mm2,
        "open_area_pct": built.open_area_pct,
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
        "suppress" => store::handle_suppress(&mut host, raw),
        "remove" => store::handle_remove(&mut host, raw),
        "refresh" => store::handle_refresh(&mut host, raw),
        _ => Err(invalid("entry", format!("unknown entry \"{entry}\""))),
    }
}

#[cfg(test)]
#[path = "apply_tests.rs"]
mod tests;
