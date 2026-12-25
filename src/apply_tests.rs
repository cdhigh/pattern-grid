use super::*;
use crate::host::Error;

#[derive(Default)]
struct Model {
    reject_inner: bool,
    sphere: bool,
    mixed: bool,
    cancel: bool,
    fail: bool,
    preview: bool,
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
        let result = match cmd {
            "model.faces" if self.mixed => json!({"faces":[
                {
                    "index":1,"name":"top","point":[20,15,4],"area":1200.,"surface_type":"plane",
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
                "index":1,"name":"top","point":[20,15,4],"area":1200.,"surface_type":"plane",
                "centroid":[20,15,4],"plane_normal":[0,0,1]
            }]}),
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
                json!({"results":vec![json!({"class":"on","normal":[0,0,1],"face":"top"});n]})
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
                json!({"feature":id,"name":"feature"})
            }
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
    assert!(commands.contains(&"plugin.preview"));
    assert!(commands.contains(&"storage.get"));
    assert!(commands.contains(&"storage.set"));
    assert!(!commands.contains(&"sketch.create"));
    let defs = &manifest["$defs"];
    for item in defs["shape"]["oneOf"].as_array().unwrap() {
        let shape = item["const"].as_str().unwrap();
        let raw = json!({"faces":[{"body":"A","index":1}],"shape":shape}).to_string();
        assert!(crate::params::Params::parse(&raw).is_ok(), "shape {shape}");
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
    assert_eq!(seigaiha.grid.clip, crate::cells::CellClip::Whole);
    for item in defs["end_style"]["oneOf"].as_array().unwrap() {
        let end_style = item["const"].as_str().unwrap();
        let raw = json!({"faces":[{"body":"A","index":1}],"shape":"stripe","end_style":end_style})
            .to_string();
        assert!(
            crate::params::Params::parse(&raw).is_ok(),
            "end_style {end_style}"
        );
    }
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
    assert_eq!(find_entry("apply")["input_schema"]["title"], "Create Pattern");
    assert!(find_entry("apply").get("slots").is_none());
    assert_eq!(find_entry("manage")["input_schema"]["title"], "Manage Patterns");
    assert_eq!(find_entry("refresh")["host_ui"], false);
    assert_eq!(find_entry("close")["effect"], "read");
    let json_toolbar: Vec<&str> = ui_json["panels"][0]["layout"]["nodes"][1]["widget"]["toolbar"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["entry"].as_str().unwrap())
        .collect();
    assert_eq!(json_toolbar, vec!["edit", "rebuild", "remove", "close"]);
    if let crate::craft::plugin::ui::Widget::Toolbar(btns) = &ui_decl.panels[0].layout.nodes[1].widget {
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
        ("seigaiha", "hexagonal"),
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
            if matches!(shape, "concentric" | "seigaiha") {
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
    assert_eq!(model.count("model.faces"), 1);
    assert_eq!(model.count("model.edges"), 1);
    assert_eq!(model.count("sketch.insert_dxf"), 3);
    assert_eq!(model.count("sketch.finish"), 3);
    assert_eq!(model.count("timeline.group"), 3);
    assert_eq!(model.first("timeline.group")["name"], "PG");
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

    // 4. Listener refresh updates panel without calling forbidden clear_data / show_panel.
    model.listener_mode = true;
    let listener_out = execute(
        &mut model,
        "refresh",
        &json!({"design":{"document_id":"d1","revision":"r2"}}).to_string(),
    )
    .unwrap();
    assert!(listener_out.contains("\"patterns\":1"));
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
        group_ids: vec![],
        feature_ids: vec![],
        total_cells: 10,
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
    // Non-circle shapes reject gradient layout.
    assert!(
        crate::params::Params::parse(
            &json!({"faces":[{"body":"A","index":1}],"shape":"polygon","dot_grid":"gradient"})
                .to_string(),
        )
        .is_err()
    );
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
    // min_size is persisted in form map only for circle + gradient.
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
    assert_eq!(form["min_size"], 1.2);
    let hex = crate::params::Params::parse(
        &json!({"faces":[{"body":"A","index":1}],"shape":"circle","dot_grid":"hexagonal"})
            .to_string(),
    )
    .unwrap();
    assert!(hex.to_form_map().get("min_size").is_none());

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
