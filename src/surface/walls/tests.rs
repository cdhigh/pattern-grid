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

#[test]
fn thin_twisted_saddle_recovers_all_cells_and_tilts_patches_to_local_normals() {
    // 150 x 60 mm thin twisted hyperbolic paraboloid (z = 6.24 * (x/75) * (y/30)),
    // 2.0 mm thick along Z, matching Body7's relief and steep twist (~25-35 deg).
    let mut mock = Mock(|[x, y, z]| {
        let within = x.abs() <= 75. && y.abs() <= 30.;
        let h = 6.24 * (x / 75.) * (y / 30.);
        if within && (z - h).abs() < 1e-6 {
            let nx = -6.24 * (y / 30.) / 75.;
            let ny = -6.24 * (x / 75.) / 30.;
            let n = norm3([nx, ny, 1.]).unwrap();
            json!({"class":"on","normal":n})
        } else {
            json!({"class": if within && z <= h && z >= h - 2.0 { "inside" } else { "outside" }})
        }
    });
    let face = ModelFace {
        name: "Twisted".into(),
        area: 9000.,
        point: [0., 0., 0.],
        centroid: [0., 0., -1.],
        surface_type: "spline".into(),
        ..Default::default()
    };
    let corners = [
        [-75., -30., 6.24],
        [75., -30., -6.24],
        [75., 30., 6.24],
        [-75., 30., -6.24],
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
                name: "Twisted|side".into(),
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
    let p = Params::parse(
        r#"{"faces":[{"body":"Part"}],"shape":"triangle","triangle_style":"aperture","size":6,"web":1.5,"depth":1.5}"#,
    )
    .unwrap();
    let mut host = Host::new(&mut mock);
    let mut ctx = Context {
        host: &mut host,
        slices: vec![],
        refs: Default::default(),
    };
    let ops = general(&mut ctx, &input, &p).unwrap().ops.unwrap();
    let total_cells: usize = ops.iter().map(|op| op.cells.len()).sum();
    // All four quadrants of the thin twisted saddle must be populated (no missing blank patches).
    assert!(
        total_cells >= 260,
        "expected dense coverage across thin twisted saddle, got only {total_cells} cells"
    );
    let mut quadrants = [0usize; 4];
    for op in &ops {
        let pl = op.plane;
        for c in &op.cells {
            let p3 = add3(
                pl.origin,
                add3(scale3(pl.x_dir, c.center[0]), scale3(pl.y_dir, c.center[1])),
            );
            let q = usize::from(p3[0] >= 0.) + 2 * usize::from(p3[1] >= 0.);
            quadrants[q] += 1;
        }
    }
    assert!(
        quadrants.iter().all(|&n| n >= 50),
        "expected balanced coverage in all 4 saddle quadrants, got {quadrants:?}"
    );
    // Must use full band budget (> 4) rather than collapsing to 4 bands when cells > 130.
    assert!(
        ops.len() >= 10,
        "expected >= 10 conformal local-normal patches, got {}",
        ops.len()
    );
    // Patches near steep corners must tilt away from global Z to conform to the local surface normal.
    let max_tilt_deg = ops
        .iter()
        .map(|op| {
            let n = cross3(op.plane.x_dir, op.plane.y_dir);
            dot3(n, [0., 0., 1.]).clamp(-1., 1.).acos().to_degrees()
        })
        .fold(0.0_f64, f64::max);
    assert!(
        max_tilt_deg > 8.0,
        "expected tilted local-normal patches (> 8 deg), got max {max_tilt_deg:.2} deg"
    );
    // Every patch's cut distance must stay tight around clearance + depth (no 6-7 mm over-cuts).
    for op in &ops {
        assert!(
            op.cut_distance <= 4.2,
            "expected conformal cut_distance <= 4.2 mm, got {:.3} mm",
            op.cut_distance
        );
    }

    // Lightweight preview cap (5 bands) must keep identical cell coverage while emitting <= 5 ops.
    let mut preview_p = p;
    preview_p.max_bands = 5;
    let mut preview_host = Host::new(&mut mock);
    let mut preview_ctx = Context {
        host: &mut preview_host,
        slices: vec![],
        refs: Default::default(),
    };
    let preview_ops = general(&mut preview_ctx, &input, &preview_p)
        .unwrap()
        .ops
        .unwrap();
    assert!(
        preview_ops.len() <= 5,
        "expected lightweight preview <= 5 bands, got {}",
        preview_ops.len()
    );
    let preview_cells: usize = preview_ops.iter().map(|op| op.cells.len()).sum();
    assert_eq!(
        preview_cells, total_cells,
        "lightweight preview must preserve full cell count"
    );
}

#[test]
fn thin_twisted_saddle_stripes_preserve_all_cells_and_conform_to_local_normals() {
    // 150 x 60 mm thin twisted hyperbolic paraboloid (z = 6.24 * (x/75) * (y/30)),
    // 2.0 mm thick, with adjacent end caps (including a 40-deg tilted cap like Body7's F51:end).
    let mut mock = Mock(|[x, y, z]| {
        let within = x.abs() <= 75. && y.abs() <= 30.;
        let h = 6.24 * (x / 75.) * (y / 30.);
        if within && (z - h).abs() < 1e-6 {
            let nx = -6.24 * (y / 30.) / 75.;
            let ny = -6.24 * (x / 75.) / 30.;
            let n = norm3([nx, ny, 1.]).unwrap();
            json!({"class":"on","normal":n})
        } else {
            json!({"class": if within && z <= h && z >= h - 2.0 { "inside" } else { "outside" }})
        }
    });
    let face = ModelFace {
        name: "Twisted".into(),
        area: 9000.,
        point: [0., 0., 0.],
        centroid: [0., 0., -1.],
        surface_type: "spline".into(),
        ..Default::default()
    };
    let cap_end = ModelFace {
        name: "CapEnd".into(),
        area: 300.,
        point: [-75., 0., -1.],
        centroid: [-75., 0., -1.],
        surface_type: "plane".into(),
        plane_normal: Some([-1., 0., 0.]),
        ..Default::default()
    };
    let corners = [
        [-75., -30., 6.24],
        [75., -30., -6.24],
        [75., 30., 6.24],
        [-75., 30., -6.24],
    ];
    let edge_names = [
        "Twisted|side1",
        "Twisted|side2",
        "Twisted|side3",
        "Twisted|CapEnd",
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
                name: edge_names[i].into(),
            }
        })
        .collect();
    let all_faces = [face.clone(), cap_end];
    let input = FaceInput {
        body: "Part",
        face: &face,
        pick_point: face.point,
        edges: &edges,
        all_faces: &all_faces,
        all_edges: &edges,
        stitch: None,
    };
    for end_style in ["rounded", "square"] {
        let p = Params::parse(&format!(
            r#"{{"faces":[{{"body":"Part"}}],"shape":"stripe","end_style":"{end_style}","size":6,"web":1.5,"depth":1.5}}"#
        ))
        .unwrap();
        let mut host = Host::new(&mut mock);
        let mut ctx = Context {
            host: &mut host,
            slices: vec![],
            refs: Default::default(),
        };
        let ops = general(&mut ctx, &input, &p).unwrap().ops.unwrap();
        let total_cells: usize = ops.iter().map(|op| op.cells.len()).sum();
        assert!(
            total_cells >= 18,
            "{end_style}: expected all ~19 stripes across 150mm twisted saddle, got only {total_cells}"
        );
        let (mut left, mut mid, mut right) = (0usize, 0usize, 0usize);
        for op in &ops {
            let pl = op.plane;
            assert!(
                op.cut_distance <= 4.5,
                "{end_style}: expected tight conformal cut_distance <= 4.5 mm, got {:.3} mm",
                op.cut_distance
            );
            for c in &op.cells {
                let p3 = add3(
                    pl.origin,
                    add3(scale3(pl.x_dir, c.center[0]), scale3(pl.y_dir, c.center[1])),
                );
                if p3[0] < -40. {
                    left += 1;
                } else if p3[0] > 40. {
                    right += 1;
                } else {
                    mid += 1;
                }
                if end_style == "rounded" {
                    assert_eq!(c.kind, CellKind::Slot);
                    let len = 2. * c.slot_half_len + c.diameter;
                    assert!(
                        len >= 52.0,
                        "rounded stripe must preserve full projected span on tilted patch, got {len:.2}"
                    );
                }
            }
        }
        assert!(
            left >= 4 && mid >= 8 && right >= 4,
            "{end_style}: expected full coverage across left/mid/right without blank gaps, got ({left}, {mid}, {right})"
        );
        let max_tilt_deg = ops
            .iter()
            .map(|op| {
                let n = cross3(op.plane.x_dir, op.plane.y_dir);
                dot3(n, [0., 0., 1.]).clamp(-1., 1.).acos().to_degrees()
            })
            .fold(0.0_f64, f64::max);
        assert!(
            max_tilt_deg > 8.0,
            "{end_style}: expected tilted local-normal patches (> 8 deg), got {max_tilt_deg:.2} deg"
        );

        // Preview band cap must keep full stripe count too.
        let mut preview_p = p;
        preview_p.max_bands = 5;
        let mut preview_host = Host::new(&mut mock);
        let mut preview_ctx = Context {
            host: &mut preview_host,
            slices: vec![],
            refs: Default::default(),
        };
        let preview_ops = general(&mut preview_ctx, &input, &preview_p)
            .unwrap()
            .ops
            .unwrap();
        let preview_cells: usize = preview_ops.iter().map(|op| op.cells.len()).sum();
        assert_eq!(
            preview_cells, total_cells,
            "{end_style}: preview must preserve every stripe"
        );
    }

    // Longitudinal stripes (angle = 90) on an arched twisted shell (sag ~ 2.3 mm, matching
    // Body7's skewed loft) must keep every stripe without dropping the middle arched stripe
    // and must still enter group_tilted so sloping stripes conform instead of over-cutting.
    let mut arched_mock = Mock(|[x, y, z]| {
        let within = x.abs() <= 75. && y.abs() <= 30.;
        let u = x / 75.;
        let v = y / 30.;
        let h = 6.24 * u * v + 2.3 * (1. - u * u) * (1. - v * v);
        if within && (z - h).abs() < 1e-6 {
            let nx = -(6.24 * v - 4.6 * u * (1. - v * v)) / 75.;
            let ny = -(6.24 * u - 4.6 * v * (1. - u * u)) / 30.;
            let n = norm3([nx, ny, 1.]).unwrap();
            json!({"class":"on","normal":n})
        } else {
            json!({"class": if within && z <= h && z >= h - 2.0 { "inside" } else { "outside" }})
        }
    });
    for end_style in ["rounded", "square"] {
        let p = Params::parse(&format!(
            r#"{{"faces":[{{"body":"Part"}}],"shape":"stripe","end_style":"{end_style}","size":6,"web":1.5,"depth":2,"angle":90}}"#
        ))
        .unwrap();
        let mut host = Host::new(&mut arched_mock);
        let mut ctx = Context {
            host: &mut host,
            slices: vec![],
            refs: Default::default(),
        };
        let ops = general(&mut ctx, &input, &p).unwrap().ops.unwrap();
        let total_cells: usize = ops.iter().map(|op| op.cells.len()).sum();
        let expected = if end_style == "rounded" { 7 } else { 9 };
        assert_eq!(
            total_cells, expected,
            "{end_style} angle=90: expected all {expected} longitudinal stripes across 60mm width, got {total_cells}"
        );
        // Must tilt patches to follow each stripe's longitudinal slope (not flat Z extrude).
        let max_tilt_deg = ops
            .iter()
            .map(|op| {
                let n = cross3(op.plane.x_dir, op.plane.y_dir);
                dot3(n, [0., 0., 1.]).clamp(-1., 1.).acos().to_degrees()
            })
            .fold(0.0_f64, f64::max);
        assert!(
            max_tilt_deg > 2.5,
            "{end_style} angle=90: expected tilted patches (> 2.5 deg), got max {max_tilt_deg:.2} deg"
        );
    }
}

#[test]
fn downward_twisted_face_with_acute_bevel_cap_fills_to_edge() {
    // Models Body7's downward-facing spline F51:side:l1 meeting the 40-deg overhanging
    // planar end cap F51:end (dot(n_cap, n_face) ~= -0.75). Both cut and raised modes
    // must keep cells all the way up to the beveled edge margin instead of leaving a
    // wide blank strip along the cap.
    let n_cap = norm3([-0.6428, 0.0, 0.7660]).unwrap();
    let cap_origin = [-75., 0., 0.];
    let mut mock = Mock(|[x, y, z]| {
        let cap_h = (x + 75.) * (-0.6428) + z * 0.7660;
        let within = x <= 75. && y.abs() <= 30. && cap_h <= 1e-6;
        let h_bot = 6.24 * (x / 75.) * (y / 30.);
        let h_top = h_bot + 3.2;
        if within && (z - h_bot).abs() < 1e-6 {
            let nx = 6.24 * (y / 30.) / 75.;
            let ny = 6.24 * (x / 75.) / 30.;
            let n = norm3([nx, ny, -1.]).unwrap();
            json!({"class":"on","normal":n})
        } else {
            json!({"class": if within && z >= h_bot && z <= h_top { "inside" } else { "outside" }})
        }
    });
    let face = ModelFace {
        name: "BottomTwisted".into(),
        area: 9000.,
        point: [0., 0., 0.],
        centroid: [0., 0., 1.6],
        surface_type: "spline".into(),
        ..Default::default()
    };
    let cap_end = ModelFace {
        name: "BevelEnd".into(),
        area: 300.,
        point: cap_origin,
        centroid: cap_origin,
        surface_type: "plane".into(),
        plane_normal: Some(n_cap),
        ..Default::default()
    };
    // Bottom edge along cap_h == 0 lies at x = -75 + z * (0.7660 / 0.6428).
    let slope = 0.7660 / 0.6428;
    let corners = [
        [-75. + 6.24 * slope, -30., 6.24],
        [75., -30., -6.24],
        [75., 30., 6.24],
        [-75. - 6.24 * slope, 30., -6.24],
    ];
    let edge_names = [
        "BottomTwisted|side1",
        "BottomTwisted|side2",
        "BottomTwisted|side3",
        "BottomTwisted|BevelEnd",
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
                name: edge_names[i].into(),
            }
        })
        .collect();
    let all_faces = [face.clone(), cap_end];
    let input = FaceInput {
        body: "Part",
        face: &face,
        pick_point: face.point,
        edges: &edges,
        all_faces: &all_faces,
        all_edges: &edges,
        stitch: None,
    };
    let p = Params::parse(
        r#"{"faces":[{"body":"Part"}],"shape":"polygon","size":6,"web":1.5,"depth":2.5,"margin":1.5}"#,
    )
    .unwrap();
    let mut host = Host::new(&mut mock);
    let mut ctx = Context {
        host: &mut host,
        slices: vec![],
        refs: Default::default(),
    };
    let ops = general(&mut ctx, &input, &p).unwrap().ops.unwrap();
    let mut near_bevel = 0usize;
    let total_cells: usize = ops.iter().map(|op| op.cells.len()).sum();
    for op in &ops {
        let pl = op.plane;
        let n_pl = cross3(pl.x_dir, pl.y_dir);
        for c in &op.cells {
            // Project from sketch plane back toward the surface (~cut_distance - depth)
            // so we measure h_cap right on the bottom surface.
            let surf_p3 = sub3(
                add3(
                    pl.origin,
                    add3(scale3(pl.x_dir, c.center[0]), scale3(pl.y_dir, c.center[1])),
                ),
                scale3(n_pl, (op.cut_distance - p.depth).max(0.)),
            );
            let h_cap = dot3(sub3(surf_p3, cap_origin), n_cap);
            if h_cap > -4.5 {
                near_bevel += 1;
            }
        }
    }
    assert!(
        near_bevel >= 5 && total_cells >= 150,
        "expected cells right along acute BevelEnd edge, got near_bevel={near_bevel}, total={total_cells}"
    );
}
