use super::*;
use crate::host::Error;

#[derive(Default)]
struct Model {
    reject_inner: bool,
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
            "model.faces" => json!({"faces":[{
                "index":1,"name":"top","point":[20,15,4],"area":1200.,"surface_type":"plane",
                "centroid":[20,15,4],"plane_normal":[0,0,1]
            }]}),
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
            | "sketch.polygon.circumscribed"
            | "sketch.slot.center_to_center"
            | "sketch.line" => json!({"created":{"curves":["c1"]}}),
            "solid.emboss" | "solid.extrude" if self.fail => json!({"error":"invalid solid"}),
            "solid.emboss" | "solid.extrude" => {
                json!({"feature":self.commands.len(),"name":"feature"})
            }
            "sketch.pattern.rectangular"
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
fn validates_before_any_host_calls() {
    let mut model = Model::default();
    for (raw, field) in [
        ("{", "params"),
        ("{}", "faces"),
        (r#"{"faces":[{"body":"b"}],"size":0.39}"#, "size"),
        (r#"{"faces":[{"body":"b"}],"shape":"hex"}"#, "shape"),
        (r#"{"faces":[{"body":"b"}],"depth":501}"#, "depth"),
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
    assert_eq!(commit.first("solid.emboss")["mode"], "deboss");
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
        matches!(execute(&mut model,"apply",raw),Err(Error::CommandFailed(e)) if e.command=="solid.emboss")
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
