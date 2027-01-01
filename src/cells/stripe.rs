//! Full-span stripes (bottle-cap ribs, flutes, slatted grilles) with rounded or square ends.
use super::*;

pub(crate) fn make_stripe(
    center: Vec2,
    width: f64,
    length: f64,
    angle_deg: f64,
    end: StripeEnd,
) -> Option<CellCandidate> {
    if !width.is_finite() || !length.is_finite() || width < 0.1 {
        return None;
    }
    let hw = width * 0.5;
    match end {
        StripeEnd::Rounded => {
            if length < width - 1e-6 {
                return None;
            }
            let half = ((length - width) * 0.5).max(0.);
            let slot_angle = angle_deg + 90.;
            Some(CellCandidate {
                kind: CellKind::Slot,
                center,
                diameter: width,
                angle_deg: slot_angle,
                slot_half_len: half,
                outer_radius: half + hw,
                check_points: slot_check_points(center, width, half, slot_angle),
                ..Default::default()
            })
        }
        StripeEnd::Square => {
            if length < 0.1 {
                return None;
            }
            let hl = length * 0.5;
            let theta = radians(angle_deg);
            let vertices = [[-hw, -hl], [hw, -hl], [hw, hl], [-hw, hl]]
                .into_iter()
                .map(|p| add2(center, rot2(p, theta)))
                .collect();
            Some(CellCandidate {
                kind: CellKind::FreePoly,
                center,
                diameter: width,
                sides: 4,
                angle_deg,
                outer_radius: hw.hypot(hl),
                vertices,
                ..Default::default()
            })
        }
    }
}

pub(super) fn generate(domain: Domain2D, spec: &GridSpec, margin: f64) -> Vec<CellCandidate> {
    if spec.is_wave_stripe() {
        return super::wave::generate(domain, spec, margin);
    }
    let width_dom = domain.u_max - domain.u_min;
    let height_dom = domain.v_max - domain.v_min;
    if width_dom <= 1e-6 || height_dom <= 1e-6 {
        return vec![];
    }
    let size = spec.size;
    let pitch = size + spec.web;
    if pitch <= 1e-6 {
        return vec![];
    }
    let wrap = spec.wrap_width.filter(|&w| w > 1e-3);
    let aligned_to = |target: f64, period: f64| {
        let d = (spec.angle_deg - target).rem_euclid(period);
        d < 0.5 || period - d < 0.5
    };
    let aligned_v = aligned_to(0., 180.);
    let aligned_h = aligned_to(90., 180.);
    let seamless = wrap.is_some() && spec.seamless_wrap && aligned_v;

    if seamless {
        let wrap_width = wrap.unwrap();
        let cols = (wrap_width / pitch).round().max(3.) as i32;
        let actual_pitch = wrap_width / cols as f64;
        let scale = (actual_pitch / pitch).min(1.);
        let stripe_width = (size * scale).max(0.4);
        let v0 = domain.v_min + margin;
        let v1 = domain.v_max - margin;
        let len = v1 - v0;
        let mid_v = (v0 + v1) * 0.5;
        let phase_u = spec
            .anchor_uv
            .map(|a| a[0].rem_euclid(actual_pitch))
            .unwrap_or(0.5 * actual_pitch);
        let mut cells = Vec::with_capacity(cols as usize);
        for col in 0..cols {
            let mut u = -wrap_width * 0.5 + col as f64 * actual_pitch + phase_u;
            if u > wrap_width * 0.5 - 1e-6 {
                u -= wrap_width;
            }
            if let Some(cell) = make_stripe([u, mid_v], stripe_width, len, 0., spec.stripe_end) {
                cells.push(cell);
            }
        }
        return cells;
    }

    if let Some(wrap_width) = wrap
        && spec.seamless_wrap
        && aligned_h
    {
        // Quantize the left endpoint to 1e-6 so (x_hi - x_lo) stays within 0.5e-6 of
        // TAU * r after DXF emission, triggering SolidCraft's exact analytical full-turn
        // ring emboss (`emboss_full_bands`).
        let x_lo = (-(wrap_width * 0.5) * 1e6).round() / 1e6;
        let x_hi = x_lo + wrap_width;
        let hw = size * 0.5;
        let eff_margin = margin.max(0.05);
        let v_lo = domain.v_min + eff_margin;
        let v_hi = domain.v_max - eff_margin;
        let span_v = (v_hi - v_lo).max(0.);
        if span_v < size - 1e-6 {
            return vec![];
        }
        let origin_v = spec
            .anchor_uv
            .map(|a| a[1])
            .unwrap_or((domain.v_min + domain.v_max) * 0.5);
        let phase_v = if spec.anchor_uv.is_some() {
            0.
        } else {
            phase(span_v, hw, pitch)
        };
        let a_lo = v_lo + hw - 1e-6;
        let a_hi = v_hi - hw + 1e-6;
        let row_min = ((a_lo - origin_v - phase_v) / pitch).floor() as i32 - 1;
        let row_max = ((a_hi - origin_v - phase_v) / pitch).ceil() as i32 + 1;
        let mut cells = Vec::new();
        for row in row_min..=row_max {
            let v = origin_v + row as f64 * pitch + phase_v;
            if v < a_lo || v > a_hi {
                continue;
            }
            let vertices = vec![
                [x_lo, v - hw],
                [x_hi, v - hw],
                [x_hi, v + hw],
                [x_lo, v + hw],
            ];
            let mut cell = free_poly(vertices, size);
            cell.center = [0.5 * (x_lo + x_hi), v];
            cell.sides = 4;
            cell.angle_deg = 90.;
            cells.push(cell);
        }
        return cells;
    }

    let origin = spec.anchor_uv.unwrap_or([
        (domain.u_min + domain.u_max) * 0.5,
        (domain.v_min + domain.v_max) * 0.5,
    ]);
    let theta = radians(spec.angle_deg);
    let (s, c) = theta.sin_cos();
    let across = [c, s];
    let along = [-s, c];
    let corners = [
        [domain.u_min, domain.v_min],
        [domain.u_max, domain.v_min],
        [domain.u_max, domain.v_max],
        [domain.u_min, domain.v_max],
    ];
    let (mut a_min, mut a_max) = (f64::INFINITY, f64::NEG_INFINITY);
    let (mut l_min, mut l_max) = (f64::INFINITY, f64::NEG_INFINITY);
    for corner in corners {
        let rel = sub2(corner, origin);
        let a = dot2(rel, across);
        let l = dot2(rel, along);
        a_min = a_min.min(a);
        a_max = a_max.max(a);
        l_min = l_min.min(l);
        l_max = l_max.max(l);
    }
    let span_a = ((a_max - a_min) - 2. * margin).max(0.);
    let phase_a = if spec.anchor_uv.is_some() {
        0.
    } else {
        phase(span_a, size * 0.5, pitch)
    };
    let (l0, l1) = if aligned_v {
        (l_min + margin, l_max - margin)
    } else {
        (l_min, l_max)
    };
    let len = l1 - l0;
    let mid_l = (l0 + l1) * 0.5;
    let pad_a = if spec.clip == CellClip::Whole || spec.stripe_end == StripeEnd::Rounded {
        margin + size * 0.5 - 1e-6
    } else {
        margin - size * 0.5 - 1e-6
    };
    let a_lo = a_min + pad_a;
    let a_hi = a_max - pad_a;
    let col_min = ((a_lo - phase_a) / pitch).floor() as i32 - 1;
    let col_max = ((a_hi - phase_a) / pitch).ceil() as i32 + 1;
    let mut cells = Vec::new();
    for col in col_min..=col_max {
        let a = col as f64 * pitch + phase_a;
        if a < a_lo || a > a_hi {
            continue;
        }
        let center = add2(origin, add2(scale2(across, a), scale2(along, mid_l)));
        if let Some(cell) = make_stripe(center, size, len, spec.angle_deg, spec.stripe_end) {
            cells.push(cell);
        }
    }
    cells
}

/// Trim stripes exactly against the outer boundary and interior holes.
/// Rounded stripes keep true semicircular DXF arcs at every trimmed end;
/// square stripes split cleanly around holes and clip flush to outer edges.
pub(super) fn clip(
    candidates: Vec<CellCandidate>,
    outer: &[Vec2],
    holes: &[Vec<Vec2>],
    spec: &GridSpec,
    margin: f64,
    skip_x: bool,
) -> Vec<CellCandidate> {
    if spec.is_wave_stripe() {
        return super::wave::clip(candidates, outer, holes, spec, margin, skip_x);
    }
    if candidates.is_empty() || outer.len() < 3 {
        return candidates;
    }
    let outer_ccw = super::clip::ccw(outer);
    let hole_polys: Vec<_> = holes
        .iter()
        .filter(|h| h.len() >= 3)
        .map(|h| super::clip::ccw(h))
        .collect();
    if skip_x && hole_polys.is_empty() {
        return candidates;
    }

    let theta = radians(spec.angle_deg);
    let (s, c) = theta.sin_cos();
    let across = [c, s];
    let along = [-s, c];
    let pad = margin.max(0.);

    match spec.stripe_end {
        StripeEnd::Rounded => {
            let mut out = Vec::with_capacity(candidates.len());
            for cell in candidates {
                let width = cell.diameter;
                let hw = width * 0.5;
                let nominal_len = 2. * cell.slot_half_len + width;
                let mut segs = line_poly_intervals(cell.center, along, &outer_ccw);
                if segs.is_empty() {
                    continue;
                }
                for hole in &hole_polys {
                    for hole_seg in line_poly_intervals(cell.center, along, hole) {
                        segs = subtract_interval(segs, hole_seg.0, hole_seg.1);
                    }
                }
                let clear = pad + hw;
                for (a, b) in edges2(&outer_ccw) {
                    if skip_x && is_vertical_wrap_edge(a, b) {
                        continue;
                    }
                    if let Some((lo, hi)) = line_stadium_interval(cell.center, along, a, b, clear) {
                        segs = subtract_interval(segs, lo, hi);
                    }
                }
                for hole in &hole_polys {
                    for (a, b) in edges2(hole) {
                        if let Some((lo, hi)) =
                            line_stadium_interval(cell.center, along, a, b, clear)
                        {
                            segs = subtract_interval(segs, lo, hi);
                        }
                    }
                }
                for (t0, t1) in segs {
                    let t0 = t0.max(-cell.slot_half_len);
                    let t1 = t1.min(cell.slot_half_len);
                    if t1 < t0 - 1e-6 {
                        continue;
                    }
                    let len = (t1 - t0).max(0.) + width;
                    if len < width - 1e-6 {
                        continue;
                    }
                    if spec.clip == CellClip::Whole && len + 1e-3 < nominal_len {
                        continue;
                    }
                    let mid = add2(cell.center, scale2(along, (t0 + t1) * 0.5));
                    if let Some(trimmed) =
                        make_stripe(mid, width, len, spec.angle_deg, StripeEnd::Rounded)
                    {
                        out.push(trimmed);
                    }
                }
            }
            out
        }
        StripeEnd::Square => {
            let mut split = Vec::with_capacity(candidates.len());
            for cell in candidates {
                let width = cell.diameter;
                let hw = width * 0.5;
                // Recover exact [t_min, t_max] along the stripe from its 4 corners.
                let (mut t_lo, mut t_hi) = (f64::INFINITY, f64::NEG_INFINITY);
                for &v in &cell.vertices {
                    let t = dot2(sub2(v, cell.center), along);
                    t_lo = t_lo.min(t);
                    t_hi = t_hi.max(t);
                }
                if !t_lo.is_finite() || t_hi - t_lo < 0.1 {
                    continue;
                }
                let mut segs = vec![(t_lo, t_hi)];
                // Split square stripes cleanly around any interior holes overlapping the strip.
                for hole in &hole_polys {
                    let (mut ha_min, mut ha_max) = (f64::INFINITY, f64::NEG_INFINITY);
                    let (mut hl_min, mut hl_max) = (f64::INFINITY, f64::NEG_INFINITY);
                    for &v in hole.iter() {
                        let rel = sub2(v, cell.center);
                        let a = dot2(rel, across);
                        let l = dot2(rel, along);
                        ha_min = ha_min.min(a);
                        ha_max = ha_max.max(a);
                        hl_min = hl_min.min(l);
                        hl_max = hl_max.max(l);
                    }
                    if ha_min < hw + pad - 1e-6 && ha_max > -(hw + pad) + 1e-6 {
                        // Compute tighter longitudinal span from points within the strip band.
                        let mut cut_lo = f64::INFINITY;
                        let mut cut_hi = f64::NEG_INFINITY;
                        for (a, b) in edges2(hole) {
                            if let Some((e_lo, e_hi)) =
                                edge_band_span(cell.center, across, along, a, b, hw + pad)
                            {
                                cut_lo = cut_lo.min(e_lo);
                                cut_hi = cut_hi.max(e_hi);
                            }
                        }
                        if cut_lo.is_finite() && cut_hi > cut_lo {
                            segs = subtract_interval(segs, cut_lo - pad, cut_hi + pad);
                        } else {
                            segs = subtract_interval(segs, hl_min - pad, hl_max + pad);
                        }
                    }
                }
                for (t0, t1) in segs {
                    let len = t1 - t0;
                    if len < 0.1 {
                        continue;
                    }
                    let mid = add2(cell.center, scale2(along, (t0 + t1) * 0.5));
                    if let Some(piece) =
                        make_stripe(mid, width, len, spec.angle_deg, StripeEnd::Square)
                    {
                        split.push(piece);
                    }
                }
            }
            // Clip each rectangular segment against the outer polygon (and any remaining holes).
            let mut out = Vec::with_capacity(split.len());
            let mut scratch = Vec::new();
            let convex = is_convex_ccw2(&outer_ccw);
            let outer_planes: Vec<_> = edges2(&outer_ccw)
                .filter_map(|(a, b)| {
                    if skip_x && is_vertical_wrap_edge(a, b) {
                        return None;
                    }
                    let [dx, dy] = sub2(b, a);
                    let len = dx.hypot(dy);
                    (len > 1e-8).then(|| {
                        let normal = [dy / len, -dx / len];
                        (a, b, normal, dot2(a, normal) - pad)
                    })
                })
                .collect();
            let min_area = (spec.size * 0.15).max(0.08);
            for cell in split {
                let hw = cell.diameter * 0.5;
                if spec.clip == CellClip::Whole {
                    let all_in = cell.vertices.iter().all(|&p| {
                        point_in_poly2(&outer_ccw, p)
                            && !poly_edge_within_dist2(&outer_ccw, p, pad - 1e-3)
                    });
                    if all_in {
                        out.push(cell);
                    }
                    continue;
                }
                if convex {
                    let mut poly = cell.vertices.clone();
                    for &(_, _, normal, rhs) in &outer_planes {
                        clip_in_place(&mut poly, &mut scratch, normal, rhs);
                        if poly.len() < 3 {
                            break;
                        }
                    }
                    if poly.len() >= 3 && poly_area2(&poly).abs() >= min_area {
                        // Ensure the clipped strip kept meaningful width (avoid razor slivers).
                        let (mut a0, mut a1) = (f64::INFINITY, f64::NEG_INFINITY);
                        for &p in &poly {
                            let a = dot2(sub2(p, cell.center), across);
                            a0 = a0.min(a);
                            a1 = a1.max(a);
                        }
                        if a1 - a0 >= (hw * 0.4).max(0.15) {
                            let mut c = free_poly(poly, cell.diameter);
                            c.angle_deg = cell.angle_deg;
                            out.push(c);
                        }
                    }
                } else {
                    // Concave outer polygon: use centerline intervals trimmed by outer edges,
                    // clamped to this segment's existing longitudinal extent.
                    let (mut c_lo, mut c_hi) = (f64::INFINITY, f64::NEG_INFINITY);
                    for &v in &cell.vertices {
                        let t = dot2(sub2(v, cell.center), along);
                        c_lo = c_lo.min(t);
                        c_hi = c_hi.max(t);
                    }
                    let mut segs = line_poly_intervals(cell.center, along, &outer_ccw);
                    let clear = pad + hw;
                    for (a, b) in edges2(&outer_ccw) {
                        if let Some((lo, hi)) =
                            line_stadium_interval(cell.center, along, a, b, clear)
                        {
                            segs = subtract_interval(segs, lo, hi);
                        }
                    }
                    for (t0, t1) in segs {
                        let e0 = (t0 - hw).max(c_lo);
                        let e1 = (t1 + hw).min(c_hi);
                        let len = e1 - e0;
                        if len < 0.1 {
                            continue;
                        }
                        let mid = add2(cell.center, scale2(along, (e0 + e1) * 0.5));
                        if let Some(piece) =
                            make_stripe(mid, cell.diameter, len, spec.angle_deg, StripeEnd::Square)
                        {
                            out.push(piece);
                        }
                    }
                }
            }
            out
        }
    }
}

fn is_vertical_wrap_edge(a: Vec2, b: Vec2) -> bool {
    let [dx, dy] = sub2(b, a);
    let len = dx.hypot(dy);
    len > 1e-8 && (dy / len).abs() > 0.9
}

fn scale2(v: Vec2, s: f64) -> Vec2 {
    [v[0] * s, v[1] * s]
}

/// Intersect the line `origin + t * dir` with a simple closed polygon, returning sorted `[t0, t1]`
/// intervals where the line is inside the polygon.
fn line_poly_intervals(origin: Vec2, dir: Vec2, poly: &[Vec2]) -> Vec<(f64, f64)> {
    let perp = [-dir[1], dir[0]];
    let mut ts = Vec::new();
    for (a, b) in edges2(poly) {
        let da = dot2(sub2(a, origin), perp);
        let db = dot2(sub2(b, origin), perp);
        // Half-open endpoint rule prevents double-counting vertices.
        if (da > 0.) != (db > 0.) {
            let frac = da / (da - db);
            let hit = [a[0] + (b[0] - a[0]) * frac, a[1] + (b[1] - a[1]) * frac];
            ts.push(dot2(sub2(hit, origin), dir));
        }
    }
    ts.sort_by(f64::total_cmp);
    ts.as_chunks::<2>()
        .0
        .iter()
        .filter_map(|&[a, b]| (b > a + 1e-9).then_some((a, b)))
        .collect()
}

/// Exact interval `(lo, hi)` of line parameters `t` where `dist(origin + t * dir, seg(a, b)) < r`.
fn line_stadium_interval(origin: Vec2, dir: Vec2, a: Vec2, b: Vec2, r: f64) -> Option<(f64, f64)> {
    if r <= 0. {
        return None;
    }
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    let mut include = |x0: f64, x1: f64| {
        if x1 > x0 {
            lo = lo.min(x0);
            hi = hi.max(x1);
        }
    };
    let r2 = r * r;
    for end in [a, b] {
        let w = sub2(origin, end);
        let b_coef = dot2(w, dir);
        let c_coef = dot2(w, w) - r2;
        let disc = b_coef * b_coef - c_coef;
        if disc > 0. {
            let root = disc.sqrt();
            include(-b_coef - root, -b_coef + root);
        }
    }
    let ab = sub2(b, a);
    let len = len2(ab);
    if len > 1e-9 {
        let u = scale2(ab, 1. / len);
        let n = [-u[1], u[0]];
        let w = sub2(origin, a);
        let (mut t0, mut t1) = (f64::NEG_INFINITY, f64::INFINITY);
        let mut clamp_band = |val0: f64, rate: f64, min_v: f64, max_v: f64| -> bool {
            if rate.abs() < 1e-12 {
                val0 >= min_v && val0 <= max_v
            } else {
                let a_t = (min_v - val0) / rate;
                let b_t = (max_v - val0) / rate;
                t0 = t0.max(a_t.min(b_t));
                t1 = t1.min(a_t.max(b_t));
                t1 > t0
            }
        };
        if clamp_band(dot2(w, u), dot2(dir, u), 0., len)
            && clamp_band(dot2(w, n), dot2(dir, n), -r, r)
        {
            include(t0, t1);
        }
    }
    (hi > lo).then_some((lo, hi))
}

fn edge_band_span(
    origin: Vec2,
    across: Vec2,
    along: Vec2,
    a: Vec2,
    b: Vec2,
    half_band: f64,
) -> Option<(f64, f64)> {
    let ra = sub2(a, origin);
    let rb = sub2(b, origin);
    let aa = dot2(ra, across);
    let ab = dot2(rb, across);
    let la = dot2(ra, along);
    let lb = dot2(rb, along);
    let da = ab - aa;
    let (mut s0, mut s1) = (0_f64, 1_f64);
    if da.abs() < 1e-12 {
        if aa < -half_band || aa > half_band {
            return None;
        }
    } else {
        let t0 = (-half_band - aa) / da;
        let t1 = (half_band - aa) / da;
        s0 = s0.max(t0.min(t1));
        s1 = s1.min(t0.max(t1));
        if s1 < s0 {
            return None;
        }
    }
    let p0 = la + (lb - la) * s0;
    let p1 = la + (lb - la) * s1;
    Some((p0.min(p1), p0.max(p1)))
}

fn subtract_interval(segs: Vec<(f64, f64)>, cut_lo: f64, cut_hi: f64) -> Vec<(f64, f64)> {
    if cut_hi <= cut_lo {
        return segs;
    }
    let mut out = Vec::with_capacity(segs.len() + 1);
    for (a, b) in segs {
        if cut_hi <= a || cut_lo >= b {
            out.push((a, b));
        } else {
            if cut_lo > a + 1e-9 {
                out.push((a, cut_lo));
            }
            if cut_hi < b - 1e-9 {
                out.push((cut_hi, b));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounded_stripes_split_around_center_hole_with_exact_margin() {
        let domain = Domain2D {
            u_min: -20.,
            u_max: 20.,
            v_min: -15.,
            v_max: 15.,
        };
        let outer = [[-20., -15.], [20., -15.], [20., 15.], [-20., 15.]];
        let holes = [vec![[-3., -3.], [3., -3.], [3., 3.], [-3., 3.]]];
        let spec = GridSpec {
            shape: CellShape::Stripe,
            stripe_end: StripeEnd::Rounded,
            size: 2.,
            web: 2.,
            ..Default::default()
        };
        let raw = generate(domain, &spec, 1.5);
        let kept = clip(raw, &outer, &holes, &spec, 1.5, false);
        assert!(kept.len() > 8);
        for cell in &kept {
            assert_eq!(cell.kind, CellKind::Slot);
            for &pt in cell.check_points() {
                assert!(pt[0].abs() <= 20. - 1.5 + 1e-5);
                assert!(pt[1].abs() <= 15. - 1.5 + 1e-5);
                assert!(
                    !point_in_poly2(&holes[0], pt)
                        && !poly_edge_within_dist2(&holes[0], pt, 1.5 - 1e-5),
                    "point ({:.3}, {:.3}) violated hole margin",
                    pt[0],
                    pt[1]
                );
            }
        }
        // Center stripes crossing the hole split into an upper and lower rounded segment.
        let center_stripes: Vec<_> = kept.iter().filter(|c| c.center[0].abs() < 3.).collect();
        assert!(center_stripes.iter().any(|c| c.center[1] > 4.));
        assert!(center_stripes.iter().any(|c| c.center[1] < -4.));
    }

    #[test]
    fn square_stripes_rotate_and_clip_flush_to_rectangle() {
        let domain = Domain2D {
            u_min: -20.,
            u_max: 20.,
            v_min: -10.,
            v_max: 10.,
        };
        let outer = [[-20., -10.], [20., -10.], [20., 10.], [-20., 10.]];
        let spec = GridSpec {
            shape: CellShape::Stripe,
            stripe_end: StripeEnd::Square,
            size: 3.,
            web: 2.,
            angle_deg: 45.,
            ..Default::default()
        };
        let kept = clip(generate(domain, &spec, 1.), &outer, &[], &spec, 1., false);
        assert!(!kept.is_empty());
        for cell in &kept {
            assert_eq!(cell.kind, CellKind::FreePoly);
            for &[x, y] in &cell.vertices {
                assert!(x.abs() <= 19. + 1e-5 && y.abs() <= 9. + 1e-5);
            }
        }
    }

    #[test]
    fn two_pass_bend_seam_clip_preserves_outer_margin_for_rounded_and_square_stripes() {
        let domain = Domain2D {
            u_min: 0.,
            u_max: 120.,
            v_min: 0.,
            v_max: 80.,
        };
        let margin = 4.0;
        let outer_ext = [[0., 0.], [70., 0.], [70., 80.], [0., 80.]];
        // Pass 2 strip rect spans +/-10 beyond v_min..v_max, as in `chain.rs`.
        let strip_rect = [[0., -10.], [59.25, -10.], [59.25, 90.], [0., 90.]];
        for end in [StripeEnd::Rounded, StripeEnd::Square] {
            for angle_deg in [0.0, 90.0] {
                let spec = GridSpec {
                    shape: CellShape::Stripe,
                    stripe_end: end,
                    size: 4.0,
                    web: 1.5,
                    angle_deg,
                    ..Default::default()
                };
                let raw = generate(domain, &spec, margin);
                let pass1 = clip(raw, &outer_ext, &[], &spec, margin, false);
                let pass2 = clip(
                    pass1,
                    &strip_rect,
                    &[],
                    &GridSpec {
                        clip: CellClip::Free,
                        ..spec
                    },
                    0.0,
                    false,
                );
                assert!(
                    !pass2.is_empty(),
                    "expected stripes for {end:?} angle={angle_deg}"
                );
                for cell in &pass2 {
                    for &[x, y] in cell.check_points() {
                        assert!(
                            y >= margin - 1e-4 && y <= 80.0 - margin + 1e-4,
                            "{end:?} angle={angle_deg} violated v margin {margin}: y={y:.3}"
                        );
                        assert!(
                            x >= margin - 1e-4 && x <= 59.25 + 1e-4,
                            "{end:?} angle={angle_deg} violated u bounds: x={x:.3}"
                        );
                    }
                }
            }
        }
    }
}
