use super::*;
use serde_json::Value;

// Synthetic barrel with circular rims. The classifier uses the exact nonlinear
// profile while the planner has access only to the face, rims and point probes.
struct Barrel;
impl Runtime for Barrel {
    fn run(&mut self, cmd: &str, args: &str) -> Result<String> {
        assert_eq!(cmd, "inspect.classify_points");
        let q: Value = serde_json::from_str(args).unwrap();
        let results: Vec<_> = q["points"]
            .as_array()
            .unwrap()
            .iter()
            .map(|point| {
                let [x, y, z] = [0, 1, 2].map(|k| point[k].as_f64().unwrap());
                let r = 15. + 4. * (PI * z / 34.).sin();
                if q["face"] == "wall" {
                    json!({"class":"on","normal":[1,0,0]})
                } else if (0.0..=34.).contains(&z) && x.hypot(y) <= r {
                    json!({"class":"inside"})
                } else {
                    json!({"class":"outside"})
                }
            })
            .collect();
        Ok(json!({"results":results}).to_string())
    }
}

#[test]
fn barrel_matches_original_meridian_and_sector_plans() {
    let faces = [
        ModelFace {
            name: "wall".into(),
            surface_type: "spline".into(),
            area: 3650.,
            point: [19., 0., 17.],
            centroid: [0., 0., 17.],
            ..Default::default()
        },
        ModelFace {
            name: "cap".into(),
            plane_normal: Some([0., 0., 1.]),
            point: [0., 0., 34.],
            centroid: [0., 0., 34.],
            ..Default::default()
        },
    ];
    let edges = [0., 34.].map(|z| ModelEdge {
        index: 0,
        name: "wall|cap".into(),
        start: [15., 0., z],
        mid: [-15., 0., z],
        end: [15., 0., z],
        length: 30. * PI,
    });
    let i = FaceInput {
        body: "b",
        face: &faces[0],
        edges: &edges,
        all_edges: &edges,
        all_faces: &faces,
        pick_point: faces[0].point,
        stitch: None,
    };
    for (shape, expected) in [
        (
            "circle",
            vec![
                (1, 16, 4.476302185689827),
                (1, 16, 4.428445090753025),
                (1, 16, 4.432814616711349),
            ],
        ),
        (
            "kumiko",
            vec![(18, 5, 10.1040215930809), (10, 5, 9.342633214877424)],
        ),
    ] {
        let p = Params::parse(
            &json!({"faces":[{"body":"b","index":0}],"shape":shape,"depth":2}).to_string(),
        )
        .unwrap();
        let mut runtime = Barrel;
        let mut host = Host::new(&mut runtime);
        let mut ctx = Context {
            host: &mut host,
            slices: vec![],
            refs: Default::default(),
        };
        let ops = analyze(&mut ctx, &i, &p).unwrap().unwrap().ops.unwrap();
        assert_eq!(ops.len(), expected.len());
        for (op, (cells, count, cut)) in ops.iter().zip(expected) {
            assert_eq!(op.cells.len(), cells);
            assert_eq!(op.circular_pattern.unwrap().count, count);
            assert!((op.cut_distance - cut).abs() < 1e-8);
        }
    }
}
