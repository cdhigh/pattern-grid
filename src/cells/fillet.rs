//! Exact 2D polygon corner rounding into DXF `LWPOLYLINE` bulge arcs, plus exact area
//! measurement for straight and arc-outlined cells.
use super::*;

/// Round sharp corners of a polygon `CellCandidate` in place, emitting exact circular
/// arcs in `cell.arc_outline`. Non-polygon cells or cells already carrying arc outlines
/// are left untouched.
pub fn round_cell_corners(cell: &mut CellCandidate, radius: f64) {
    if !radius.is_finite()
        || radius <= 1e-4
        || cell.kind != CellKind::FreePoly
        || !cell.arc_outline.is_empty()
    {
        return;
    }
    let raw = if cell.vertices.len() >= 3 {
        &cell.vertices
    } else {
        return;
    };
    let oriented = clip::ccw(raw);
    let mut pts: Vec<Vec2> = Vec::with_capacity(oriented.len());
    for &p in oriented.iter() {
        if pts.last().is_none_or(|&q| dist_sq2(p, q) > 1e-10) {
            pts.push(p);
        }
    }
    if pts.len() > 1 && dist_sq2(pts[0], *pts.last().unwrap()) <= 1e-10 {
        pts.pop();
    }
    let n = pts.len();
    if n < 3 {
        return;
    }

    // Precompute edge lengths, unit directions, and desired tangent setbacks per vertex.
    let mut edge_len = vec![0.0; n];
    let mut edge_dir = vec![[0.0; 2]; n];
    for i in 0..n {
        let d = sub2(pts[(i + 1) % n], pts[i]);
        let l = len2(d);
        if l <= 1e-8 {
            return;
        }
        edge_len[i] = l;
        edge_dir[i] = [d[0] / l, d[1] / l];
    }

    let mut turn = vec![0.0; n];
    let mut setback = vec![0.0; n];
    for i in 0..n {
        let u_in = edge_dir[(i + n - 1) % n];
        let u_out = edge_dir[i];
        let cross = u_in[0] * u_out[1] - u_in[1] * u_out[0];
        let dot = dot2(u_in, u_out);
        let alpha = cross.atan2(dot); // signed exterior turn angle in (-pi, pi)
        if alpha.abs() < 1e-4 || (PI - alpha.abs()) < 1e-4 {
            continue;
        }
        turn[i] = alpha;
        setback[i] = radius * (alpha.abs() * 0.5).tan();
    }

    // Clamp setbacks so adjacent corners on the same edge never overlap or leave zero-length stubs.
    for i in 0..n {
        let next = (i + 1) % n;
        let sum = setback[i] + setback[next];
        let max_sum = edge_len[i] * 0.94;
        if sum > max_sum && sum > 1e-9 {
            let scale = max_sum / sum;
            setback[i] *= scale;
            setback[next] *= scale;
        }
    }

    let mut outline: Vec<(Vec2, f64)> = Vec::with_capacity(n * 2);
    for i in 0..n {
        let t = setback[i];
        let alpha = turn[i];
        if t <= 1e-5 || alpha.abs() < 1e-4 {
            outline.push((pts[i], 0.0));
            continue;
        }
        let u_in = edge_dir[(i + n - 1) % n];
        let u_out = edge_dir[i];
        let p_start = [pts[i][0] - u_in[0] * t, pts[i][1] - u_in[1] * t];
        let p_end = [pts[i][0] + u_out[0] * t, pts[i][1] + u_out[1] * t];
        let bulge = (alpha * 0.25).tan();
        if bulge.is_finite() && bulge.abs() > 1e-6 {
            outline.push((p_start, bulge));
            outline.push((p_end, 0.0));
        } else {
            outline.push((pts[i], 0.0));
        }
    }

    if outline.len() >= 3 && outline.iter().any(|&(_, b)| b.abs() > 1e-6) {
        cell.arc_outline = outline;
    }
}

/// Chamfer sharp corners of a polygon `CellCandidate` in place using equal-distance bevels
/// along adjacent edges (45° chamfer on right-angle corners), emitting straight `vertices`.
pub fn chamfer_cell_corners(cell: &mut CellCandidate, distance: f64) {
    if !distance.is_finite()
        || distance <= 1e-4
        || cell.kind != CellKind::FreePoly
        || !cell.arc_outline.is_empty()
    {
        return;
    }
    let raw = if cell.vertices.len() >= 3 {
        &cell.vertices
    } else {
        return;
    };
    let oriented = clip::ccw(raw);
    let mut pts: Vec<Vec2> = Vec::with_capacity(oriented.len());
    for &p in oriented.iter() {
        if pts.last().is_none_or(|&q| dist_sq2(p, q) > 1e-10) {
            pts.push(p);
        }
    }
    if pts.len() > 1 && dist_sq2(pts[0], *pts.last().unwrap()) <= 1e-10 {
        pts.pop();
    }
    let n = pts.len();
    if n < 3 {
        return;
    }

    let mut edge_len = vec![0.0; n];
    let mut edge_dir = vec![[0.0; 2]; n];
    for i in 0..n {
        let d = sub2(pts[(i + 1) % n], pts[i]);
        let l = len2(d);
        if l <= 1e-8 {
            return;
        }
        edge_len[i] = l;
        edge_dir[i] = [d[0] / l, d[1] / l];
    }

    let mut setback = vec![0.0; n];
    for i in 0..n {
        let u_in = edge_dir[(i + n - 1) % n];
        let u_out = edge_dir[i];
        let cross = u_in[0] * u_out[1] - u_in[1] * u_out[0];
        let dot = dot2(u_in, u_out);
        let alpha = cross.atan2(dot);
        if alpha.abs() < 1e-4 || (PI - alpha.abs()) < 1e-4 {
            continue;
        }
        setback[i] = distance;
    }

    // Clamp setbacks so adjacent chamfers on the same edge never overlap or leave zero-length stubs.
    for i in 0..n {
        let next = (i + 1) % n;
        let sum = setback[i] + setback[next];
        let max_sum = edge_len[i] * 0.94;
        if sum > max_sum && sum > 1e-9 {
            let scale = max_sum / sum;
            setback[i] *= scale;
            setback[next] *= scale;
        }
    }

    let mut beveled: Vec<Vec2> = Vec::with_capacity(n * 2);
    for i in 0..n {
        let t = setback[i];
        if t <= 1e-5 {
            beveled.push(pts[i]);
            continue;
        }
        let u_in = edge_dir[(i + n - 1) % n];
        let u_out = edge_dir[i];
        let p_start = [pts[i][0] - u_in[0] * t, pts[i][1] - u_in[1] * t];
        let p_end = [pts[i][0] + u_out[0] * t, pts[i][1] + u_out[1] * t];
        if dist_sq2(p_start, p_end) > 1e-10 {
            beveled.push(p_start);
            beveled.push(p_end);
        } else {
            beveled.push(pts[i]);
        }
    }

    if beveled.len() >= 3 && poly_area2(&beveled).abs() > 1e-6 {
        cell.outer_radius = radius_sq(&beveled, cell.center).sqrt();
        cell.vertices = beveled;
    }
}

/// Apply corner rounding (fillet) or beveling (chamfer) to all polygon cells when `spec.corner_radius > 0`.
pub fn apply_corner_radius(cells: &mut [CellCandidate], spec: &GridSpec) {
    if spec.corner_radius <= 1e-4 || !spec.supports_corner_radius() {
        return;
    }
    match spec.corner_style {
        CornerStyle::Fillet => {
            for cell in cells {
                round_cell_corners(cell, spec.corner_radius);
            }
        }
        CornerStyle::Chamfer => {
            for cell in cells {
                chamfer_cell_corners(cell, spec.corner_radius);
            }
        }
    }
}

/// Exact 2D area (mm²) of a cell candidate, accounting for circular arcs in `Circle`,
/// `Slot`, `Quatrefoil`, and bulge-encoded `arc_outline`.
pub fn cell_area(cell: &CellCandidate) -> f64 {
    match cell.kind {
        CellKind::Circle => {
            let r = cell.diameter * 0.5;
            if r.is_finite() && r > 0. {
                PI * r * r
            } else {
                0.
            }
        }
        CellKind::Slot => {
            let r = cell.diameter * 0.5;
            if r.is_finite() && r > 0. {
                PI * r * r + 2. * cell.diameter * cell.slot_half_len.max(0.)
            } else {
                0.
            }
        }
        CellKind::Quatrefoil => {
            let r = cell.diameter * 0.25;
            if r.is_finite() && r > 0. {
                (4. + 2. * PI) * r * r
            } else {
                0.
            }
        }
        CellKind::FreePoly => {
            if cell.arc_outline.len() >= 2 {
                let n = cell.arc_outline.len();
                let mut poly_twice = 0.0;
                let mut arc_seg = 0.0;
                for i in 0..n {
                    let (a, bulge) = cell.arc_outline[i];
                    let (b, _) = cell.arc_outline[(i + 1) % n];
                    poly_twice += a[0] * b[1] - b[0] * a[1];
                    if bulge.abs() > 1e-7 {
                        let chord = len2(sub2(b, a));
                        if chord > 1e-9 {
                            let theta = 4.0 * bulge.abs().atan();
                            let half = theta * 0.5;
                            let sin_half = half.sin();
                            if sin_half > 1e-9 {
                                let radius = chord / (2.0 * sin_half);
                                let seg = 0.5 * radius * radius * (theta - theta.sin());
                                arc_seg += if bulge > 0.0 { seg } else { -seg };
                            }
                        }
                    }
                }
                let signed = poly_twice * 0.5 + arc_seg;
                return signed.abs();
            }
            if cell.vertices.len() >= 3 {
                poly_area2(&cell.vertices).abs()
            } else if cell.sides >= 3 && cell.diameter > 0. {
                let r_in = cell.diameter * 0.5;
                let n = cell.sides as f64;
                n * r_in * r_in * (PI / n).tan()
            } else {
                0.
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounds_square_into_exact_quarter_circle_arcs_and_measures_exact_area() {
        let mut sq = CellCandidate {
            kind: CellKind::FreePoly,
            center: [0., 0.],
            diameter: 10.,
            vertices: vec![[-5., -5.], [5., -5.], [5., 5.], [-5., 5.]],
            ..Default::default()
        };
        round_cell_corners(&mut sq, 2.0);
        assert_eq!(sq.arc_outline.len(), 8);
        let arc_bulges: Vec<f64> = sq
            .arc_outline
            .iter()
            .filter(|&&(_, b)| b.abs() > 1e-6)
            .map(|&(_, b)| b)
            .collect();
        assert_eq!(arc_bulges.len(), 4);
        let expected_bulge = (PI / 8.0).tan(); // 90 deg / 4
        for b in arc_bulges {
            assert!((b - expected_bulge).abs() < 1e-9);
        }
        // Area of 10x10 square with R=2 rounded corners = 100 - (4 - pi) * 4
        let expected_area = 100.0 - (4.0 - PI) * 4.0;
        assert!(
            (cell_area(&sq) - expected_area).abs() < 1e-6,
            "got {} vs {}",
            cell_area(&sq),
            expected_area
        );
    }

    #[test]
    fn clamps_oversized_radius_safely_without_degenerate_edges() {
        let mut hex = build_single_cell(
            [0., 0.],
            &GridSpec {
                shape: CellShape::Polygon,
                sides: 6,
                size: 6.,
                ..Default::default()
            },
            false,
        );
        let sharp_area = cell_area(&hex);
        round_cell_corners(&mut hex, 50.0);
        assert_eq!(hex.arc_outline.len(), 12);
        let rounded_area = cell_area(&hex);
        assert!(rounded_area > sharp_area * 0.8 && rounded_area < sharp_area);
    }

    #[test]
    fn chamfers_square_into_exact_bevels_and_dispatches_via_corner_style() {
        let mut sq = CellCandidate {
            kind: CellKind::FreePoly,
            center: [0., 0.],
            diameter: 10.,
            vertices: vec![[-5., -5.], [5., -5.], [5., 5.], [-5., 5.]],
            ..Default::default()
        };
        let spec = GridSpec {
            shape: CellShape::Square,
            corner_style: CornerStyle::Chamfer,
            corner_radius: 2.0,
            ..Default::default()
        };
        apply_corner_radius(std::slice::from_mut(&mut sq), &spec);
        assert!(
            sq.arc_outline.is_empty(),
            "chamfer must emit straight edges"
        );
        assert_eq!(sq.vertices.len(), 8);
        // 10x10 square with 2x2 chamfer on all 4 corners => 100 - 4 * (0.5 * 2 * 2) = 92.
        let expected_area = 92.0;
        assert!(
            (cell_area(&sq) - expected_area).abs() < 1e-6,
            "got {} vs {}",
            cell_area(&sq),
            expected_area
        );

        // Oversized chamfer clamps safely without degenerate edges.
        let mut hex = build_single_cell(
            [0., 0.],
            &GridSpec {
                shape: CellShape::Polygon,
                sides: 6,
                size: 6.,
                ..Default::default()
            },
            false,
        );
        let sharp_area = cell_area(&hex);
        chamfer_cell_corners(&mut hex, 50.0);
        assert_eq!(hex.vertices.len(), 12);
        let beveled_area = cell_area(&hex);
        assert!(beveled_area > sharp_area * 0.7 && beveled_area < sharp_area);
    }
}
