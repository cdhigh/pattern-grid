use super::*;
use crate::host::Error;

#[derive(Default)]
struct Model {
    reject_inner: bool,
    sphere: bool,
    mixed: bool,
    preview: bool,
    cancel: bool,
    fail: bool,
    commands: Vec<(String, Value)>,
    events: usize,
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
    fn run(&mut self, cmd: &str, args: &str) -> Result<String> {
        let v: Value = serde_json::from_str(args).unwrap();
        self.commands.push((cmd.into(), v.clone()));
        let result = match cmd {
            "plugin.preview" => json!({"preview":self.preview}),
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
            "sketch.create" => json!({"sketch":self.commands.len()}),
            "sketch.circle.center"
            | "sketch.arc.three_point"
            | "sketch.polygon.circumscribed"
            | "sketch.slot.center_to_center"
            | "sketch.line" => json!({"created":{"curves":["c1"]}}),
            "solid.emboss" | "solid.extrude" if self.fail => json!({"error":"invalid solid"}),
            "solid.emboss" | "solid.extrude" => {
                json!({"feature":self.commands.len(),"name":"feature"})
            }
            "sketch.pattern.circular"
            | "sketch.pattern.rectangular"
            | "sketch.finish"
            | "sketch.insert_dxf"
            | "browser.visibility"
            | "timeline.group" => json!({}),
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
    let props = &manifest["runtime"]["entries"][0]["input_schema"]["properties"];
    for item in props["shape"]["oneOf"].as_array().unwrap() {
        let shape = item["const"].as_str().unwrap();
        let raw = json!({"faces":[{"body":"A","index":1}],"shape":shape}).to_string();
        assert!(crate::params::Params::parse(&raw).is_ok(), "shape {shape}");
    }
    for item in props["dot_grid"]["oneOf"].as_array().unwrap() {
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
    let hex = crate::params::Params::parse(
        &json!({"faces":[{"body":"A","index":1}],"shape":"hexagon"}).to_string(),
    )
    .unwrap();
    assert_eq!(hex.grid.clip, crate::cells::CellClip::Snap);
}

#[test]
fn procedural_sphere_previews_a_solid_sample_and_run_respects_cut_depth() {
    for (shape, dot_grid) in [
        ("concentric", "hexagonal"),
        ("kumiko", "hexagonal"),
        ("kagome", "hexagonal"),
        ("seigaiha", "hexagonal"),
        ("circle", "fibonacci"),
        ("ice_ray", "hexagonal"),
        ("voronoi", "hexagonal"),
    ] {
        let params = json!({
            "faces":[{"body":"A","index":1}],
            "shape":shape,
            "dot_grid":dot_grid,
            "depth":2,
            "hub_diameter":6
        });
        let mut preview = Model {
            sphere: true,
            preview: true,
            ..Default::default()
        };
        let out = apply(&mut preview, params.clone());
        assert_eq!(preview.count("sketch.create"), 1, "{shape}");
        if shape == "concentric" {
            assert_eq!(out["total_cells"], 16);
            assert_eq!(preview.count("sketch.arc.three_point"), 4);
            assert_eq!(preview.count("sketch.pattern.circular"), 2);
            assert_eq!(preview.first("sketch.pattern.circular")["count"], 8);
        } else if shape == "seigaiha" {
            assert_eq!(out["total_cells"], 4, "{shape}");
            assert!(preview.count("sketch.arc.three_point") >= 2, "{shape}");
        } else {
            assert_eq!(out["total_cells"], 4, "{shape}");
            assert!((1..=4).contains(&preview.count("sketch.line")), "{shape}");
        }
        assert_eq!(preview.count("solid.extrude"), 1, "{shape}");
        assert_eq!(preview.first("solid.extrude")["to_offset"], 2., "{shape}");
        assert!(
            preview.first("sketch.create")["plane"]["origin"][2]
                .as_f64()
                .unwrap()
                > 24.,
            "{shape}: preview uses the picked side"
        );
        let mut commit = Model {
            sphere: true,
            ..Default::default()
        };
        apply(&mut commit, params);
        assert_eq!(commit.count("solid.extrude"), 6, "{shape}");
        for (_, args) in commit
            .commands
            .iter()
            .filter(|(cmd, _)| cmd == "solid.extrude")
        {
            assert_eq!(args["to_offset"], 2., "{shape}");
            assert!(
                args["to"].is_array() && args.get("distance").is_none(),
                "{shape}"
            );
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
fn concentric_preview_and_commit_draw_the_same_openings() {
    let mut preview = Model {
        preview: true,
        ..Default::default()
    };
    let mut commit = Model::default();
    let params = json!({"faces":[{"body":"A","index":1}],"shape":"concentric",
        "spokes":6,"ring_spacing":5,"hub_diameter":3,"web":1});
    let out = apply(&mut preview, params.clone());
    let full = apply(&mut commit, params);
    assert_eq!(out["details"], full["details"]);
    assert_eq!(full["total_cells"], 12);
    assert_eq!(preview.count("sketch.line"), 12);
    assert_eq!(preview.first("sketch.line")["closed"], true);
    let dxf = commit.first("sketch.insert_dxf")["text"].as_str().unwrap();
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
    assert_eq!(model.count("timeline.group"), 3);
    assert_eq!(model.first("timeline.group")["name"], "P");
    assert_eq!(model.count("browser.visibility"), 1);
    assert_eq!(model.first("solid.extrude")["operation"], "join");
    assert_eq!(model.first("solid.extrude")["distance"], 2.25);
    let start = model
        .commands
        .iter()
        .position(|(cmd, _)| cmd == "sketch.create")
        .unwrap();
    assert!(
        model.commands[start..]
            .iter()
            .all(|(cmd, _)| cmd != "inspect.classify_points")
    );
}
#[test]
fn preview_and_commit_agree_on_regular_grid() {
    let mut preview = Model {
        preview: true,
        ..Default::default()
    };
    let mut commit = Model::default();
    let v = json!({"faces":[{"body":"A","index":1}],"shape":"circle","clip":"whole","group_timeline":false});
    let out = apply(&mut preview, v.clone());
    let full = apply(&mut commit, v);
    assert_eq!(out["details"], full["details"]);
    assert_eq!(commit.count("timeline.group"), 0);
    assert_eq!(preview.count("sketch.insert_dxf"), 0);
    assert!(preview.count("sketch.pattern.rectangular") > 0);
    assert_eq!(commit.count("sketch.insert_dxf"), 1);
    assert_eq!(commit.count("solid.emboss"), 0);
    assert_eq!(commit.first("solid.extrude")["operation"], "cut");
    assert_eq!(commit.first("solid.extrude")["distance"], 2.5);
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
