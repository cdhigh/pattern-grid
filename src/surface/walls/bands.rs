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
}
impl Probe {
    fn at(&self, p: Vec2, limits: (f64, f64)) -> f64 {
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
        }
    }
    fn finish_depth(&mut self, fit: &Fit, limits: (f64, f64), depth: f64) {
        self.gradient = fit.solve(1e-8).unwrap_or([0.; 2]);
        let len = len2(self.gradient);
        if len > 2.2 {
            self.gradient = self.gradient.map(|v| v / len * 2.2)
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
        self.finish_depth(&fit, limits, depth);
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
                    p.set_depth(&self.measured, radius, limits, params.depth);
                }
            }
        } else {
            for p in &mut probes {
                p.set_depth(&self.measured, radius, limits, params.depth);
            }
        }
        let caps = Cap::collect(input, self.refs);
        let pad = (params.margin * 0.45).clamp(0.45, 0.85);
        let slack = (params.depth * 0.35).min(0.8);
        if !caps.is_empty() {
            let safe: Vec<_> = probes
                .iter()
                .map(|pc| {
                    let base = if params.raised {
                        pc.base
                    } else {
                        pc.floor - slack
                    };
                    std::iter::once(&pc.cell.center)
                        .chain(pc.cell.check_points())
                        .all(|&p| {
                            let top = self.frame.at(p, pc.at(p, limits));
                            let bottom = self.frame.at(p, base);
                            !caps.iter().any(|cap| cap.grazes(top, bottom, pad))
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
        Ok(self.group(probes, params))
    }

    fn estimate(&self, p: Vec2) -> f64 {
        let mut total = 0.;
        let mut weight = 0.;
        for &(q, w) in &self.measured {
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
            0.5 * (self.lo + self.hi)
        }
    }

    // Probe downward at common levels plus two inverse-distance estimates.
    // Bracket outward bulges separately before parallel binary refinement.
    fn probe(
        &self,
        ctx: &mut Context,
        body: &str,
        cells: Vec<CellCandidate>,
    ) -> Result<Vec<Probe>> {
        struct Bracket {
            cell: CellCandidate,
            lo: f64,
            hi: f64,
            expand: bool,
        }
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
        let hits: Vec<_> = ranges
            .into_iter()
            .map(|r| {
                let start = r.start;
                let i = r.into_iter().find(|&i| coarse.get(i).is_some_and(solid))?;
                let lo = samples[i];
                let expand = i == start;
                let hi = if expand { lo + initial } else { samples[i - 1] };
                Some((lo, hi, expand))
            })
            .collect();
        if hits.iter().all(Option::is_none) {
            return Ok(cells
                .into_iter()
                .map(|c| {
                    let w = self.estimate(c.center).clamp(self.lo, self.hi);
                    Probe::new(c, w)
                })
                .collect());
        }
        let mut brackets: Vec<_> = cells
            .into_iter()
            .zip(hits)
            .filter_map(|(cell, hit)| {
                let (lo, hi, expand) = hit?;
                Some(Bracket {
                    cell,
                    lo,
                    hi,
                    expand,
                })
            })
            .collect();
        let mut step = 2. * initial;
        let mut iterations = 5;
        for _ in 0..5 {
            coords.clear();
            coords.extend(
                brackets
                    .iter()
                    .filter(|b| b.expand)
                    .map(|b| self.frame.at(b.cell.center, b.hi)),
            );
            if coords.is_empty() {
                break;
            }
            iterations = 6;
            let status = ctx.classify(body, &coords, None)?;
            for (b, c) in brackets.iter_mut().filter(|b| b.expand).zip(status) {
                if solid(&c) {
                    b.lo = b.hi;
                    b.hi += step
                } else {
                    b.expand = false
                }
            }
            step *= 2.;
        }
        for _ in 0..iterations {
            coords.clear();
            coords.extend(
                brackets
                    .iter()
                    .map(|b| self.frame.at(b.cell.center, 0.5 * (b.lo + b.hi))),
            );
            let status = ctx.classify(body, &coords, None)?;
            for (b, c) in brackets.iter_mut().zip(status) {
                let m = 0.5 * (b.lo + b.hi);
                if solid(&c) { b.lo = m } else { b.hi = m }
            }
        }
        Ok(brackets
            .into_iter()
            .map(|b| Probe::new(b.cell, 0.5 * (b.lo + b.hi)))
            .collect())
    }

    fn check_corners(
        &self,
        ctx: &mut Context,
        body: &str,
        params: &Params,
        mut probes: Vec<Probe>,
        limits: (f64, f64),
    ) -> Result<Vec<Probe>> {
        let entry = (params.depth * 0.35).clamp(0.5, 0.8);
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
            for i in 0..take {
                let p = cp[i * cp.len() / take];
                let w = pc.at(p, limits);
                let deep = if params.raised {
                    w - entry
                } else {
                    (pc.floor - 0.25).min(w - min_deep)
                };
                coords.push(self.frame.at(p, pc.high.max(w) + pad));
                coords.push(self.frame.at(p, w - entry));
                if !params.raised {
                    coords.push(self.frame.at(p, deep))
                }
                corners.push((p, deep));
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
            let (mut above, mut in_floor, mut exited) = (false, false, false);
            for k in r {
                let item = &status[k * stride..(k + 1) * stride];
                above |= item[0].class == "inside";
                let entry_in = solid(&item[1]);
                let floor_in = solid(&item[stride - 1]);
                if !entry_in && !floor_in {
                    missed.push(corners[k])
                }
                if !params.raised {
                    in_floor |= floor_in;
                    exited |= entry_in && !floor_in;
                }
            }
            if above || (in_floor && exited) {
                continue;
            }
            if missed.is_empty() {
                accepted.push(index);
            } else if relief > 3. && recover.len() < 40 {
                // Steep arches can fall below the tangent estimate at a corner.
                // Distinguish these from overhangs in a single batched check.
                let start = levels.len();
                for (p, w) in missed {
                    let ws = [w - 1.5, w - 3.5, (w - 6.).min(limits.0 + 1.5)];
                    coords.extend(ws.map(|h| self.frame.at(p, h)));
                    levels.push(ws);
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

    fn group(&self, mut probes: Vec<Probe>, params: &Params) -> Vec<RingOp> {
        let key = |pc: &Probe| if params.raised { pc.top } else { pc.floor };
        probes.sort_by(|a, b| key(a).total_cmp(&key(b)));
        let span = key(&probes[probes.len() - 1]) - key(&probes[0]);
        let max_bands =
            (150usize.saturating_sub(probes.len()) / 5).clamp(4, params.max_bands.clamp(4, 14));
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
