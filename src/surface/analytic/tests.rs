//! Reference plans from ts_src/src/surface.ts under the same classification
//! oracle. Check both standalone sketches and the multiplicity of each ring.
use super::*;

struct Classifier;
impl Runtime for Classifier {
    fn run(&mut self, command: &str, args: &str) -> Result<String> {
        assert_eq!(command, "inspect.classify_points");
        let args: serde_json::Value = serde_json::from_str(args).unwrap();
        let body = args["body"].as_str().unwrap();
        let points = args["points"].as_array().unwrap();
        assert!(!points.is_empty() && points.len() <= 256);
        let results: Vec<_> = points
            .iter()
            .map(|pt| {
                let [x, y, z] = [0, 1, 2].map(|k| pt[k].as_f64().unwrap());
                let outside = match body {
                    "cap" => z < 3. - 1e-6,
                    "upper" => z < -1e-6,
                    "partial" => x < -1e-6,
                    "wedge" => x < y.abs() - 1e-6,
                    _ => false,
                };
                if body == "bore" {
                    json!({"class":"on","normal":[-1,0,0]})
                } else {
                    json!({"class":if outside{"outside"}else{"on"}})
                }
            })
            .collect();
        Ok(json!({"results":results}).to_string())
    }
}

fn fixture(kind: Kind, body: &str) -> (ModelFace, Vec<ModelEdge>) {
    let axis = [0., 0., 1.];
    let origin = [0.; 3];
    let rim = |r: f64, z: f64| {
        let q = r / 2_f64.sqrt();
        let (start, mid, end) = match body {
            "partial" => ([0., -r, z], [r, 0., z], [0., r, z]),
            "wedge" => ([q, -q, z], [r, 0., z], [q, q, z]),
            _ => ([r, 0., z], [-r, 0., z], [r, 0., z]),
        };
        ModelEdge {
            index: 0,
            name: "wall|cap".into(),
            start,
            mid,
            end,
            length: TAU * r,
        }
    };
    let mut face = ModelFace {
        name: "wall".into(),
        ..Default::default()
    };
    let edges = match kind {
        Kind::Cylinder => {
            face.surface_type = "cylinder".into();
            face.point = [20., 0., 20.];
            face.area = PI * 1600.;
            face.cylinder = Some(CylinderInfo {
                origin,
                axis,
                radius: 20.,
            });
            if body == "bore" {
                vec![]
            } else {
                vec![rim(20., 0.), rim(20., 40.)]
            }
        }
        Kind::Cone => {
            face.surface_type = "cone".into();
            face.point = [33. / 3_f64.sqrt(), 0., 33.];
            face.cone = Some(ConeInfo {
                apex: origin,
                axis,
                half_angle_deg: 30.,
            });
            vec![rim(12. / 3_f64.sqrt(), 12.), rim(54. / 3_f64.sqrt(), 54.)]
        }
        Kind::Sphere => {
            face.surface_type = "sphere".into();
            face.point = [0., 0., 24.];
            face.sphere = Some(SphereInfo {
                center: origin,
                radius: 24.,
            });
            if body == "cap" {
                vec![rim(567_f64.sqrt(), 3.)]
            } else {
                vec![]
            }
        }
        Kind::Torus => {
            face.surface_type = "torus".into();
            face.point = [48., 0., 0.];
            face.torus = Some(TorusInfo {
                center: origin,
                axis,
                major: 36.,
                minor: 12.,
            });
            if body == "upper" {
                vec![rim(24., 0.), rim(48., 0.)]
            } else {
                vec![]
            }
        }
        _ => unreachable!(),
    };
    (face, edges)
}

fn check(
    kind: Kind,
    body: &str,
    mut options: serde_json::Value,
    counts: &[usize],
    sweep: f64,
    sum_r: f64,
    first: &[f64],
) {
    let (face, edges) = fixture(kind, body);
    let input = FaceInput {
        body,
        face: &face,
        pick_point: face.point,
        edges: &edges,
        all_faces: &[],
        all_edges: &edges,
        stitch: None,
    };
    options["faces"] = json!([{"body":body,"name":"wall"}]);
    if options.get("depth").is_none() {
        options["depth"] = json!(2);
    }
    let p = Params::parse(&options.to_string()).unwrap();
    let mut runtime = Classifier;
    let mut host = Host::new(&mut runtime);
    let mut ctx = Context {
        host: &mut host,
        slices: vec![],
        refs: Default::default(),
    };
    let plan = match kind {
        Kind::Cylinder => cylinder(&mut ctx, &input, &p),
        Kind::Cone => cone(&mut ctx, &input, &p),
        Kind::Sphere => sphere(&mut ctx, &input, &p),
        Kind::Torus => torus(&mut ctx, &input, &p),
        _ => unreachable!(),
    }
    .unwrap();
    assert_eq!(plan.kind, kind);
    assert_eq!(
        plan.wrap_width.is_some(),
        kind == Kind::Cylinder && body != "partial"
    );
    let label = format!("{kind:?} {options}");
    let actual_first: &[f64] = if let Some(ops) = &plan.ops {
        &ops[0].plane.origin
    } else {
        &plan.cells[0].center
    };
    assert!(
        actual_first.len() == first.len()
            && actual_first
                .iter()
                .zip(first)
                .all(|(a, b)| (a - b).abs() < 1e-6),
        "{label} first {actual_first:?}, expected {first:?}"
    );
    let radius: f64 = if let Some(ops) = plan.ops {
        let actual: Vec<_> = ops
            .iter()
            .map(|op| op.cells.len() * op.circular_pattern.map_or(1, |pattern| pattern.count))
            .collect();
        assert_eq!(actual, counts, "{label}");
        let distance: f64 = ops
            .iter()
            .map(|op| {
                if p.raised {
                    op.raised_distance
                } else {
                    op.cut_distance
                }
            })
            .sum();
        assert!(
            (distance - sweep).abs() < 1e-6,
            "{label} distance {distance}, expected {sweep}"
        );
        ops.iter()
            .flat_map(|op| &op.cells)
            .map(|c| c.outer_radius)
            .sum()
    } else {
        assert_eq!(counts, [plan.cells.len()], "{label}");
        assert_eq!(sweep, 0.);
        plan.cells.iter().map(|c| c.outer_radius).sum()
    };
    assert!(
        (radius - sum_r).abs() < 1e-6,
        "{label} radius {radius}, expected {sum_r}"
    );
}

#[test]
fn cylinder_reference_plans() {
    check(
        Kind::Cylinder,
        "full",
        json!({}),
        &[119],
        0.,
        395.724930745,
        &[-55.439870357, 2.442723560],
    );
    check(
        Kind::Cylinder,
        "bore",
        json!({"shape":"circle","mode":"raised"}),
        &[119],
        0.,
        358.147158502,
        &[-55.439870357, 2.774733613],
    );
    check(
        Kind::Cylinder,
        "partial",
        json!({"shape":"slot","angle":15}),
        &[25],
        0.,
        176.607753030,
        &[15.780664291, 2.933011255],
    );
}
#[test]
fn cone_reference_plans() {
    check(
        Kind::Cone,
        "full",
        json!({}),
        &[16, 16, 12, 16, 8],
        22.186855401,
        17.233599307,
        &[20.784610000, 0., 32.],
    );
    check(
        Kind::Cone,
        "full",
        json!({"shape":"circle","mode":"raised","depth":3}),
        &[24, 24, 18, 15, 12, 9],
        28.483395821,
        17.589200696,
        &[31.958003000, 0., 48.352886000],
    );
    check(
        Kind::Cone,
        "partial",
        json!({"shape":"triangle"}),
        &[6, 5, 4, 2],
        20.569903359,
        24.,
        &[7.048511000, -28.294235000, 46.504809000],
    );
    check(
        Kind::Cone,
        "wedge",
        json!({"shape":"square"}),
        &[14],
        0.,
        59.396969620,
        &[0., -18.750000000],
    );
    check(
        Kind::Cone,
        "full",
        json!({"projection":"straight"}),
        &[25],
        0.,
        85.964303231,
        &[0., -16.237976321],
    );
    check(
        Kind::Cone,
        "full",
        json!({"shape":"kumiko"}),
        &[192],
        5.470444023,
        80.582444993,
        &[20.784610000, 0., 32.],
    );
    // Regression: Whole clip mode on a cone sector must not drop procedural cells
    // in generate_cells when cone() clips each sector patch in Free mode.
    for extra in [
        json!({"shape":"isometric_cube","clip":"whole","size":6,"web":1.5,"margin":1.5}),
        json!({"shape":"isometric_cube","stripes":6,"clip":"whole","size":6,"web":1.5,"margin":1.5}),
        json!({"shape":"y_chevron","clip":"whole","size":6,"web":1.5,"margin":1.5}),
    ] {
        let (face, edges) = fixture(Kind::Cone, "full");
        let input = FaceInput {
            body: "full",
            face: &face,
            pick_point: face.point,
            edges: &edges,
            all_faces: &[],
            all_edges: &edges,
            stitch: None,
        };
        let mut opts = extra;
        opts["faces"] = json!([{"body":"full","name":"wall"}]);
        let p = Params::parse(&opts.to_string()).unwrap();
        let mut runtime = Classifier;
        let mut host = Host::new(&mut runtime);
        let mut ctx = Context {
            host: &mut host,
            slices: vec![],
            refs: Default::default(),
        };
        let plan = cone(&mut ctx, &input, &p).unwrap();
        let ops = plan.ops.expect("cone procedural ops");
        assert!(
            ops.iter().any(|op| !op.cells.is_empty()),
            "expected cells for {}",
            p.shape_name
        );
    }
}

#[test]
fn procedural_cone_respects_bottom_margin_across_sector() {
    let apex = [0., 0., 50.];
    let axis = [0., 0., -1.];
    let alpha = 45_f64.to_radians();
    let cos = alpha.cos();
    let face = ModelFace {
        name: "wall".into(),
        surface_type: "cone".into(),
        point: [25., 0., 25.],
        cone: Some(ConeInfo {
            apex,
            axis,
            half_angle_deg: 45.,
        }),
        ..Default::default()
    };
    let edges = vec![ModelEdge {
        index: 0,
        name: "wall|base".into(),
        start: [50., 0., 0.],
        mid: [-50., 0., 0.],
        end: [50., 0., 0.],
        length: TAU * 50.,
    }];
    let input = FaceInput {
        body: "full",
        face: &face,
        pick_point: face.point,
        edges: &edges,
        all_faces: &[],
        all_edges: &edges,
        stitch: None,
    };
    for (shape, dot_grid, mode) in [
        ("voronoi", "hexagonal", "cut"),
        ("voronoi", "hexagonal", "raised"),
        ("kumiko", "hexagonal", "cut"),
        ("kagome", "hexagonal", "cut"),
        ("seigaiha", "hexagonal", "cut"),
        ("circle", "fibonacci", "cut"),
        ("circle", "gradient", "cut"),
        ("ice_ray", "hexagonal", "cut"),
        ("leaf_vein", "hexagonal", "cut"),
        ("concentric", "hexagonal", "cut"),
        ("stripe", "hexagonal", "cut"),
        ("stripe", "hexagonal", "raised"),
    ] {
        let p = Params::parse(
            &json!({"faces":[{"body":"full","name":"wall"}],"shape":shape,"dot_grid":dot_grid,"mode":mode})
                .to_string(),
        )
        .unwrap();
        let mut runtime = Classifier;
        let mut host = Host::new(&mut runtime);
        let mut ctx = Context {
            host: &mut host,
            slices: vec![],
            refs: Default::default(),
        };
        let plan = cone(&mut ctx, &input, &p).unwrap();
        let ops = plan.ops.unwrap();
        assert_eq!(ops.len(), 1, "{shape}");
        let op = &ops[0];
        assert!(!op.cells.is_empty(), "{shape}");
        let n = norm3(cross3(op.plane.x_dir, op.plane.y_dir)).unwrap();
        let ray = scale3(n, -1.);
        let da = dot3(ray, axis);
        let cos2 = cos * cos;
        let a = da * da - cos2;
        let max_z = 50. - p.margin * cos;
        for cell in &op.cells {
            for &[u, v] in cell.check_points() {
                let start = add3(
                    add3(op.plane.origin, scale3(op.plane.x_dir, u)),
                    scale3(op.plane.y_dir, v),
                );
                let w = sub3(start, apex);
                let wa = dot3(w, axis);
                let b = 2. * (da * wa - dot3(ray, w) * cos2);
                let c = wa * wa - dot3(w, w) * cos2;
                let t = if a.abs() < 1e-10 {
                    -c / b
                } else {
                    let disc = (b * b - 4. * a * c).max(0.).sqrt();
                    let t1 = (-b - disc) / (2. * a);
                    let t2 = (-b + disc) / (2. * a);
                    [t1.min(t2), t1.max(t2)]
                        .into_iter()
                        .find(|&t| t > 0. && wa + t * da > 0.)
                        .unwrap()
                };
                let z = wa + t * da;
                let slant_margin = (50. - z) / cos;
                assert!(
                    z <= max_z + 1e-2,
                    "{shape}: vertex ({u:.3}, {v:.3}) lands at z={z:.3} (slant margin {slant_margin:.3}mm < {}mm)",
                    p.margin
                );
            }
        }
    }
}
#[test]
fn cone_stripes_uses_single_meridian_rib_and_circular_pattern() {
    let apex = [0., 0., 120.];
    let axis = [0., 0., -1.];
    let half_angle_deg = 10_f64;
    let alpha = half_angle_deg.to_radians();
    let slope = alpha.tan();
    // Tapered bottle-cap frustum: z in [0, 20] -> axial distance from apex in [100, 120].
    let r_top = 100. * slope;
    let r_bot = 120. * slope;
    let face = ModelFace {
        name: "cap_wall".into(),
        surface_type: "cone".into(),
        point: [r_bot, 0., 0.],
        cone: Some(ConeInfo {
            apex,
            axis,
            half_angle_deg,
        }),
        ..Default::default()
    };
    let edges = vec![
        ModelEdge {
            index: 0,
            name: "cap_wall|top".into(),
            start: [r_top, 0., 20.],
            mid: [-r_top, 0., 20.],
            end: [r_top, 0., 20.],
            length: TAU * r_top,
        },
        ModelEdge {
            index: 1,
            name: "cap_wall|bot".into(),
            start: [r_bot, 0., 0.],
            mid: [-r_bot, 0., 0.],
            end: [r_bot, 0., 0.],
            length: TAU * r_bot,
        },
    ];
    let input = FaceInput {
        body: "cap",
        face: &face,
        pick_point: face.point,
        edges: &edges,
        all_faces: &[],
        all_edges: &edges,
        stitch: None,
    };
    for (mode, end_style, expected_kind) in [
        ("raised", "rounded", CellKind::Slot),
        ("cut", "square", CellKind::FreePoly),
    ] {
        let p = Params::parse(
            &json!({
                "faces": [{"body": "cap", "name": "cap_wall"}],
                "shape": "stripe",
                "end_style": end_style,
                "mode": mode,
                "size": 2.0,
                "web": 1.5,
                "depth": 1.0,
                "margin": 1.5
            })
            .to_string(),
        )
        .unwrap();
        let mut runtime = Classifier;
        let mut host = Host::new(&mut runtime);
        let mut ctx = Context {
            host: &mut host,
            slices: vec![],
            refs: Default::default(),
        };
        let plan = cone(&mut ctx, &input, &p).unwrap();
        let ops = plan.ops.unwrap();
        assert_eq!(ops.len(), 1, "{mode}/{end_style}");
        assert_eq!(ops[0].cells.len(), 1, "{mode}/{end_style}");
        assert_eq!(ops[0].cells[0].kind, expected_kind, "{mode}/{end_style}");
        let pat = ops[0].circular_pattern.expect("expected circular pattern");
        assert!(
            pat.count >= 25,
            "expected dense bottle-cap ribs, got {}",
            pat.count
        );
        assert!((pat.angle_deg - 360.).abs() < 1e-6);
    }

    // 90-degree horizontal stripes on a complete cone use a single 360-degree revolve op
    // with meridian cross-sections strictly clear of the cone axis.
    for mode in ["cut", "raised"] {
        let p = Params::parse(
            &json!({
                "faces": [{"body": "cap", "name": "cap_wall"}],
                "shape": "stripe",
                "angle": 90.0,
                "mode": mode,
                "size": 1.5,
                "web": 1.5,
                "depth": 1.5,
                "margin": 1.5
            })
            .to_string(),
        )
        .unwrap();
        let mut runtime = Classifier;
        let mut host = Host::new(&mut runtime);
        let mut ctx = Context {
            host: &mut host,
            slices: vec![],
            refs: Default::default(),
        };
        let plan = cone(&mut ctx, &input, &p).unwrap();
        let ops = plan.ops.unwrap();
        assert_eq!(ops.len(), 1, "{mode}");
        let rev = ops[0].revolve.expect("expected full-turn revolve op");
        assert!((rev.angle_deg - 360.).abs() < 1e-6, "{mode}");
        assert!(rev.surface_area > 100., "{mode}");
        assert!(
            ops[0].cells.len() >= 5,
            "{mode}: got {}",
            ops[0].cells.len()
        );
        for c in &ops[0].cells {
            assert_eq!(c.vertices.len(), 4);
            assert!(
                c.vertices.iter().all(|&[x, _]| x >= 0.2),
                "{mode}: revolve vertex too close to axis: {:?}",
                c.vertices
            );
        }
    }
}

#[test]
fn sphere_reference_plans() {
    check(
        Kind::Sphere,
        "full",
        json!({}),
        &[20, 20, 20, 16, 16, 10, 10, 1, 1],
        38.933573549,
        30.837518491,
        &[26., 0., 0.],
    );
    check(
        Kind::Sphere,
        "full",
        json!({"shape":"square","angle":20,"mode":"raised","depth":4}),
        &[16, 15, 15, 12, 12, 7, 7, 1, 1],
        52.804882216,
        37.632982601,
        &[28.500000000, 0., 0.],
    );
    check(
        Kind::Sphere,
        "cap",
        json!({"shape":"circle"}),
        &[13, 7, 13, 1],
        17.072952802,
        12.,
        &[17.349201000, 0., 19.365052000],
    );
    check(
        Kind::Sphere,
        "full",
        json!({"projection":"straight"}),
        &[14],
        0.,
        48.497422612,
        &[-3.750000000, -12.990381057],
    );
    check(
        Kind::Sphere,
        "full",
        json!({"shape":"kumiko"}),
        &[40, 40, 40, 40, 40, 40],
        0.,
        0.,
        &[0., 0., 26.],
    );
}

#[test]
fn sphere_leaf_vein_uses_fast_polygon_distance_cuts() {
    let (face, edges) = fixture(Kind::Sphere, "full");
    let input = FaceInput {
        body: "full",
        face: &face,
        pick_point: face.point,
        edges: &edges,
        all_faces: &[],
        all_edges: &edges,
        stitch: None,
    };
    for opts in [
        json!({"faces":[{"body":"full","name":"wall"}],"shape":"leaf_vein","depth":2}),
        json!({"faces":[{"body":"full","name":"wall"}],"shape":"leaf_vein","mode":"raised","depth":2}),
    ] {
        let p = Params::parse(&opts.to_string()).unwrap();
        let mut runtime = Classifier;
        let mut host = Host::new(&mut runtime);
        let mut ctx = Context {
            host: &mut host,
            slices: vec![],
            refs: Default::default(),
        };
        let plan = sphere(&mut ctx, &input, &p).unwrap();
        let ops = plan.ops.expect("6-face sphere ops");
        assert_eq!(ops.len(), 6);
        for op in &ops {
            assert!(
                op.cut_to.is_none(),
                "LeafVein sphere must not use to_offset"
            );
            assert!(!op.cells.is_empty());
            assert!(op.cut_distance > 4.0 && op.cut_distance <= 24.0 * 0.85 + 1e-6);
            for cell in &op.cells {
                assert!(
                    cell.arc_outline.is_empty(),
                    "sphere LeafVein must emit pure polygons"
                );
                assert!(cell.vertices.len() >= 3 && cell.vertices.len() <= 16);
            }
        }
    }
}

#[test]
fn sphere_gradient_uses_circular_rosettes_and_fast_distance_cuts() {
    let r = 25.;
    let face = ModelFace {
        name: "S".into(),
        surface_type: "sphere".into(),
        area: 4. * PI * r * r,
        point: [0., 0., r],
        centroid: [0., 0., 0.],
        sphere: Some(SphereInfo {
            center: [0., 0., 0.],
            radius: r,
        }),
        ..Default::default()
    };
    let input = FaceInput {
        body: "ball",
        face: &face,
        pick_point: face.point,
        edges: &[],
        all_faces: &[],
        all_edges: &[],
        stitch: None,
    };
    struct Ball(f64);
    impl Runtime for Ball {
        fn run(&mut self, cmd: &str, args: &str) -> Result<String> {
            assert_eq!(cmd, "inspect.classify_points");
            let v: serde_json::Value = serde_json::from_str(args).unwrap();
            let r = self.0;
            let items: Vec<_> = v["points"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| {
                    let pt = [
                        p[0].as_f64().unwrap(),
                        p[1].as_f64().unwrap(),
                        p[2].as_f64().unwrap(),
                    ];
                    let n = norm3(pt).unwrap_or([0., 0., 1.]);
                    let on = (len3(pt) - r).abs() < 0.05;
                    json!({"class": if on { "on" } else { "outside" }, "normal": n})
                })
                .collect();
            Ok(json!({"results": items}).to_string())
        }
    }
    let p = Params::parse(
        &json!({
            "faces":[{"body":"ball","name":"S"}],
            "shape":"circle",
            "dot_grid":"gradient",
            "size":6,
            "min_size":1.5,
            "web":1.5,
            "depth":2.5
        })
        .to_string(),
    )
    .unwrap();
    let mut runtime = Ball(r);
    let mut host = Host::new(&mut runtime);
    let mut ctx = Context {
        host: &mut host,
        slices: vec![],
        refs: Default::default(),
    };
    let plan = sphere(&mut ctx, &input, &p).unwrap();
    let ops = plan.ops.unwrap();
    assert_eq!(ops.len(), 6);
    let limit = r * 0.62 - 0.75 + 1e-5;
    for op in &ops {
        assert!(
            op.cut_to.is_none(),
            "sphere gradient must avoid slow cut_to"
        );
        assert!(op.cut_distance > 5. && op.cut_distance < 12.);
        assert!(
            op.cells.len() <= 30 && op.cells.len() >= 15,
            "expected lean circular rosette, got {} cells",
            op.cells.len()
        );
        for cell in &op.cells {
            assert!(
                len2(cell.center) + cell.outer_radius <= limit,
                "rosette circle leaked outside inscribed disk"
            );
        }
    }
}
#[test]
fn torus_reference_plans() {
    check(
        Kind::Torus,
        "full",
        json!({}),
        &[40, 40, 40, 31, 31, 24, 24, 20],
        36.589670853,
        27.241842419,
        &[50., 0., 0.],
    );
    check(
        Kind::Torus,
        "full",
        json!({"shape":"circle","mode":"raised","depth":4}),
        &[40, 40, 40, 34, 34, 28, 28, 23, 23, 20],
        58.719446941,
        29.641424217,
        &[52.500000000, 0., 0.],
    );
    check(
        Kind::Torus,
        "upper",
        json!({}),
        &[30, 23, 30],
        13.772624121,
        10.392304845,
        &[36., 0., 14.],
    );
    check(
        Kind::Torus,
        "full",
        json!({"projection":"straight"}),
        &[69],
        0.,
        239.023011445,
        &[-7.500000000, -42.218738434],
    );
    check(
        Kind::Torus,
        "full",
        json!({"shape":"kumiko"}),
        &[90, 45, 27, 45],
        27.375483827,
        86.571479981,
        &[50., 0., 0.],
    );
}
