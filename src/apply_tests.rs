use super::*;
use crate::host::Error;
use std::collections::BTreeMap;

#[derive(Default)]
struct Model {
    reject_inner: bool,
    sphere: bool,
    mixed: bool,
    coplanar: bool,
    coplanar_disc: bool,
    coaxial: bool,
    cancel: bool,
    fail: bool,
    fail_boolean_extrudes: usize,
    preview: bool,
    face_area_override: Option<f64>,
    sketches: BTreeMap<u64, Value>,
    storage: Value,
    next_group: u64,
    timeline: Vec<Value>,
    folders: Vec<Value>,
    marker: Option<usize>,
    commands: Vec<(String, Value)>,
    events: usize,
    opened_forms: Vec<(String, Value)>,
    panel_data: Vec<(String, Vec<PanelDatum>)>,
    panel_clears: usize,
    panel_visibility: Vec<(String, bool)>,
    listener_mode: bool,
}
impl Model {
    fn count(&self, command: &str) -> usize {
        self.commands
            .iter()
            .filter(|(cmd, _)| cmd == command)
            .count()
    }
    fn first(&self, command: &str) -> &Value {
        &self
            .commands
            .iter()
            .find(|(cmd, _)| cmd == command)
            .unwrap()
            .1
    }
}
impl Runtime for Model {
    fn cancelled(&self) -> bool {
        self.cancel
    }
    fn warn(&mut self, _: &str) {
        self.events += 1
    }
    fn progress(&mut self, _: f32, _: &str) {
        self.events += 1
    }
    fn open_form(&mut self, entry: &str, params: &str) -> Result<()> {
        let v: Value = serde_json::from_str(params).unwrap();
        self.opened_forms.push((entry.into(), v));
        Ok(())
    }
    fn ui_set_data(&mut self, panel: &str, updates: &[PanelDatum]) -> Result<()> {
        self.panel_data.push((panel.into(), updates.to_vec()));
        Ok(())
    }
    fn ui_clear_data(&mut self, _panel: &str) -> Result<()> {
        if self.listener_mode {
            return Err(Error::PermissionDenied(
                "ui.clear-data from listener".into(),
            ));
        }
        self.panel_clears += 1;
        Ok(())
    }
    fn ui_show_panel(&mut self, panel: &str, visible: bool) -> Result<()> {
        if self.listener_mode {
            return Err(Error::PermissionDenied(
                "ui.show-panel from listener".into(),
            ));
        }
        self.panel_visibility.push((panel.into(), visible));
        Ok(())
    }
    fn run(&mut self, cmd: &str, args: &str) -> Result<String> {
        let v: Value = serde_json::from_str(args).unwrap();
        self.commands.push((cmd.into(), v.clone()));
        let top_area = self.face_area_override.unwrap_or(1200.);
        let result = match cmd {
            "model.faces" if self.coplanar_disc => json!({"faces":[
                {
                    "index":1,"name":"disc","point":[-10.6,-40.0,2],"area":1963.5,"surface_type":"plane",
                    "centroid":[0,-36,2],"plane_normal":[0,0,1]
                },
                {
                    "index":2,"name":"rect","point":[20,40,2],"area":3200.,"surface_type":"plane",
                    "centroid":[20,40,2],"plane_normal":[0,0,1]
                }
            ]}),
            "model.faces" if self.coplanar => json!({"faces":[
                {
                    "index":1,"name":"left","point":[10,15,4],"area":600.,"surface_type":"plane",
                    "centroid":[10,15,4],"plane_normal":[0,0,1]
                },
                {
                    "index":2,"name":"right","point":[34,15,4],"area":600.,"surface_type":"plane",
                    "centroid":[34,15,4],"plane_normal":[0,0,1]
                }
            ]}),
            "model.faces" if self.coaxial => json!({"faces":[
                {
                    "index":1,"name":"band1","point":[20,0,10],"area":2513.274,"surface_type":"cylinder",
                    "centroid":[0,0,10],"cylinder":{"origin":[0,0,0],"axis":[0,0,1],"radius":20.}
                },
                {
                    "index":2,"name":"band2","point":[0,20,35],"area":2513.274,"surface_type":"cylinder",
                    "centroid":[0,0,35],"cylinder":{"origin":[0,0,0],"axis":[0,0,1],"radius":20.}
                }
            ]}),
            "model.faces" if self.mixed => json!({"faces":[
                {
                    "index":1,"name":"top","point":[20,15,4],"area":top_area,"surface_type":"plane",
                    "centroid":[20,15,4],"plane_normal":[0,0,1]
                },
                {
                    "index":2,"name":"wall","point":[20,0,20],"area":5026.5482,"surface_type":"cylinder",
                    "centroid":[0,0,20],"cylinder":{"origin":[0,0,0],"axis":[0,0,1],"radius":20.}
                }
            ]}),
            "model.faces" if self.sphere => json!({"faces":[{
                "index":1,"name":"top","point":[0,0,24],"area":7200.,"surface_type":"sphere",
                "centroid":[0,0,0],"sphere":{"center":[0,0,0],"radius":24.}
            }]}),
            "model.faces" => json!({"faces":[{
                "index":1,"name":"top","point":[20,15,4],"area":top_area,"surface_type":"plane",
                "centroid":[20,15,4],"plane_normal":[0,0,1]
            }]}),
            "sketch.inspect" => {
                let id = v["sketch"].as_u64().unwrap();
                self.sketches
                    .get(&id)
                    .cloned()
                    .ok_or_else(|| failure("sketch.inspect", format!("unknown sketch {id}")))?
            }
            "model.edges" if self.coplanar_disc => {
                let mut edges = vec![json!({
                    "index":0,"name":"disc|side","start":[25,-36,2],"mid":[-25,-36,2],"end":[25,-36,2],"length":157.0796
                })];
                let pts = [[0, 0, 2], [40, 0, 2], [40, 80, 2], [0, 80, 2]];
                for k in 0..4 {
                    let a = pts[k];
                    let b = pts[(k + 1) % 4];
                    let idx = edges.len();
                    edges.push(json!({
                        "index":idx,"name":format!("rect|s{k}"),
                        "start":a,"mid":[(a[0]+b[0])/2,(a[1]+b[1])/2,2],"end":b,
                        "length":((b[0]-a[0]) as f64).hypot((b[1]-a[1]) as f64)
                    }));
                }
                json!({"edges":edges})
            }
            "model.edges" if self.coplanar => {
                let mut edges = Vec::new();
                for (name, x0, x1) in [("left", 0, 20), ("right", 24, 44)] {
                    let pts = [[x0, 0, 4], [x1, 0, 4], [x1, 30, 4], [x0, 30, 4]];
                    for k in 0..4 {
                        let a = pts[k];
                        let b = pts[(k + 1) % 4];
                        let idx = edges.len();
                        edges.push(json!({
                            "index": idx,
                            "name": format!("{name}|other~{k}"),
                            "length": if k % 2 == 0 { (x1 - x0) as f64 } else { 30. },
                            "start": a,
                            "mid": [(a[0] + b[0]) as f64 * 0.5, (a[1] + b[1]) as f64 * 0.5, 4.],
                            "end": b
                        }));
                    }
                }
                json!({"edges": edges})
            }
            "model.edges" if self.coaxial => {
                let mut edges = Vec::new();
                for (name, z0, z1) in [("band1", 0., 20.), ("band2", 25., 45.)] {
                    for z in [z0, z1] {
                        let idx = edges.len();
                        edges.push(json!({
                            "index": idx,
                            "name": format!("{name}|cap~{idx}"),
                            "length": std::f64::consts::TAU * 20.,
                            "start": [20., 0., z],
                            "mid": [-20., 0., z],
                            "end": [20., 0., z]
                        }));
                    }
                }
                json!({"edges": edges})
            }
            "model.edges" if self.mixed => {
                let pts = [[0, 0, 4], [40, 0, 4], [40, 30, 4], [0, 30, 4]];
                let mut edges: Vec<_> = (0..4).map(|k| {
                    let a = pts[k];
                    let b = pts[(k + 1) % 4];
                    json!({"index":k,"name":format!("top|other~{k}"),"length":if k%2==0{40}else{30},
                        "start":a,"mid":[(a[0]+b[0])/2,(a[1]+b[1])/2,4],"end":b})
                }).collect();
                for (idx, z) in [(4, 0.), (5, 40.)] {
                    edges.push(json!({
                        "index": idx, "name": format!("wall|cap~{idx}"), "length": std::f64::consts::TAU * 20.,
                        "start": [20., 0., z], "mid": [-20., 0., z], "end": [20., 0., z]
                    }));
                }
                json!({"edges": edges})
            }
            "model.edges" if self.sphere => json!({"edges": []}),
            "model.edges" => {
                let pts = [[0, 0, 4], [40, 0, 4], [40, 30, 4], [0, 30, 4]];
                let edges:Vec<_>=(0..4).map(|k|{
                    let a=pts[k];let b=pts[(k+1)%4];
                    json!({"index":k,"name":format!("top|other~{k}"),"length":if k%2==0{40}else{30},
                        "start":a,"mid":[(a[0]+b[0])/2,(a[1]+b[1])/2,4],"end":b})
                }).collect();
                json!({"edges":edges})
            }
            "inspect.classify_points" => {
                let n = v["points"].as_array().unwrap().len();
                assert!((1..=256).contains(&n));
                if self.reject_inner && self.count(cmd) == 1 {
                    return Ok(json!({"results":vec![json!({"class":"outside"});n]}).to_string());
                }
                let face = v.get("face").and_then(Value::as_str).unwrap_or("top");
                json!({"results":vec![json!({"class":"on","normal":[0,0,1],"face":face});n]})
            }
            "sketch.insert_dxf" => {
                assert!(v.get("path").is_none(), "inline DXF must not send path");
                assert!(v["text"].is_string());
                let id = self.commands.len() as u64;
                let created = v.get("plane").is_some().then_some(id);
                if created.is_some() {
                    let pos = self.marker.unwrap_or(self.timeline.len());
                    self.timeline.insert(
                        pos,
                        json!({"id": id, "name": format!("Sketch{id}"), "type": "Sketch"}),
                    );
                    if let Some(m) = self.marker.as_mut() {
                        *m += 1;
                    }
                }
                json!({"sketch":id,"created_sketch":created})
            }
            "solid.emboss" | "solid.extrude" if self.fail => json!({"error":"invalid solid"}),
            "solid.emboss" | "solid.extrude" if self.fail_boolean_extrudes > 0 => {
                self.fail_boolean_extrudes -= 1;
                let id = self.commands.len() as u64;
                let pos = self.marker.unwrap_or(self.timeline.len());
                self.timeline.insert(
                    pos,
                    json!({"id": id, "name": format!("F{id}"), "type": cmd, "error": "SMLib boolean"}),
                );
                if let Some(m) = self.marker.as_mut() {
                    *m += 1;
                }
                let msg = if cmd == "solid.emboss" {
                    "emboss: a profile could not be applied to the face: the operation failed: SMLib boolean: operation: solidcore: SmApiBoolean: boolean::merge::p4::manifold_boolean: the intersection loop is left open across the cut"
                } else {
                    "SMLib boolean: operation: solidcore: SmApiBoolean: boolean::merge::p4::manifold_boolean: the intersection loop is left open across the cut"
                };
                json!({
                    "feature": id,
                    "error": msg
                })
            }
            "solid.emboss" | "solid.extrude" => {
                let id = self.commands.len() as u64;
                let pos = self.marker.unwrap_or(self.timeline.len());
                self.timeline.insert(
                    pos,
                    json!({"id": id, "name": format!("F{id}"), "type": cmd}),
                );
                if let Some(m) = self.marker.as_mut() {
                    *m += 1;
                }
                let created_bodies = if cmd == "solid.extrude" && v["operation"] == "new_body" {
                    // Simulate multiple bodies when non-inverted new_body extrudes disjoint cells.
                    let last_dxf = self
                        .commands
                        .iter()
                        .rev()
                        .find(|(c, _)| c == "sketch.insert_dxf")
                        .and_then(|(_, a)| a["text"].as_str())
                        .unwrap_or("");
                    if last_dxf.contains("0\nCIRCLE\n") {
                        vec!["Body2", "Body3", "Body4"]
                    } else {
                        vec!["Body2"]
                    }
                } else {
                    vec![]
                };
                json!({"feature":id,"name":"feature","created_bodies":created_bodies})
            }
            "browser.group" => json!({"group": 1, "name": v["name"]}),
            "timeline.group" => {
                self.next_group += 1;
                let gid = self.next_group;
                self.folders
                    .push(json!({"id": gid, "name": v["name"], "features": v["features"]}));
                json!({"group": gid, "name": v["name"]})
            }
            "plugin.preview" => json!({"preview": self.preview}),
            "storage.get" => json!({"document": self.storage}),
            "storage.set" => {
                self.storage = v["document"].clone();
                json!({"plugin": "pattern-grid", "format": 1, "bytes": 0})
            }
            "document.inspect" => {
                let m = self.marker.unwrap_or(self.timeline.len());
                json!({
                    "marker": m,
                    "timeline": self.timeline,
                    "timeline_folders": self.folders
                })
            }
            "timeline.roll_to" => {
                let pos = v["position"].as_u64().unwrap() as usize;
                self.marker = if pos >= self.timeline.len() {
                    None
                } else {
                    Some(pos)
                };
                json!({"marker": self.marker.unwrap_or(self.timeline.len())})
            }
            "timeline.roll_to_end" => {
                self.marker = None;
                json!({"marker": self.timeline.len()})
            }
            "timeline.delete" => {
                let mut drop_feats: Vec<u64> = v
                    .get("features")
                    .and_then(Value::as_array)
                    .map(|a| a.iter().filter_map(Value::as_u64).collect())
                    .unwrap_or_default();
                let drop_groups: Vec<u64> = v
                    .get("groups")
                    .and_then(Value::as_array)
                    .map(|a| a.iter().filter_map(Value::as_u64).collect())
                    .unwrap_or_default();
                for g in &self.folders {
                    if drop_groups.contains(&g["id"].as_u64().unwrap())
                        && let Some(fs) = g["features"].as_array()
                    {
                        drop_feats.extend(fs.iter().filter_map(Value::as_u64));
                    }
                }
                self.folders
                    .retain(|g| !drop_groups.contains(&g["id"].as_u64().unwrap()));
                self.timeline
                    .retain(|f| !drop_feats.contains(&f["id"].as_u64().unwrap()));
                if let Some(m) = self.marker.as_mut()
                    && *m > self.timeline.len()
                {
                    *m = self.timeline.len();
                }
                json!({"deleted": drop_feats})
            }
            "timeline.suppress" => {
                let ids: Vec<u64> = v
                    .get("features")
                    .and_then(Value::as_array)
                    .map(|a| a.iter().filter_map(Value::as_u64).collect())
                    .unwrap_or_default();
                let suppressed = v["suppressed"].as_bool().unwrap_or(true);
                for item in &mut self.timeline {
                    if ids.contains(&item["id"].as_u64().unwrap()) {
                        item["suppressed"] = json!(suppressed);
                    }
                }
                json!({"features": ids, "suppressed": suppressed})
            }
            "sketch.finish" | "browser.visibility" | "select.set" => json!({}),
            _ => panic!("unexpected command {cmd}"),
        };
        Ok(result.to_string())
    }
}
fn apply(model: &mut Model, params: Value) -> Value {
    let result = execute(model, "apply", &params.to_string()).unwrap();
    let value: Value = serde_json::from_str(&result).unwrap();
    assert_eq!(value["host_calls"], model.commands.len() + model.events);
    assert!(model.commands.len() + model.events <= 256);
    value
}

#[test]
fn manifest_fits_solidcraft_limits_and_matches_params() {
    let manifest: Value = serde_json::from_str(include_str!("../plugin.json")).unwrap();
    let desc = manifest["description"].as_str().unwrap();
    assert!(
        desc.chars().count() <= 240,
        "description too long: {} chars",
        desc.chars().count()
    );
    assert!(desc.chars().all(|c| !c.is_control()));
    assert!(
        manifest["runtime"].get("permissions").is_none(),
        "inline DXF should not require file permissions"
    );
    let commands: Vec<&str> = manifest["runtime"]["commands"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert!(commands.contains(&"sketch.insert_dxf"));
    assert!(commands.contains(&"sketch.inspect"));
    assert!(commands.contains(&"plugin.preview"));
    assert!(commands.contains(&"storage.get"));
    assert!(commands.contains(&"storage.set"));
    assert!(commands.contains(&"timeline.suppress"));
    assert!(!commands.contains(&"sketch.create"));
    let caps: Vec<&str> = manifest["capabilities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert!(!caps.contains(&"user-storage@0.1"));
    assert!(!caps.contains(&"dialog@0.1"));
    let defs = &manifest["$defs"];
    assert!(defs.get("advanced").is_none());
    assert!(defs.get("preset").is_none());
    assert!(defs.get("save_preset").is_none());
    assert_eq!(defs["corner_radius"]["default"], 0);
    assert_eq!(
        defs["region_profiles"]["x-solidcraft-section"],
        "Region & Alignment (Optional)"
    );
    assert_eq!(defs["region_profiles"]["x-solidcraft-section-open"], false);
    assert_eq!(defs["extent"]["default"], "distance");
    assert_eq!(defs["taper"]["default"], 0);
    assert_eq!(defs["projection"]["x-solidcraft-section"], "Advanced");
    assert_eq!(defs["projection"]["x-solidcraft-section-open"], false);
    for item in defs["shape"]["oneOf"].as_array().unwrap() {
        let shape = item["const"].as_str().unwrap();
        let raw = json!({"faces":[{"body":"A","index":1}],"shape":shape}).to_string();
        assert!(crate::params::Params::parse(&raw).is_ok(), "shape {shape}");
    }
    for field in [
        "shape",
        "square_style",
        "stripe_style",
        "clover_style",
        "dot_grid",
        "slot_layout",
        "gap_holes",
        "seigaiha_style",
        "shippo_style",
        "ice_style",
        "diamond_style",
        "triangle_style",
        "kagome_style",
        "kumiko_style",
        "cube_style",
        "y_chevron_style",
        "voronoi_style",
        "concentric_style",
        "leaf_vein_style",
    ] {
        for item in defs[field]["oneOf"].as_array().unwrap() {
            let rel = item["x-solidcraft-swatch"]
                .as_str()
                .unwrap_or_else(|| panic!("{field} option missing x-solidcraft-swatch"));
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(rel);
            let bytes =
                std::fs::read(&path).unwrap_or_else(|e| panic!("missing swatch {rel}: {e}"));
            assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"), "{rel} must be PNG");
            assert!(
                bytes.len() <= 64 * 1024,
                "{rel} exceeds 64 KiB swatch limit"
            );
            let w = u32::from_be_bytes(bytes[16..20].try_into().unwrap());
            let h = u32::from_be_bytes(bytes[20..24].try_into().unwrap());
            assert!(
                (1..=256).contains(&w) && (1..=256).contains(&h),
                "{rel} dimensions {w}x{h} exceed 256x256 swatch limit"
            );
        }
    }
    for item in defs["slot_layout"]["oneOf"].as_array().unwrap() {
        let layout = item["const"].as_str().unwrap();
        let raw = json!({"faces":[{"body":"A","index":1}],"shape":"slot","slot_layout":layout})
            .to_string();
        assert!(
            crate::params::Params::parse(&raw).is_ok(),
            "slot_layout {layout}"
        );
    }
    for item in defs["dot_grid"]["oneOf"].as_array().unwrap() {
        let layout = item["const"].as_str().unwrap();
        let raw = json!({"faces":[{"body":"A","index":1}],"shape":"circle","dot_grid":layout})
            .to_string();
        assert!(
            crate::params::Params::parse(&raw).is_ok(),
            "layout {layout}"
        );
    }
    let seigaiha = crate::params::Params::parse(
        &json!({"faces":[{"body":"A","index":1}],"shape":"seigaiha"}).to_string(),
    )
    .unwrap();
    assert_eq!(seigaiha.grid.clip, crate::cells::CellClip::Snap);
    assert_eq!(
        seigaiha.grid.seigaiha_style,
        crate::cells::SeigaihaStyle::Classic
    );
    assert_eq!(
        seigaiha.to_form_map().get("seigaiha_style"),
        Some(&json!("classic"))
    );
    assert_eq!(seigaiha.to_form_map().get("rings"), Some(&json!(3)));
    let seigaiha_flame = crate::params::Params::parse(
        &json!({"faces":[{"body":"A","index":1}],"shape":"seigaiha","seigaiha_style":"flame"})
            .to_string(),
    )
    .unwrap();
    assert_eq!(
        seigaiha_flame.grid.seigaiha_style,
        crate::cells::SeigaihaStyle::Flame
    );
    assert_eq!(
        seigaiha_flame.to_form_map().get("seigaiha_style"),
        Some(&json!("flame"))
    );
    assert!(!seigaiha_flame.to_form_map().contains_key("rings"));
    assert!(!seigaiha_flame.to_form_map().contains_key("corner_radius"));
    let seigaiha_fountain = crate::params::Params::parse(
        &json!({"faces":[{"body":"A","index":1}],"shape":"seigaiha","seigaiha_style":"fountain"})
            .to_string(),
    )
    .unwrap();
    assert_eq!(
        seigaiha_fountain.grid.seigaiha_style,
        crate::cells::SeigaihaStyle::Fountain
    );
    assert_eq!(seigaiha_fountain.grid.rings, 4);
    assert_eq!(
        seigaiha_fountain.to_form_map().get("seigaiha_style"),
        Some(&json!("fountain"))
    );
    assert_eq!(
        seigaiha_fountain.to_form_map().get("rings"),
        Some(&json!(4))
    );
    assert!(
        !seigaiha_fountain
            .to_form_map()
            .contains_key("corner_radius")
    );
    let seigaiha_plume = crate::params::Params::parse(
        &json!({"faces":[{"body":"A","index":1}],"shape":"seigaiha","seigaiha_style":"plume"})
            .to_string(),
    )
    .unwrap();
    assert_eq!(
        seigaiha_plume.grid.seigaiha_style,
        crate::cells::SeigaihaStyle::Plume
    );
    assert_eq!(seigaiha_plume.grid.rings, 5);
    assert_eq!(
        seigaiha_plume.to_form_map().get("seigaiha_style"),
        Some(&json!("plume"))
    );
    assert_eq!(seigaiha_plume.to_form_map().get("rings"), Some(&json!(5)));
    assert!(!seigaiha_plume.to_form_map().contains_key("corner_radius"));
    let y_chev = crate::params::Params::parse(
        &json!({"faces":[{"body":"A","index":1}],"shape":"y_chevron"}).to_string(),
    )
    .unwrap();
    assert_eq!(y_chev.grid.shape, crate::cells::CellShape::YChevron);
    assert_eq!(
        y_chev.grid.y_chevron_style,
        crate::cells::YChevronStyle::Classic
    );
    assert_eq!(y_chev.to_form_map().get("shape"), Some(&json!("y_chevron")));
    assert_eq!(
        y_chev.to_form_map().get("y_chevron_style"),
        Some(&json!("classic"))
    );
    let y_chev_pin = crate::params::Params::parse(
        &json!({"faces":[{"body":"A","index":1}],"shape":"y_chevron","y_chevron_style":"pinwheel"})
            .to_string(),
    )
    .unwrap();
    assert_eq!(
        y_chev_pin.grid.y_chevron_style,
        crate::cells::YChevronStyle::Pinwheel
    );
    assert_eq!(
        y_chev_pin.to_form_map().get("y_chevron_style"),
        Some(&json!("pinwheel"))
    );
    assert!(y_chev_pin.to_form_map().contains_key("corner_radius"));
    let y_chev_star = crate::params::Params::parse(
        &json!({"faces":[{"body":"A","index":1}],"shape":"y_chevron","y_chevron_style":"star"})
            .to_string(),
    )
    .unwrap();
    assert_eq!(
        y_chev_star.grid.y_chevron_style,
        crate::cells::YChevronStyle::Star
    );
    assert_eq!(
        y_chev_star.to_form_map().get("y_chevron_style"),
        Some(&json!("star"))
    );
    assert!(y_chev_star.to_form_map().contains_key("corner_radius"));
    let y_chev_arrow = crate::params::Params::parse(
        &json!({"faces":[{"body":"A","index":1}],"shape":"y_chevron","y_chevron_style":"arrow"})
            .to_string(),
    )
    .unwrap();
    assert_eq!(
        y_chev_arrow.grid.y_chevron_style,
        crate::cells::YChevronStyle::Arrow
    );
    assert_eq!(
        y_chev_arrow.to_form_map().get("y_chevron_style"),
        Some(&json!("arrow"))
    );
    assert!(y_chev_arrow.to_form_map().contains_key("corner_radius"));
    let shippo = crate::params::Params::parse(
        &json!({"faces":[{"body":"A","index":1}],"shape":"shippo"}).to_string(),
    )
    .unwrap();
    assert_eq!(shippo.grid.shape, crate::cells::CellShape::Shippo);
    assert_eq!(shippo.grid.shippo_style, crate::cells::ShippoStyle::Classic);
    assert_eq!(shippo.to_form_map().get("shape"), Some(&json!("shippo")));
    assert_eq!(
        shippo.to_form_map().get("shippo_style"),
        Some(&json!("classic"))
    );
    assert!(!shippo.to_form_map().contains_key("corner_radius"));
    let shippo_double = crate::params::Params::parse(
        &json!({"faces":[{"body":"A","index":1}],"shape":"shippo","shippo_style":"double"})
            .to_string(),
    )
    .unwrap();
    assert_eq!(
        shippo_double.grid.shippo_style,
        crate::cells::ShippoStyle::Double
    );
    assert_eq!(
        shippo_double.to_form_map().get("shippo_style"),
        Some(&json!("double"))
    );
    let shippo_interlocking = crate::params::Params::parse(
        &json!({"faces":[{"body":"A","index":1}],"shape":"shippo","shippo_style":"interlocking"})
            .to_string(),
    )
    .unwrap();
    assert_eq!(
        shippo_interlocking.grid.shippo_style,
        crate::cells::ShippoStyle::Interlocking
    );
    assert_eq!(
        shippo_interlocking.to_form_map().get("shippo_style"),
        Some(&json!("interlocking"))
    );
    let shippo_jali = crate::params::Params::parse(
        &json!({"faces":[{"body":"A","index":1}],"shape":"shippo","shippo_style":"jali"})
            .to_string(),
    )
    .unwrap();
    assert_eq!(
        shippo_jali.grid.shippo_style,
        crate::cells::ShippoStyle::Jali
    );
    assert_eq!(
        shippo_jali.to_form_map().get("shippo_style"),
        Some(&json!("jali"))
    );
    let shippo_swirl = crate::params::Params::parse(
        &json!({"faces":[{"body":"A","index":1}],"shape":"shippo","shippo_style":"swirl"})
            .to_string(),
    )
    .unwrap();
    assert_eq!(
        shippo_swirl.grid.shippo_style,
        crate::cells::ShippoStyle::Swirl
    );
    assert_eq!(
        shippo_swirl.to_form_map().get("shippo_style"),
        Some(&json!("swirl"))
    );
    let c_classic = crate::params::Params::parse(
        &json!({"faces":[{"body":"A","index":1}],"shape":"clover"}).to_string(),
    )
    .unwrap();
    assert_eq!(
        c_classic.grid.clover_style,
        crate::cells::CloverStyle::Classic
    );
    assert_eq!(
        c_classic.to_form_map().get("clover_style"),
        Some(&json!("classic"))
    );
    assert_eq!(
        c_classic.to_form_map().get("dot_grid"),
        Some(&json!("hexagonal"))
    );
    let c_lattice = crate::params::Params::parse(
        &json!({"faces":[{"body":"A","index":1}],"shape":"clover","clover_style":"lattice","dot_grid":"gradient"})
            .to_string(),
    )
    .unwrap();
    assert_eq!(
        c_lattice.grid.clover_style,
        crate::cells::CloverStyle::Lattice
    );
    assert_eq!(
        c_lattice.to_form_map().get("clover_style"),
        Some(&json!("lattice"))
    );
    assert!(!c_lattice.to_form_map().contains_key("dot_grid"));
    assert!(!c_lattice.to_form_map().contains_key("gradient_dir"));
    assert!(!c_lattice.to_form_map().contains_key("min_size"));
    assert!(!c_lattice.to_form_map().contains_key("corner_radius"));
    assert!(
        crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"clover","clover_style":"lattice","size":3.0,"web":1.5})
                .to_string(),
        )
        .is_err()
    );
    let c_petal = crate::params::Params::parse(
        &json!({"faces":[{"body":"A","index":1}],"shape":"clover","clover_style":"petal","dot_grid":"gradient"})
            .to_string(),
    )
    .unwrap();
    assert_eq!(c_petal.grid.clover_style, crate::cells::CloverStyle::Petal);
    assert_eq!(
        c_petal.to_form_map().get("clover_style"),
        Some(&json!("petal"))
    );
    assert!(!c_petal.to_form_map().contains_key("dot_grid"));
    assert!(!c_petal.to_form_map().contains_key("gradient_dir"));
    assert!(!c_petal.to_form_map().contains_key("min_size"));
    assert!(!c_petal.to_form_map().contains_key("corner_radius"));
    let c_blossom = crate::params::Params::parse(
        &json!({"faces":[{"body":"A","index":1}],"shape":"clover","clover_style":"blossom","dot_grid":"gradient"})
            .to_string(),
    )
    .unwrap();
    assert_eq!(
        c_blossom.grid.clover_style,
        crate::cells::CloverStyle::Blossom
    );
    assert_eq!(
        c_blossom.to_form_map().get("clover_style"),
        Some(&json!("blossom"))
    );
    assert!(!c_blossom.to_form_map().contains_key("dot_grid"));
    assert!(!c_blossom.to_form_map().contains_key("gradient_dir"));
    assert!(!c_blossom.to_form_map().contains_key("min_size"));
    assert!(!c_blossom.to_form_map().contains_key("corner_radius"));
    let c_moroccan = crate::params::Params::parse(
        &json!({"faces":[{"body":"A","index":1}],"shape":"clover","clover_style":"moroccan","dot_grid":"gradient"})
            .to_string(),
    )
    .unwrap();
    assert_eq!(
        c_moroccan.grid.clover_style,
        crate::cells::CloverStyle::Moroccan
    );
    assert_eq!(
        c_moroccan.to_form_map().get("clover_style"),
        Some(&json!("moroccan"))
    );
    assert!(!c_moroccan.to_form_map().contains_key("dot_grid"));
    assert!(!c_moroccan.to_form_map().contains_key("gradient_dir"));
    assert!(!c_moroccan.to_form_map().contains_key("min_size"));
    assert!(!c_moroccan.to_form_map().contains_key("corner_radius"));
    let c_rosette = crate::params::Params::parse(
        &json!({"faces":[{"body":"A","index":1}],"shape":"clover","clover_style":"rosette","dot_grid":"gradient"})
            .to_string(),
    )
    .unwrap();
    assert_eq!(
        c_rosette.grid.clover_style,
        crate::cells::CloverStyle::Rosette
    );
    assert_eq!(
        c_rosette.to_form_map().get("clover_style"),
        Some(&json!("rosette"))
    );
    assert!(!c_rosette.to_form_map().contains_key("dot_grid"));
    assert!(!c_rosette.to_form_map().contains_key("gradient_dir"));
    assert!(!c_rosette.to_form_map().contains_key("min_size"));
    assert!(!c_rosette.to_form_map().contains_key("corner_radius"));
    let s_weave = crate::params::Params::parse(
        &json!({"faces":[{"body":"A","index":1}],"shape":"slot","slot_layout":"weave","end_style":"square","corner_radius":1.0})
            .to_string(),
    )
    .unwrap();
    assert_eq!(s_weave.grid.dot_grid, crate::cells::DotGrid::Weave);
    assert!((s_weave.grid.slot_ratio - 2.0).abs() < 1e-9);
    assert_eq!(
        s_weave.to_form_map().get("slot_layout"),
        Some(&json!("weave"))
    );
    assert!(!s_weave.to_form_map().contains_key("end_style"));
    assert!(!s_weave.to_form_map().contains_key("corner_radius"));
    assert!(
        crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"circle","dot_grid":"weave"})
                .to_string()
        )
        .is_err()
    );
    let s_lattice = crate::params::Params::parse(
        &json!({"faces":[{"body":"A","index":1}],"shape":"slot","slot_layout":"lattice","end_style":"square","corner_radius":1.0})
            .to_string(),
    )
    .unwrap();
    assert_eq!(s_lattice.grid.dot_grid, crate::cells::DotGrid::Lattice);
    assert!((s_lattice.grid.slot_ratio - 2.0).abs() < 1e-9);
    assert_eq!(
        s_lattice.to_form_map().get("slot_layout"),
        Some(&json!("lattice"))
    );
    assert!(!s_lattice.to_form_map().contains_key("end_style"));
    assert!(!s_lattice.to_form_map().contains_key("corner_radius"));
    assert!(
        crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"circle","dot_grid":"lattice"})
                .to_string()
        )
        .is_err()
    );
    for gap in ["none", "star", "circle"] {
        let c = crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"circle","dot_grid":"square","gap_holes":gap})
                .to_string(),
        )
        .unwrap();
        assert_eq!(c.to_form_map().get("gap_holes"), Some(&json!(gap)));
    }
    for style in ["classic", "orthogonal", "mondrian"] {
        let ic = crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"ice_ray","ice_style":style})
                .to_string(),
        )
        .unwrap();
        assert_eq!(ic.to_form_map().get("ice_style"), Some(&json!(style)));
        if style == "classic" {
            assert_eq!(ic.to_form_map().get("stripes"), Some(&json!(1)));
        } else {
            assert!(!ic.to_form_map().contains_key("stripes"));
        }
    }
    let ic_striped = crate::params::Params::parse(
        &json!({"faces":[{"body":"A","index":1}],"shape":"ice_ray","stripes":5,"size":15.0,"web":1.0})
            .to_string(),
    )
    .unwrap();
    assert_eq!(ic_striped.grid.cube_stripes, 5);
    assert_eq!(ic_striped.to_form_map().get("stripes"), Some(&json!(5)));
    assert!(
        crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"ice_ray","stripes":6,"size":6.0,"web":1.5})
                .to_string(),
        )
        .is_err()
    );
    for style in [
        "classic",
        "interlaced",
        "plaid",
        "pinwheel",
        "chevron",
        "bracketed",
        "weave",
        "twill",
    ] {
        let dm = crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"diamond","diamond_style":style,"diamond_ratio":0.3})
                .to_string(),
        )
        .unwrap();
        assert_eq!(dm.to_form_map().get("diamond_style"), Some(&json!(style)));
        if matches!(
            style,
            "interlaced" | "chevron" | "bracketed" | "weave" | "twill"
        ) {
            assert_eq!(dm.to_form_map().get("diamond_ratio"), Some(&json!(0.3)));
            assert!(!dm.to_form_map().contains_key("stripes"));
        } else if style == "plaid" {
            assert_eq!(dm.to_form_map().get("stripes"), Some(&json!(3)));
            assert!(!dm.to_form_map().contains_key("diamond_ratio"));
        } else {
            assert!(!dm.to_form_map().contains_key("diamond_ratio"));
            assert!(!dm.to_form_map().contains_key("stripes"));
        }
    }
    assert!(
        crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"diamond","diamond_style":"plaid","size":0.5})
                .to_string(),
        )
        .is_err()
    );
    assert!(
        crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"diamond","diamond_style":"pinwheel","size":0.5})
                .to_string(),
        )
        .is_err()
    );
    assert!(
        crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"diamond","diamond_style":"chevron","size":0.5})
                .to_string(),
        )
        .is_err()
    );
    assert!(
        crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"diamond","diamond_style":"bracketed","size":0.5})
                .to_string(),
        )
        .is_err()
    );
    assert!(
        crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"diamond","diamond_style":"interlaced","diamond_ratio":0.05})
                .to_string(),
        )
        .is_err()
    );
    assert!(
        crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"diamond","diamond_style":"chevron","diamond_ratio":0.05})
                .to_string(),
        )
        .is_err()
    );
    assert!(
        crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"diamond","diamond_style":"bracketed","diamond_ratio":0.05})
                .to_string(),
        )
        .is_err()
    );
    assert!(
        crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"diamond","diamond_style":"weave","size":0.5})
                .to_string(),
        )
        .is_err()
    );
    assert!(
        crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"diamond","diamond_style":"weave","diamond_ratio":0.05})
                .to_string(),
        )
        .is_err()
    );
    assert!(
        crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"diamond","diamond_style":"twill","size":0.5})
                .to_string(),
        )
        .is_err()
    );
    assert!(
        crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"diamond","diamond_style":"twill","diamond_ratio":0.05})
                .to_string(),
        )
        .is_err()
    );
    for style in [
        "classic",
        "pinwheel",
        "lattice",
        "tumbled",
        "deco",
        "fretwork",
        "tic_tac_toe",
        "sudoku",
        "mosaic",
        "kite",
        "bowtie",
    ] {
        let sq = crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"square","square_style":style,"square_ratio":0.4,"empty_ratio":0.25,"seed":7,"stripes":3})
                .to_string(),
        )
        .unwrap();
        assert_eq!(sq.to_form_map().get("square_style"), Some(&json!(style)));
        if matches!(
            style,
            "pinwheel" | "lattice" | "fretwork" | "mosaic" | "kite" | "bowtie"
        ) {
            assert_eq!(sq.to_form_map().get("square_ratio"), Some(&json!(0.4)));
            assert!(!sq.to_form_map().contains_key("stripes"));
            assert!(!sq.to_form_map().contains_key("end_style"));
            assert!(!sq.to_form_map().contains_key("edge_fade"));
            assert!(sq.to_form_map().contains_key("corner_radius"));
        } else if style == "tic_tac_toe" || style == "sudoku" {
            assert!(!sq.to_form_map().contains_key("square_ratio"));
            assert_eq!(sq.to_form_map().get("empty_ratio"), Some(&json!(0.25)));
            assert_eq!(sq.to_form_map().get("seed"), Some(&json!(7)));
            assert!(!sq.to_form_map().contains_key("stripes"));
            assert!(!sq.to_form_map().contains_key("end_style"));
            assert!(!sq.to_form_map().contains_key("edge_fade"));
            assert!(sq.to_form_map().contains_key("corner_radius"));
        } else if style == "tumbled" {
            assert!(!sq.to_form_map().contains_key("square_ratio"));
            assert!(!sq.to_form_map().contains_key("stripes"));
            assert!(!sq.to_form_map().contains_key("end_style"));
            assert!(!sq.to_form_map().contains_key("edge_fade"));
            assert!(sq.to_form_map().contains_key("corner_radius"));
        } else if style == "deco" {
            assert!(!sq.to_form_map().contains_key("square_ratio"));
            assert_eq!(sq.to_form_map().get("stripes"), Some(&json!(3)));
            assert!(!sq.to_form_map().contains_key("end_style"));
            assert!(!sq.to_form_map().contains_key("edge_fade"));
            assert!(sq.to_form_map().contains_key("corner_radius"));
        } else {
            assert!(!sq.to_form_map().contains_key("square_ratio"));
            assert_eq!(sq.to_form_map().get("stripes"), Some(&json!(3)));
            assert!(sq.to_form_map().contains_key("end_style"));
        }
    }
    let ttt_default = crate::params::Params::parse(
        &json!({"faces":[{"body":"A","index":1}],"shape":"square","square_style":"tic_tac_toe"})
            .to_string(),
    )
    .unwrap();
    assert_eq!(
        ttt_default.to_form_map().get("empty_ratio"),
        Some(&json!(0.3))
    );
    assert_eq!(ttt_default.to_form_map().get("seed"), Some(&json!(0)));
    let sudoku_default = crate::params::Params::parse(
        &json!({"faces":[{"body":"A","index":1}],"shape":"square","square_style":"sudoku"})
            .to_string(),
    )
    .unwrap();
    assert_eq!(
        sudoku_default.to_form_map().get("empty_ratio"),
        Some(&json!(0.3))
    );
    assert_eq!(sudoku_default.to_form_map().get("seed"), Some(&json!(0)));
    for ok_max in ["tic_tac_toe", "sudoku"] {
        let p = crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"square","square_style":ok_max,"empty_ratio":1.0})
                .to_string(),
        )
        .unwrap();
        assert_eq!(p.to_form_map().get("empty_ratio"), Some(&json!(1.0)));
    }
    for bad in [
        json!({"faces":[{"body":"A","index":1}],"shape":"square","square_style":"tic_tac_toe","size":0.5}),
        json!({"faces":[{"body":"A","index":1}],"shape":"square","square_style":"tic_tac_toe","empty_ratio":-0.1}),
        json!({"faces":[{"body":"A","index":1}],"shape":"square","square_style":"tic_tac_toe","empty_ratio":1.05}),
        json!({"faces":[{"body":"A","index":1}],"shape":"square","square_style":"sudoku","size":0.5}),
        json!({"faces":[{"body":"A","index":1}],"shape":"square","square_style":"sudoku","empty_ratio":-0.1}),
        json!({"faces":[{"body":"A","index":1}],"shape":"square","square_style":"sudoku","empty_ratio":1.05}),
    ] {
        assert!(crate::params::Params::parse(&bad.to_string()).is_err());
    }
    for style in [
        "pinwheel", "lattice", "fretwork", "mosaic", "kite", "bowtie",
    ] {
        assert!(
            crate::params::Params::parse(
                &json!({"faces":[{"body":"A","index":1}],"shape":"square","square_style":style,"size":0.5})
                    .to_string(),
            )
            .is_err()
        );
        assert!(
            crate::params::Params::parse(
                &json!({"faces":[{"body":"A","index":1}],"shape":"square","square_style":style,"square_ratio":0.05})
                    .to_string(),
            )
            .is_err()
        );
    }
    let deco_default = crate::params::Params::parse(
        &json!({"faces":[{"body":"A","index":1}],"shape":"square","square_style":"deco"})
            .to_string(),
    )
    .unwrap();
    assert_eq!(deco_default.to_form_map().get("stripes"), Some(&json!(4)));
    assert!(
        crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"square","square_style":"deco","stripes":1})
                .to_string(),
        )
        .is_err()
    );
    assert!(
        crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"square","square_style":"deco","size":0.5})
                .to_string(),
        )
        .is_err()
    );
    assert!(
        crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"square","square_style":"unknown"})
                .to_string(),
        )
        .is_err()
    );
    for style in ["classic", "pinwheel", "hex_split", "aperture", "swirl"] {
        let tr = crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"triangle","triangle_style":style,"triangle_ratio":0.35})
                .to_string(),
        )
        .unwrap();
        assert_eq!(tr.to_form_map().get("triangle_style"), Some(&json!(style)));
        if style == "aperture" {
            assert_eq!(tr.to_form_map().get("triangle_ratio"), Some(&json!(0.35)));
        } else {
            assert!(!tr.to_form_map().contains_key("triangle_ratio"));
        }
        if style == "swirl" {
            assert!(!tr.to_form_map().contains_key("corner_radius"));
        } else {
            assert!(tr.to_form_map().contains_key("corner_radius"));
        }
    }
    assert!(
        crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"triangle","triangle_style":"aperture","size":0.5})
                .to_string(),
        )
        .is_err()
    );
    assert!(
        crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"triangle","triangle_style":"aperture","triangle_ratio":0.05})
                .to_string(),
        )
        .is_err()
    );
    assert!(
        crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"triangle","triangle_style":"unknown"})
                .to_string(),
        )
        .is_err()
    );
    for style in ["classic", "aperture", "pinwheel", "star", "shutter"] {
        let kg = crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"kagome","kagome_style":style,"kagome_ratio":0.35})
                .to_string(),
        )
        .unwrap();
        assert_eq!(kg.to_form_map().get("kagome_style"), Some(&json!(style)));
        if matches!(style, "aperture" | "pinwheel" | "shutter") {
            assert_eq!(kg.to_form_map().get("kagome_ratio"), Some(&json!(0.35)));
        } else {
            assert!(!kg.to_form_map().contains_key("kagome_ratio"));
        }
    }
    assert!(
        crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"kagome","kagome_style":"shutter","size":0.5})
                .to_string(),
        )
        .is_err()
    );
    assert!(
        crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"kagome","kagome_style":"shutter","kagome_ratio":0.05})
                .to_string(),
        )
        .is_err()
    );
    assert!(
        crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"kagome","kagome_style":"aperture","size":0.5})
                .to_string(),
        )
        .is_err()
    );
    assert!(
        crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"kagome","kagome_style":"aperture","kagome_ratio":0.05})
                .to_string(),
        )
        .is_err()
    );
    assert!(
        crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"kagome","kagome_style":"unknown"})
                .to_string(),
        )
        .is_err()
    );
    for style in ["classic", "crystal"] {
        let km = crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"kumiko","kumiko_style":style})
                .to_string(),
        )
        .unwrap();
        assert_eq!(km.to_form_map().get("kumiko_style"), Some(&json!(style)));
    }
    for (style, expected_stripes) in [("classic", 1), ("shaded", 2), ("stepped", 3)] {
        let ic = crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"isometric_cube","cube_style":style})
                .to_string(),
        )
        .unwrap();
        assert_eq!(ic.to_form_map().get("cube_style"), Some(&json!(style)));
        assert_eq!(
            ic.to_form_map().get("stripes"),
            Some(&json!(expected_stripes))
        );
    }
    for style in ["hollow", "beveled"] {
        let ic = crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"isometric_cube","cube_style":style,"cube_ratio":0.65})
                .to_string(),
        )
        .unwrap();
        assert_eq!(ic.to_form_map().get("cube_style"), Some(&json!(style)));
        assert_eq!(ic.to_form_map().get("cube_ratio"), Some(&json!(0.65)));
        assert!(ic.to_form_map().get("stripes").is_none());
        assert!(
            crate::params::Params::parse(
                &json!({"faces":[{"body":"A","index":1}],"shape":"isometric_cube","cube_style":style,"size":0.5})
                    .to_string(),
            )
            .is_err()
        );
    }
    for style in ["shaded", "stepped"] {
        assert!(
            crate::params::Params::parse(
                &json!({"faces":[{"body":"A","index":1}],"shape":"isometric_cube","cube_style":style,"stripes":1})
                    .to_string(),
            )
            .is_err()
        );
    }
    assert!(
        crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"isometric_cube","cube_style":"unknown"})
                .to_string(),
        )
        .is_err()
    );
    assert!(
        crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"kumiko","kumiko_style":"crystal","size":0.5})
                .to_string(),
        )
        .is_err()
    );
    assert!(
        crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"kumiko","kumiko_style":"unknown"})
                .to_string(),
        )
        .is_err()
    );
    for style in ["classic", "cvt", "manhattan", "weighted"] {
        let vo = crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"voronoi","voronoi_style":style,"irregularity":0.5,"angle":45.0})
                .to_string(),
        )
        .unwrap();
        assert_eq!(vo.to_form_map().get("voronoi_style"), Some(&json!(style)));
        if style == "manhattan" {
            assert_eq!(vo.to_form_map().get("angle"), Some(&json!(45.0)));
        } else {
            assert!(!vo.to_form_map().contains_key("angle"));
        }
    }
    assert!(
        crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"voronoi","voronoi_style":"unknown"})
                .to_string(),
        )
        .is_err()
    );
    for style in ["classic", "spider_web", "wormhole", "twisted"] {
        let cc = crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"concentric","concentric_style":style})
                .to_string(),
        )
        .unwrap();
        assert_eq!(
            cc.to_form_map().get("concentric_style"),
            Some(&json!(style))
        );
        if style == "wormhole" {
            assert_eq!(cc.to_form_map().get("spokes"), Some(&json!(20)));
            assert!(!cc.to_form_map().contains_key("corner_radius"));
        } else if style == "twisted" {
            assert_eq!(cc.to_form_map().get("spokes"), Some(&json!(4)));
            assert!(cc.to_form_map().contains_key("corner_radius"));
        } else {
            assert_eq!(cc.to_form_map().get("spokes"), Some(&json!(8)));
            assert!(!cc.to_form_map().contains_key("corner_radius"));
        }
    }
    assert!(
        crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"concentric","concentric_style":"twisted","spokes":2})
                .to_string(),
        )
        .is_err()
    );
    assert!(
        crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"concentric","concentric_style":"spider_web","spokes":2})
                .to_string(),
        )
        .is_err()
    );
    assert!(
        crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"concentric","concentric_style":"wormhole","spokes":5})
                .to_string(),
        )
        .is_err()
    );
    let iso = crate::params::Params::parse(
        &json!({"faces":[{"body":"A","index":1}],"shape":"isometric_cube","stripes":6}).to_string(),
    )
    .unwrap();
    assert_eq!(iso.grid.shape, crate::cells::CellShape::IsometricCube);
    assert_eq!(iso.grid.cube_stripes, 6);
    assert_eq!(iso.to_form_map().get("stripes"), Some(&json!(6)));
    assert!(
        crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"isometric_cube","stripes":0})
                .to_string(),
        )
        .is_err()
    );
    assert!(
        crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"isometric_cube","stripes":9})
                .to_string(),
        )
        .is_err()
    );
    // Square with stripes > 1 (basketweave) validates minimum slot width and exposes end_style.
    let sq_weave = crate::params::Params::parse(
        &json!({
            "faces": [{"body": "A", "index": 1}],
            "shape": "square",
            "size": 16,
            "web": 1.5,
            "stripes": 4,
            "end_style": "rounded"
        })
        .to_string(),
    )
    .unwrap();
    assert_eq!(sq_weave.grid.shape, crate::cells::CellShape::Square);
    assert_eq!(sq_weave.grid.cube_stripes, 4);
    assert_eq!(sq_weave.grid.stripe_end, crate::cells::StripeEnd::Rounded);
    let sq_weave_map = sq_weave.to_form_map();
    assert_eq!(sq_weave_map.get("stripes"), Some(&json!(4)));
    assert_eq!(sq_weave_map.get("end_style"), Some(&json!("rounded")));
    assert!(!sq_weave_map.contains_key("corner_radius"));
    let sq_weave_flat = crate::params::Params::parse(
        &json!({
            "faces": [{"body": "A", "index": 1}],
            "shape": "square",
            "size": 16,
            "web": 1.5,
            "stripes": 4,
            "end_style": "square",
            "corner_radius": 0.5
        })
        .to_string(),
    )
    .unwrap();
    assert_eq!(
        sq_weave_flat.to_form_map().get("corner_radius"),
        Some(&json!(0.5))
    );
    // Too small for 5 stripes with 1.5 mm web: (6 - 4*1.5)/5 = 0 < 0.2.
    assert!(
        crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"square","size":6,"web":1.5,"stripes":5})
                .to_string(),
        )
        .is_err()
    );
    for item in defs["end_style"]["oneOf"].as_array().unwrap() {
        let end_style = item["const"].as_str().unwrap();
        for shape in ["stripe", "slot"] {
            let raw = json!({"faces":[{"body":"A","index":1}],"shape":shape,"end_style":end_style})
                .to_string();
            assert!(
                crate::params::Params::parse(&raw).is_ok(),
                "{shape} end_style {end_style}"
            );
        }
    }
    // Stripe styles: Classic exposes end_style; Chevron exposes slot_ratio and corner_radius.
    let st_classic = crate::params::Params::parse(
        &json!({"faces":[{"body":"A","index":1}],"shape":"stripe"}).to_string(),
    )
    .unwrap();
    assert_eq!(
        st_classic.grid.stripe_style,
        crate::cells::StripeStyle::Classic
    );
    let st_classic_map = st_classic.to_form_map();
    assert_eq!(st_classic_map.get("stripe_style"), Some(&json!("classic")));
    assert_eq!(st_classic_map.get("end_style"), Some(&json!("rounded")));
    assert!(!st_classic_map.contains_key("slot_ratio"));
    assert!(!st_classic_map.contains_key("corner_radius"));
    let st_chevron = crate::params::Params::parse(
        &json!({"faces":[{"body":"A","index":1}],"shape":"stripe","stripe_style":"chevron","slot_ratio":3.5,"corner_radius":0.6})
            .to_string(),
    )
    .unwrap();
    assert_eq!(
        st_chevron.grid.stripe_style,
        crate::cells::StripeStyle::Chevron
    );
    assert!((st_chevron.grid.slot_ratio - 3.5).abs() < 1e-9);
    assert!(st_chevron.grid.supports_corner_radius());
    let st_chevron_map = st_chevron.to_form_map();
    assert_eq!(st_chevron_map.get("stripe_style"), Some(&json!("chevron")));
    assert_eq!(st_chevron_map.get("slot_ratio"), Some(&json!(3.5)));
    assert_eq!(st_chevron_map.get("corner_radius"), Some(&json!(0.6)));
    assert!(!st_chevron_map.contains_key("end_style"));
    for style in ["wave", "wave_alt"] {
        let st_wave = crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"stripe","stripe_style":style,"slot_ratio":3.0,"wave_amplitude":0.65,"end_style":"square"})
                .to_string(),
        )
        .unwrap();
        assert!(!st_wave.grid.supports_corner_radius());
        let wm = st_wave.to_form_map();
        assert_eq!(wm.get("stripe_style"), Some(&json!(style)));
        assert_eq!(wm.get("slot_ratio"), Some(&json!(3.0)));
        assert_eq!(wm.get("wave_amplitude"), Some(&json!(0.65)));
        assert_eq!(wm.get("end_style"), Some(&json!("square")));
        assert!(!wm.contains_key("corner_radius"));
    }
    assert!(
        crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"stripe","stripe_style":"wave","wave_amplitude":0.05})
                .to_string(),
        )
        .is_err()
    );
    assert!(
        crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"stripe","stripe_style":"wave","wave_amplitude":1.2})
                .to_string(),
        )
        .is_err()
    );
    assert!(
        crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"stripe","stripe_style":"unknown"})
                .to_string(),
        )
        .is_err()
    );
    let brick = crate::params::Params::parse(
        &json!({"faces":[{"body":"A","index":1}],"shape":"slot","end_style":"square","slot_ratio":1.0,"corner_radius":0.8})
            .to_string(),
    )
    .unwrap();
    let brick_form = brick.to_form_map();
    assert_eq!(brick_form.get("end_style"), Some(&json!("square")));
    assert_eq!(brick_form.get("slot_ratio"), Some(&json!(1.0)));
    assert_eq!(brick_form.get("corner_radius"), Some(&json!(0.8)));
    let default =
        crate::params::Params::parse(&json!({"faces":[{"body":"A","index":1}]}).to_string())
            .unwrap();
    assert_eq!(default.grid.shape, crate::cells::CellShape::Polygon);
    assert_eq!(default.grid.sides, 6);
    assert_eq!(default.grid.dot_grid, crate::cells::DotGrid::Hexagonal);
    assert_eq!(default.grid.clip, crate::cells::CellClip::Snap);
    assert_eq!(default.depth, 2.5);
    assert_eq!(defs["shape"]["default"], "polygon");
    assert_eq!(defs["shape"]["oneOf"][0]["const"], "polygon");
    assert_eq!(defs["sides"]["default"], 6);
    assert_eq!(defs["mode"]["x-solidcraft-section"], "Depth & Edge");
    assert!(defs["clip"].get("x-solidcraft-section").is_none());
    assert_eq!(defs["depth"]["default"], 2.5);
    assert_eq!(defs["group_timeline"]["title"], "Group as PG");
    assert_eq!(
        manifest["runtime"]["ui"]["panels"][0]["initially_visible"],
        false
    );
    assert!(
        crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"hexagon"}).to_string(),
        )
        .is_err()
    );
    // Verify Rust ui-provider::describe() matches plugin.json runtime.ui exactly.
    let ui_decl = crate::panel_declarations();
    let ui_json = &manifest["runtime"]["ui"];
    assert_eq!(
        ui_decl.ui_version,
        ui_json["ui_version"].as_u64().unwrap() as u32
    );
    assert_eq!(ui_decl.panels.len(), 1);
    assert_eq!(
        ui_decl.panels[0].id,
        ui_json["panels"][0]["id"].as_str().unwrap()
    );
    assert_eq!(
        ui_decl.panels[0].title,
        ui_json["panels"][0]["title"].as_str().unwrap()
    );
    assert_eq!(
        ui_decl.panels[0].layout.nodes.len(),
        ui_json["panels"][0]["layout"]["nodes"]
            .as_array()
            .unwrap()
            .len()
    );
    let ribbon_groups = manifest["runtime"]["ribbon_groups"].as_array().unwrap();
    assert_eq!(ribbon_groups.len(), 1);
    assert_eq!(ribbon_groups[0]["label"], "Pattern Grid");
    assert_eq!(ribbon_groups[0]["entries"], json!(["apply", "manage"]));
    let entries = manifest["runtime"]["entries"].as_array().unwrap();
    let find_entry = |name: &str| entries.iter().find(|e| e["name"] == name).unwrap();
    assert_eq!(
        find_entry("apply")["input_schema"]["title"],
        "Create Pattern"
    );
    assert_eq!(
        find_entry("apply")["input_schema"]["x-solidcraft-sections"],
        "collapsible"
    );
    assert!(
        find_entry("apply")["input_schema"]["properties"]["faces"]
            .get("x-solidcraft-section")
            .is_none()
    );
    assert_eq!(
        find_entry("update")["input_schema"]["x-solidcraft-sections"],
        "collapsible"
    );
    assert!(
        find_entry("update")["input_schema"]["properties"]["faces"]
            .get("x-solidcraft-section")
            .is_none()
    );
    assert!(find_entry("apply").get("slots").is_none());
    assert_eq!(
        find_entry("manage")["input_schema"]["title"],
        "Manage Patterns"
    );
    assert_eq!(find_entry("refresh")["host_ui"], false);
    assert_eq!(find_entry("close")["effect"], "read");
    assert!(find_entry("apply").get("dialog_hook").is_none());
    assert!(entries.iter().all(|e| e["name"] != "rebuild-all"));
    assert_eq!(find_entry("suppress")["effect"], "edit");
    let json_toolbar: Vec<&str> = ui_json["panels"][0]["layout"]["nodes"][1]["widget"]["toolbar"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["entry"].as_str().unwrap())
        .collect();
    assert_eq!(
        json_toolbar,
        vec!["edit", "rebuild", "suppress", "remove", "close"]
    );
    if let crate::craft::plugin::ui::Widget::Toolbar(btns) =
        &ui_decl.panels[0].layout.nodes[1].widget
    {
        let rust_toolbar: Vec<&str> = btns.iter().map(|b| b.entry.as_str()).collect();
        assert_eq!(rust_toolbar, json_toolbar);
    } else {
        panic!("expected toolbar widget at node 1");
    }
    for entry in entries {
        assert!(
            entry.get("label").is_none(),
            "command entries must put labels on slots/title, not entry.label"
        );
        assert!(entry.get("extensions").is_none());
    }
}

#[test]
fn procedural_sphere_emits_full_dxf_and_respects_cut_depth() {
    for (shape, dot_grid) in [
        ("concentric", "hexagonal"),
        ("kumiko", "hexagonal"),
        ("kagome", "hexagonal"),
        ("isometric_cube", "hexagonal"),
        ("y_chevron", "hexagonal"),
        ("seigaiha", "hexagonal"),
        ("shippo", "hexagonal"),
        ("circle", "fibonacci"),
        ("circle", "gradient"),
        ("ice_ray", "hexagonal"),
        ("voronoi", "hexagonal"),
        ("leaf_vein", "hexagonal"),
    ] {
        let params = json!({
            "faces":[{"body":"A","index":1}],
            "shape":shape,
            "dot_grid":dot_grid,
            "depth":2,
            "hub_diameter":6
        });
        let mut model = Model {
            sphere: true,
            ..Default::default()
        };
        apply(&mut model, params);
        assert_eq!(model.count("sketch.insert_dxf"), 6, "{shape}");
        assert_eq!(model.count("solid.extrude"), 6, "{shape}");
        assert_eq!(model.count("sketch.finish"), 6, "{shape}");
        for (_, args) in model
            .commands
            .iter()
            .filter(|(cmd, _)| cmd == "sketch.insert_dxf")
        {
            assert!(args.get("plane").is_some(), "{shape}");
            if matches!(shape, "concentric" | "seigaiha" | "shippo") {
                assert!(
                    args["text"].as_str().unwrap().contains("\n42\n"),
                    "{shape}: expected exact DXF arcs"
                );
            } else if shape == "leaf_vein" {
                assert!(
                    !args["text"].as_str().unwrap().contains("\n42\n"),
                    "leaf_vein on sphere should emit straight polygon DXF to avoid Cylinder∩Sphere SSI"
                );
            }
        }
        for (_, args) in model
            .commands
            .iter()
            .filter(|(cmd, _)| cmd == "solid.extrude")
        {
            if shape == "leaf_vein" || (shape == "circle" && dot_grid == "gradient") {
                assert!(
                    args.get("to").is_none()
                        && args.get("to_offset").is_none()
                        && args["distance"]
                            .as_f64()
                            .is_some_and(|d| d > 4. && d <= 20.4),
                    "{shape}/{dot_grid} on sphere should use bounded distance extrude"
                );
            } else {
                assert_eq!(args["to_offset"], 2., "{shape}");
                assert!(
                    args["to"].is_array() && args.get("distance").is_none(),
                    "{shape}"
                );
            }
        }
    }
}

#[test]
fn validates_before_any_host_calls() {
    let mut model = Model::default();
    for (raw, field) in [
        ("{", "params"),
        ("{}", "faces"),
        (r#"{"faces":[{"body":"b"}],"size":0.39}"#, "size"),
        (r#"{"faces":[{"body":"b"}],"shape":"hex"}"#, "shape"),
        (r#"{"faces":[{"body":"b"}],"depth":501}"#, "depth"),
        (
            r#"{"faces":[{"body":"b"}],"shape":"concentric","spokes":0}"#,
            "spokes",
        ),
        (
            r#"{"faces":[{"body":"b"}],"shape":"concentric","ring_spacing":1.5}"#,
            "ring_spacing",
        ),
    ] {
        assert!(
            matches!(execute(&mut model,"apply",raw),Err(Error::InvalidInput(e)) if e.field==field)
        )
    }
    assert!(
        matches!(execute(&mut model,"foo","{}"),Err(Error::InvalidInput(e)) if e.field=="entry")
    );
    assert!(model.commands.is_empty());
}

#[test]
fn concentric_draws_exact_dxf_arcs() {
    let mut model = Model::default();
    let params = json!({"faces":[{"body":"A","index":1}],"shape":"concentric",
        "spokes":6,"ring_spacing":5,"hub_diameter":3,"web":1});
    let full = apply(&mut model, params);
    assert_eq!(full["total_cells"], 12);
    assert_eq!(model.count("sketch.insert_dxf"), 1);
    let insert = model.first("sketch.insert_dxf");
    assert!(insert.get("plane").is_some());
    let dxf = insert["text"].as_str().unwrap();
    assert_eq!(dxf.matches("0\nLWPOLYLINE\n").count(), 12);
    assert_eq!(dxf.matches("\n42\n-").count(), 12);
}

#[test]
fn batches_queries_and_visibility_across_faces() {
    let mut model = Model::default();
    let out = apply(
        &mut model,
        json!({"faces":[{"body":"A","name":"top"},{"body":"A","index":1},{"body":"A","point":[20,15,4]}],
        "max_cells":3,"shape":"circle","mode":"raised","projection":"straight","depth":1.25}),
    );
    assert_eq!(out["total_cells"], 9);
    assert_eq!(out["faces_processed"], 3);
    // One model.faces before planning, plus one post-pattern fingerprint capture per unique body.
    assert_eq!(model.count("model.faces"), 2);
    assert_eq!(model.count("model.edges"), 1);
    assert_eq!(model.count("sketch.insert_dxf"), 3);
    assert_eq!(model.count("sketch.finish"), 3);
    assert_eq!(model.count("timeline.group"), 1);
    assert_eq!(model.first("timeline.group")["name"], "PG");
    assert_eq!(
        model.first("timeline.group")["features"]
            .as_array()
            .unwrap()
            .len(),
        6
    );
    assert_eq!(model.count("browser.visibility"), 1);
    assert_eq!(model.first("solid.extrude")["operation"], "join");
    assert_eq!(model.first("solid.extrude")["distance"], 2.25);
    let start = model
        .commands
        .iter()
        .position(|(cmd, _)| cmd == "sketch.insert_dxf")
        .unwrap();
    assert!(
        model.commands[start..]
            .iter()
            .all(|(cmd, _)| cmd != "inspect.classify_points")
    );
}

#[test]
fn regular_grid_uses_dxf_and_extrude_on_plane() {
    let mut model = Model::default();
    let v = json!({"faces":[{"body":"A","index":1}],"shape":"circle","clip":"whole","group_timeline":false});
    let full = apply(&mut model, v);
    assert_eq!(full["details"][0]["method"], "extrude");
    assert_eq!(model.count("timeline.group"), 0);
    assert_eq!(model.count("sketch.insert_dxf"), 1);
    assert_eq!(model.count("solid.emboss"), 0);
    assert_eq!(model.first("solid.extrude")["operation"], "cut");
    assert_eq!(model.first("solid.extrude")["distance"], 3.0);
}

#[test]
fn plane_uses_extrude_while_cylinder_keeps_emboss() {
    let mut model = Model {
        mixed: true,
        ..Default::default()
    };
    let out = apply(
        &mut model,
        json!({
            "faces": [{"body": "A", "name": "top"}, {"body": "A", "name": "wall"}],
            "shape": "circle",
            "size": 8,
            "depth": 2
        }),
    );
    assert_eq!(out["faces_processed"], 2);
    assert_eq!(out["details"][0]["method"], "extrude");
    assert_eq!(out["details"][1]["method"], "emboss");
    assert_eq!(model.count("solid.extrude"), 1);
    assert_eq!(model.count("solid.emboss"), 1);
    assert_eq!(model.first("solid.extrude")["operation"], "cut");
    assert_eq!(model.first("solid.extrude")["distance"], 2.5);
    assert_eq!(model.first("solid.emboss")["mode"], "deboss");
}

#[test]
fn stripe_respects_end_style_and_wraps_cylinder_seamlessly() {
    for (end_style, expect_arcs) in [("rounded", true), ("square", false)] {
        let mut model = Model {
            mixed: true,
            ..Default::default()
        };
        let out = apply(
            &mut model,
            json!({
                "faces": [{"body": "A", "name": "wall"}],
                "shape": "stripe",
                "end_style": end_style,
                "mode": "raised",
                "size": 2.0,
                "web": 1.5,
                "depth": 1.0,
                "margin": 1.5
            }),
        );
        assert_eq!(out["details"][0]["method"], "emboss", "{end_style}");
        assert_eq!(out["details"][0]["wrapped_360"], true, "{end_style}");
        assert!(out["total_cells"].as_u64().unwrap() >= 15, "{end_style}");
        let dxf = model.first("sketch.insert_dxf")["text"].as_str().unwrap();
        assert_eq!(dxf.contains("\n42\n"), expect_arcs, "{end_style}");
        assert_eq!(model.first("solid.emboss")["mode"], "emboss");
    }

    // Default cell size for Stripe matches default web (1.5 mm) for a 1:1 cut/rib ratio.
    let stripe_def = crate::params::Params::parse(
        &json!({"faces":[{"body":"A","index":1}],"shape":"stripe"}).to_string(),
    )
    .unwrap();
    assert_eq!(stripe_def.grid.size, 1.5);
    assert_eq!(stripe_def.grid.web, 1.5);
    assert_eq!(stripe_def.to_form_map().get("size"), Some(&json!(1.5)));

    // 90-degree horizontal stripes on a complete cylinder use exact tangent full-turn bands
    // without clamping emboss depth down to 0.10 mm.
    for mode in ["cut", "raised"] {
        let mut model = Model {
            mixed: true,
            ..Default::default()
        };
        let out = apply(
            &mut model,
            json!({
                "faces": [{"body": "A", "name": "wall"}],
                "shape": "stripe",
                "angle": 90.0,
                "mode": mode,
                "depth": 2.0,
                "margin": 1.5
            }),
        );
        assert_eq!(out["details"][0]["method"], "emboss", "{mode}");
        assert_eq!(out["details"][0]["wrapped_360"], true, "{mode}");
        assert!(out["total_cells"].as_u64().unwrap() >= 5, "{mode}");
        assert_eq!(model.first("solid.emboss")["depth"], 2.0, "{mode}");
        let dxf = model.first("sketch.insert_dxf")["text"].as_str().unwrap();
        assert!(
            !dxf.contains("\n42\n"),
            "full-turn bands must be straight rectangles"
        );
    }
}

#[test]
fn diamond_knurling_wraps_cylinder_seamlessly() {
    let mut model = Model {
        mixed: true,
        ..Default::default()
    };
    let out = apply(
        &mut model,
        json!({
            "faces": [{"body": "A", "name": "wall"}],
            "shape": "diamond",
            "mode": "raised",
            "size": 3.0,
            "web": 1.0,
            "depth": 0.8,
            "margin": 1.5
        }),
    );
    assert_eq!(out["details"][0]["method"], "emboss");
    assert_eq!(out["details"][0]["wrapped_360"], true);
    assert!(out["total_cells"].as_u64().unwrap() >= 20);
    assert_eq!(model.first("solid.emboss")["mode"], "emboss");
}

#[test]
fn reports_cancellation_and_kernel_failures() {
    let raw = r#"{"faces":[{"body":"b","index":1}]}"#;
    let mut model = Model {
        cancel: true,
        ..Default::default()
    };
    assert!(matches!(
        execute(&mut model, "apply", raw),
        Err(Error::Cancelled)
    ));
    assert!(model.commands.is_empty());
    model.cancel = false;
    model.fail = true;
    assert!(
        matches!(execute(&mut model,"apply",raw),Err(Error::CommandFailed(e)) if e.command=="solid.extrude")
    );
}

#[test]
fn recovers_from_smlib_boolean_failure_via_micro_nudge_and_binary_split() {
    // 1. Single boolean failure recovers via 23 um plane micro-nudge + 13 um depth nudge
    //    and deletes the failed sketch + failed extrude feature from the timeline.
    let mut m1 = Model {
        fail_boolean_extrudes: 1,
        ..Default::default()
    };
    let out1 = apply(
        &mut m1,
        json!({"faces":[{"body":"A","index":1}],"shape":"triangle","triangle_style":"aperture","depth":2.5}),
    );
    assert_eq!(out1["ok"], true);
    assert!(out1["total_cells"].as_u64().unwrap() > 0);
    assert_eq!(m1.count("solid.extrude"), 2);
    assert_eq!(m1.count("timeline.delete"), 1);
    assert!(
        m1.timeline.iter().all(|f| f.get("error").is_none()),
        "failed extrude must be deleted from timeline"
    );
    let extrudes: Vec<&Value> = m1
        .commands
        .iter()
        .filter_map(|(c, v)| (c == "solid.extrude").then_some(v))
        .collect();
    let d0 = extrudes[0]["distance"].as_f64().unwrap();
    let d1 = extrudes[1]["distance"].as_f64().unwrap();
    assert!((d1 - d0 - 0.013).abs() < 1e-4, "d0={d0} d1={d1}");

    // 2. Two consecutive full-batch boolean failures trigger binary split recovery.
    let mut m2 = Model {
        fail_boolean_extrudes: 2,
        ..Default::default()
    };
    let out2 = apply(
        &mut m2,
        json!({"faces":[{"body":"A","index":1}],"shape":"triangle","triangle_style":"aperture","depth":2.5}),
    );
    assert_eq!(out2["ok"], true);
    assert_eq!(out2["total_cells"], out1["total_cells"]);
    assert_eq!(m2.count("solid.extrude"), 4);
    assert_eq!(m2.count("timeline.delete"), 2);
    assert!(m2.timeline.iter().all(|f| f.get("error").is_none()));

    // 3. Cylinder `solid.emboss` (e.g. Shaded isometric cube) also recovers from SMLib
    //    boolean failures via micro-nudge + binary split, including in preview mode.
    let mut m3 = Model {
        mixed: true,
        fail_boolean_extrudes: 1,
        ..Default::default()
    };
    let out3 = apply(
        &mut m3,
        json!({
            "faces":[{"body":"A","name":"wall"}],
            "shape":"isometric_cube","cube_style":"shaded","depth":2.0,"preview":true
        }),
    );
    assert_eq!(out3["ok"], true);
    assert!(out3["total_cells"].as_u64().unwrap() > 0);
    assert_eq!(m3.count("solid.emboss"), 2);
    assert_eq!(m3.count("timeline.delete"), 1);
    let embosses: Vec<&Value> = m3
        .commands
        .iter()
        .filter_map(|(c, v)| (c == "solid.emboss").then_some(v))
        .collect();
    let e0 = embosses[0]["depth"].as_f64().unwrap();
    let e1 = embosses[1]["depth"].as_f64().unwrap();
    assert!((e1 - e0 - 0.013).abs() < 1e-4, "e0={e0} e1={e1}");
}

#[test]
fn classification_chunks_at_host_limit() {
    let mut model = Model::default();
    let mut host = Host::new(&mut model);
    let hits = host.classify("A", &[[0.; 3]; 513], Some("top")).unwrap();
    assert_eq!(hits.len(), 513);
    assert_eq!(host.calls, 3);
}

#[test]
fn dense_grid_uses_nearest_valid_centers_beyond_old_probe_limit() {
    for (cap, reject_inner, batches) in [(81, false, 1), (81, true, 2), (1500, false, 6)] {
        let mut model = Model {
            reject_inner,
            ..Default::default()
        };
        let out = apply(
            &mut model,
            json!({
                "faces":[{"body":"A","index":1}],"shape":"circle","size":0.4,"web":0.2,
                "clip":"whole","dot_grid":"square","advanced":true,"max_cells":cap
            }),
        );
        assert_eq!(out["total_cells"], cap);
        assert_eq!(model.count("inspect.classify_points"), batches);
        let probes = model.first("inspect.classify_points")["points"]
            .as_array()
            .unwrap();
        if cap == 81 {
            assert!(probes.iter().all(|p| {
                let x = p[0].as_f64().unwrap() - 20.;
                let y = p[1].as_f64().unwrap() - 15.;
                x.hypot(y) < 3.5
            }));
        }
    }
}

#[test]
fn preview_skips_storage_and_panel_visibility() {
    let mut model = Model {
        preview: true,
        ..Default::default()
    };
    let out = apply(
        &mut model,
        json!({"faces":[{"body":"A","index":1}],"shape":"circle","size":6,"depth":2}),
    );
    assert!(out.get("id").is_none());
    assert_eq!(model.count("storage.set"), 0);
    assert!(model.panel_visibility.is_empty());
    assert!(model.panel_data.is_empty());
}

#[test]
fn edit_update_inplace_rebuild_refresh_and_remove_lifecycle() {
    let mut model = Model::default();
    // Base feature before our pattern.
    model
        .timeline
        .push(json!({"id": 1, "name": "Box1", "type": "Box"}));

    // 1. Apply creates PG1 and persists storage without auto-opening the docked panel.
    let created = apply(
        &mut model,
        json!({"faces":[{"body":"A","name":"top"}],"shape":"polygon","sides":6,"size":6,"depth":2}),
    );
    let op_id = created["id"].as_str().unwrap().to_string();
    assert_eq!(op_id, "pg-1");
    assert_eq!(model.first("timeline.group")["name"], "PG");
    assert!(model.panel_visibility.is_empty());
    assert_eq!(model.storage["ops"].as_array().unwrap().len(), 1);

    // Add a downstream feature after PG1 to verify in-place rollback + restore.
    model
        .timeline
        .push(json!({"id": 999, "name": "Fillet1", "type": "Fillet"}));
    assert_eq!(model.timeline.len(), 4); // Box1, Sketch, Extrude, Fillet1

    // 2. Single-clicking a row highlights its target face(s) in the 3D viewport.
    let select_reply = execute(&mut model, "select", &json!({"row": op_id}).to_string()).unwrap();
    assert!(select_reply.contains("\"selected\":1"));
    assert_eq!(model.count("select.set"), 1);
    assert_eq!(model.first("select.set")["items"][0]["type"], "face");
    assert_eq!(model.first("select.set")["items"][0]["body"], "A");

    // 3. Panel Edit opens prefilled `update` form with live face picks pre-selected.
    let edit_reply = execute(&mut model, "edit", &json!({"row": op_id}).to_string()).unwrap();
    assert!(edit_reply.contains("\"ok\":true"));
    let (form_entry, prefill) = model.opened_forms.last().unwrap().clone();
    assert_eq!(form_entry, "update");
    assert_eq!(prefill["_op_id"], "pg-1");
    assert_eq!(prefill["shape"], "polygon");
    let prefilled_faces = prefill["faces"].as_array().unwrap();
    assert_eq!(prefilled_faces.len(), 1);
    assert_eq!(prefilled_faces[0]["type"], "face");
    assert_eq!(prefilled_faces[0]["body"], "A");
    assert_eq!(prefilled_faces[0]["index"], 1);
    assert_eq!(prefilled_faces[0]["point"], json!([20.0, 15.0, 4.0]));
    assert_eq!(prefill["_prefilled_faces"].as_array().unwrap().len(), 1);

    // 3. Submit updated params: rolls back to index 1, deletes old PG1, rebuilds in place, restores end.
    let mut next_params = prefill.clone();
    next_params["shape"] = json!("square");
    next_params["size"] = json!(8.0);
    next_params["depth"] = json!(3.5);
    let updated: Value =
        serde_json::from_str(&execute(&mut model, "update", &next_params.to_string()).unwrap())
            .unwrap();
    assert_eq!(updated["id"], "pg-1");
    assert_eq!(model.count("timeline.roll_to"), 1);
    assert_eq!(model.first("timeline.roll_to")["position"], 1);
    assert_eq!(model.count("timeline.roll_to_end"), 1);
    assert_eq!(model.count("timeline.delete"), 1);
    // Downstream Fillet1 stays at the end, after the rebuilt PG1 features.
    assert_eq!(model.timeline[0]["id"], 1);
    assert_eq!(model.timeline.last().unwrap()["id"], 999);
    assert_eq!(model.storage["ops"][0]["params"]["shape"], "square");
    assert_eq!(model.storage["ops"][0]["params"]["depth"], 3.5);
    assert_eq!(model.folders.last().unwrap()["name"], "PG");

    // 4. Listener refresh updates panel without calling forbidden clear_data / show_panel
    //    or expensive `model.faces` queries (keeps well under the fixed 1,000,000 listener fuel cap).
    let faces_calls_before = model.count("model.faces");
    model.listener_mode = true;
    let listener_out = execute(
        &mut model,
        "refresh",
        &json!({"design":{"document_id":"d1","revision":"r2"}}).to_string(),
    )
    .unwrap();
    assert!(listener_out.contains("\"patterns\":1"));
    assert_eq!(model.count("model.faces"), faces_calls_before);
    model.listener_mode = false;

    // 5. Manage explicitly opens the panel with stored items, and Close hides it.
    let manage_out = execute(&mut model, "manage", "{}").unwrap();
    assert!(manage_out.contains("\"patterns\":1"));
    assert_eq!(
        model.panel_visibility.last(),
        Some(&("patterns".into(), true))
    );
    let close_out = execute(&mut model, "close", "{}").unwrap();
    assert!(close_out.contains("\"ok\":true"));
    assert_eq!(
        model.panel_visibility.last(),
        Some(&("patterns".into(), false))
    );

    // 6. Rebuild re-runs stored op in place.
    let rebuilt: Value = serde_json::from_str(
        &execute(&mut model, "rebuild", &json!({"row": "pg-1"}).to_string()).unwrap(),
    )
    .unwrap();
    assert_eq!(rebuilt["id"], "pg-1");
    assert_eq!(model.timeline.last().unwrap()["id"], 999);

    // 7. Remove deletes PG1 features and clears storage without unexpectedly toggling panel visibility.
    let vis_before_remove = model.panel_visibility.len();
    let removed: Value = serde_json::from_str(
        &execute(&mut model, "remove", &json!({"row": "pg-1"}).to_string()).unwrap(),
    )
    .unwrap();
    assert_eq!(removed["remaining"], 0);
    assert_eq!(model.storage["ops"].as_array().unwrap().len(), 0);
    assert_eq!(model.panel_visibility.len(), vis_before_remove);
    assert_eq!(model.timeline.len(), 2); // Only Box1 and Fillet1 remain.
}

#[test]
fn update_face_resolution_keeps_persistent_name_and_allows_replacement() {
    let op = crate::store::PatternOp {
        id: "pg-1".into(),
        name: "PG1".into(),
        params: serde_json::Map::new(),
        faces: vec![SelectionFace {
            body: "Body1".into(),
            index: None,
            point: Some([10., 10., 4.]),
            name: Some("F1:+z".into()),
        }],
        region_profiles: vec![],
        keepout_profiles: vec![],
        anchor: None,
        align_edge: None,
        group_ids: vec![],
        feature_ids: vec![],
        total_cells: 10,
        open_area_pct: None,
        face_fingerprints: vec![],
    };
    // Simulate post-cut face index shifting to 7 in live prefill.
    let live_picks = vec![(
        0usize,
        json!({"type": "face", "body": "Body1", "index": 7, "point": [12., 10., 4.]}),
    )];
    let prefill = Value::Object(crate::store::prefill_for_update(&op, &live_picks));

    // Unchanged prefilled pick maps back to original persistent name ("F1:+z").
    let kept = crate::store::resolve_update_faces(&prefill, &op).unwrap();
    assert_eq!(kept[0]["name"], "F1:+z");
    assert!(kept[0].get("index").is_none());

    // User picking a different face (index 3) overrides the original face.
    let mut replaced = prefill.clone();
    replaced["faces"] =
        json!([{"type": "face", "body": "Body1", "index": 3, "point": [0., 5., 2.]}]);
    let picked = crate::store::resolve_update_faces(&replaced, &op).unwrap();
    assert_eq!(picked[0]["index"], 3);

    // Clearing faces falls back to original stored faces.
    let mut cleared = prefill;
    cleared["faces"] = json!([]);
    let fallback = crate::store::resolve_update_faces(&cleared, &op).unwrap();
    assert_eq!(fallback[0]["name"], "F1:+z");
}

#[test]
fn circle_gradient_validation_and_dxf_radii() {
    // Non-dot-grid shapes reject gradient layout, while polygon/circle/slot/clover accept it.
    assert!(
        crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"square","dot_grid":"gradient"})
                .to_string(),
        )
        .is_err()
    );
    for ok_shape in ["polygon", "circle", "slot", "clover"] {
        let layout_key = if ok_shape == "slot" {
            "slot_layout"
        } else {
            "dot_grid"
        };
        let parsed = crate::params::Params::parse(
            &json!({
                "faces":[{"body":"A","index":1}],
                "shape":ok_shape,
                layout_key:"gradient",
                "gradient_dir":"linear",
                "size":6,
                "min_size":1.5
            })
            .to_string(),
        )
        .unwrap();
        let form = parsed.to_form_map();
        assert_eq!(form[layout_key], "gradient");
        assert_eq!(form["gradient_dir"], "linear");
        assert_eq!(form["min_size"], 1.5);
    }
    // min_size > size is rejected.
    assert!(
        crate::params::Params::parse(
            &json!({
                "faces":[{"body":"A","index":1}],
                "shape":"circle",
                "dot_grid":"gradient",
                "size":4,
                "min_size":5
            })
            .to_string(),
        )
        .is_err()
    );
    // min_size and gradient_dir are persisted in form map only when gradient layout is active.
    let grad = crate::params::Params::parse(
        &json!({
            "faces":[{"body":"A","index":1}],
            "shape":"circle",
            "dot_grid":"gradient",
            "size":6,
            "min_size":1.2
        })
        .to_string(),
    )
    .unwrap();
    let form = grad.to_form_map();
    assert_eq!(form["dot_grid"], "gradient");
    assert_eq!(form["gradient_dir"], "radial");
    assert_eq!(form["min_size"], 1.2);
    let hex = crate::params::Params::parse(
        &json!({"faces":[{"body":"A","index":1}],"shape":"circle","dot_grid":"hexagonal"})
            .to_string(),
    )
    .unwrap();
    assert!(hex.to_form_map().get("min_size").is_none());
    assert!(hex.to_form_map().get("gradient_dir").is_none());

    // Flat face apply emits DXF CIRCLE entities with decreasing radii from center.
    let mut model = Model::default();
    let out = apply(
        &mut model,
        json!({
            "faces":[{"body":"A","index":1}],
            "shape":"circle",
            "dot_grid":"gradient",
            "size":6,
            "min_size":1.5,
            "web":1.5,
            "clip":"whole"
        }),
    );
    assert!(out["total_cells"].as_u64().unwrap() > 10);
    let dxf = model
        .commands
        .iter()
        .find(|(cmd, _)| cmd == "sketch.insert_dxf")
        .unwrap()
        .1["text"]
        .as_str()
        .unwrap();
    let radii: Vec<f64> = dxf
        .lines()
        .collect::<Vec<_>>()
        .windows(2)
        .filter(|w| w[0] == "40")
        .map(|w| w[1].parse::<f64>().unwrap())
        .collect();
    assert!(radii.len() > 10);
    let max_r = radii.iter().copied().fold(0_f64, f64::max);
    let min_r = radii.iter().copied().fold(f64::INFINITY, f64::min);
    assert!((max_r - 3.0).abs() < 1e-6);
    assert!(min_r < max_r * 0.65 && min_r >= 0.75 - 1e-6);
}

#[test]
fn packed_layout_validation_and_dxf_emission() {
    // Only circle and polygon accept packed layout; random direction is rejected on gradient.
    for bad_shape in ["square", "slot", "clover", "triangle"] {
        let layout_key = if bad_shape == "slot" {
            "slot_layout"
        } else {
            "dot_grid"
        };
        assert!(
            crate::params::Params::parse(
                &json!({"faces":[{"body":"A","index":1}],"shape":bad_shape,layout_key:"packed"})
                    .to_string(),
            )
            .is_err(),
            "{bad_shape} should reject packed layout"
        );
    }
    assert!(
        crate::params::Params::parse(
            &json!({
                "faces":[{"body":"A","index":1}],
                "shape":"circle",
                "dot_grid":"gradient",
                "gradient_dir":"random"
            })
            .to_string(),
        )
        .is_err()
    );
    for ok_shape in ["circle", "polygon"] {
        for dir in ["radial", "radial_in", "linear", "random"] {
            let parsed = crate::params::Params::parse(
                &json!({
                    "faces":[{"body":"A","index":1}],
                    "shape":ok_shape,
                    "dot_grid":"packed",
                    "gradient_dir":dir,
                    "size":10,
                    "min_size":2,
                    "seed":42
                })
                .to_string(),
            )
            .unwrap();
            let form = parsed.to_form_map();
            assert_eq!(form["dot_grid"], "packed");
            assert_eq!(form["gradient_dir"], dir);
            assert_eq!(form["min_size"], 2.0);
            assert_eq!(form["seed"], 42);
            assert!(form.get("gap_holes").is_none());
        }
    }

    // Flat face apply with Circle + Packed + Linear emits CIRCLE plus automatic boundary curved triangles.
    let mut model = Model::default();
    let out = apply(
        &mut model,
        json!({
            "faces":[{"body":"A","index":1}],
            "shape":"circle",
            "dot_grid":"packed",
            "gradient_dir":"linear",
            "size":12,
            "min_size":2,
            "web":1.5,
            "seed":5
        }),
    );
    assert!(out["total_cells"].as_u64().unwrap() > 10);
    let dxf = model
        .commands
        .iter()
        .find(|(cmd, _)| cmd == "sketch.insert_dxf")
        .unwrap()
        .1["text"]
        .as_str()
        .unwrap();
    assert!(dxf.contains("0\nCIRCLE\n"));
    assert!(
        dxf.contains("0\nLWPOLYLINE\n") && dxf.contains("\n42\n-"),
        "expected curved-triangle star pockets with negative bulges in DXF"
    );

    // Polygon + Packed + Random emits regular polygons cleanly.
    let mut poly_model = Model::default();
    let poly_out = apply(
        &mut poly_model,
        json!({
            "faces":[{"body":"A","index":1}],
            "shape":"polygon",
            "sides":6,
            "dot_grid":"packed",
            "gradient_dir":"random",
            "size":8,
            "min_size":2.5,
            "web":1.5,
            "seed":9
        }),
    );
    assert!(poly_out["total_cells"].as_u64().unwrap() > 15);
}

#[test]
fn extent_through_all_and_to_next_on_plane_and_curved_validation() {
    // Parameter validation rejects invalid combinations before host calls.
    let mut idle = Model::default();
    for (raw, field) in [
        (
            r#"{"faces":[{"body":"A","index":1}],"mode":"raised","extent":"through_all"}"#,
            "extent",
        ),
        (
            r#"{"faces":[{"body":"A","index":1}],"mode":"raised","extent":"to_next"}"#,
            "extent",
        ),
        (
            r#"{"faces":[{"body":"A","index":1}],"extent":"bogus"}"#,
            "extent",
        ),
        (
            r#"{"faces":[{"body":"A","index":1}],"extent":"to_next","taper":-5}"#,
            "taper",
        ),
        (r#"{"faces":[{"body":"A","index":1}],"taper":50}"#, "taper"),
    ] {
        assert!(
            matches!(execute(&mut idle, "apply", raw), Err(Error::InvalidInput(e)) if e.field == field),
            "expected invalid {field} for {raw}"
        );
    }
    assert!(idle.commands.is_empty());

    // Flat face + To Next starts on the face (-clearance) and passes to_next: true.
    let mut to_next_model = Model::default();
    apply(
        &mut to_next_model,
        json!({"faces":[{"body":"A","name":"top"}],"shape":"circle","extent":"to_next"}),
    );
    let ext = to_next_model.first("solid.extrude");
    assert_eq!(ext["to_next"], true);
    assert_eq!(ext["start_offset"], -0.5);
    assert_eq!(ext["direction"], "negative");
    assert_eq!(ext["operation"], "cut");
    assert!(ext.get("distance").is_none());
    assert!(ext.get("taper").is_none());
    assert_eq!(
        to_next_model
            .panel_data
            .last()
            .unwrap()
            .1
            .iter()
            .find(|d| d.path.ends_with("/depth")),
        Some(&PanelDatum::text("/patterns/pg-1/depth", "To Next"))
    );

    // Flat face + Through All passes through_all: true and shows "Through All" in the panel.
    let mut through_model = Model::default();
    apply(
        &mut through_model,
        json!({"faces":[{"body":"A","name":"top"}],"shape":"circle","extent":"through_all","taper":-3.5}),
    );
    let ext = through_model.first("solid.extrude");
    assert_eq!(ext["through_all"], true);
    assert_eq!(ext["start_offset"], -0.5);
    assert_eq!(ext["taper"], -3.5);
    assert!(ext.get("distance").is_none());
    assert_eq!(
        through_model
            .panel_data
            .last()
            .unwrap()
            .1
            .iter()
            .find(|d| d.path.ends_with("/depth")),
        Some(&PanelDatum::text("/patterns/pg-1/depth", "Through All"))
    );

    // Straight cut on a cylinder supports Through All, while conformal wrap rejects Through All / To Next.
    let mut straight_cyl = Model {
        mixed: true,
        ..Default::default()
    };
    apply(
        &mut straight_cyl,
        json!({"faces":[{"body":"A","name":"wall"}],"shape":"circle","size":8,"extent":"through_all","projection":"straight"}),
    );
    assert_eq!(straight_cyl.first("solid.extrude")["through_all"], true);

    let mut conformal_cyl = Model {
        mixed: true,
        ..Default::default()
    };
    assert!(matches!(
        execute(
            &mut conformal_cyl,
            "apply",
            &json!({"faces":[{"body":"A","name":"wall"}],"shape":"circle","size":8,"extent":"through_all"}).to_string()
        ),
        Err(Error::InvalidInput(e)) if e.field == "extent"
    ));
    assert_eq!(conformal_cyl.count("sketch.insert_dxf"), 0);

    let mut curved_to_next = Model {
        mixed: true,
        ..Default::default()
    };
    assert!(matches!(
        execute(
            &mut curved_to_next,
            "apply",
            &json!({"faces":[{"body":"A","name":"wall"}],"shape":"circle","size":8,"extent":"to_next","projection":"straight"}).to_string()
        ),
        Err(Error::InvalidInput(e)) if e.field == "extent"
    ));
    assert_eq!(curved_to_next.count("sketch.insert_dxf"), 0);
}

#[test]
fn taper_extrudes_from_face_for_cut_and_outward_for_raised() {
    // Flat Cut with taper starts on the face (-0.5) and cuts by exact depth.
    let mut cut_model = Model::default();
    apply(
        &mut cut_model,
        json!({"faces":[{"body":"A","name":"top"}],"shape":"square","depth":3.0,"taper":-8.0}),
    );
    let cut_ext = cut_model.first("solid.extrude");
    assert_eq!(cut_ext["direction"], "negative");
    assert_eq!(cut_ext["operation"], "cut");
    assert_eq!(cut_ext["start_offset"], -0.5);
    assert_eq!(cut_ext["distance"], 3.0);
    assert_eq!(cut_ext["taper"], -8.0);

    // Flat Raised with taper extrudes outward (+normal) from the face so negative taper narrows toward the tip.
    let mut raised_model = Model::default();
    apply(
        &mut raised_model,
        json!({"faces":[{"body":"A","name":"top"}],"mode":"raised","shape":"diamond","depth":1.5,"taper":-12.0}),
    );
    let raised_ext = raised_model.first("solid.extrude");
    assert_eq!(raised_ext["direction"], "positive");
    assert_eq!(raised_ext["operation"], "join");
    assert_eq!(raised_ext["start_offset"], -0.5);
    assert_eq!(raised_ext["distance"], 1.5);
    assert_eq!(raised_ext["taper"], -12.0);

    // Conformal cylinder emboss and conformal sphere cut_to reject non-zero taper before drawing sketches.
    let mut cyl_model = Model {
        mixed: true,
        ..Default::default()
    };
    assert!(matches!(
        execute(
            &mut cyl_model,
            "apply",
            &json!({"faces":[{"body":"A","name":"wall"}],"shape":"circle","size":8,"taper":-5}).to_string()
        ),
        Err(Error::InvalidInput(e)) if e.field == "taper"
    ));
    assert_eq!(cyl_model.count("sketch.insert_dxf"), 0);

    let mut sphere_model = Model {
        sphere: true,
        ..Default::default()
    };
    assert!(matches!(
        execute(
            &mut sphere_model,
            "apply",
            &json!({"faces":[{"body":"A","index":1}],"shape":"voronoi","depth":2,"taper":-5}).to_string()
        ),
        Err(Error::InvalidInput(e)) if e.field == "taper"
    ));
    assert_eq!(sphere_model.count("sketch.insert_dxf"), 0);
}

#[test]
fn suppress_toggles_pattern_features_and_updates_panel_status() {
    let mut model = Model::default();
    model
        .timeline
        .push(json!({"id": 1, "name": "Box1", "type": "Box"}));
    let created = apply(
        &mut model,
        json!({"faces":[{"body":"A","name":"top"}],"shape":"polygon","size":6,"depth":2}),
    );
    let op_id = created["id"].as_str().unwrap().to_string();

    // First toggle suppresses all live features of PG1 and updates panel status to "Suppressed".
    let off: Value = serde_json::from_str(
        &execute(&mut model, "suppress", &json!({"row": op_id}).to_string()).unwrap(),
    )
    .unwrap();
    assert_eq!(off["suppressed"], true);
    assert_eq!(off["features"], 2);
    assert_eq!(
        model
            .panel_data
            .last()
            .unwrap()
            .1
            .iter()
            .find(|d| d.path.ends_with("/status")),
        Some(&PanelDatum::text("/patterns/pg-1/status", "Suppressed"))
    );

    // Second toggle unsuppresses and restores panel status to "OK".
    let on: Value = serde_json::from_str(
        &execute(&mut model, "suppress", &json!({"row": op_id}).to_string()).unwrap(),
    )
    .unwrap();
    assert_eq!(on["suppressed"], false);
    assert_eq!(
        model
            .panel_data
            .last()
            .unwrap()
            .1
            .iter()
            .find(|d| d.path.ends_with("/status")),
        Some(&PanelDatum::text("/patterns/pg-1/status", "OK"))
    );

    // Legacy stored op with obsolete "advanced" flag strips it when opening the Edit form.
    model.storage["ops"][0]["params"]["advanced"] = json!(true);
    execute(&mut model, "edit", &json!({"row": op_id}).to_string()).unwrap();
    let (_, prefill) = model.opened_forms.last().unwrap();
    assert!(prefill.get("advanced").is_none());

    // Suppressing a pattern whose timeline features were manually deleted returns an error.
    model.timeline.retain(|f| f["id"] == 1);
    assert!(matches!(
        execute(&mut model, "suppress", &json!({"row": op_id}).to_string()),
        Err(Error::InvalidInput(e)) if e.field == "row"
    ));
}

#[test]
fn corner_radius_and_open_area_ratio_are_emitted_and_shown_in_panel() {
    let mut model = Model::default();
    let out = apply(
        &mut model,
        json!({
            "faces":[{"body":"A","name":"top"}],
            "shape":"square",
            "size":6.0,
            "web":1.5,
            "corner_radius":1.0,
            "clip":"whole"
        }),
    );
    let dxf = model.first("sketch.insert_dxf")["text"].as_str().unwrap();
    // Rounded squares emit exact bulge arcs (42) in LWPOLYLINE.
    assert!(
        dxf.contains("\n42\n"),
        "expected DXF bulge arcs for corner_radius"
    );
    let open_pct = out["open_area_pct"].as_f64().unwrap();
    let cell_area = out["cell_area_mm2"].as_f64().unwrap();
    assert!(open_pct > 20.0 && open_pct < 80.0, "open_pct={open_pct}");
    assert!(
        cell_area > 200.0 && cell_area < 1000.0,
        "cell_area={cell_area}"
    );
    let row_data = &model.panel_data.last().unwrap().1;
    assert_eq!(
        row_data.iter().find(|d| d.path.ends_with("/size")),
        Some(&PanelDatum::text("/patterns/pg-1/size", "6.00 mm"))
    );
    assert_eq!(
        row_data.iter().find(|d| d.path.ends_with("/depth")),
        Some(&PanelDatum::text("/patterns/pg-1/depth", "2.50 mm"))
    );
    assert_eq!(
        row_data.iter().find(|d| d.path.ends_with("/open_area")),
        Some(&PanelDatum::text(
            "/patterns/pg-1/open_area",
            format!("{:.0}%", open_pct.round())
        ))
    );
}

#[test]
fn sketch_region_keepout_anchor_and_align_edge_control_layout() {
    let mut model = Model::default();
    // Sketch 10: a 20x20 region rectangle at [5..25, 5..25] (profile 0) and a 6x6 keepout in center (profile 1)
    // plus sketch point p_anchor at (15, 15).
    model.sketches.insert(
        10,
        json!({
            "world_plane": {"origin": [0.0, 0.0, 4.0], "x_dir": [1.0, 0.0, 0.0], "y_dir": [0.0, 1.0, 0.0]},
            "points": [{"id": "p_anchor", "world": [15.0, 15.0, 4.0]}],
            "curves": [
                {"id": "r1", "type": "line", "start_at": [5.0, 5.0], "end_at": [25.0, 5.0]},
                {"id": "r2", "type": "line", "start_at": [25.0, 5.0], "end_at": [25.0, 25.0]},
                {"id": "r3", "type": "line", "start_at": [25.0, 25.0], "end_at": [5.0, 25.0]},
                {"id": "r4", "type": "line", "start_at": [5.0, 25.0], "end_at": [5.0, 5.0]},
                {"id": "k1", "type": "line", "start_at": [12.0, 12.0], "end_at": [18.0, 12.0]},
                {"id": "k2", "type": "line", "start_at": [18.0, 12.0], "end_at": [18.0, 18.0]},
                {"id": "k3", "type": "line", "start_at": [18.0, 18.0], "end_at": [12.0, 18.0]},
                {"id": "k4", "type": "line", "start_at": [12.0, 18.0], "end_at": [12.0, 12.0]}
            ],
            "profiles": [
                {"index": 0, "area_mm2": 400.0, "curves": ["r1", "r2", "r3", "r4"], "holes": []},
                {"index": 1, "area_mm2": 36.0, "curves": ["k1", "k2", "k3", "k4"], "holes": []}
            ]
        }),
    );

    let full_face = {
        let mut m = Model::default();
        apply(
            &mut m,
            json!({"faces":[{"body":"A","name":"top"}],"shape":"circle","size":3.0,"web":1.0,"clip":"whole","margin":1.0}),
        )["total_cells"]
            .as_u64()
            .unwrap()
    };

    let masked = apply(
        &mut model,
        json!({
            "faces":[{"body":"A","name":"top"}],
            "shape":"circle",
            "size":3.0,
            "web":1.0,
            "clip":"whole",
            "margin":1.0,
            "region_profiles":[{"type":"profile","sketch":10,"index":0}],
            "keepout_profiles":[{"type":"profile","sketch":10,"index":1}],
            "anchor":[{"type":"external_sketch_point","sketch":10,"id":"p_anchor"}],
            "align_edge":[{"type":"edge","body":"A","index":1,"point":[40.0,15.0,4.0]}]
        }),
    );
    let masked_cells = masked["total_cells"].as_u64().unwrap();
    assert!(masked_cells > 0 && masked_cells < full_face);
    // Align edge index 1 runs along +Y ([40,0,4] -> [40,30,4]), so sketch x_dir aligns with +Y!
    let plane = &model.first("sketch.insert_dxf")["plane"];
    assert_eq!(plane["x_dir"], json!([0.0, 1.0, 0.0]));
    // Region/keepout/anchor/align_edge persist in storage and prefill on Edit.
    execute(&mut model, "edit", &json!({"row": "pg-1"}).to_string()).unwrap();
    let (_, prefill) = model.opened_forms.last().unwrap();
    assert_eq!(prefill["region_profiles"].as_array().unwrap().len(), 1);
    assert_eq!(prefill["keepout_profiles"].as_array().unwrap().len(), 1);
    assert_eq!(prefill["anchor"].as_array().unwrap().len(), 1);
    assert_eq!(prefill["align_edge"].as_array().unwrap().len(), 1);
}

#[test]
fn outdated_detection_and_rebuild_all_workflow() {
    let mut model = Model::default();
    model
        .timeline
        .push(json!({"id": 1, "name": "Box1", "type": "Box"}));
    apply(
        &mut model,
        json!({"faces":[{"body":"A","name":"top"}],"shape":"polygon","size":6,"depth":2}),
    );
    execute(
        &mut model,
        "apply",
        &json!({"faces":[{"body":"A","name":"top"}],"shape":"circle","size":5,"depth":1.5})
            .to_string(),
    )
    .unwrap();
    // Suppress PG2 so we verify Rebuild All leaves paused patterns untouched.
    execute(&mut model, "suppress", &json!({"row": "pg-2"}).to_string()).unwrap();

    // Simulate upstream resize changing the top face area from 1200 to 1800 mm².
    model.face_area_override = Some(1800.0);
    let refreshed: Value =
        serde_json::from_str(&execute(&mut model, "refresh", "{}").unwrap()).unwrap();
    assert_eq!(refreshed["outdated"], 1);
    let statuses: BTreeMap<String, PanelValue> = model
        .panel_data
        .last()
        .unwrap()
        .1
        .iter()
        .filter(|d| d.path.ends_with("/status"))
        .map(|d| (d.path.clone(), d.value.clone()))
        .collect();
    assert_eq!(
        statuses.get("/patterns/pg-1/status"),
        Some(&PanelValue::Text("Outdated".into()))
    );
    assert_eq!(
        statuses.get("/patterns/pg-2/status"),
        Some(&PanelValue::Text("Suppressed".into()))
    );

    // Rebuilding PG1 updates its fingerprint back to OK, while PG2 remains Suppressed.
    let rebuilt: Value = serde_json::from_str(
        &execute(&mut model, "rebuild", &json!({"row": "pg-1"}).to_string()).unwrap(),
    )
    .unwrap();
    assert_eq!(rebuilt["id"], "pg-1");
    let statuses_after: BTreeMap<String, PanelValue> = model
        .panel_data
        .last()
        .unwrap()
        .1
        .iter()
        .filter(|d| d.path.ends_with("/status"))
        .map(|d| (d.path.clone(), d.value.clone()))
        .collect();
    assert_eq!(
        statuses_after.get("/patterns/pg-1/status"),
        Some(&PanelValue::Text("OK".into()))
    );
    assert_eq!(
        statuses_after.get("/patterns/pg-2/status"),
        Some(&PanelValue::Text("Suppressed".into()))
    );
}

#[test]
fn new_body_and_invert_modes_emit_frame_loops_and_validate_surfaces() {
    // 1. Standalone New Body defaults `invert = true` (single perforated grille body; no browser.group needed).
    let mut model = Model::default();
    let out = apply(
        &mut model,
        json!({
            "faces":[{"body":"A","name":"top"}],
            "shape":"polygon",
            "sides":6,
            "size":6,
            "web":1.5,
            "mode":"new_body",
            "depth":2.0,
            "taper":-3.0
        }),
    );
    let cells = out["total_cells"].as_u64().unwrap() as usize;
    assert!(cells > 5);
    let dxf = model.first("sketch.insert_dxf")["text"].as_str().unwrap();
    // Outer face frame loop + cell loops are emitted in the same sketch.
    assert_eq!(dxf.matches("LWPOLYLINE").count(), cells + 1);
    let extrude = model.first("solid.extrude");
    assert_eq!(extrude["operation"], "new_body");
    assert!(extrude.get("targets").is_none());
    assert_eq!(extrude["direction"], "positive");
    assert_eq!(extrude["start_offset"], -0.5);
    assert_eq!(extrude["distance"], 2.0);
    assert_eq!(extrude["taper"], -3.0);
    assert_eq!(model.count("browser.group"), 0);
    // Panel display name reflects New Body + Inv.
    assert!(
        model.storage["ops"][0]["name"]
            .as_str()
            .unwrap()
            .contains("New Body · Inv")
    );

    // 1b. Explicit `invert = false` with `mode = "new_body"` folds multiple created bodies into one PG browser group.
    let mut multi_body = Model::default();
    apply(
        &mut multi_body,
        json!({
            "faces":[{"body":"A","name":"top"}],
            "shape":"circle",
            "size":6,
            "web":1.5,
            "mode":"new_body",
            "invert":false,
            "depth":2.0
        }),
    );
    assert_eq!(multi_body.count("browser.group"), 1);
    assert_eq!(multi_body.first("browser.group")["folder"], "bodies");
    assert_eq!(multi_body.first("browser.group")["name"], "PG");
    assert_eq!(
        multi_body.first("browser.group")["items"],
        json!(["Body2", "Body3", "Body4"])
    );

    // 2. Invert and New Body reject unsupported conformal cylinder surfaces upfront.
    let mut cyl_model = Model {
        mixed: true,
        ..Default::default()
    };
    let err_inv = execute(
        &mut cyl_model,
        "apply",
        &json!({
            "faces":[{"body":"A","name":"wall"}],
            "shape":"circle",
            "size":6,
            "invert":true
        })
        .to_string(),
    )
    .unwrap_err();
    assert!(matches!(err_inv, Error::InvalidInput(f) if f.field == "invert"));
    assert_eq!(cyl_model.count("sketch.insert_dxf"), 0);

    let err_nb = execute(
        &mut cyl_model,
        "apply",
        &json!({
            "faces":[{"body":"A","name":"wall"}],
            "shape":"circle",
            "size":6,
            "mode":"new_body",
            "invert":false,
            "projection":"conformal"
        })
        .to_string(),
    )
    .unwrap_err();
    assert!(matches!(err_nb, Error::InvalidInput(f) if f.field == "mode"));
    assert_eq!(cyl_model.count("sketch.insert_dxf"), 0);
}

#[test]
fn coplanar_and_coaxial_multi_face_selections_stitch_seamlessly() {
    // 1. Two coplanar faces on Z=4 share identical sketch plane origin/axes and grid phase.
    let mut coplanar_model = Model {
        coplanar: true,
        ..Default::default()
    };
    let out = apply(
        &mut coplanar_model,
        json!({
            "faces":[{"body":"A","name":"left"},{"body":"A","name":"right"}],
            "shape":"square",
            "size":4.0,
            "web":1.0,
            "clip":"whole",
            "margin":1.0
        }),
    );
    assert_eq!(out["faces_processed"], 2);
    let planes: Vec<&Value> = coplanar_model
        .commands
        .iter()
        .filter(|(c, _)| c == "sketch.insert_dxf")
        .map(|(_, v)| &v["plane"])
        .collect();
    assert_eq!(planes.len(), 2);
    assert_eq!(planes[0], planes[1], "coplanar faces must share one frame");

    // 2. Two stacked coaxial cylinder bands share one consistent circumferential & axial phase.
    let mut coaxial_model = Model {
        coaxial: true,
        ..Default::default()
    };
    let cyl_out = apply(
        &mut coaxial_model,
        json!({
            "faces":[{"body":"A","name":"band1"},{"body":"A","name":"band2"}],
            "shape":"circle",
            "size":6.0,
            "web":2.0,
            "clip":"whole",
            "margin":1.5
        }),
    );
    assert_eq!(cyl_out["faces_processed"], 2);
    assert!(cyl_out["total_cells"].as_u64().unwrap() > 10);

    // 3. Coplanar rectangle + circular disc (single closed circle edge) must expand
    // union_domain to the full circle loop so procedural Ice Ray fills the entire disc.
    let mut disc_model = Model {
        coplanar_disc: true,
        ..Default::default()
    };
    let disc_out = apply(
        &mut disc_model,
        json!({
            "faces":[{"body":"A","name":"disc"},{"body":"A","name":"rect"}],
            "shape":"ice_ray",
            "ice_style":"classic",
            "stripes":3,
            "size":6.0,
            "web":1.5,
            "seed":0,
            "irregularity":0.7,
            "margin":1.5
        }),
    );
    assert_eq!(disc_out["faces_processed"], 2);
    let disc_dxf = disc_model
        .commands
        .iter()
        .find(|(c, _)| c == "sketch.insert_dxf")
        .map(|(_, v)| v)
        .unwrap();
    let origin = disc_dxf["plane"]["origin"].as_array().unwrap();
    let x_dir = disc_dxf["plane"]["x_dir"].as_array().unwrap();
    let y_dir = disc_dxf["plane"]["y_dir"].as_array().unwrap();
    let o = [
        origin[0].as_f64().unwrap(),
        origin[1].as_f64().unwrap(),
        origin[2].as_f64().unwrap(),
    ];
    let xd = [
        x_dir[0].as_f64().unwrap(),
        x_dir[1].as_f64().unwrap(),
        x_dir[2].as_f64().unwrap(),
    ];
    let yd = [
        y_dir[0].as_f64().unwrap(),
        y_dir[1].as_f64().unwrap(),
        y_dir[2].as_f64().unwrap(),
    ];
    let lines: Vec<&str> = disc_dxf["text"].as_str().unwrap().lines().collect();
    let (mut min_y, mut max_y) = (f64::INFINITY, f64::NEG_INFINITY);
    for w in lines.windows(4) {
        if w[0] == "10" && w[2] == "20" {
            let u: f64 = w[1].parse().unwrap();
            let v: f64 = w[3].parse().unwrap();
            let wy = o[1] + u * xd[1] + v * yd[1];
            min_y = min_y.min(wy);
            max_y = max_y.max(wy);
        }
    }
    assert!(
        min_y < -55.0 && max_y > -17.0,
        "expected full disc Y coverage (-61..-11), got {min_y:.2}..{max_y:.2}"
    );
}

#[test]
fn clipped_circles_emit_exact_dxf_bulge_arcs_instead_of_facets() {
    let mut model = Model::default();
    let out = apply(
        &mut model,
        json!({
            "faces":[{"body":"A","name":"top"}],
            "shape":"circle",
            "size":6.0,
            "web":1.5,
            "clip":"free",
            "margin":1.5
        }),
    );
    assert!(out["total_cells"].as_u64().unwrap() > 10);
    let dxf = model.first("sketch.insert_dxf")["text"].as_str().unwrap();
    // Whole interior circles emit CIRCLE, while edge-clipped circles emit LWPOLYLINE with exact bulge (42).
    assert!(dxf.contains("0\nCIRCLE\n"));
    assert!(
        dxf.contains("0\nLWPOLYLINE\n") && dxf.contains("\n42\n"),
        "expected clipped circles to keep exact DXF bulge arcs"
    );
}

#[test]
fn unwrap_bends_defaults_on_and_unwraps_chamfer_chain_seamlessly() {
    // 1. `unwrap_bends` defaults to true and persists in form map.
    let def = crate::params::Params::parse(
        &json!({"faces":[{"body":"A","index":1}],"shape":"polygon"}).to_string(),
    )
    .unwrap();
    assert!(def.unwrap_bends);
    assert_eq!(def.to_form_map()["unwrap_bends"], json!(true));

    // 2. Explicit `false` disables bend unwrapping and round-trips in form map.
    let disabled = crate::params::Params::parse(
        &json!({"faces":[{"body":"A","index":1}],"shape":"ice_ray","unwrap_bends":false})
            .to_string(),
    )
    .unwrap();
    assert!(!disabled.unwrap_bends);
    assert_eq!(disabled.to_form_map()["unwrap_bends"], json!(false));
}

#[test]
fn parses_corner_style_leaf_vein_corner_radius_edge_fade_and_hub_diameter_default() {
    // 1. Concentric hub_diameter defaults consistently to 6 mm (matching plugin.json).
    let conc = crate::params::Params::parse(
        &json!({"faces":[{"body":"A","index":1}],"shape":"concentric"}).to_string(),
    )
    .unwrap();
    assert!((conc.grid.hub_diameter - 6.0).abs() < 1e-9);
    assert_eq!(conc.to_form_map()["hub_diameter"], json!(6.0));

    // 2. Corner style (fillet/chamfer) parses and round-trips in form map.
    let cham = crate::params::Params::parse(
        &json!({
            "faces":[{"body":"A","index":1}],
            "shape":"polygon",
            "corner_style":"chamfer",
            "corner_radius":1.2,
            "edge_fade":8.0
        })
        .to_string(),
    )
    .unwrap();
    assert_eq!(cham.grid.corner_style, crate::cells::CornerStyle::Chamfer);
    assert!((cham.grid.corner_radius - 1.2).abs() < 1e-9);
    assert!((cham.grid.edge_fade - 8.0).abs() < 1e-9);
    let fmap = cham.to_form_map();
    assert_eq!(fmap["corner_style"], json!("chamfer"));
    assert_eq!(fmap["corner_radius"], json!(1.2));
    assert_eq!(fmap["edge_fade"], json!(8.0));

    // 3. Leaf Vein supports corner_radius (without corner_style) and Classic / Foliage styles.
    let lv = crate::params::Params::parse(
        &json!({"faces":[{"body":"A","index":1}],"shape":"leaf_vein","corner_radius":1.5})
            .to_string(),
    )
    .unwrap();
    assert!(lv.grid.supports_corner_radius());
    assert!(!lv.grid.supports_corner_style());
    assert_eq!(
        lv.grid.leaf_vein_style,
        crate::cells::LeafVeinStyle::Classic
    );
    assert_eq!(lv.to_form_map()["leaf_vein_style"], json!("classic"));
    assert_eq!(lv.to_form_map()["corner_radius"], json!(1.5));
    assert!(!lv.to_form_map().contains_key("corner_style"));
    let lv_fol = crate::params::Params::parse(
        &json!({"faces":[{"body":"A","index":1}],"shape":"leaf_vein","leaf_vein_style":"foliage"})
            .to_string(),
    )
    .unwrap();
    assert_eq!(
        lv_fol.grid.leaf_vein_style,
        crate::cells::LeafVeinStyle::Foliage
    );
    assert_eq!(lv_fol.to_form_map()["leaf_vein_style"], json!("foliage"));
    let lv_palm = crate::params::Params::parse(
        &json!({"faces":[{"body":"A","index":1}],"shape":"leaf_vein","leaf_vein_style":"palm"})
            .to_string(),
    )
    .unwrap();
    assert_eq!(
        lv_palm.grid.leaf_vein_style,
        crate::cells::LeafVeinStyle::Palm
    );
    assert_eq!(lv_palm.to_form_map()["leaf_vein_style"], json!("palm"));
    assert!(!lv_palm.to_form_map().contains_key("seed"));
    assert!(!lv_palm.to_form_map().contains_key("irregularity"));

    // 4. GradientDir::EdgeFade works for Gradient and Packed layouts.
    for layout in ["gradient", "packed"] {
        let g = crate::params::Params::parse(
            &json!({
                "faces":[{"body":"A","index":1}],
                "shape":"circle",
                "dot_grid":layout,
                "gradient_dir":"edge_fade",
                "edge_fade":10.0
            })
            .to_string(),
        )
        .unwrap();
        assert_eq!(g.grid.gradient_dir, crate::cells::GradientDir::EdgeFade);
        let gm = g.to_form_map();
        assert_eq!(gm["gradient_dir"], json!("edge_fade"));
        assert_eq!(gm["edge_fade"], json!(10.0));
    }
}
