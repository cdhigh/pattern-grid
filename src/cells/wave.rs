//! Exact G1-tangent circular-arc wavy stripes (in-phase parallel and 180° opposed)
//! with uniform normal width, exact minimum web clearance, rounded or square ends,
//! arbitrary boundary/hole clipping, and seamless 360° cylinder wrap.
use super::*;

#[derive(Clone, Copy, Debug)]
pub(super) struct WaveGeom {
    pub size: f64,
    pub half_len: f64,
    pub alpha: f64,
    pub radius: f64,
    pub amplitude: f64,
    pub pitch_x: f64,
    pub opposed: bool,
}

impl WaveGeom {
    pub(super) fn new(
        size: f64,
        web: f64,
        slot_ratio: f64,
        wave_amplitude: f64,
        opposed: bool,
    ) -> Self {
        let ratio = slot_ratio.clamp(1.0, 8.0);
        let amp = wave_amplitude.clamp(0.1, 1.0);
        let half_len = size * ratio;
        // Keep inner arc radius R - size/2 >= 0.15 * size so walls stay strictly smooth and monotonic.
        let alpha_max = (PI / 3.0).min((ratio / 1.3).min(1.0).asin());
        let alpha = (amp * alpha_max).max(1e-3);
        let sin_a = alpha.sin();
        let cos_a = alpha.cos();
        let radius = half_len / (2.0 * sin_a);
        let amplitude = 0.5 * half_len * (0.5 * alpha).tan();
        let pitch_x = if opposed {
            size + web + 2.0 * amplitude
        } else {
            let term = (2.0 * radius + size + web).powi(2) - half_len * half_len;
            (term.max(0.0).sqrt() - 2.0 * radius * cos_a).max(size + web)
        };
        Self {
            size,
            half_len,
            alpha,
            radius,
            amplitude,
            pitch_x,
            opposed,
        }
    }

    /// Evaluate centerline `(x, y)` and rightward unit normal `(nx, ny)` in local wave
    /// coordinates at longitudinal parameter `u_y = l - y_origin` for a stripe centered at `x_c`.
    fn spine_at(&self, x_c: f64, u_y: f64, flip: bool) -> (Vec2, Vec2) {
        let h = self.half_len;
        let k = (u_y / h).floor() as i32;
        let sgn = if (k.rem_euclid(2) == 0) ^ flip {
            1.0
        } else {
            -1.0
        };
        let yc = (k as f64 + 0.5) * h;
        let cx = x_c - sgn * self.radius * self.alpha.cos();
        let sin_a = self.alpha.sin();
        let phi = ((u_y - yc) / self.radius).clamp(-sin_a, sin_a).asin();
        let (sp, cp) = phi.sin_cos();
        let pt = [cx + sgn * self.radius * cp, yc + self.radius * sp];
        let normal = [cp, sgn * sp];
        (pt, normal)
    }

    /// Build exact CCW `arc_outline` in local `(x, y)` wave coordinates on `u_y in [u0, u1]`.
    fn build_local_arc_outline(
        &self,
        x_c: f64,
        u0: f64,
        u1: f64,
        flip: bool,
        end: StripeEnd,
    ) -> Vec<(Vec2, f64)> {
        let h = self.half_len;
        let hw = self.size * 0.5;
        let sin_a = self.alpha.sin();
        let cos_a = self.alpha.cos();
        let k0 = (u0 / h).floor() as i32;
        let k1 = ((u1 - 1e-9) / h).floor().max(k0 as f64) as i32;

        struct Seg {
            sgn: f64,
            cx: f64,
            yc: f64,
            phi_a: f64,
            phi_b: f64,
        }
        let mut segs = Vec::with_capacity((k1 - k0 + 1).max(1) as usize);
        for k in k0..=k1 {
            let lo = u0.max(k as f64 * h);
            let hi = u1.min((k + 1) as f64 * h);
            if hi - lo <= 1e-8 {
                continue;
            }
            let sgn = if (k.rem_euclid(2) == 0) ^ flip {
                1.0
            } else {
                -1.0
            };
            let yc = (k as f64 + 0.5) * h;
            let cx = x_c - sgn * self.radius * cos_a;
            let phi_a = ((lo - yc) / self.radius).clamp(-sin_a, sin_a).asin();
            let phi_b = ((hi - yc) / self.radius).clamp(-sin_a, sin_a).asin();
            if phi_b - phi_a > 1e-7 {
                segs.push(Seg {
                    sgn,
                    cx,
                    yc,
                    phi_a,
                    phi_b,
                });
            }
        }
        if segs.is_empty() {
            return vec![];
        }

        let wall_pt = |seg: &Seg, phi: f64, side: f64| -> Vec2 {
            let (sp, cp) = phi.sin_cos();
            let r = self.radius + seg.sgn * side * hw;
            [seg.cx + seg.sgn * r * cp, seg.yc + r * sp]
        };

        let mut outline = Vec::with_capacity(segs.len() * 2 + 2);
        // 1. Right wall going UP.
        for seg in &segs {
            let p_start = wall_pt(seg, seg.phi_a, 1.0);
            let bulge = seg.sgn * (0.25 * (seg.phi_b - seg.phi_a)).tan();
            outline.push((p_start, bulge));
        }
        // 2. Top end cap: from right wall top to left wall top.
        let last = segs.last().unwrap();
        let top_right = wall_pt(last, last.phi_b, 1.0);
        let cap_bulge = if end == StripeEnd::Rounded { 1.0 } else { 0.0 };
        outline.push((top_right, cap_bulge));
        // 3. Left wall going DOWN.
        for seg in segs.iter().rev() {
            let p_start = wall_pt(seg, seg.phi_b, -1.0);
            let bulge = -seg.sgn * (0.25 * (seg.phi_b - seg.phi_a)).tan();
            outline.push((p_start, bulge));
        }
        // 4. Bottom end cap: from left wall bottom to right wall bottom.
        let first = &segs[0];
        let bot_left = wall_pt(first, first.phi_a, -1.0);
        outline.push((bot_left, cap_bulge));
        outline
    }
}

/// Solve an effective stripe width `<= size` whose wave pitch fits `target_pitch`
/// while preserving `web`, `slot_ratio`, and `wave_amplitude`.
fn fit_size_for_pitch(
    target_pitch: f64,
    size: f64,
    web: f64,
    slot_ratio: f64,
    wave_amplitude: f64,
    opposed: bool,
) -> f64 {
    let base = WaveGeom::new(size, web, slot_ratio, wave_amplitude, opposed);
    if base.pitch_x <= target_pitch + 1e-9 {
        return size;
    }
    let mut lo = 0.2_f64.min(size);
    let mut hi = size;
    for _ in 0..24 {
        let mid = 0.5 * (lo + hi);
        let g = WaveGeom::new(mid, web, slot_ratio, wave_amplitude, opposed);
        if g.pitch_x <= target_pitch {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo.max(0.2)
}

#[allow(clippy::too_many_arguments)]
fn make_wave_stripe(
    x_c: f64,
    y_lo: f64,
    y_hi: f64,
    y_origin: f64,
    flip: bool,
    col: i32,
    geom: WaveGeom,
    angle_deg: f64,
    end: StripeEnd,
    clip_ends_to_y: Option<(f64, f64)>,
) -> Option<CellCandidate> {
    if !y_lo.is_finite() || !y_hi.is_finite() || y_hi - y_lo < 0.05 || geom.size < 0.1 {
        return None;
    }
    let hw = geom.size * 0.5;
    let ext = if clip_ends_to_y.is_some() {
        hw * geom.alpha.sin() + 0.05
    } else {
        0.0
    };
    let u0 = y_lo - ext - y_origin;
    let u1 = y_hi + ext - y_origin;
    let mut local_outline = geom.build_local_arc_outline(x_c, u0, u1, flip, end);
    if local_outline.len() < 3 {
        return None;
    }
    if let Some((v0, v1)) = clip_ends_to_y {
        let u_lo = v0 - y_origin;
        let u_hi = v1 - y_origin;
        local_outline = super::clip::clip_arc_loop(&local_outline, [0.0, -1.0], -u_lo)?;
        if local_outline.len() < 3 {
            return None;
        }
        local_outline = super::clip::clip_arc_loop(&local_outline, [0.0, 1.0], u_hi)?;
        if local_outline.len() < 3 {
            return None;
        }
    }

    let (s, c) = radians(angle_deg).sin_cos();
    let to_world = |[lx, ly]: Vec2| -> Vec2 {
        let y_abs = ly + y_origin;
        [lx * c - y_abs * s, lx * s + y_abs * c]
    };
    let arc_outline: Vec<(Vec2, f64)> = local_outline
        .into_iter()
        .map(|(p, b)| (to_world(p), b))
        .collect();
    let vertices = super::clip::sample_arc_outline(&arc_outline);
    if vertices.len() < 3 || poly_area2(&vertices).abs() < 1e-4 {
        return None;
    }
    let y_mid = 0.5 * (y_lo + y_hi);
    let center = [x_c * c - y_mid * s, x_c * s + y_mid * c];
    let outer_radius = radius_sq(&vertices, center).sqrt();
    Some(CellCandidate {
        kind: CellKind::FreePoly,
        center,
        diameter: geom.size,
        sides: vertices.len(),
        angle_deg,
        slot_half_len: 0.5 * (y_hi - y_lo),
        vertices,
        arc_outline,
        outer_radius,
        lattice: Some(Lattice {
            parity: flip,
            row: 0,
            col,
            pitch_x: geom.pitch_x,
            pitch_y: geom.half_len * 2.0,
        }),
        wave_origin_l: y_origin,
        ..Default::default()
    })
}

pub(super) fn lattice_pitch(spec: &GridSpec) -> LatticePitch {
    let g = WaveGeom::new(
        spec.size,
        spec.web,
        spec.slot_ratio,
        spec.wave_amplitude,
        spec.stripe_style == StripeStyle::WaveAlt,
    );
    LatticePitch {
        pitch_x: if g.opposed {
            2.0 * g.pitch_x
        } else {
            g.pitch_x
        },
        pitch_y: 2.0 * g.half_len,
        stagger: 0.0,
        outer_radius: g.size * 0.5 + g.amplitude,
    }
}

pub(super) fn generate(domain: Domain2D, spec: &GridSpec, margin: f64) -> Vec<CellCandidate> {
    let width_dom = domain.u_max - domain.u_min;
    let height_dom = domain.v_max - domain.v_min;
    if width_dom <= 1e-6 || height_dom <= 1e-6 {
        return vec![];
    }
    let opposed = spec.stripe_style == StripeStyle::WaveAlt;
    let base_geom = WaveGeom::new(
        spec.size,
        spec.web,
        spec.slot_ratio,
        spec.wave_amplitude,
        opposed,
    );
    if base_geom.pitch_x <= 1e-6 {
        return vec![];
    }
    let wrap = spec.wrap_width.filter(|&w| w > 1e-3);
    let aligned = |period: f64| (spec.angle_deg % period + period) % period < 0.5;
    let aligned_v = aligned(180.);
    let seamless = wrap.is_some() && spec.seamless_wrap && aligned_v;

    if seamless {
        let wrap_width = wrap.unwrap();
        let cols = if opposed {
            // Opposed waves require an even stripe count so phase wraps cleanly across 360°.
            let pairs = (wrap_width / (2.0 * base_geom.pitch_x)).round().max(2.0) as i32;
            2 * pairs
        } else {
            (wrap_width / base_geom.pitch_x).round().max(3.0) as i32
        };
        let actual_pitch = wrap_width / cols as f64;
        let eff_size = fit_size_for_pitch(
            actual_pitch,
            spec.size,
            spec.web,
            spec.slot_ratio,
            spec.wave_amplitude,
            opposed,
        );
        let geom = WaveGeom::new(
            eff_size,
            spec.web,
            spec.slot_ratio,
            spec.wave_amplitude,
            opposed,
        );
        let v0 = domain.v_min + margin;
        let v1 = domain.v_max - margin;
        let hw = eff_size * 0.5;
        let (y_lo, y_hi, clip_y) = match spec.stripe_end {
            StripeEnd::Rounded => (v0 + hw, v1 - hw, None),
            StripeEnd::Square => (v0, v1, Some((v0, v1))),
        };
        if y_hi - y_lo < 0.05 {
            return vec![];
        }
        let y_origin = spec
            .anchor_uv
            .map_or(0.5 * (v0 + v1) - 0.5 * geom.half_len, |a| a[1]);
        let phase_u = spec
            .anchor_uv
            .map(|a| a[0].rem_euclid(actual_pitch))
            .unwrap_or(0.5 * actual_pitch);
        let mut cells = Vec::with_capacity(cols as usize);
        for col in 0..cols {
            let mut u = -wrap_width * 0.5 + col as f64 * actual_pitch + phase_u;
            if u >= wrap_width * 0.5 - 1e-6 {
                u -= wrap_width;
            }
            let flip = opposed && (col & 1 != 0);
            if let Some(cell) = make_wave_stripe(
                u,
                y_lo,
                y_hi,
                y_origin,
                flip,
                col,
                geom,
                0.0,
                spec.stripe_end,
                clip_y,
            ) {
                cells.push(cell);
            }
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
        let a = dot2(corner, across);
        let l = dot2(corner, along);
        a_min = a_min.min(a);
        a_max = a_max.max(a);
        l_min = l_min.min(l);
        l_max = l_max.max(l);
    }
    let origin_a = dot2(origin, across);
    let origin_l = dot2(origin, along);
    let pitch = base_geom.pitch_x;
    let hw = base_geom.size * 0.5;
    let swing = base_geom.amplitude + hw;

    let phase_a = if spec.anchor_uv.is_some() {
        origin_a
    } else if opposed {
        // Place opposing stripes symmetrically at ±(k + 0.5) * pitch for exact X-mirror symmetry.
        origin_a + 0.5 * pitch
    } else {
        let span_a = ((a_max - a_min) - 2.0 * margin).max(0.0);
        origin_a + phase(span_a, hw, pitch)
    };

    let y_origin = if spec.anchor_uv.is_some() {
        origin_l
    } else {
        // Align a crest/trough at the face vertical center for exact Y-mirror symmetry.
        origin_l - 0.5 * base_geom.half_len
    };

    let (y_lo, y_hi, clip_y) = if aligned_v {
        let v0 = l_min + margin;
        let v1 = l_max - margin;
        match spec.stripe_end {
            StripeEnd::Rounded => (v0 + hw, v1 - hw, None),
            StripeEnd::Square => (v0, v1, Some((v0, v1))),
        }
    } else {
        match spec.stripe_end {
            StripeEnd::Rounded => (l_min, l_max, None),
            StripeEnd::Square => (l_min - hw, l_max + hw, None),
        }
    };
    if y_hi - y_lo < 0.05 {
        return vec![];
    }

    let pad_a = if spec.clip == CellClip::Whole {
        margin + swing - 1e-6
    } else {
        margin - swing - 1e-6
    };
    let a_lo = a_min + pad_a;
    let a_hi = a_max - pad_a;
    let col_min = ((a_lo - phase_a) / pitch).floor() as i32 - 1;
    let col_max = ((a_hi - phase_a) / pitch).ceil() as i32 + 1;
    let mut cells = Vec::new();
    for col in col_min..=col_max {
        let x_c = phase_a + col as f64 * pitch;
        if x_c < a_lo || x_c > a_hi {
            continue;
        }
        let flip = opposed && (col.rem_euclid(2) != 0);
        if let Some(cell) = make_wave_stripe(
            x_c,
            y_lo,
            y_hi,
            y_origin,
            flip,
            col,
            base_geom,
            spec.angle_deg,
            spec.stripe_end,
            clip_y,
        ) {
            cells.push(cell);
        }
    }
    cells
}

/// Find valid longitudinal intervals `[l0, l1]` along a wave spine where `pred(l)` holds,
/// refining every boundary transition by binary search to `< 1e-4 mm`.
fn valid_spine_intervals<F: Fn(f64) -> bool>(
    y_lo: f64,
    y_hi: f64,
    step: f64,
    pred: F,
) -> Vec<(f64, f64)> {
    let span = y_hi - y_lo;
    if span <= 1e-6 {
        return vec![];
    }
    let n = ((span / step).ceil() as usize).clamp(4, 4096);
    let dl = span / n as f64;
    let refine = |mut a: f64, mut b: f64, a_in: bool| -> f64 {
        for _ in 0..14 {
            let m = 0.5 * (a + b);
            if pred(m) == a_in {
                a = m;
            } else {
                b = m;
            }
        }
        if a_in { a } else { b }
    };

    let mut segs = Vec::new();
    let mut prev_l = y_lo;
    let mut prev_in = pred(prev_l);
    let mut start = if prev_in { Some(prev_l) } else { None };
    for i in 1..=n {
        let l = if i == n { y_hi } else { y_lo + i as f64 * dl };
        let curr_in = pred(l);
        if curr_in != prev_in {
            let cross = refine(prev_l, l, prev_in);
            if curr_in {
                start = Some(cross);
            } else if let Some(s0) = start.take()
                && cross > s0 + 1e-6
            {
                segs.push((s0, cross));
            }
        }
        prev_l = l;
        prev_in = curr_in;
    }
    if let Some(s0) = start
        && y_hi > s0 + 1e-6
    {
        segs.push((s0, y_hi));
    }
    segs
}

/// Trim wavy stripes cleanly against the outer boundary and interior holes.
pub(super) fn clip(
    candidates: Vec<CellCandidate>,
    outer: &[Vec2],
    holes: &[Vec<Vec2>],
    spec: &GridSpec,
    margin: f64,
    skip_x: bool,
) -> Vec<CellCandidate> {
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

    let opposed = spec.stripe_style == StripeStyle::WaveAlt;
    let theta = radians(spec.angle_deg);
    let (s, c) = theta.sin_cos();
    let across = [c, s];
    let along = [-s, c];
    let pad = margin.max(0.0);

    let outer_edges: Vec<(Vec2, Vec2)> = edges2(&outer_ccw)
        .filter(|&(a, b)| !(skip_x && is_vertical_wrap_edge(a, b)))
        .collect();

    let spine_world = |geom: &WaveGeom, x_c: f64, l: f64, y_origin: f64, flip: bool| -> Vec2 {
        let (pt_local, _) = geom.spine_at(x_c, l - y_origin, flip);
        let y_abs = pt_local[1] + y_origin;
        [pt_local[0] * c - y_abs * s, pt_local[0] * s + y_abs * c]
    };

    let clear_of_holes = |p: Vec2, clear_sq: f64| -> bool {
        for hole in &hole_polys {
            if point_in_poly2(hole, p) {
                return false;
            }
            for (a, b) in edges2(hole) {
                if dist_seg_sq2(p, a, b) < clear_sq {
                    return false;
                }
            }
        }
        true
    };

    let inside_outer_clear = |p: Vec2, clear_sq: f64| -> bool {
        if !point_in_poly2(&outer_ccw, p) {
            return false;
        }
        for &(a, b) in &outer_edges {
            if dist_seg_sq2(p, a, b) < clear_sq {
                return false;
            }
        }
        true
    };

    match spec.stripe_end {
        StripeEnd::Rounded => {
            let mut out = Vec::with_capacity(candidates.len());
            for cell in candidates {
                let geom = WaveGeom::new(
                    cell.diameter,
                    spec.web,
                    spec.slot_ratio,
                    spec.wave_amplitude,
                    opposed,
                );
                let hw = geom.size * 0.5;
                let clear = (pad + hw - 1e-6).max(0.0);
                let clear_sq = clear * clear;
                let x_c = dot2(cell.center, across);
                let y_mid = dot2(cell.center, along);
                let y_lo = y_mid - cell.slot_half_len;
                let y_hi = y_mid + cell.slot_half_len;
                let y_origin = cell.wave_origin_l;
                let flip = cell.lattice.is_some_and(|l| l.parity);
                let col = cell.lattice.map_or(0, |l| l.col);
                let step = (geom.half_len / 12.0)
                    .min(geom.size * 0.35)
                    .clamp(0.08, 0.6);
                let segs = valid_spine_intervals(y_lo, y_hi, step, |l| {
                    let p = spine_world(&geom, x_c, l, y_origin, flip);
                    inside_outer_clear(p, clear_sq) && clear_of_holes(p, clear_sq)
                });
                if spec.clip == CellClip::Whole {
                    if segs.len() == 1
                        && (segs[0].0 - y_lo).abs() <= 1e-2
                        && (y_hi - segs[0].1).abs() <= 1e-2
                    {
                        out.push(cell);
                    }
                    continue;
                }
                let min_span = (geom.size * 0.1).max(0.05);
                for (l0, l1) in segs {
                    if l1 - l0 < min_span {
                        continue;
                    }
                    if let Some(trimmed) = make_wave_stripe(
                        x_c,
                        l0,
                        l1,
                        y_origin,
                        flip,
                        col,
                        geom,
                        spec.angle_deg,
                        StripeEnd::Rounded,
                        None,
                    ) {
                        out.push(trimmed);
                    }
                }
            }
            out
        }
        StripeEnd::Square => {
            let convex = is_convex_ccw2(&outer_ccw);
            let outer_planes: Vec<(Vec2, f64)> = outer_edges
                .iter()
                .filter_map(|&(a, b)| {
                    let [dx, dy] = sub2(b, a);
                    let len = dx.hypot(dy);
                    (len > 1e-8).then(|| {
                        let normal = [dy / len, -dx / len];
                        (normal, dot2(a, normal) - pad)
                    })
                })
                .collect();
            let min_area = (spec.size * spec.size * 0.12).max(0.10);
            let min_edge = (spec.size * 0.06).clamp(0.04, 0.20);
            let min_r = (spec.size * 0.12).clamp(0.08, 0.35);

            let mut out = Vec::with_capacity(candidates.len());
            for cell in candidates {
                let geom = WaveGeom::new(
                    cell.diameter,
                    spec.web,
                    spec.slot_ratio,
                    spec.wave_amplitude,
                    opposed,
                );
                let hw = geom.size * 0.5;
                let x_c = dot2(cell.center, across);
                let y_mid = dot2(cell.center, along);
                let y_lo = y_mid - cell.slot_half_len;
                let y_hi = y_mid + cell.slot_half_len;
                let y_origin = cell.wave_origin_l;
                let flip = cell.lattice.is_some_and(|l| l.parity);
                let col = cell.lattice.map_or(0, |l| l.col);

                if spec.clip == CellClip::Whole {
                    let pad_check = (pad - 1e-3).max(0.0);
                    let pad_sq = pad_check * pad_check;
                    let all_in = cell.vertices.iter().all(|&p| {
                        point_in_poly2(&outer_ccw, p)
                            && outer_edges
                                .iter()
                                .all(|&(a, b)| dist_seg_sq2(p, a, b) >= pad_sq)
                            && clear_of_holes(p, pad_sq)
                    });
                    if all_in {
                        out.push(cell);
                    }
                    continue;
                }

                // 1. Split cleanly around any interior holes along the wave spine.
                let pieces: Vec<CellCandidate> = if hole_polys.is_empty() {
                    vec![cell]
                } else {
                    let clear = (pad + hw - 1e-6).max(0.0);
                    let clear_sq = clear * clear;
                    let step = (geom.half_len / 12.0)
                        .min(geom.size * 0.35)
                        .clamp(0.08, 0.6);
                    let segs = valid_spine_intervals(y_lo, y_hi, step, |l| {
                        let p = spine_world(&geom, x_c, l, y_origin, flip);
                        clear_of_holes(p, clear_sq)
                    });
                    let mut split = Vec::with_capacity(segs.len());
                    for (l0, l1) in segs {
                        if l1 - l0 < 0.1 {
                            continue;
                        }
                        if let Some(piece) = make_wave_stripe(
                            x_c,
                            l0,
                            l1,
                            y_origin,
                            flip,
                            col,
                            geom,
                            spec.angle_deg,
                            StripeEnd::Square,
                            None,
                        ) {
                            split.push(piece);
                        }
                    }
                    split
                };

                // 2. Clip each piece against the outer boundary.
                for piece in pieces {
                    if convex {
                        let mut arc_opt =
                            (!piece.arc_outline.is_empty()).then(|| piece.arc_outline.clone());
                        for &(normal, rhs) in &outer_planes {
                            if let Some(curr) = arc_opt {
                                arc_opt = super::clip::clip_arc_loop(&curr, normal, rhs);
                                if arc_opt.as_ref().is_some_and(Vec::is_empty) {
                                    break;
                                }
                            } else {
                                break;
                            }
                        }
                        if let Some(clipped_arc) = arc_opt {
                            if clipped_arc.len() >= 3 {
                                let verts = super::clip::sample_arc_outline(&clipped_arc);
                                let area = poly_area2(&verts).abs();
                                let perim: f64 =
                                    edges2(&verts).map(|(a, b)| len2(sub2(a, b))).sum();
                                if area >= min_area && perim > 1e-6 && 2.0 * area / perim >= min_r {
                                    let mut c_out = free_poly(verts, piece.diameter);
                                    c_out.angle_deg = piece.angle_deg;
                                    c_out.arc_outline = clipped_arc;
                                    out.push(c_out);
                                }
                            }
                            continue;
                        }
                        // Non-convex wave split into multiple disconnected lobes by a side edge:
                        // fall back to exact half-plane polygon splitting on the smooth sampled loop.
                        let mut loops = vec![piece.vertices];
                        for &(normal, rhs) in &outer_planes {
                            let mut next = Vec::new();
                            for lp in loops {
                                next.extend(super::clip::split_poly_half_plane(&lp, normal, rhs));
                            }
                            loops = next;
                            if loops.is_empty() {
                                break;
                            }
                        }
                        for mut lp in loops {
                            if super::clip::clean_polygon(&mut lp, min_area, min_edge, min_r) {
                                let mut c_out = free_poly(lp, piece.diameter);
                                c_out.angle_deg = piece.angle_deg;
                                out.push(c_out);
                            }
                        }
                    } else {
                        // Concave outer polygon: trim via exact spine intervals, preserving exact arcs.
                        let clear = (pad + hw - 1e-6).max(0.0);
                        let clear_sq = clear * clear;
                        let step = (geom.half_len / 12.0)
                            .min(geom.size * 0.35)
                            .clamp(0.08, 0.6);
                        let p_mid = dot2(piece.center, along);
                        let p_lo = p_mid - piece.slot_half_len;
                        let p_hi = p_mid + piece.slot_half_len;
                        let segs = valid_spine_intervals(p_lo, p_hi, step, |l| {
                            let p = spine_world(&geom, x_c, l, y_origin, flip);
                            inside_outer_clear(p, clear_sq)
                        });
                        for (l0, l1) in segs {
                            if l1 - l0 < 0.1 {
                                continue;
                            }
                            if let Some(trimmed) = make_wave_stripe(
                                x_c,
                                l0,
                                l1,
                                y_origin,
                                flip,
                                col,
                                geom,
                                spec.angle_deg,
                                StripeEnd::Square,
                                None,
                            ) {
                                out.push(trimmed);
                            }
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

fn dist_seg_sq2(p: Vec2, a: Vec2, b: Vec2) -> f64 {
    let ab = sub2(b, a);
    let len2_ab = dot2(ab, ab);
    if len2_ab <= 1e-12 {
        return dist_sq2(p, a);
    }
    let t = (dot2(sub2(p, a), ab) / len2_ab).clamp(0.0, 1.0);
    let proj = [a[0] + ab[0] * t, a[1] + ab[1] * t];
    dist_sq2(p, proj)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn min_cell_gap(cells: &[CellCandidate], wrap_w: Option<f64>) -> f64 {
        let shifts: &[f64] = if let Some(w) = wrap_w {
            &[-w, 0.0, w][..]
        } else {
            &[0.0][..]
        };
        let mut best = f64::INFINITY;
        for i in 0..cells.len() {
            for j in (i + 1)..cells.len() {
                for &sh in shifts {
                    let b_verts: Vec<Vec2> = cells[j]
                        .vertices
                        .iter()
                        .map(|&[x, y]| [x + sh, y])
                        .collect();
                    for &p in &cells[i].vertices {
                        best = best.min(dist_to_poly_edges2(&b_verts, p));
                    }
                    for &p in &b_verts {
                        best = best.min(dist_to_poly_edges2(&cells[i].vertices, p));
                    }
                }
            }
        }
        best
    }

    #[test]
    fn wave_and_wave_alt_keep_exact_web_exact_arcs_symmetry_clip_and_wrap() {
        let size = 5.0;
        let web = 1.5;
        let d = Domain2D {
            u_min: -50.0,
            u_max: 50.0,
            v_min: -40.0,
            v_max: 40.0,
        };
        let outer = vec![[-50.0, -40.0], [50.0, -40.0], [50.0, 40.0], [-50.0, 40.0]];

        for style in [StripeStyle::Wave, StripeStyle::WaveAlt] {
            for (ratio, amp) in [(1.0, 1.0), (2.5, 0.5), (5.0, 0.8)] {
                for end in [StripeEnd::Rounded, StripeEnd::Square] {
                    let spec = GridSpec {
                        shape: CellShape::Stripe,
                        stripe_style: style,
                        stripe_end: end,
                        size,
                        web,
                        slot_ratio: ratio,
                        wave_amplitude: amp,
                        clip: CellClip::Free,
                        ..Default::default()
                    };
                    let cells = clip(generate(d, &spec, 2.0), &outer, &[], &spec, 2.0, false);
                    assert!(
                        cells.len() >= 4,
                        "{style:?} ratio={ratio} amp={amp} end={end:?}: len={}",
                        cells.len()
                    );
                    // Interior stripes emit exact DXF circular-arc outlines with non-zero bulges.
                    assert!(
                        cells.iter().any(|c| !c.arc_outline.is_empty()
                            && c.arc_outline.iter().any(|&(_, b)| b.abs() > 1e-4)),
                        "{style:?} ratio={ratio} amp={amp} end={end:?}: missing exact arc bulges"
                    );
                    // Minimum clearance between any two adjacent waves is >= web (within sampling tol).
                    let gap = min_cell_gap(&cells, None);
                    assert!(
                        gap >= web - 0.06,
                        "{style:?} ratio={ratio} amp={amp} end={end:?}: gap={gap} < web={web}"
                    );
                }
            }
        }

        // WaveAlt preserves exact X-mirror symmetry across centered rectangle.
        let alt_spec = GridSpec {
            shape: CellShape::Stripe,
            stripe_style: StripeStyle::WaveAlt,
            stripe_end: StripeEnd::Rounded,
            size,
            web,
            slot_ratio: 2.5,
            wave_amplitude: 0.5,
            clip: CellClip::Free,
            ..Default::default()
        };
        let alt_cells = clip(
            generate(d, &alt_spec, 2.0),
            &outer,
            &[],
            &alt_spec,
            2.0,
            false,
        );
        assert!(alt_cells.len() >= 4 && alt_cells.len().is_multiple_of(2));
        for c in &alt_cells {
            let mirror = [-c.center[0], c.center[1]];
            assert!(
                alt_cells
                    .iter()
                    .any(|o| dist_sq2(o.center, mirror) < 0.05 * 0.05),
                "WaveAlt missing X-mirror partner for {:?} at {:?}",
                c.center,
                mirror
            );
        }

        // Clipping splits cleanly around an interior hole for both Rounded and Square ends.
        let hole = vec![[-8.0, -8.0], [8.0, -8.0], [8.0, 8.0], [-8.0, 8.0]];
        for end in [StripeEnd::Rounded, StripeEnd::Square] {
            let hole_spec = GridSpec {
                shape: CellShape::Stripe,
                stripe_style: StripeStyle::Wave,
                stripe_end: end,
                size,
                web,
                slot_ratio: 2.5,
                wave_amplitude: 0.5,
                clip: CellClip::Free,
                ..Default::default()
            };
            let kept = clip(
                generate(d, &hole_spec, 2.0),
                &outer,
                std::slice::from_ref(&hole),
                &hole_spec,
                2.0,
                false,
            );
            assert!(kept.len() > 6, "hole split end={end:?}: len={}", kept.len());
            for c in &kept {
                for &p in &c.vertices {
                    assert!(
                        !point_in_poly2(&hole, p),
                        "hole split end={end:?}: vertex {:?} intrudes into hole",
                        p
                    );
                }
            }
        }

        // Seamless 360° cylinder wrap maintains >= web across seam (and even count for WaveAlt).
        let w = TAU * 35.0;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: -30.0,
            v_max: 30.0,
        };
        for style in [StripeStyle::Wave, StripeStyle::WaveAlt] {
            for end in [StripeEnd::Rounded, StripeEnd::Square] {
                let cyl_spec = GridSpec {
                    shape: CellShape::Stripe,
                    stripe_style: style,
                    stripe_end: end,
                    size,
                    web,
                    slot_ratio: 2.5,
                    wave_amplitude: 0.6,
                    wrap_width: Some(w),
                    seamless_wrap: true,
                    ..Default::default()
                };
                let cyl_cells = generate(cyl, &cyl_spec, 2.0);
                assert!(cyl_cells.len() >= 4);
                if style == StripeStyle::WaveAlt {
                    assert_eq!(
                        cyl_cells.len() % 2,
                        0,
                        "WaveAlt 360° wrap must have even stripe count"
                    );
                }
                assert!(cyl_cells.iter().all(|c| !c.arc_outline.is_empty()));
                let seam_gap = min_cell_gap(&cyl_cells, Some(w));
                assert!(
                    seam_gap >= web - 0.06,
                    "{style:?} {end:?}: cylinder seam_gap={seam_gap} < web={web}"
                );
            }
        }
    }
}
