//! Regression values from ts_src/src/surface.ts using the same analytic classifiers.
use super::*;
use serde_json::{Value, json};

struct Mock(fn(Vec3) -> Value);
impl Runtime for Mock {
    fn run(&mut self, cmd: &str, args: &str) -> Result<String> {
        assert_eq!(cmd, "inspect.classify_points");
        let mut args: Value = serde_json::from_str(args).unwrap();
        let points: Vec<Vec3> = serde_json::from_value(args["points"].take()).unwrap();
        assert!(!points.is_empty() && points.len() <= 256);
        let results: Vec<_> = points.into_iter().map(self.0).collect();
        Ok(json!({"results":results}).to_string())
    }
}
fn params() -> Params {
    Params::parse(r#"{"faces":[{"body":"Part"}],"depth":2}"#).unwrap()
}

#[test]
fn dome_height_bands_match_original_cut_and_raised() {
    let mut mock = Mock(|[x, y, z]| {
        let h = 2. * (1. - x * x / 400.) * (1. - y * y / 225.);
        let within = x.abs() <= 20. && y.abs() <= 15.;
        if within && (z - h).abs() < 1e-6 {
            json!({"class":"on","normal":[0.,0.,1.]})
        } else {
            json!({"class":if within && z<h && z>= -8.{"inside"}else{"outside"}})
        }
    });
    let face = ModelFace {
        name: "F".into(),
        area: 1200.,
        point: [0., 0., 2.],
        centroid: [0., 0., 1.],
        surface_type: "spline".into(),
        ..Default::default()
    };
    let corners = [
        [-20., -15., 0.],
        [20., -15., 0.],
        [20., 15., 0.],
        [-20., 15., 0.],
    ];
    let edges: Vec<_> = (0..4)
        .map(|i| {
            let start = corners[i];
            let end = corners[(i + 1) % 4];
            ModelEdge {
                index: i,
                start,
                end,
                mid: scale3(add3(start, end), 0.5),
                length: dist3(start, end),
                name: "F|x".into(),
            }
        })
        .collect();
    let input = FaceInput {
        body: "Part",
        face: &face,
        pick_point: face.point,
        edges: &edges,
        all_faces: std::slice::from_ref(&face),
        all_edges: &edges,
        stitch: None,
    };
    let mut p = params();
    for raised in [false, true] {
        p.raised = raised;
        let mut host = Host::new(&mut mock);
        let mut ctx = Context {
            host: &mut host,
            slices: vec![],
            refs: Default::default(),
        };
        assert!(
            super::super::revolution_axis::detect(&mut ctx, &input)
                .unwrap()
                .is_none()
        );
        assert_eq!(ctx.calls, 0);
        let ops = general(&mut ctx, &input, &p).unwrap().ops.unwrap();
        assert_eq!(
            ops.iter().map(|op| op.cells.len()).collect::<Vec<_>>(),
            [8, 9, 5]
        );
        for (op, (z, distance)) in ops.iter().zip([
            (3.53125, 4.42699423),
            (4.063802, 4.53024113),
            (4.771094, 4.35111616),
        ]) {
            assert_eq!(op.plane.origin, [0., 0., z]);
            assert!((op.cut_distance - 5.).abs() < 1e-7);
            assert!((op.raised_distance - distance).abs() < 1e-7);
        }
        assert!(ctx.calls <= if raised { 8 } else { 9 });
    }
}

#[test]
fn sweep_matches_original_and_reuses_slice() {
    let mut mock = Mock(
        |[x, y, z]| json!({"class":if x*x+y*y<=144. && (0.0..=30.).contains(&z){"inside"}else{"outside"}}),
    );
    let mut host = Host::new(&mut mock);
    let mut ctx = Context {
        host: &mut host,
        slices: vec![],
        refs: Default::default(),
    };
    let face = ModelFace {
        name: "F".into(),
        area: 1200.,
        point: [12., 0., 15.],
        centroid: [0., 0., 1.],
        surface_type: "spline".into(),
        ..Default::default()
    };
    let cap = ModelFace {
        name: "cap".into(),
        plane_normal: Some([0., 0., 1.]),
        ..Default::default()
    };
    let edges = [0., 30.].map(|z| ModelEdge {
        index: 0,
        name: "F|cap".into(),
        start: [12., 0., z],
        mid: [-12., 0., z],
        end: [12., 0., z],
        length: 12. * TAU,
    });
    let input = FaceInput {
        body: "Part",
        face: &face,
        pick_point: face.point,
        edges: &edges,
        all_faces: &[face.clone(), cap],
        all_edges: &edges,
        stitch: None,
    };
    let axis = super::super::revolution_axis::detect(&mut ctx, &input)
        .unwrap()
        .unwrap();
    assert_eq!(axis.origin, [0.; 3]);
    assert_eq!(axis.dir, [0., 0., 1.]);
    assert_eq!(axis.normal, Some([1., 0., 0.]));
    assert_eq!(axis.rims.len(), 2);
    assert!(ctx.calls <= 2);
    let mut p = params();
    for raised in [false, true] {
        p.raised = raised;
        let start = ctx.calls;
        let ops = extruded(&mut ctx, &input, &p)
            .unwrap()
            .unwrap()
            .ops
            .unwrap();
        assert_eq!(
            ops.iter().map(|op| op.cells.len()).collect::<Vec<_>>(),
            [4, 4, 4, 4, 4, 6, 4, 6, 4]
        );
        assert_eq!(
            ops[0].plane.origin,
            if raised {
                [2.394343, 14.510677, 15.]
            } else {
                [2.085022, 12.636025, 15.]
            }
        );
        assert!((ops[5].cut_distance - 4.8179420193).abs() < 1e-7);
        assert!((ops[5].raised_distance - 5.9179420193).abs() < 1e-7);
        assert_eq!(ctx.slices.len(), 1);
        assert!(ctx.calls - start <= if raised { 3 } else { 12 });
    }
}
