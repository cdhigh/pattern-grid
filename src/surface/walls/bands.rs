//! Height field sampling and banded extrusions for arbitrary freeform faces.
use super::*;

pub(super) struct Surface<'a> {
    pub(super) frame: Frame,
    pub(super) lo: f64,
    pub(super) hi: f64,
    pub(super) measured: Vec<(Vec2, f64)>,
    pub(super) refs: &'a [Vec3],
    pub(super) domain: Domain2D,
    pub(super) spec: GridSpec,
}

struct Probe {
    cell: CellCandidate,
    w: f64,
    gradient: Vec2,
    low: f64,
    high: f64,
    floor: f64,
    top: f64,
    base: f64,
    samples: Vec<(Vec2, f64)>,
}
impl Probe {
    fn at(&self, p: Vec2, limits: (f64, f64)) -> f64 {
        if !self.samples.is_empty() {
            if self.cell.kind == CellKind::Slot && self.cell.slot_half_len > 1.5 {
                let (s, c) = self.cell.angle_deg.to_radians().sin_cos();
                let dir = [c, s];
                let perp = [-s, c];
                let mut stations = Vec::with_capacity(self.samples.len() + 1);
                stations.push((0.0, self.w));
                for &(q, h) in &self.samples {
                    stations.push((dot2(sub2(q, self.cell.center), dir), h));
                }
                stations.sort_by(|a, b| a.0.total_cmp(&b.0));
                if stations.len() >= 2 {
                    let rel = sub2(p, self.cell.center);
                    let tp = dot2(rel, dir);
                    let sp = dot2(rel, perp);
                    let idx = if tp <= stations[0].0 {
                        0
                    } else if tp >= stations[stations.len() - 1].0 {
                        stations.len() - 2
                    } else {
                        stations
                            .windows(2)
                            .position(|w| tp >= w[0].0 && tp <= w[1].0)
                            .unwrap_or(stations.len() - 2)
                    };
                    let (t0, h0) = stations[idx];
                    let (t1, h1) = stations[idx + 1];
                    let h_along = if (t1 - t0).abs() > 1e-6 {
                        h0 + (h1 - h0) * (tp - t0) / (t1 - t0)
                    } else {
                        0.5 * (h0 + h1)
                    };
                    let h = h_along + sp * dot2(self.gradient, perp);
                    return h.clamp(limits.0, limits.1);
                }
            }
            let (mut best_q, mut best_h, mut best_d2) =
                (self.cell.center, self.w, dist_sq2(p, self.cell.center));
            for &(q, h) in &self.samples {
                let d2 = dist_sq2(p, q);
                if d2 < best_d2 {
                    best_d2 = d2;
                    best_q = q;
                    best_h = h;
                }
            }
            let [du, dv] = sub2(p, best_q);
            return (best_h + self.gradient[0] * du + self.gradient[1] * dv)
                .clamp(limits.0, limits.1);
        }
        let [du, dv] = sub2(p, self.cell.center);
        (self.w + self.gradient[0] * du + self.gradient[1] * dv).clamp(limits.0, limits.1)
    }
    fn new(cell: CellCandidate, w: f64) -> Self {
        Self {
            cell,
            w,
            gradient: [0.; 2],
            low: w,
            high: w,
            floor: w,
            top: w,
            base: w,
            samples: Vec::new(),
        }
    }
    fn finish_depth(&mut self, fit: &Fit, limits: (f64, f64), depth: f64) {
        self.gradient = fit.solve(1e-8).unwrap_or([0.; 2]);
        let len = len2(self.gradient);
        if len > 2.2 {
            self.gradient = self.gradient.map(|v| v / len * 2.2)
        }
        for &(_, w) in &self.samples {
            self.low = self.low.min(w);
            self.high = self.high.max(w);
        }
        for &p in self.cell.check_points() {
            let w = self.at(p, limits);
            self.low = self.low.min(w);
            self.high = self.high.max(w);
        }
        let tip = (depth * 0.25).min(0.2);
        self.floor = (self.w - depth).min(self.low - tip);
        self.top = (self.w + depth).max(self.high + tip);
        self.base = self.low - depth.clamp(1.2, 2.5);
    }
    fn set_depth(
        &mut self,
        measured: &[(Vec2, f64)],
        radius_sq: f64,
        limits: (f64, f64),
        depth: f64,
    ) {
        let mut fit = Fit::default();
        for &(p, height) in measured {
            let delta = sub2(p, self.cell.center);
            let d2 = dot2(delta, delta);
            if d2 >= 1e-4 && d2 <= radius_sq {
                fit.add(delta, height - self.w, 1. / (d2 + 1.));
            }
        }
        for &(p, height) in &self.samples {
            let delta = sub2(p, self.cell.center);
            let d2 = dot2(delta, delta);
            if d2 >= 1e-4 {
                fit.add(delta, height - self.w, 1. / (d2.sqrt() + 1.));
            }
        }
        self.finish_depth(&fit, limits, depth);
    }
}

fn elongated_sample_pts(cell: &CellCandidate, max_per_cell: usize) -> Vec<Vec2> {
    if max_per_cell == 0 {
        return Vec::new();
    }
    match cell.kind {
        CellKind::Slot if cell.slot_half_len > 1.5 => {
            let (s, c) = cell.angle_deg.to_radians().sin_cos();
            let fracs: &[f64] = if max_per_cell >= 4 && cell.slot_half_len > 12. {
                &[-0.9, -0.45, 0.45, 0.9]
            } else {
                &[-0.85, 0.85]
            };
            fracs
                .iter()
                .map(|&f| {
                    let t = f * cell.slot_half_len;
                    [cell.center[0] + c * t, cell.center[1] + s * t]
                })
                .collect()
        }
        CellKind::FreePoly if cell.vertices.len() >= 3 => {
            let verts = &cell.vertices;
            let take = verts.len().min(max_per_cell);
            let mut pts = Vec::with_capacity(take);
            for i in 0..take {
                let v = verts[i * verts.len() / take];
                let d = sub2(v, cell.center);
                if dot2(d, d) > 2.25 {
                    pts.push([cell.center[0] + d[0] * 0.88, cell.center[1] + d[1] * 0.88]);
                }
            }
            pts
        }
        _ => Vec::new(),
    }
}

// Bound contact tests by each adjacent planar face's finite footprint.
struct Cap {
    local: Frame,
    bounds: Domain2D,
    poly: Vec<Vec2>,
    half_space: bool,
}
impl Cap {
    fn collect(input: &FaceInput, refs: &[Vec3]) -> Vec<Self> {
        let mut caps = vec![];
        for f in adjacent(input) {
            let Some(n) = f.plane_normal.and_then(norm3) else {
                continue;
            };
            let edges: Vec<_> = input
                .all_edges
                .iter()
                .filter(|e| incident(&e.name).any(|n| n == f.name))
                .cloned()
                .collect();
            if edges.is_empty() {
                continue;
            }
            let local = Frame {
                anchor: f.point,
                basis: ortho_basis(n),
            };
            let mut bounds = empty_box();
            for e in &edges {
                for p in samples(e) {
                    include_point(&mut bounds, local.project(p), 0.)
                }
            }
            let mut poly = vec![];
            for lp in chain_edge_loops_3d(&edges, Some(n), 0.02) {
                if lp.len() > poly.len() {
                    poly = lp.into_iter().map(|p| local.project(p)).collect()
                }
            }
            let mut lo = f64::INFINITY;
            let mut hi = f64::NEG_INFINITY;
            for &p in refs {
                let d = local.height(p);
                lo = lo.min(d);
                hi = hi.max(d)
            }
            caps.push(Self {
                local,
                bounds,
                poly,
                half_space: hi <= 0.25 && lo < -0.5,
            });
        }
        caps
    }

    fn grazes(&self, top: Vec3, bot: Vec3, pad: f64) -> bool {
        let a = self.local.height(top);
        let b = self.local.height(bot);
        if a.max(b) <= -pad || (!self.half_space && a.min(b) >= pad) {
            return false;
        }
        let hit = if (a >= 0. && b <= 0.) || (a <= 0. && b >= 0.) {
            let t = if (a - b).abs() > 1e-9 {
                (a / (a - b)).clamp(0., 1.)
            } else {
                0.5
            };
            add3(top, scale3(sub3(bot, top), t))
        } else if a.abs() <= b.abs() {
            top
        } else {
            bot
        };
        let [u, v] = self.local.project(hit);
        let bounds = self.bounds;
        if u < bounds.u_min - pad
            || u > bounds.u_max + pad
            || v < bounds.v_min - pad
            || v > bounds.v_max + pad
        {
            return false;
        }
        self.poly.is_empty()
            || point_in_poly2(&self.poly, [u, v])
            || dist_to_poly_edges2(&self.poly, [u, v]) <= pad
    }
}

impl Surface<'_> {
    pub(super) fn build(
        mut self,
        ctx: &mut Context,
        input: &FaceInput,
        params: &Params,
        mut cells: Vec<CellCandidate>,
    ) -> Result<Vec<RingOp>> {
        if cells.is_empty() {
            return Ok(vec![]);
        }
        cap_center(&mut cells, self.domain, params.max_cells);
        let mut probes = self.probe(ctx, input.body, cells)?;
        let mut min = self.lo;
        let mut max = self.hi;
        for p in &probes {
            self.measured.push((p.cell.center, p.w));
            min = min.min(p.w);
            max = max.max(p.w);
        }
        self.probe_elongated(ctx, input.body, &mut probes, &mut min, &mut max)?;
        let limits = (min - 1.5, max + 1.5);
        let radius_len = (self.spec.size + self.spec.web).max(4.) * 2.5;
        let radius = radius_len * radius_len;
        if self.measured.len() > 64 {
            let inv = 1. / radius_len.max(1e-3);
            let mut b = empty_box();
            for &(p, _) in &self.measured {
                include_point(&mut b, p, 0.);
            }
            let cols = ((b.u_max - b.u_min) * inv) as usize + 1;
            let rows = ((b.v_max - b.v_min) * inv) as usize + 1;
            if let Some(area) = cols.checked_mul(rows)
                && area <= 65_536
            {
                let mut grid = vec![Vec::new(); area];
                let cell_of = |[u, v]: Vec2| {
                    (
                        (((u - b.u_min) * inv).floor().max(0.) as usize).min(cols - 1),
                        (((v - b.v_min) * inv).floor().max(0.) as usize).min(rows - 1),
                    )
                };
                for (idx, &(p, _)) in self.measured.iter().enumerate() {
                    let (gx, gy) = cell_of(p);
                    grid[gy * cols + gx].push(idx);
                }
                let mut nearby = Vec::with_capacity(64);
                for probe in &mut probes {
                    if !probe.samples.is_empty() {
                        probe.set_depth(&self.measured, radius, limits, params.depth);
                        continue;
                    }
                    let eff_len = radius_len.max(probe.cell.outer_radius * 1.15);
                    if eff_len > radius_len + 1e-3 {
                        probe.set_depth(&self.measured, eff_len * eff_len, limits, params.depth);
                        continue;
                    }
                    let (bx, by) = cell_of(probe.cell.center);
                    nearby.clear();
                    for gy in by.saturating_sub(1)..=(by + 1).min(rows - 1) {
                        for gx in bx.saturating_sub(1)..=(bx + 1).min(cols - 1) {
                            nearby.extend_from_slice(&grid[gy * cols + gx]);
                        }
                    }
                    nearby.sort_unstable();
                    let mut fit = Fit::default();
                    for &idx in &nearby {
                        let (p, height) = self.measured[idx];
                        let delta = sub2(p, probe.cell.center);
                        let d2 = dot2(delta, delta);
                        if d2 >= 1e-4 && d2 <= radius {
                            fit.add(delta, height - probe.w, 1. / (d2 + 1.));
                        }
                    }
                    probe.finish_depth(&fit, limits, params.depth);
                }
            } else {
                for p in &mut probes {
                    let r_sq = if !p.samples.is_empty() {
                        radius
                    } else {
                        let eff_len = radius_len.max(p.cell.outer_radius * 1.15);
                        eff_len * eff_len
                    };
                    p.set_depth(&self.measured, r_sq, limits, params.depth);
                }
            }
        } else {
            for p in &mut probes {
                let r_sq = if !p.samples.is_empty() {
                    radius
                } else {
                    let eff_len = radius_len.max(p.cell.outer_radius * 1.15);
                    eff_len * eff_len
                };
                p.set_depth(&self.measured, r_sq, limits, params.depth);
            }
        }
        let caps = Cap::collect(input, self.refs);
        let pad = (params.margin * 0.45).clamp(0.45, 0.85);
        let slack = (params.depth * 0.35).min(0.8);
        if !caps.is_empty() {
            let safe: Vec<_> = probes
                .iter()
                .map(|pc| {
                    let n = self.local_normal(pc.gradient);
                    let tilted = !pc.samples.is_empty()
                        || dot3(n, self.frame.basis.z) < 14.0_f64.to_radians().cos();
                    let cut_d = if params.raised {
                        params.depth.clamp(1.2, 2.5)
                    } else {
                        params.depth + slack
                    };
                    let base = if params.raised {
                        pc.base
                    } else {
                        pc.floor - slack
                    };
                    std::iter::once(&pc.cell.center)
                        .chain(pc.cell.check_points())
                        .all(|&p| {
                            let top = self.frame.at(p, pc.at(p, limits));
                            let bottom = if tilted {
                                sub3(top, scale3(n, cut_d))
                            } else {
                                self.frame.at(p, base)
                            };
                            !caps.iter().any(|cap| {
                                // Acute back-facing bevels (dot(n_cap, n_surf) < -0.35) act as
                                // clean exit faces on thin tapered edges rather than side grazes.
                                dot3(cap.local.basis.z, n) >= -0.35 && cap.grazes(top, bottom, pad)
                            })
                        })
                })
                .collect();
            // Preserve the original all-missed fallback for thin surfaces.
            if safe.iter().any(|b| *b) {
                let mut flags = safe.into_iter();
                probes.retain(|_| flags.next() == Some(true));
            }
        }
        if probes.len() <= 160 {
            probes = self.check_corners(ctx, input.body, params, probes, limits)?;
        }
        Ok(self.group(probes, params, limits, ctx.calls))
    }

    fn estimate(&self, p: Vec2) -> f64 {
        Self::idw(&self.measured, p, 0.5 * (self.lo + self.hi))
    }

    fn idw(samples: &[(Vec2, f64)], p: Vec2, fallback: f64) -> f64 {
        let mut total = 0.;
        let mut weight = 0.;
        for &(q, w) in samples {
            let d = dist_sq2(p, q);
            if d < 1e-6 {
                return w;
            }
            let k = 1. / d;
            total += k * w;
            weight += k;
        }
        if weight > 0. {
            total / weight
        } else {
            fallback
        }
    }

    // Local k-nearest IDW for missed-cell recovery once neighboring Pass-1 hits are known.
    fn local_estimate(known: &[(Vec2, f64)], p: Vec2, fallback: f64) -> f64 {
        const K: usize = 8;
        let mut best: [(f64, f64); K] = [(f64::INFINITY, 0.); K];
        let mut count = 0usize;
        for &(q, w) in known {
            let d = dist_sq2(p, q);
            if d < 1e-6 {
                return w;
            }
            if count < K {
                best[count] = (d, w);
                count += 1;
            } else {
                let mut worst = 0;
                for i in 1..K {
                    if best[i].0 > best[worst].0 {
                        worst = i;
                    }
                }
                if d < best[worst].0 {
                    best[worst] = (d, w);
                }
            }
        }
        let (mut total, mut weight) = (0., 0.);
        for &(d, w) in &best[..count] {
            let k = 1. / (d + 1e-4);
            total += k * w;
            weight += k;
        }
        if weight > 0. {
            total / weight
        } else {
            fallback
        }
    }

    fn refine_brackets(
        &self,
        ctx: &mut Context,
        body: &str,
        mut brackets: Vec<(CellCandidate, f64, f64, bool)>,
        initial: f64,
    ) -> Result<Vec<Probe>> {
        if brackets.is_empty() {
            return Ok(vec![]);
        }
        let mut coords = Vec::with_capacity(brackets.len());
        let mut step = 2. * initial;
        let mut iterations = 5;
        for _ in 0..5 {
            coords.clear();
            coords.extend(
                brackets
                    .iter()
                    .filter(|b| b.3)
                    .map(|b| self.frame.at(b.0.center, b.2)),
            );
            if coords.is_empty() {
                break;
            }
            iterations = 6;
            let status = ctx.classify(body, &coords, None)?;
            for (b, c) in brackets.iter_mut().filter(|b| b.3).zip(status) {
                if solid(&c) {
                    b.1 = b.2;
                    b.2 += step
                } else {
                    b.3 = false
                }
            }
            step *= 2.;
        }
        for _ in 0..iterations {
            coords.clear();
            coords.extend(
                brackets
                    .iter()
                    .map(|b| self.frame.at(b.0.center, 0.5 * (b.1 + b.2))),
            );
            let status = ctx.classify(body, &coords, None)?;
            for (b, c) in brackets.iter_mut().zip(status) {
                let m = 0.5 * (b.1 + b.2);
                if solid(&c) { b.1 = m } else { b.2 = m }
            }
        }
        Ok(brackets
            .into_iter()
            .map(|(cell, lo, hi, _)| Probe::new(cell, 0.5 * (lo + hi)))
            .collect())
    }

    // Probe downward at common levels plus two inverse-distance estimates.
    // Recover any cells that missed coarse levels (e.g. thin twisted shells) with
    // neighbor-guided + dense vertical probing before binary refinement.
    fn probe(
        &self,
        ctx: &mut Context,
        body: &str,
        cells: Vec<CellCandidate>,
    ) -> Result<Vec<Probe>> {
        let top = self.hi + 0.5;
        let bot = self.lo - 0.5;
        let span = (top - bot).max(0.5);
        let levels = ((512 / cells.len()).clamp(4, 7) - 2).max(3);
        let mut coords = Vec::with_capacity(cells.len() * (levels + 2));
        let mut samples = Vec::with_capacity(coords.capacity());
        let mut ranges = Vec::with_capacity(cells.len());
        for cell in &cells {
            let p = cell.center;
            let estimate = self.estimate(p).clamp(bot, top);
            let mut ws = [0.; 7];
            for (k, w) in ws[..levels].iter_mut().enumerate() {
                *w = top - span * k as f64 / (levels - 1) as f64
            }
            ws[levels] = (estimate - 0.2).clamp(bot, top);
            ws[levels + 1] = (estimate - 0.9).clamp(bot, top);
            let sorted = &mut ws[..levels + 2];
            sorted.sort_unstable_by(|a, b| b.total_cmp(a));
            let start = samples.len();
            let mut prev = f64::INFINITY;
            for &w in sorted.iter() {
                if prev - w > 0.05 {
                    samples.push(w);
                    coords.push(self.frame.at(p, w));
                    prev = w;
                }
            }
            ranges.push(start..samples.len());
        }
        let coarse = ctx.classify(body, &coords, None)?;
        let initial = (span * 0.25).max(2.);
        let mut brackets = Vec::with_capacity(cells.len());
        let mut missed = Vec::new();
        for (cell, r) in cells.into_iter().zip(ranges) {
            let start = r.start;
            if let Some(i) = r.into_iter().find(|&i| coarse.get(i).is_some_and(solid)) {
                let lo = samples[i];
                let expand = i == start;
                let hi = if expand { lo + initial } else { samples[i - 1] };
                brackets.push((cell, lo, hi, expand));
            } else {
                missed.push(cell);
            }
        }
        let mut probes = self.refine_brackets(ctx, body, brackets, initial)?;
        if !missed.is_empty() && ctx.calls + 18 < CALL_CAP {
            let mut known = Vec::with_capacity(self.measured.len() + probes.len());
            known.extend_from_slice(&self.measured);
            for p in &probes {
                known.push((p.cell.center, p.w));
            }
            let fallback = 0.5 * (self.lo + self.hi);
            let max_pts = CALL_CAP.saturating_sub(ctx.calls + 18) * 256;
            let per_cell_cap = (max_pts / missed.len()).clamp(4, 20);
            let dense_levels = ((span / 1.1).ceil() as usize)
                .clamp(6, 16)
                .min(per_cell_cap.saturating_sub(4).max(4));
            let mut r_coords = Vec::with_capacity(missed.len() * (dense_levels + 4));
            let mut r_samples = Vec::with_capacity(r_coords.capacity());
            let mut r_ranges = Vec::with_capacity(missed.len());
            let mut ws = Vec::with_capacity(dense_levels + 4);
            for cell in &missed {
                let p = cell.center;
                let est = Self::local_estimate(&known, p, fallback).clamp(bot, top);
                ws.clear();
                for k in 0..dense_levels {
                    ws.push(top - span * k as f64 / (dense_levels - 1) as f64);
                }
                for off in [0.8, -0.15, -0.7, -1.5] {
                    ws.push((est + off).clamp(bot, top));
                }
                ws.sort_unstable_by(|a, b| b.total_cmp(a));
                let start = r_samples.len();
                let mut prev = f64::INFINITY;
                for &w in &ws {
                    if prev - w > 0.05 {
                        r_samples.push(w);
                        r_coords.push(self.frame.at(p, w));
                        prev = w;
                    }
                }
                r_ranges.push(start..r_samples.len());
            }
            let dense = ctx.classify(body, &r_coords, None)?;
            let mut recovered = Vec::new();
            let mut still_missed = Vec::new();
            for (cell, r) in missed.into_iter().zip(r_ranges) {
                let start = r.start;
                if let Some(i) = r.into_iter().find(|&i| dense.get(i).is_some_and(solid)) {
                    let lo = r_samples[i];
                    let expand = i == start;
                    let hi = if expand {
                        lo + initial
                    } else {
                        r_samples[i - 1]
                    };
                    recovered.push((cell, lo, hi, expand));
                } else {
                    still_missed.push(cell);
                }
            }
            probes.extend(self.refine_brackets(ctx, body, recovered, initial)?);
            if probes.is_empty() {
                return Ok(still_missed
                    .into_iter()
                    .map(|c| {
                        let w = self.estimate(c.center).clamp(self.lo, self.hi);
                        Probe::new(c, w)
                    })
                    .collect());
            }
        }
        Ok(probes)
    }

    // Elongated cells (e.g. full-span stripes) often have collinear centers, leaving local
    // tangent fits blind along the cell's major axis. Probe interior points along each
    // elongated cell in one batched pass to populate 2D height coverage.
    fn probe_elongated(
        &mut self,
        ctx: &mut Context,
        body: &str,
        probes: &mut [Probe],
        min: &mut f64,
        max: &mut f64,
    ) -> Result<()> {
        if probes.is_empty() || ctx.calls + 24 >= CALL_CAP {
            return Ok(());
        }
        let threshold = (self.spec.size + self.spec.web).max(4.) * 0.9;
        let elongated_indices: Vec<usize> = probes
            .iter()
            .enumerate()
            .filter_map(|(i, p)| (p.cell.outer_radius > threshold).then_some(i))
            .collect();
        if elongated_indices.is_empty() {
            return Ok(());
        }
        let max_per_cell = if elongated_indices.len() <= 32 { 4 } else { 2 };
        let max_cells = (160 / max_per_cell).max(1);
        let take = elongated_indices.len().min(max_cells);
        let mut tasks: Vec<(usize, Vec2)> = Vec::with_capacity(take * max_per_cell);
        for k in 0..take {
            let idx = elongated_indices[k * elongated_indices.len() / take];
            for pt in elongated_sample_pts(&probes[idx].cell, max_per_cell) {
                tasks.push((idx, pt));
            }
        }
        if tasks.is_empty() {
            return Ok(());
        }
        let top = (*max).max(self.hi) + 0.5;
        let bot = (*min).min(self.lo) - 0.5;
        let span = (top - bot).max(0.5);
        let fallback = 0.5 * (self.lo + self.hi);
        let max_pts = CALL_CAP.saturating_sub(ctx.calls + 20) * 256;
        let per_pt_cap = (max_pts / tasks.len()).clamp(4, 16);
        let levels = ((span / 1.4).ceil() as usize)
            .clamp(5, 12)
            .min(per_pt_cap.saturating_sub(3).max(4));
        let mut coords = Vec::with_capacity(tasks.len() * (levels + 3));
        let mut samples = Vec::with_capacity(coords.capacity());
        let mut ranges = Vec::with_capacity(tasks.len());
        let mut ws = Vec::with_capacity(levels + 3);
        for &(_, p) in &tasks {
            let est = Self::local_estimate(&self.measured, p, fallback).clamp(bot, top);
            ws.clear();
            for k in 0..levels {
                ws.push(top - span * k as f64 / (levels - 1) as f64);
            }
            for off in [0.5, -0.2, -0.9] {
                ws.push((est + off).clamp(bot, top));
            }
            ws.sort_unstable_by(|a, b| b.total_cmp(a));
            let start = samples.len();
            let mut prev = f64::INFINITY;
            for &w in &ws {
                if prev - w > 0.05 {
                    samples.push(w);
                    coords.push(self.frame.at(p, w));
                    prev = w;
                }
            }
            ranges.push(start..samples.len());
        }
        let coarse = ctx.classify(body, &coords, None)?;
        let initial = (span * 0.25).max(2.);
        let mut brackets: Vec<(usize, Vec2, f64, f64, bool)> = Vec::new();
        for ((idx, pt), r) in tasks.into_iter().zip(ranges) {
            let start = r.start;
            if let Some(i) = r.into_iter().find(|&i| coarse.get(i).is_some_and(solid)) {
                let lo = samples[i];
                let expand = i == start;
                let hi = if expand { lo + initial } else { samples[i - 1] };
                brackets.push((idx, pt, lo, hi, expand));
            }
        }
        if brackets.is_empty() {
            return Ok(());
        }
        let mut step = 2. * initial;
        let mut iterations = 5;
        for _ in 0..5 {
            coords.clear();
            coords.extend(
                brackets
                    .iter()
                    .filter(|b| b.4)
                    .map(|b| self.frame.at(b.1, b.3)),
            );
            if coords.is_empty() {
                break;
            }
            iterations = 6;
            let status = ctx.classify(body, &coords, None)?;
            for (b, c) in brackets.iter_mut().filter(|b| b.4).zip(status) {
                if solid(&c) {
                    b.2 = b.3;
                    b.3 += step;
                } else {
                    b.4 = false;
                }
            }
            step *= 2.;
        }
        for _ in 0..iterations {
            coords.clear();
            coords.extend(
                brackets
                    .iter()
                    .map(|b| self.frame.at(b.1, 0.5 * (b.2 + b.3))),
            );
            let status = ctx.classify(body, &coords, None)?;
            for (b, c) in brackets.iter_mut().zip(status) {
                let m = 0.5 * (b.2 + b.3);
                if solid(&c) { b.2 = m } else { b.3 = m }
            }
        }
        for (idx, pt, lo, hi, _) in brackets {
            let w = 0.5 * (lo + hi);
            probes[idx].samples.push((pt, w));
            self.measured.push((pt, w));
            *min = (*min).min(w);
            *max = (*max).max(w);
        }
        Ok(())
    }

    fn check_corners(
        &self,
        ctx: &mut Context,
        body: &str,
        params: &Params,
        mut probes: Vec<Probe>,
        limits: (f64, f64),
    ) -> Result<Vec<Probe>> {
        let entry = (params.depth * 0.25).clamp(0.25, 0.55);
        let min_deep = params.depth.max(1.5);
        let stride = if params.raised { 2 } else { 3 };
        let max = match probes.len() {
            0..=42 => 6,
            43..=80 => 4,
            _ => 3,
        };
        let relief = self.hi - self.lo;
        let pad = if relief > 5. { 2. } else { 1.2 };
        let mut coords = Vec::with_capacity(probes.len() * max * stride);
        let mut corners = Vec::with_capacity(probes.len() * max);
        let mut ranges = Vec::with_capacity(probes.len());
        for pc in &probes {
            let start = corners.len();
            let cp = pc.cell.check_points();
            let take = cp.len().min(max);
            let n = self.local_normal(pc.gradient);
            let tilted =
                !pc.samples.is_empty() || dot3(n, self.frame.basis.z) < 14.0_f64.to_radians().cos();
            for i in 0..take {
                let p = cp[i * cp.len() / take];
                let w = pc.at(p, limits);
                let deep = if params.raised {
                    w - entry
                } else {
                    (pc.floor - 0.25).min(w - min_deep)
                };
                if tilted {
                    let surf = self.frame.at(p, w);
                    coords.push(add3(surf, scale3(n, pad)));
                    coords.push(sub3(surf, scale3(n, entry)));
                    if !params.raised {
                        coords.push(sub3(surf, scale3(n, min_deep)));
                    }
                } else {
                    coords.push(self.frame.at(p, pc.high.max(w) + pad));
                    coords.push(self.frame.at(p, w - entry));
                    if !params.raised {
                        coords.push(self.frame.at(p, deep))
                    }
                }
                corners.push((p, w, deep, tilted, n));
            }
            ranges.push(start..corners.len());
        }
        let status = ctx.classify(body, &coords, None)?;
        let mut accepted = vec![];
        let mut recover = vec![];
        let mut levels = vec![];
        coords.clear();
        for (index, r) in ranges.into_iter().enumerate() {
            let mut missed = vec![];
            let mut above = false;
            for k in r {
                let item = &status[k * stride..(k + 1) * stride];
                above |= item[0].class == "inside";
                let entry_in = solid(&item[1]);
                let floor_in = solid(&item[stride - 1]);
                if !entry_in && !floor_in {
                    missed.push(corners[k])
                }
            }
            if above {
                continue;
            }
            if missed.is_empty() {
                accepted.push(index);
            } else if relief > 3. && recover.len() < 40 {
                // Steep arches can fall below the tangent estimate at a corner.
                // Distinguish these from overhangs in a single batched check.
                let start = levels.len();
                for (p, w_surf, deep, tilted, n) in missed {
                    if tilted {
                        let surf = self.frame.at(p, w_surf);
                        let offs = [0.6, -0.3, -1.8];
                        let ws = offs.map(|off| {
                            let pt = add3(surf, scale3(n, off));
                            coords.push(pt);
                            self.frame.height(pt)
                        });
                        levels.push(ws);
                    } else {
                        let ws = [deep - 1.5, deep - 3.5, (deep - 6.).min(limits.0 + 1.5)];
                        coords.extend(ws.map(|h| self.frame.at(p, h)));
                        levels.push(ws);
                    }
                }
                recover.push((index, start..levels.len()));
            }
        }
        if !recover.is_empty() {
            let recovered = ctx.classify(body, &coords, None)?;
            for (index, mut range) in recover {
                let pc = &mut probes[index];
                let hit = range.try_fold(pc.low, |lo, k| {
                    let i = recovered[k * 3..k * 3 + 3].iter().position(solid)?;
                    Some(lo.min(levels[k][i]))
                });
                if let Some(low) = hit {
                    pc.low = low;
                    pc.floor = pc
                        .floor
                        .min((pc.w - params.depth - 3.).max(low - (params.depth * 0.25).min(0.2)));
                    pc.base = pc.base.min(low - 1.2);
                    accepted.push(index);
                }
            }
        }
        if accepted.is_empty() {
            return Ok(probes);
        }
        let mut slots: Vec<_> = probes.into_iter().map(Some).collect();
        Ok(accepted
            .into_iter()
            .filter_map(|i| slots[i].take())
            .collect())
    }

    fn local_normal(&self, grad: Vec2) -> Vec3 {
        let Basis { x, y, z } = self.frame.basis;
        norm3(sub3(z, add3(scale3(x, grad[0]), scale3(y, grad[1])))).unwrap_or(z)
    }

    fn group(
        &self,
        mut probes: Vec<Probe>,
        params: &Params,
        limits: (f64, f64),
        calls_used: usize,
    ) -> Vec<RingOp> {
        if probes.is_empty() {
            return vec![];
        }
        let budget_bands = CALL_CAP.saturating_sub(calls_used + 24) / 4;
        let max_bands = budget_bands.min(params.max_bands).clamp(4, 14);
        let relief = self.hi - self.lo;
        let min_dot = probes
            .iter()
            .map(|p| dot3(self.local_normal(p.gradient), self.frame.basis.z))
            .fold(1.0_f64, f64::min);
        let max_cell_drop = probes
            .iter()
            .map(|p| p.high - p.low)
            .fold(0.0_f64, f64::max);
        if min_dot < 14.0_f64.to_radians().cos()
            || (relief > 5.0 && min_dot < 10.0_f64.to_radians().cos())
            || max_cell_drop > (params.depth * 0.75).max(1.5)
        {
            return self.group_tilted(probes, params, limits, max_bands);
        }
        let key = |pc: &Probe| if params.raised { pc.top } else { pc.floor };
        probes.sort_by(|a, b| key(a).total_cmp(&key(b)));
        let span = key(&probes[probes.len() - 1]) - key(&probes[0]);
        let base = (params.depth * 0.25).clamp(0.25, 0.8);
        let tol = if span > base * max_bands as f64 {
            span / max_bands as f64 + 1e-6
        } else {
            base
        };
        let clearance = if self.hi - self.lo > 5. { 2. } else { 1.5 };
        let tip = (params.depth * 0.25).min(0.2);
        let mut ops = vec![];
        let mut iter = probes.into_iter().peekable();
        while let Some(first) = iter.peek() {
            let start = key(first);
            let (mut high, mut low, mut bottom) = (f64::NEG_INFINITY, f64::INFINITY, f64::INFINITY);
            let (mut sum_floor, mut sum_top) = (0., 0.);
            let mut cells = vec![];
            while let Some(pc) =
                iter.next_if(|p| key(p) - start <= tol || ops.len() + 1 >= max_bands)
            {
                high = high.max(pc.high);
                low = low.min(pc.low);
                bottom = bottom.min(pc.base);
                sum_floor += pc.floor;
                sum_top += pc.top;
                cells.push(pc.cell);
            }
            let floor = (sum_floor / cells.len() as f64).min(low - tip);
            let top = (sum_top / cells.len() as f64).max(high + tip);
            let w = (high + clearance).max(top + 1.);
            ops.push(RingOp {
                plane: self.frame.plane(w),
                cells,
                cut_distance: (w - floor).max(0.2),
                raised_start_offset: (w - top).max(0.2),
                raised_distance: (top - bottom).max(0.2),
                ..Default::default()
            });
        }
        ops
    }

    // Partition steeply curved or twisted freeform faces into spatially compact
    // local-tangent patches so each extrude cuts/raises perpendicular to the local
    // surface instead of stepping along one global normal.
    fn group_tilted(
        &self,
        probes: Vec<Probe>,
        params: &Params,
        limits: (f64, f64),
        max_bands: usize,
    ) -> Vec<RingOp> {
        struct PatchStats {
            mean_p: Vec3,
            normal: Vec3,
            lo: f64,
            hi: f64,
            mean_h: f64,
            min_dot: f64,
            error: f64,
        }
        let fit_patch = |group: &[Probe]| -> PatchStats {
            let (mut su, mut sv, mut sw) = (0., 0., 0.);
            let mut mean_p = [0.; 3];
            let mut avg_g = [0.; 2];
            let mut pt_count = 0usize;
            for pc in group {
                avg_g = add2(avg_g, pc.gradient);
                for &(pt, h) in std::iter::once(&(pc.cell.center, pc.w)).chain(&pc.samples) {
                    su += pt[0];
                    sv += pt[1];
                    sw += h;
                    mean_p = add3(mean_p, self.frame.at(pt, h));
                    pt_count += 1;
                }
            }
            let inv_pts = 1. / pt_count.max(1) as f64;
            let inv_cells = 1. / group.len() as f64;
            let mean_uv = [su * inv_pts, sv * inv_pts];
            let mean_w = sw * inv_pts;
            mean_p = scale3(mean_p, inv_pts);
            avg_g = [avg_g[0] * inv_cells, avg_g[1] * inv_cells];
            let mut fit = Fit::default();
            for pc in group {
                for &(pt, h) in std::iter::once(&(pc.cell.center, pc.w)).chain(&pc.samples) {
                    fit.add(sub2(pt, mean_uv), h - mean_w, 1.);
                }
            }
            let trace = fit.uu + fit.vv;
            let det = fit.uu * fit.vv - fit.uv * fit.uv;
            let mut grad = if det > 1e-4 && det > 1e-4 * trace * trace {
                fit.solve(1e-4).unwrap_or(avg_g)
            } else {
                avg_g
            };
            let glen = len2(grad);
            if glen > 2.2 {
                grad = grad.map(|v| v / glen * 2.2);
            }
            let normal = self.local_normal(grad);
            let (mut lo, mut hi, mut sum_h) = (f64::INFINITY, f64::NEG_INFINITY, 0.);
            let mut min_dot = 1.0_f64;
            for pc in group {
                min_dot = min_dot.min(dot3(self.local_normal(pc.gradient), normal));
                let c3 = self.frame.at(pc.cell.center, pc.w);
                let hc = dot3(sub3(c3, mean_p), normal);
                lo = lo.min(hc);
                hi = hi.max(hc);
                sum_h += hc;
                for &(pt, h_sample) in &pc.samples {
                    let h = dot3(sub3(self.frame.at(pt, h_sample), mean_p), normal);
                    lo = lo.min(h);
                    hi = hi.max(h);
                }
                for &pt in pc.cell.check_points() {
                    let h = dot3(sub3(self.frame.at(pt, pc.at(pt, limits)), mean_p), normal);
                    lo = lo.min(h);
                    hi = hi.max(h);
                }
            }
            let spread = (hi - lo).max(0.);
            PatchStats {
                mean_p,
                normal,
                lo,
                hi,
                mean_h: sum_h * inv_cells,
                min_dot,
                error: spread + 12. * (1. - min_dot),
            }
        };

        let base = (params.depth * 0.25).clamp(0.25, 0.8);
        let cos_tol = 8.0_f64.to_radians().cos();
        let mut groups: Vec<(Vec<Probe>, PatchStats)> = vec![{
            let st = fit_patch(&probes);
            (probes, st)
        }];

        while groups.len() < max_bands {
            let best = groups
                .iter()
                .enumerate()
                .filter(|(_, (g, st))| {
                    g.len() >= 2 && (st.hi - st.lo > base || st.min_dot < cos_tol)
                })
                .max_by(|(_, (_, a)), (_, (_, b))| a.error.total_cmp(&b.error))
                .map(|(i, _)| i);
            let Some(idx) = best else { break };
            let (mut g, _) = groups.swap_remove(idx);
            let inv = 1. / g.len() as f64;
            let mean_uv = g
                .iter()
                .fold([0.; 2], |acc, p| add2(acc, p.cell.center))
                .map(|v| v * inv);
            let (mut cxx, mut cxy, mut cyy) = (0., 0., 0.);
            for pc in &g {
                let [du, dv] = sub2(pc.cell.center, mean_uv);
                cxx += du * du;
                cxy += du * dv;
                cyy += dv * dv;
            }
            // Principal axis of the 2D covariance matrix splits the longest patch span.
            let axis = if cxy.abs() > 1e-9 || (cxx - cyy).abs() > 1e-9 {
                let theta = 0.5 * (2. * cxy).atan2(cxx - cyy);
                [theta.cos(), theta.sin()]
            } else {
                [1., 0.]
            };
            g.sort_by(|a, b| dot2(a.cell.center, axis).total_cmp(&dot2(b.cell.center, axis)));
            let mid = g.len() / 2;
            let right = g.split_off(mid);
            let st_l = fit_patch(&g);
            let st_r = fit_patch(&right);
            groups.push((g, st_l));
            groups.push((right, st_r));
        }

        let tip = (params.depth * 0.25).min(0.2);
        let embed = (params.depth * 0.5).clamp(0.6, 1.2);
        let mut ops = Vec::with_capacity(groups.len());
        for (group, st) in groups {
            let n = st.normal;
            let x_proj = sub3(self.frame.basis.x, scale3(n, dot3(self.frame.basis.x, n)));
            let x = norm3(x_proj).unwrap_or_else(|| ortho_basis(n).x);
            let Some(y) = norm3(cross3(n, x)) else {
                continue;
            };
            let clearance = ((st.hi - st.lo) * 0.5 + 1.2).clamp(1.2, 2.0);
            let floor = (st.mean_h - params.depth).min(st.lo - tip);
            let top = (st.mean_h + params.depth).max(st.hi + tip);
            let bottom = st.lo - embed;
            let w = (st.hi + clearance).max(top + 1.);
            let origin = add3(st.mean_p, scale3(n, w));
            let patch_frame = Frame {
                anchor: origin,
                basis: Basis { x, y, z: n },
            };
            let mut cells = Vec::with_capacity(group.len());
            for pc in group {
                let orig_center = pc.cell.center;
                let project_pt = |pt: Vec2| {
                    let h = pc.at(pt, limits);
                    patch_frame.project(self.frame.at(pt, h))
                };
                let mut cell = pc.cell.clone();
                match cell.kind {
                    CellKind::Slot if cell.slot_half_len > 1e-4 => {
                        let (s, c) = cell.angle_deg.to_radians().sin_cos();
                        let half = cell.slot_half_len;
                        let p0 = [orig_center[0] - c * half, orig_center[1] - s * half];
                        let p1 = [orig_center[0] + c * half, orig_center[1] + s * half];
                        let q0 = project_pt(p0);
                        let q1 = project_pt(p1);
                        let d = sub2(q1, q0);
                        let seg_len = len2(d);
                        cell.center = [(q0[0] + q1[0]) * 0.5, (q0[1] + q1[1]) * 0.5];
                        cell.slot_half_len = seg_len * 0.5;
                        if seg_len > 1e-6 {
                            cell.angle_deg = d[1].atan2(d[0]).to_degrees();
                        }
                        let hw = cell.diameter * 0.5;
                        let w0 = project_pt([orig_center[0] + s * hw, orig_center[1] - c * hw]);
                        let w1 = project_pt([orig_center[0] - s * hw, orig_center[1] + c * hw]);
                        let proj_w = len2(sub2(w1, w0));
                        if proj_w.is_finite() && proj_w >= cell.diameter * 0.5 {
                            cell.diameter = proj_w;
                        }
                    }
                    CellKind::Circle | CellKind::Slot | CellKind::Clover => {
                        cell.center = patch_frame.project(self.frame.at(cell.center, pc.w));
                    }
                    CellKind::FreePoly => {
                        if !cell.arc_outline.is_empty() {
                            for (pt, _) in &mut cell.arc_outline {
                                *pt = project_pt(*pt);
                            }
                            for v in &mut cell.vertices {
                                *v = project_pt(*v);
                            }
                        } else if cell.vertices.len() >= 3 {
                            for v in &mut cell.vertices {
                                *v = project_pt(*v);
                            }
                        } else {
                            let sides = if cell.sides == 0 { 6 } else { cell.sides };
                            cell.vertices = regular_poly_vertices(
                                cell.center,
                                cell.diameter,
                                sides,
                                cell.angle_deg,
                            )
                            .into_iter()
                            .map(project_pt)
                            .collect();
                        }
                        cell.sides = cell.vertices.len();
                        cell.angle_deg = 0.;
                        cell.check_points.clear();
                        cell.center = patch_frame.project(self.frame.at(cell.center, pc.w));
                    }
                }
                cells.push(cell);
            }
            ops.push(RingOp {
                plane: Plane::rounded(origin, x, y),
                cells,
                cut_distance: (w - floor).max(0.2),
                raised_start_offset: (w - top).max(0.2),
                raised_distance: (top - bottom).max(0.2),
                ..Default::default()
            });
        }
        ops
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn slope_fit_reproduces_oblique_plane_and_protects_low_corner() {
        let mut probe = Probe::new(
            CellCandidate {
                check_points: vec![[1., 0.], [0., 1.]],
                ..Default::default()
            },
            0.,
        );
        probe.set_depth(&[([1., 0.], 1.), ([0., 1.], -2.)], 4., (-5., 5.), 0.5);
        assert!((probe.low + 1.96774).abs() < 0.001);
        assert!((probe.high - 0.98387).abs() < 0.001);
        assert!((probe.floor - probe.low + 0.125).abs() < 1e-9);
    }
    #[test]
    fn cap_tests_respect_finite_extent() {
        let cap = Cap {
            local: Frame {
                anchor: [0.; 3],
                basis: ortho_basis([0., 0., 1.]),
            },
            bounds: Domain2D {
                u_min: -1.,
                u_max: 1.,
                v_min: -1.,
                v_max: 1.,
            },
            poly: vec![],
            half_space: false,
        };
        assert!(cap.grazes([0., 0., 1.], [0., 0., -1.], 0.5));
        assert!(!cap.grazes([5., 0., 1.], [5., 0., -1.], 0.5));
    }
}
