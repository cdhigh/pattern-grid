//! Recognize generalized cylinders, unfold their walls and fit local tangent sketches.
use super::*;
use std::borrow::Cow;
use std::f64::consts::FRAC_1_SQRT_2;
mod curve;
use curve::Curve;

pub(in crate::surface) struct Slice {
    body: String,
    frame: Frame,
    height: f64,
    loops: Vec<Contour>,
}

fn straight(e: &ModelEdge) -> bool {
    let chord = sub3(e.end, e.start);
    let l = len3(chord);
    if l < 0.5 {
        return false;
    }
    let t = dot3(sub3(e.mid, e.start), chord) / (l * l);
    let foot = add3(e.start, scale3(chord, t));
    dist3(e.mid, foot) <= (l * 0.006).max(0.05)
        && (e.length <= 0. || (e.length - l).abs() <= (l * 0.02).max(0.08))
}

fn candidate_axes(input: &FaceInput) -> Vec<Vec3> {
    let mut axes = vec![];
    let mut add = |dir| {
        let Some(mut u) = norm3(dir) else { return };
        if u[2] < -0.5 || (u[2].abs() <= 0.5 && (u[1] < -0.5 || (u[1].abs() <= 0.5 && u[0] < 0.))) {
            u = scale3(u, -1.);
        }
        if !axes.iter().any(|&v| dot3(v, u).abs() > 0.995) {
            axes.push(u)
        }
    };
    let mut directions = vec![];
    for e in input.edges {
        let chord = sub3(e.end, e.start);
        if straight(e) {
            if let Some(dir) = norm3(chord) {
                directions.push(dir)
            }
        } else {
            let n = cross3(sub3(e.mid, e.start), chord);
            if len3(n) > 0.5 {
                add(n)
            }
        }
    }
    for (i, &d) in directions.iter().enumerate() {
        for &q in &directions[i + 1..] {
            let dp = dot3(d, q);
            if dp.abs() > 0.99 {
                add(if dp >= 0. { add3(d, q) } else { sub3(d, q) });
                add(d)
            }
        }
    }
    for n in adjacent(input).filter_map(|f| f.plane_normal) {
        add(n)
    }
    axes
}

struct Sweep<'a> {
    frame: Frame,
    axis: Vec3,
    lo: f64,
    hi: f64,
    drift: f64,
    rulings: Vec<&'a ModelEdge>,
    caps: Vec<&'a ModelEdge>,
}

impl<'a> Sweep<'a> {
    fn height(&self) -> f64 {
        self.hi - self.lo
    }
    fn middle(&self) -> f64 {
        0.5 * (self.hi + self.lo)
    }
    fn detect(edges: &'a [ModelEdge], axis: Vec3) -> Option<Self> {
        let mut lo = f64::INFINITY;
        let mut hi = f64::NEG_INFINITY;
        for p in edges.iter().flat_map(samples) {
            let h = dot3(p, axis);
            lo = lo.min(h);
            hi = hi.max(h);
        }
        let height = hi - lo;
        if !height.is_finite() || height < 1.5 {
            return None;
        }
        let mut caps = vec![];
        let mut rulings = vec![];
        let mut drift = 0.0_f64;
        for e in edges {
            let chord = sub3(e.end, e.start);
            let l = len3(chord);
            let along = dot3(chord, axis);
            if l > 0.5 && along.abs() / l > 0.99 && straight(e) {
                rulings.push(e);
                drift = drift.max(len3(sub3(chord, scale3(axis, along))));
            } else if [lo, hi].iter().any(|h| {
                samples(e)
                    .iter()
                    .all(|&p| (dot3(p, axis) - h).abs() <= 0.25)
            }) {
                caps.push(e);
            } else {
                return None;
            }
        }
        if drift > (height * 0.12).min(2.5)
            || !caps.iter().any(|e| {
                let l = dist3(e.start, e.end);
                closed_edge(e)
                    || e.length > l * 1.03
                    || dist3(e.start, e.mid) + dist3(e.mid, e.end) > l * 1.02
            })
        {
            return None;
        }
        let mut basis = ortho_basis(axis);
        basis.z = axis;
        Some(Self {
            frame: Frame {
                anchor: [0.; 3],
                basis,
            },
            axis,
            lo,
            hi,
            drift,
            rulings,
            caps,
        })
    }

    // A constant section must give the same inside/outside results at three
    // heights, with at least two offsets on each side of the wall.
    fn invariant(&self, ctx: &mut Context, input: &FaceInput) -> Result<bool> {
        let mut refs = vec![self.frame.project(input.face.point)];
        let near = |h: f64| {
            self.caps
                .iter()
                .find(|e| (dot3(e.mid, self.axis) - h).abs() <= 0.3)
        };
        if let (Some(a), Some(b)) = (near(self.lo), near(self.hi)) {
            let mid = self.frame.project(scale3(add3(a.mid, b.mid), 0.5));
            if dist_sq2(mid, refs[0]) >= 4. {
                refs.push(mid)
            }
        }
        let delta = self.height() * 0.18;
        let heights = [self.lo + delta, self.middle(), self.hi - delta];
        let d = (self.drift * 1.6 + 0.55).clamp(0.55, 3.);
        let q = d * FRAC_1_SQRT_2;
        let offsets = [
            [d, 0.],
            [-d, 0.],
            [0., d],
            [0., -d],
            [q, q],
            [-q, q],
            [q, -q],
            [-q, -q],
        ];
        let mut coords = Vec::with_capacity(refs.len() * 24);
        for p in refs {
            for offset in offsets {
                let uv = add2(p, offset);
                coords.extend(heights.map(|h| self.frame.at(uv, h)));
            }
        }
        let status = ctx.classify(input.body, &coords, None)?;
        let mut hits = 0;
        let mut matches = 0;
        for triplet in status.as_chunks::<3>().0 {
            let mid = solid(&triplet[1]);
            hits += usize::from(mid);
            matches += usize::from(solid(&triplet[0]) == mid && solid(&triplet[2]) == mid);
        }
        let count = coords.len() / 3;
        Ok(hits >= 2 && hits + 2 <= count && matches * 4 >= count * 3)
    }
    fn expected_length(&self) -> f64 {
        let mut top = 0.;
        let mut bottom = 0.;
        for e in &self.caps {
            let len = if e.length > 0. {
                e.length
            } else {
                dist3(e.start, e.mid) + dist3(e.mid, e.end)
            };
            let h = dot3(e.mid, self.axis);
            if (h - self.hi).abs() < (h - self.lo).abs() {
                top += len
            } else {
                bottom += len
            }
        }
        if top > 0. && bottom > 0. {
            0.5 * (top + bottom)
        } else {
            top.max(bottom)
        }
    }
    fn cached<'b>(&self, slice: &'b Slice, check: &[Vec2]) -> Option<Cow<'b, [Contour]>> {
        let b = self.frame.basis;
        let old = slice.frame.basis;
        if dot3(old.z, self.axis).abs() < 0.998
            || (slice.height - self.middle()).abs() > (self.height() * 0.15).min(2.5)
        {
            return None;
        }
        let loops = if dot3(old.x, b.x) > 0.9999 && dot3(old.y, b.y) > 0.9999 {
            Cow::Borrowed(slice.loops.as_slice())
        } else {
            Cow::Owned(
                slice
                    .loops
                    .iter()
                    .map(|lp| {
                        Contour::new(
                            lp.poly
                                .iter()
                                .map(|&p| self.frame.project(slice.frame.at(p, 0.)))
                                .collect(),
                        )
                    })
                    .collect(),
            )
        };
        check
            .iter()
            .all(|&p| {
                loops
                    .iter()
                    .any(|lp| lp.poly.iter().any(|&v| dist_sq2(p, v) <= 9.))
            })
            .then_some(loops)
    }
    fn curve(&self, ctx: &mut Context, input: &FaceInput) -> Result<Option<Curve>> {
        let mut ends = vec![];
        for e in &self.rulings {
            let p = self.frame.project(e.mid);
            if !ends.iter().any(|&q| dist_sq2(p, q) < 0.25) {
                ends.push(p)
            }
        }
        let mut guides = vec![self.frame.project(input.face.point)];
        guides.extend(self.caps.iter().map(|e| self.frame.project(e.mid)));
        let check = if ends.len() >= 2 {
            &ends[..]
        } else {
            &guides[..1]
        };
        let fit = |contours: &[Contour]| {
            Curve::fit(
                contours,
                &ends,
                &guides,
                self.expected_length(),
                self.frame,
                self.middle(),
            )
        };
        for slice in &ctx.slices {
            if slice.body == input.body
                && let Some(loops) = self.cached(slice, check)
            {
                return Ok(fit(&loops));
            }
        }
        let mut bounds = empty_box();
        include_point(&mut bounds, guides[0], 0.);
        for e in input.edges.iter().chain(input.all_edges.iter().filter(|e| {
            let h = dot3(e.mid, self.axis);
            h >= self.lo - 1. && h <= self.hi + 1.
        })) {
            for p in samples(e) {
                include_point(&mut bounds, self.frame.project(p), 0.)
            }
        }
        bounds = self.frame.padded(bounds, self.caps.iter().copied(), 4.);
        let loops = self
            .frame
            .slice(ctx, input.body, self.middle(), bounds, 0.18)?;
        if loops.is_empty() {
            return Ok(None);
        }
        let curve = fit(&loops);
        ctx.slices.push(Slice {
            body: input.body.into(),
            frame: self.frame,
            height: self.middle(),
            loops,
        });
        Ok(curve)
    }
}

pub(in crate::surface) fn extruded(
    ctx: &mut Context,
    input: &FaceInput,
    params: &Params,
) -> Result<Option<Plan>> {
    if input.edges.len() < 2 {
        return Ok(None);
    }
    for axis in candidate_axes(input) {
        let Some(sweep) = Sweep::detect(input.edges, axis) else {
            continue;
        };
        if !sweep.invariant(ctx, input)? {
            continue;
        }
        let Some(curve) = sweep.curve(ctx, input)? else {
            return Ok(None);
        };
        let h = sweep.height() * 0.5;
        let width = curve.length;
        let mid = curve.sample([width * 0.5, 0.]);
        let plane = Plane::rounded(
            add3(mid.pos, scale3(mid.normal, 1.5)),
            norm3(cross3(axis, mid.normal)).unwrap_or(sweep.frame.basis.x),
            axis,
        );
        let domain = Domain2D {
            u_min: 0.,
            u_max: width,
            v_min: -h,
            v_max: h,
        };
        let wrap_width = curve.closed.then_some(width);
        let spec = params.spec(&plane, wrap_width, false);
        let candidates = generate_cells(domain, &spec, params.margin);
        let rect = [[0., -h], [width, -h], [width, h], [0., h]];
        let mut kept =
            clip_cells_to_boundary(candidates, &rect, &[], &spec, params.margin, curve.closed);
        kept.truncate(params.max_cells);
        let half_drift = 0.5 * sweep.drift;
        let valid = validate(ctx, input.body, &curve, kept, params, half_drift)?;
        let ops = patches(valid, &curve, params, axis, half_drift);
        return Ok(Some(Plan {
            face_pick_point: round3(input.face.point),
            kind: Kind::Freeform,
            plane,
            domain,
            wrap_width,
            ops: Some(ops),
            extrude_sweep_distance: 6.,
            plane_clearance: 1.5,
            ..Default::default()
        }));
    }
    Ok(None)
}

struct WallCell {
    cell: CellCandidate,
    mid: curve::Sample,
    clearance: f64,
    boundary: Vec<Vec3>,
}
fn validate(
    ctx: &mut Context,
    body: &str,
    curve: &Curve,
    cells: Vec<CellCandidate>,
    params: &Params,
    drift: f64,
) -> Result<Vec<WallCell>> {
    let max = match cells.len() {
        0..=45 => 4,
        46..=85 => 3,
        _ => 2,
    };
    let stride = if params.raised { 2 } else { 3 };
    let mut coords = Vec::with_capacity(cells.len() * max * stride);
    let mut checks = Vec::with_capacity(cells.len());
    for cell in cells {
        let mid = curve.sample(cell.center);
        let clearance = drift
            + if mid.curvature < -0.015 {
                (0.25 / mid.curvature.abs()).clamp(0.35, 0.8)
            } else {
                0.9
            };
        let take = cell.check_points.len().min(max);
        let mut points = [([0.; 3], 0.); 4];
        let mut high = 0.0_f64;
        for (i, slot) in points.iter_mut().take(take).enumerate() {
            let p = curve.position(cell.check_points[i * cell.check_points.len() / take]);
            let w = dot3(sub3(p, mid.pos), mid.normal);
            *slot = (p, w);
            high = high.max(w);
        }
        let start = coords.len();
        for &(p, w) in &points[..take] {
            coords.push(add3(p, scale3(mid.normal, high - w + clearance)));
            coords.push(add3(p, scale3(mid.normal, -(0.45 + drift))));
            if !params.raised {
                coords.push(add3(p, scale3(mid.normal, -(params.depth + 0.15 + drift))))
            }
        }
        checks.push((
            start..coords.len(),
            WallCell {
                cell,
                mid,
                clearance,
                boundary: vec![],
            },
        ));
    }
    let hits = ctx.classify(body, &coords, None)?;
    let mut valid = vec![];
    for (span, mut item) in checks {
        let mut inside = false;
        let mut outside = false;
        let safe = hits[span].chunks_exact(stride).all(|chunk| {
            if chunk[0].class == "inside" || !solid(&chunk[1]) {
                return false;
            }
            if !params.raised {
                let floor = solid(&chunk[2]);
                inside |= floor;
                outside |= !floor;
            }
            !(inside && outside)
        });
        if safe {
            // Cache on-wall positions once for all candidate patch fits.
            item.boundary = item
                .cell
                .check_points
                .iter()
                .map(|&p| curve.position(p))
                .collect();
            valid.push(item);
        }
    }
    valid.sort_by(|a, b| a.cell.center[0].total_cmp(&b.cell.center[0]));
    Ok(valid)
}

struct Stats {
    normals: Vec3,
    centers: Vec3,
    n: Vec3,
    center: Vec3,
    lo: f64,
    hi: f64,
    min_dot: f64,
    clearance: f64,
    concave: bool,
}
impl Stats {
    fn from_sums(
        items: &[WallCell],
        normals: Vec3,
        centers: Vec3,
        clearance: f64,
        concave: bool,
    ) -> Self {
        let n = norm3(normals).unwrap_or(items[0].mid.normal);
        let center = scale3(centers, 1. / items.len() as f64);
        let mut min_dot = 1.0_f64;
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        for it in items {
            min_dot = min_dot.min(dot3(it.mid.normal, n));
            for &p in std::iter::once(&it.mid.pos).chain(&it.boundary) {
                let w = dot3(sub3(p, center), n);
                lo = lo.min(w);
                hi = hi.max(w);
            }
        }
        Self {
            normals,
            centers,
            n,
            center,
            lo,
            hi,
            min_dot,
            clearance,
            concave,
        }
    }
    fn fit(items: &[WallCell]) -> Self {
        let mut normals = [0.; 3];
        let mut centers = [0.; 3];
        let mut clearance = 1.0_f64;
        let mut concave = false;
        for it in items {
            normals = add3(normals, it.mid.normal);
            centers = add3(centers, it.mid.pos);
            clearance = clearance.min(it.clearance);
            concave |= it.mid.curvature < -0.015;
        }
        Self::from_sums(items, normals, centers, clearance, concave)
    }
    fn extend(&self, items: &[WallCell]) -> Self {
        let last = items.last().unwrap();
        Self::from_sums(
            items,
            add3(self.normals, last.mid.normal),
            add3(self.centers, last.mid.pos),
            self.clearance.min(last.clearance),
            self.concave || last.mid.curvature < -0.015,
        )
    }
    fn acceptable(&self, prev: &Self) -> bool {
        let (angle, relief) = if self.concave {
            (15_f64, 1.35_f64)
        } else {
            (21., 2.3)
        };
        self.min_dot >= angle.to_radians().cos()
            && self.hi - self.lo <= relief.max(prev.hi - prev.lo + 0.15)
    }
}

fn patches(
    mut valid: Vec<WallCell>,
    curve: &Curve,
    params: &Params,
    axis: Vec3,
    drift: f64,
) -> Vec<RingOp> {
    let max = (200usize.saturating_sub(valid.len()) / 4).clamp(6, 26);
    let gap = (params.grid.size * 4.5).max(24.);
    let mut start = 0;
    let mut ops = vec![];
    while start < valid.len() {
        let mut end = start + 1;
        let mut cached = None;
        while end < valid.len() {
            if ops.len() + 1 >= max {
                end = valid.len();
                cached = None;
                break;
            }
            let s = valid[end].cell.center[0];
            if s - valid[start].cell.center[0] <= 0.5 {
                end += 1;
                cached = None;
                continue;
            }
            if s - valid[end - 1].cell.center[0] > gap {
                break;
            }
            let prev = cached.get_or_insert_with(|| Stats::fit(&valid[start..end]));
            let next = prev.extend(&valid[start..=end]);
            if !next.acceptable(prev) {
                break;
            }
            cached = Some(next);
            end += 1;
        }
        let items = &mut valid[start..end];
        let st = cached.unwrap_or_else(|| Stats::fit(items));
        start = end;
        let Some(x) = norm3(cross3(axis, st.n)) else {
            continue;
        };
        let plane_w = st.hi + st.clearance;
        let anchor = round3(add3(st.center, scale3(st.n, plane_w)));
        let frame = Frame {
            anchor,
            basis: Basis {
                x,
                y: axis,
                z: st.n,
            },
        };
        let compress = st.min_dot >= 21_f64.to_radians().cos();
        let mut cells = Vec::with_capacity(items.len());
        for it in items {
            let mut cell = std::mem::take(&mut it.cell);
            if matches!(
                cell.kind,
                CellKind::Circle | CellKind::Slot | CellKind::Quatrefoil
            ) {
                for (p, &v) in cell.check_points.iter_mut().zip(&it.boundary) {
                    *p = frame.project(v)
                }
            } else {
                if cell.vertices.len() < 3 {
                    let sides = if cell.sides == 0 { 6 } else { cell.sides };
                    cell.vertices =
                        regular_poly_vertices(cell.center, cell.diameter, sides, cell.angle_deg);
                }
                if cell.vertices == cell.check_points {
                    for (p, &v) in cell.vertices.iter_mut().zip(&it.boundary) {
                        *p = frame.project(v)
                    }
                } else {
                    for v in &mut cell.vertices {
                        *v = frame.project(curve.position(*v))
                    }
                }
                cell.kind = CellKind::FreePoly;
                cell.arc_outline.clear();
                cell.sides = cell.vertices.len();
                cell.angle_deg = 0.;
                cell.check_points.clone_from(&cell.vertices);
            }
            cell.center = frame.project(it.mid.pos);
            cells.push(cell)
        }
        project_lattice(&mut cells, compress);
        let top = st.hi + drift + params.depth;
        let base = st.lo - drift - params.depth.clamp(1.2, 2.2);
        let raised_w = plane_w.max(top + 0.8);
        let origin = if params.raised {
            add3(st.center, scale3(st.n, raised_w))
        } else {
            anchor
        };
        ops.push(RingOp {
            plane: Plane::rounded(origin, x, axis),
            cells,
            cut_distance: (plane_w - (st.lo - drift - params.depth)).max(0.3),
            raised_start_offset: (raised_w - top).max(0.2),
            raised_distance: (top - base).max(0.3),
            uniform_tol: if compress { 0.75 } else { 1e-3 },
            ..Default::default()
        });
    }
    ops
}

// Measure projected lattice steps on gentle bends. On sharper bends only
// adjacent cells along the straight extrusion axis can share a command.
fn project_lattice(cells: &mut [CellCandidate], compress: bool) {
    use std::rc::Rc;
    if !compress {
        for cell in cells {
            let Some(lat) = &mut cell.lattice else {
                continue;
            };
            if lat.step_row[0].abs() < 1e-4 {
                lat.group_key = Rc::from(format!("{}_c{}", lat.group_key, lat.col));
                lat.col = 0;
                lat.step_row[0] = 0.;
            } else if lat.step_col[0].abs() < 1e-4 {
                lat.group_key = Rc::from(format!("{}_r{}", lat.group_key, lat.row));
                lat.row = 0;
                lat.step_col[0] = 0.;
            } else {
                cell.lattice = None
            }
        }
        return;
    }
    let mut sums: BTreeMap<Rc<str>, [(Vec2, usize); 2]> = BTreeMap::new();
    let mut positions = BTreeMap::new();
    for cell in cells.iter() {
        if let Some(l) = &cell.lattice {
            positions.insert((l.group_key.as_ref(), l.row, l.col), cell.center);
        }
    }
    for cell in cells.iter() {
        let Some(l) = &cell.lattice else { continue };
        for (i, (r, c)) in [(l.row, l.col + 1), (l.row + 1, l.col)]
            .into_iter()
            .enumerate()
        {
            if let Some(&next) = positions.get(&(l.group_key.as_ref(), r, c)) {
                let acc = &mut sums.entry(Rc::clone(&l.group_key)).or_default()[i];
                acc.0 = add2(acc.0, sub2(next, cell.center));
                acc.1 += 1;
            }
        }
    }
    for cell in cells {
        let Some(l) = &mut cell.lattice else { continue };
        if let Some(pair) = sums.get(&l.group_key) {
            for (dest, &(sum, n)) in [&mut l.step_col, &mut l.step_row].into_iter().zip(pair) {
                if n > 0 {
                    *dest = sum.map(|v| v / n as f64)
                }
            }
        }
    }
}
