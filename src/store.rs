//! Per-design persistent pattern store, docked panel sync, and in-place timeline replacement.
use crate::{
    host::{Host, ModelFace, PanelDatum, Result, SelectionFace, failure, invalid},
    math::dist3,
    params::Params,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub const PANEL_ID: &str = "patterns";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Store {
    #[serde(default)]
    pub next_id: u64,
    #[serde(default)]
    pub ops: Vec<PatternOp>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PatternOp {
    pub id: String,
    pub name: String,
    pub params: Map<String, Value>,
    pub faces: Vec<SelectionFace>,
    #[serde(default)]
    pub group_ids: Vec<u64>,
    #[serde(default)]
    pub feature_ids: Vec<u64>,
    #[serde(default)]
    pub total_cells: usize,
}

#[derive(Debug, Default, Deserialize)]
pub struct TimelineState {
    #[serde(default)]
    pub marker: usize,
    #[serde(default)]
    pub timeline: Vec<TimelineItem>,
    #[serde(default)]
    pub timeline_folders: Vec<TimelineFolder>,
}

#[derive(Debug, Deserialize)]
pub struct TimelineItem {
    pub id: u64,
    #[serde(default)]
    pub suppressed: bool,
    #[serde(default)]
    pub rolled_back: bool,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct TimelineFolder {
    pub id: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestoreMarker {
    None,
    End,
    Position(usize),
}

pub fn is_preview(host: &mut Host) -> Result<bool> {
    #[derive(Deserialize)]
    struct Reply {
        #[serde(default)]
        preview: bool,
    }
    let reply: Reply = host.run("plugin.preview", &json!({}))?;
    Ok(reply.preview)
}

pub fn load_store(host: &mut Host) -> Result<Store> {
    #[derive(Deserialize)]
    struct Reply {
        #[serde(default)]
        document: Value,
    }
    let reply: Reply = host.run("storage.get", &json!({}))?;
    if reply.document.is_null() {
        return Ok(Store::default());
    }
    serde_json::from_value(reply.document)
        .map_err(|e| failure("storage.get", format!("Invalid stored pattern data: {e}")))
}

pub fn save_store(host: &mut Host, store: &Store) -> Result<()> {
    host.send("storage.set", &json!({ "document": store }))
}

pub fn inspect_timeline(host: &mut Host) -> Result<TimelineState> {
    host.run(
        "document.inspect",
        &json!({ "timeline": "summary", "bodies": false }),
    )
}

pub fn display_name(index: u64, p: &Params) -> String {
    let shape = shape_label(&p.shape_name);
    let mode = if p.raised { "Raised" } else { "Cut" };
    format!("PG{index} · {shape} ({mode})")
}

pub fn shape_label(shape: &str) -> &'static str {
    match shape {
        "polygon" => "Polygon",
        "square" => "Square",
        "diamond" => "Diamond",
        "triangle" => "Triangle",
        "circle" => "Circle",
        "concentric" => "Concentric",
        "slot" => "Slot",
        "stripe" => "Stripe",
        "quatrefoil" => "Quatrefoil",
        "seigaiha" => "Seigaiha",
        "kumiko" => "Kumiko",
        "kagome" => "Kagome",
        "ice_ray" => "Ice Ray",
        "voronoi" => "Voronoi",
        "leaf_vein" => "Leaf Vein",
        _ => "Pattern",
    }
}

fn param_size(params: &Map<String, Value>) -> f64 {
    if params.get("shape").and_then(Value::as_str) == Some("concentric") {
        params
            .get("ring_spacing")
            .and_then(Value::as_f64)
            .unwrap_or(6.0)
    } else {
        params.get("size").and_then(Value::as_f64).unwrap_or(6.0)
    }
}

fn param_depth(params: &Map<String, Value>) -> f64 {
    params.get("depth").and_then(Value::as_f64).unwrap_or(2.5)
}

fn op_status(op: &PatternOp, state: Option<&TimelineState>) -> &'static str {
    let Some(state) = state else {
        return "OK";
    };
    if op.feature_ids.is_empty() {
        return "Missing";
    }
    let by_id: BTreeMap<u64, &TimelineItem> = state.timeline.iter().map(|f| (f.id, f)).collect();
    let mut alive = 0usize;
    let mut has_error = false;
    let mut all_suppressed = true;
    let mut all_rolled_back = true;
    for id in &op.feature_ids {
        if let Some(item) = by_id.get(id) {
            alive += 1;
            if item.error.as_deref().is_some_and(|e| !e.is_empty()) {
                has_error = true;
            }
            if !item.suppressed {
                all_suppressed = false;
            }
            if !item.rolled_back {
                all_rolled_back = false;
            }
        }
    }
    if alive == 0 {
        "Missing"
    } else if has_error {
        "Error"
    } else if alive < op.feature_ids.len() {
        "Partial"
    } else if all_suppressed {
        "Suppressed"
    } else if all_rolled_back {
        "Rolled back"
    } else {
        "OK"
    }
}

/// Pushes stored operations into the docked `patterns` table.
/// Pass `clear = false` inside `design.changed` listeners, where `ui.clear-data` is forbidden.
pub fn sync_panel(
    host: &mut Host,
    store: &Store,
    state: Option<&TimelineState>,
    clear: bool,
) -> Result<()> {
    if clear {
        host.ui_clear_data(PANEL_ID)?;
    }
    if store.ops.is_empty() {
        return Ok(());
    }
    let mut updates = Vec::with_capacity(store.ops.len() * 6);
    for op in &store.ops {
        let base = format!("/patterns/{}", op.id);
        let shape = op
            .params
            .get("shape")
            .and_then(Value::as_str)
            .map(shape_label)
            .unwrap_or("Pattern");
        updates.push(PanelDatum::text(format!("{base}/id"), &op.id));
        updates.push(PanelDatum::text(format!("{base}/name"), &op.name));
        updates.push(PanelDatum::text(format!("{base}/shape"), shape));
        updates.push(PanelDatum::number(
            format!("{base}/size"),
            param_size(&op.params),
        ));
        updates.push(PanelDatum::number(
            format!("{base}/depth"),
            param_depth(&op.params),
        ));
        updates.push(PanelDatum::text(
            format!("{base}/status"),
            op_status(op, state),
        ));
    }
    host.ui_set_data(PANEL_ID, &updates)
}

/// Rolls back just before `op`'s earliest surviving timeline feature and deletes its old
/// groups/features so new features are inserted in place.
pub fn prepare_inplace_replace(host: &mut Host, op: &PatternOp) -> Result<RestoreMarker> {
    let state = inspect_timeline(host)?;
    let (live_groups, live_features, earliest_idx, latest_idx) = live_entities(op, &state);
    if live_groups.is_empty() && live_features.is_empty() {
        return Ok(RestoreMarker::None);
    }
    let total = state.timeline.len();
    let at_end = state.marker >= total;
    let at_tail = latest_idx.is_some_and(|last| last + 1 == total);
    let restore = if at_end && at_tail {
        RestoreMarker::None
    } else if at_end {
        RestoreMarker::End
    } else {
        // Keep the user's manual marker position (adjusted if features before it were removed).
        let removed_before_marker = state
            .timeline
            .iter()
            .take(state.marker)
            .filter(|f| live_features.contains(&f.id))
            .count();
        RestoreMarker::Position(state.marker.saturating_sub(removed_before_marker))
    };

    if let Some(pos) = earliest_idx
        && (!at_tail || !at_end)
    {
        host.send("timeline.roll_to", &json!({ "position": pos }))?;
    }
    delete_live(host, &live_groups, &live_features)?;
    Ok(restore)
}

pub fn restore_marker(
    host: &mut Host,
    restore: RestoreMarker,
    added_features: usize,
) -> Result<()> {
    match restore {
        RestoreMarker::None => Ok(()),
        RestoreMarker::End => host.send("timeline.roll_to_end", &json!({})),
        RestoreMarker::Position(pos) => host.send(
            "timeline.roll_to",
            &json!({ "position": pos.saturating_add(added_features) }),
        ),
    }
}

pub fn delete_op_features(host: &mut Host, op: &PatternOp) -> Result<()> {
    let state = inspect_timeline(host)?;
    let (live_groups, live_features, _, _) = live_entities(op, &state);
    delete_live(host, &live_groups, &live_features)
}

fn live_entities(
    op: &PatternOp,
    state: &TimelineState,
) -> (Vec<u64>, Vec<u64>, Option<usize>, Option<usize>) {
    let folder_set: BTreeSet<u64> = state.timeline_folders.iter().map(|g| g.id).collect();
    let live_groups: Vec<u64> = op
        .group_ids
        .iter()
        .copied()
        .filter(|id| folder_set.contains(id))
        .collect();
    let op_features: BTreeSet<u64> = op.feature_ids.iter().copied().collect();
    let mut live_features = Vec::new();
    let mut earliest = None;
    let mut latest = None;
    for (idx, item) in state.timeline.iter().enumerate() {
        if op_features.contains(&item.id) {
            live_features.push(item.id);
            earliest.get_or_insert(idx);
            latest = Some(idx);
        }
    }
    (live_groups, live_features, earliest, latest)
}

fn delete_live(host: &mut Host, groups: &[u64], features: &[u64]) -> Result<()> {
    if groups.is_empty() && features.is_empty() {
        return Ok(());
    }
    let mut args = Map::new();
    if !groups.is_empty() {
        args.insert("groups".into(), json!(groups));
    }
    if !features.is_empty() {
        args.insert("features".into(), json!(features));
    }
    host.send("timeline.delete", &Value::Object(args))
}

pub fn row_id_from_params(raw: &str) -> Result<String> {
    let v: Value = serde_json::from_str(if raw.is_empty() { "{}" } else { raw })
        .map_err(|_| invalid("params", "invalid JSON parameters"))?;
    let row = v
        .get("row")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            invalid(
                "row",
                "Select a pattern row in the Pattern Grid panel first.",
            )
        })?;
    Ok(row.to_string())
}

pub fn resolve_live_face_picks(host: &mut Host, faces: &[SelectionFace]) -> Vec<(usize, Value)> {
    #[derive(Deserialize)]
    struct FacesReply {
        #[serde(default)]
        faces: Vec<ModelFace>,
    }
    let mut cache: BTreeMap<String, Vec<ModelFace>> = BTreeMap::new();
    let mut picks = Vec::new();
    for (idx, stored) in faces.iter().enumerate() {
        let body_faces = match cache.entry(stored.body.clone()) {
            std::collections::btree_map::Entry::Occupied(o) => o.into_mut(),
            std::collections::btree_map::Entry::Vacant(v) => {
                let list = host
                    .run::<FacesReply>("model.faces", &json!({ "body": stored.body }))
                    .map(|r| r.faces)
                    .unwrap_or_default();
                v.insert(list)
            }
        };
        let matched = stored
            .name
            .as_deref()
            .and_then(|name| body_faces.iter().find(|f| f.name == name))
            .or_else(|| {
                stored
                    .index
                    .and_then(|i| body_faces.iter().find(|f| f.index == i))
            })
            .or_else(|| {
                let target = stored.point?;
                body_faces
                    .iter()
                    .min_by(|a, b| dist3(a.point, target).total_cmp(&dist3(b.point, target)))
            });
        if let Some(cur) = matched {
            picks.push((
                idx,
                json!({
                    "type": "face",
                    "body": stored.body,
                    "index": cur.index,
                    "point": cur.point,
                }),
            ));
        }
    }
    picks
}

pub fn prefill_for_update(op: &PatternOp, live_picks: &[(usize, Value)]) -> Map<String, Value> {
    let mut prefill = op.params.clone();
    prefill.remove("faces");
    prefill.insert("_op_id".into(), Value::String(op.id.clone()));
    if !live_picks.is_empty() {
        let faces: Vec<Value> = live_picks.iter().map(|(_, v)| v.clone()).collect();
        let map: Vec<Value> = live_picks
            .iter()
            .map(|(orig_idx, v)| {
                json!({
                    "orig_index": orig_idx,
                    "body": v["body"],
                    "index": v["index"],
                })
            })
            .collect();
        prefill.insert("faces".into(), Value::Array(faces));
        prefill.insert("_prefilled_faces".into(), Value::Array(map));
    }
    prefill
}

/// Maps submitted `update` face picks back to stored pre-pattern faces when unchanged,
/// while preserving any newly picked faces added by the user.
pub fn resolve_update_faces(v: &Value, op: &PatternOp) -> Result<Value> {
    let Some(submitted) = v.get("faces").and_then(Value::as_array) else {
        return serde_json::to_value(&op.faces).map_err(|e| failure("update", e.to_string()));
    };
    if submitted.is_empty() {
        return serde_json::to_value(&op.faces).map_err(|e| failure("update", e.to_string()));
    }
    let prefilled = v
        .get("_prefilled_faces")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let mut resolved = Vec::with_capacity(submitted.len());
    for item in submitted {
        let body = item.get("body").and_then(Value::as_str);
        let index = item.get("index").and_then(Value::as_u64);
        let mapped = prefilled.iter().find_map(|p| {
            let same_body = body.is_some() && p.get("body").and_then(Value::as_str) == body;
            let same_idx = index.is_some() && p.get("index").and_then(Value::as_u64) == index;
            if same_body && same_idx {
                let orig = p.get("orig_index").and_then(Value::as_u64)? as usize;
                op.faces.get(orig)
            } else {
                None
            }
        });
        if let Some(orig_face) = mapped {
            resolved.push(
                serde_json::to_value(orig_face).map_err(|e| failure("update", e.to_string()))?,
            );
        } else {
            resolved.push(item.clone());
        }
    }
    Ok(Value::Array(resolved))
}

pub fn handle_manage(host: &mut Host) -> Result<String> {
    let store = load_store(host)?;
    let state = inspect_timeline(host)?;
    sync_panel(host, &store, Some(&state), true)?;
    host.ui_show_panel(PANEL_ID, true)?;
    Ok(json!({ "ok": true, "patterns": store.ops.len() }).to_string())
}

pub fn handle_close(host: &mut Host) -> Result<String> {
    host.ui_show_panel(PANEL_ID, false)?;
    Ok(json!({ "ok": true }).to_string())
}

pub fn handle_refresh(host: &mut Host, raw: &str) -> Result<String> {
    let v: Value = serde_json::from_str(if raw.is_empty() { "{}" } else { raw })
        .map_err(|_| invalid("params", "invalid JSON parameters"))?;
    let is_listener = v.get("design").is_some();
    // Listener payloads carry `{"design": null}` when no design is open.
    if is_listener && v["design"].is_null() {
        return Ok(json!({ "ok": true, "patterns": 0 }).to_string());
    }
    let store = load_store(host)?;
    let state = inspect_timeline(host)?;
    sync_panel(host, &store, Some(&state), !is_listener)?;
    Ok(json!({ "ok": true, "patterns": store.ops.len() }).to_string())
}

pub fn handle_select(host: &mut Host, raw: &str) -> Result<String> {
    let id = row_id_from_params(raw)?;
    let store = load_store(host)?;
    let Some(op) = store.ops.iter().find(|op| op.id == id) else {
        return Ok(json!({ "ok": true, "selected": 0 }).to_string());
    };
    let items: Vec<Value> = resolve_live_face_picks(host, &op.faces)
        .into_iter()
        .map(|(_, v)| v)
        .collect();
    let count = items.len();
    if !items.is_empty() {
        host.send("select.set", &json!({ "items": items }))?;
    }
    Ok(json!({ "ok": true, "id": op.id, "selected": count }).to_string())
}

pub fn handle_edit(host: &mut Host, raw: &str) -> Result<String> {
    let id = row_id_from_params(raw)?;
    let store = load_store(host)?;
    let op = store
        .ops
        .iter()
        .find(|op| op.id == id)
        .ok_or_else(|| invalid("row", format!("Pattern \"{id}\" was not found.")))?;
    let live_picks = resolve_live_face_picks(host, &op.faces);
    let prefill = prefill_for_update(op, &live_picks);
    host.open_form("update", &prefill)?;
    Ok(json!({ "ok": true, "id": op.id, "faces_prefilled": live_picks.len() }).to_string())
}

pub fn handle_remove(host: &mut Host, raw: &str) -> Result<String> {
    let id = row_id_from_params(raw)?;
    let mut store = load_store(host)?;
    let idx = store
        .ops
        .iter()
        .position(|op| op.id == id)
        .ok_or_else(|| invalid("row", format!("Pattern \"{id}\" was not found.")))?;
    let op = store.ops.remove(idx);
    delete_op_features(host, &op)?;
    save_store(host, &store)?;
    let state = if store.ops.is_empty() {
        None
    } else {
        Some(inspect_timeline(host)?)
    };
    sync_panel(host, &store, state.as_ref(), true)?;
    Ok(json!({ "ok": true, "removed": op.id, "remaining": store.ops.len() }).to_string())
}
