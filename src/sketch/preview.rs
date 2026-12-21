//! Preview cannot import DXF. Combine uniform rectangular blocks, then
//! stride-sample any remaining individual cells if the command budget is tight.
use crate::{
    cells::{CellCandidate, CellKind, quatrefoil_poly_vertices},
    host::{Host, Result, failure},
    math::{Vec2, add2, dist_sq2, len2, rot2, round_num, round2, sub2},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::BTreeMap, f64::consts::PI, rc::Rc};

// SolidCraft counts both axes and includes the original seed.
const MAX_INSTANCES: i32 = 500;

pub(super) struct Op {
    seed: CellCandidate,
    cols: usize,
    rows: usize,
}

impl Op {
    fn single(seed: CellCandidate) -> Self {
        Self {
            seed,
            cols: 1,
            rows: 1,
        }
    }
    fn uses_arc_seed(&self) -> bool {
        self.cols * self.rows > 1
            && (!self.seed.arc_outline.is_empty()
                || (self.seed.kind == CellKind::Quatrefoil && self.seed.diameter > 4e-4))
    }
    pub(super) fn calls(&self) -> usize {
        if self.cols * self.rows == 1 {
            1
        } else if !self.seed.arc_outline.is_empty() {
            self.seed.arc_outline.len() + 1
        } else if self.seed.kind == CellKind::Quatrefoil && self.seed.diameter > 4e-4 {
            5
        } else {
            2
        }
    }
    fn draw_pattern(&self, host: &mut Host, curves: Vec<Value>) -> Result<usize> {
        if curves.is_empty() {
            return Ok(1);
        }
        let lattice = self.seed.lattice.as_ref().unwrap();
        let (count, step) = if self.cols > 1 {
            (self.cols, lattice.step_col)
        } else {
            (self.rows, lattice.step_row)
        };
        let spacing = len2(step);
        let mut args = json!({
            "entities": curves, "count": count,
            "spacing": round_num(spacing), "dir": round2(step.map(|x| x / spacing))
        });
        if self.cols > 1 && self.rows > 1 {
            let spacing = len2(lattice.step_row);
            args["count2"] = json!(self.rows);
            args["spacing2"] = json!(round_num(spacing));
            args["dir2"] = json!(round2(lattice.step_row.map(|x| x / spacing)));
        }
        host.send("sketch.pattern.rectangular", &args)?;
        Ok(self.cols * self.rows)
    }
    fn draw(&self, host: &mut Host) -> Result<usize> {
        if self.cols * self.rows == 1 {
            draw_cell(&self.seed, host, false)?;
            return Ok(1);
        }
        let curves = if !self.seed.arc_outline.is_empty() {
            draw_arc_outline(&self.seed.arc_outline, host)?
        } else if self.seed.kind == CellKind::Quatrefoil && self.seed.diameter > 4e-4 {
            let r = self.seed.diameter * 0.25;
            let (sin, cos) = (self.seed.angle_deg * PI / 180.).sin_cos();
            let outline = [[r, -r], [r, r], [-r, r], [-r, -r]].map(|[x, y]| {
                (
                    add2(self.seed.center, [x * cos - y * sin, x * sin + y * cos]),
                    1.,
                )
            });
            draw_arc_outline(&outline, host)?
        } else {
            draw_cell(&self.seed, host, true)?
        };
        self.draw_pattern(host, curves)
    }
}

struct RawGroup {
    cells: Vec<(i32, i32, CellCandidate)>,
    r_min: i32,
    r_max: i32,
    c_min: i32,
    c_max: i32,
}
impl RawGroup {
    fn new(r: i32, c: i32, cell: CellCandidate) -> Self {
        Self {
            cells: vec![(r, c, cell)],
            r_min: r,
            r_max: r,
            c_min: c,
            c_max: c,
        }
    }
    fn push(&mut self, r: i32, c: i32, cell: CellCandidate) {
        self.r_min = self.r_min.min(r);
        self.r_max = self.r_max.max(r);
        self.c_min = self.c_min.min(c);
        self.c_max = self.c_max.max(c);
        self.cells.push((r, c, cell));
    }
}

enum Group {
    Dense {
        cells: Vec<Option<CellCandidate>>,
        grid: Vec<u32>,
        rows: usize,
        cols: usize,
        count: usize,
    },
    Sparse(BTreeMap<(i32, i32), CellCandidate>),
}
impl Group {
    fn from_raw(raw: RawGroup) -> Self {
        let rows = (raw.r_max as i64 - raw.r_min as i64 + 1) as usize;
        let cols = (raw.c_max as i64 - raw.c_min as i64 + 1) as usize;
        if let Some(area) = rows.checked_mul(cols)
            && area <= raw.cells.len().saturating_mul(4).saturating_add(256)
            && raw.cells.len() < u32::MAX as usize
        {
            let mut grid = vec![u32::MAX; area];
            let mut cells = Vec::with_capacity(raw.cells.len());
            let mut count = 0;
            for (r, c, cell) in raw.cells {
                let slot = (r - raw.r_min) as usize * cols + (c - raw.c_min) as usize;
                let id = cells.len() as u32;
                cells.push(Some(cell));
                if grid[slot] == u32::MAX {
                    count += 1;
                }
                grid[slot] = id;
            }
            return Self::Dense {
                cells,
                grid,
                rows,
                cols,
                count,
            };
        }
        let mut map = BTreeMap::new();
        for (r, c, cell) in raw.cells {
            map.insert((r, c), cell);
        }
        Self::Sparse(map)
    }
    fn len(&self) -> usize {
        match self {
            Self::Dense { count, .. } => *count,
            Self::Sparse(map) => map.len(),
        }
    }
}

pub(super) fn plan(cells: Vec<CellCandidate>, tol: f64) -> Vec<Op> {
    let mut singles = Vec::new();
    let mut raw_groups: Vec<RawGroup> = Vec::new();
    let mut keys: BTreeMap<Rc<str>, usize> = BTreeMap::new();
    for mut cell in cells {
        cell.check_points = Vec::new();
        if cell.kind != CellKind::FreePoly {
            cell.vertices = Vec::new();
            cell.arc_outline = Vec::new();
        }
        if let Some(meta) = &cell.lattice {
            let (r, c) = (meta.row, meta.col);
            if let Some(&id) = keys.get(&meta.group_key) {
                raw_groups[id].push(r, c, cell);
            } else {
                let id = raw_groups.len();
                keys.insert(Rc::clone(&meta.group_key), id);
                raw_groups.push(RawGroup::new(r, c, cell));
            }
        } else {
            singles.push(Op::single(cell))
        }
    }
    let mut groups: Vec<Group> = raw_groups.into_iter().map(Group::from_raw).collect();
    // Stable for equal-sized groups: preserve the seed order used by preview.
    groups.sort_by_key(|g| std::cmp::Reverse(g.len()));
    let tol2 = tol * tol;
    let mut ops = Vec::new();
    for group in groups {
        match group {
            Group::Dense {
                mut cells,
                mut grid,
                rows,
                cols,
                ..
            } => {
                for r in 0..rows {
                    for c in 0..cols {
                        let seed_id = grid[r * cols + c];
                        if seed_id == u32::MAX {
                            continue;
                        }
                        grid[r * cols + c] = u32::MAX;
                        let seed = cells[seed_id as usize].take().unwrap();
                        let meta = seed.lattice.as_ref().unwrap();
                        let mut width = 1usize;
                        if len2(meta.step_col) > 1e-6 {
                            let max_w = (MAX_INSTANCES as usize).min(cols - c);
                            while width < max_w && grid[r * cols + c + width] != u32::MAX {
                                width += 1;
                            }
                        }
                        let mut height = 1usize;
                        if len2(meta.step_row) > 1e-6 {
                            let max_h = ((MAX_INSTANCES as usize) / width).min(rows - r);
                            while height < max_h
                                && grid[(r + height) * cols + c..(r + height) * cols + c + width]
                                    .iter()
                                    .all(|&id| id != u32::MAX)
                            {
                                height += 1;
                            }
                        }
                        let block_height = height;
                        'rows: for y in 0..block_height {
                            let row_width = width;
                            let row_base = (r + y) * cols + c;
                            for x in 0..row_width {
                                if x == 0 && y == 0 {
                                    continue;
                                }
                                let id = grid[row_base + x] as usize;
                                let actual = cells[id].as_ref().unwrap().center;
                                let expected = add2(
                                    add2(seed.center, meta.step_col.map(|v| v * x as f64)),
                                    meta.step_row.map(|v| v * y as f64),
                                );
                                if dist_sq2(actual, expected) > tol2 {
                                    if x == 0 {
                                        width = 1;
                                        height = y;
                                        break 'rows;
                                    }
                                    width = x;
                                    break;
                                }
                            }
                        }
                        for y in 0..height {
                            let row_base = (r + y) * cols + c;
                            for x in usize::from(y == 0)..width {
                                grid[row_base + x] = u32::MAX;
                            }
                        }
                        ops.push(Op {
                            seed,
                            cols: width,
                            rows: height,
                        });
                    }
                }
            }
            Group::Sparse(mut group) => {
                while let Some(((r, c), seed)) = group.pop_first() {
                    let meta = seed.lattice.as_ref().unwrap();
                    let mut width = 1;
                    if len2(meta.step_col) > 1e-6 {
                        while width < MAX_INSTANCES && group.contains_key(&(r, c + width)) {
                            width += 1
                        }
                    }
                    let mut height = 1;
                    if len2(meta.step_row) > 1e-6 {
                        while (height + 1) * width <= MAX_INSTANCES
                            && (0..width).all(|x| group.contains_key(&(r + height, c + x)))
                        {
                            height += 1
                        }
                    }
                    // As in the original planner, shrink columns first, then rows. The
                    // leftmost mismatched column determines the answer in one scan.
                    let block_height = height;
                    'rows: for y in 0..block_height {
                        let row_width = width;
                        for x in 0..row_width {
                            if x == 0 && y == 0 {
                                continue;
                            }
                            let actual = group[&(r + y, c + x)].center;
                            let expected = add2(
                                add2(seed.center, meta.step_col.map(|v| v * x as f64)),
                                meta.step_row.map(|v| v * y as f64),
                            );
                            if dist_sq2(actual, expected) > tol2 {
                                if x == 0 {
                                    width = 1;
                                    height = y;
                                    break 'rows;
                                }
                                width = x;
                                break;
                            }
                        }
                    }
                    for y in 0..height {
                        for x in i32::from(y == 0)..width {
                            group.remove(&(r + y, c + x));
                        }
                    }
                    ops.push(Op {
                        seed,
                        cols: width as usize,
                        rows: height as usize,
                    });
                }
            }
        }
    }
    ops.extend(singles);
    ops
}

pub(super) fn emit(host: &mut Host, ops: Vec<Op>, need: usize, budget: usize) -> Result<usize> {
    let mut drawn = 0;
    if need <= budget {
        for op in ops {
            drawn += op.draw(host)?
        }
        return Ok(drawn);
    }

    let mut remaining = budget;
    let mut singles = Vec::new();
    for op in &ops {
        let calls = op.calls();
        if calls == 1 {
            singles.push(op)
        } else if remaining >= calls {
            drawn += op.draw(host)?;
            remaining -= calls;
            if remaining == 0 {
                return Ok(drawn);
            }
        } else if remaining >= 2 && op.uses_arc_seed() {
            let curves = draw_cell(&op.seed, host, true)?;
            drawn += op.draw_pattern(host, curves)?;
            remaining -= 2;
            if remaining == 0 {
                return Ok(drawn);
            }
        }
    }
    if singles.is_empty() && drawn == 0 {
        // A one-call allocation must not leave an empty construction sketch.
        draw_cell(&ops[0].seed, host, false)?;
        return Ok(1);
    }
    let take = remaining.min(singles.len());
    for i in 0..take {
        drawn += singles[i * singles.len() / take].draw(host)?
    }
    Ok(drawn)
}

#[derive(Deserialize, Default)]
struct Curves {
    curves: Option<Vec<Value>>,
}
#[derive(Deserialize)]
pub(super) struct Reply {
    created: Option<Curves>,
    curves: Option<Vec<Value>>,
}

impl Reply {
    pub(super) fn into_curves(self, prefer_nested: bool) -> Vec<Value> {
        let nested = self.created.unwrap_or_default().curves;
        if prefer_nested {
            nested.or(self.curves)
        } else {
            self.curves.or(nested)
        }
        .unwrap_or_default()
    }
}

pub(super) fn draw_arc_outline(outline: &[(Vec2, f64)], host: &mut Host) -> Result<Vec<Value>> {
    let mut curves = Vec::with_capacity(outline.len());
    for ((a, bulge), (b, _)) in outline
        .iter()
        .copied()
        .zip(outline.iter().copied().cycle().skip(1))
    {
        let pa = round2(a);
        let pb = round2(b);
        if dist_sq2(pa, pb) < 1e-10 {
            continue;
        }
        let (command, args) = if bulge == 0. {
            ("sketch.line", json!({"points": [pa, pb], "connect": false}))
        } else {
            let [dx, dy] = sub2(b, a);
            let through = round2([
                (a[0] + b[0] + bulge * dy) * 0.5,
                (a[1] + b[1] - bulge * dx) * 0.5,
            ]);
            let det = 2.
                * (pa[0] * (through[1] - pb[1])
                    + through[0] * (pb[1] - pa[1])
                    + pb[0] * (pa[1] - through[1]));
            if det.abs() >= 1e-9 {
                (
                    "sketch.arc.three_point",
                    json!({"start": pa, "through": through, "end": pb, "connect": false}),
                )
            } else {
                ("sketch.line", json!({"points": [pa, pb], "connect": false}))
            }
        };
        let reply: Reply = host.run(command, &args)?;
        let ids = reply.into_curves(false);
        if ids.is_empty() {
            return Err(failure(command, "No curve created for the arc preview"));
        }
        curves.extend(ids);
    }
    Ok(curves)
}

pub(super) fn draw_cell(
    cell: &CellCandidate,
    host: &mut Host,
    need_curves: bool,
) -> Result<Vec<Value>> {
    let center = round2(cell.center);
    let diameter = round_num(cell.diameter);
    let (cmd, args) = match cell.kind {
        CellKind::Circle => (
            "sketch.circle.center",
            json!({"center":center,"diameter":diameter,"connect":false}),
        ),
        CellKind::Slot => {
            let d = rot2([cell.slot_half_len, 0.], cell.angle_deg * PI / 180.);
            (
                "sketch.slot.center_to_center",
                json!({
                    "p0": round2(sub2(cell.center, d)), "p1": round2(add2(cell.center, d)),
                    "width": diameter, "connect": false
                }),
            )
        }
        CellKind::Quatrefoil | CellKind::FreePoly
            if cell.kind == CellKind::Quatrefoil || cell.vertices.len() >= 3 =>
        {
            let lobes;
            let pts = if cell.kind == CellKind::Quatrefoil {
                lobes = quatrefoil_poly_vertices(cell.center, cell.diameter, cell.angle_deg, 5);
                &lobes
            } else {
                &cell.vertices
            };
            let points: Vec<_> = pts.iter().copied().map(round2).collect();
            (
                "sketch.line",
                json!({"points":points,"closed":true,"connect":false}),
            )
        }
        _ => (
            "sketch.polygon.circumscribed",
            json!({
                "center": center, "diameter": diameter, "sides": if cell.sides >= 3 {cell.sides} else {6},
                "angle": round_num(cell.angle_deg), "connect": false
            }),
        ),
    };
    if !need_curves {
        host.send(cmd, &args)?;
        return Ok(Vec::new());
    }
    let reply: Reply = host.run(cmd, &args)?;
    Ok(reply.into_curves(cell.kind == CellKind::Circle))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{cells::Lattice, host::Runtime, sketch};
    #[derive(Default)]
    struct Mock(Vec<(String, Value)>);
    impl Runtime for Mock {
        fn run(&mut self, cmd: &str, args: &str) -> Result<String> {
            self.0
                .push((cmd.into(), serde_json::from_str(args).unwrap()));
            Ok(r#"{"created":{"curves":["c1"]}}"#.into())
        }
    }

    fn grid(rows: i32, cols: i32) -> Vec<CellCandidate> {
        (0..rows)
            .flat_map(|row| {
                (0..cols).map(move |col| CellCandidate {
                    kind: CellKind::Circle,
                    center: [col as f64 * 2., row as f64 * 3.],
                    diameter: 1.,
                    lattice: Some(Lattice {
                        row,
                        col,
                        step_col: [2., 0.],
                        step_row: [0., 3.],
                        ..Default::default()
                    }),
                    ..Default::default()
                })
            })
            .collect()
    }

    #[test]
    fn arrays_respect_instance_limit() {
        let mut mock = Mock::default();
        let drawing = sketch::plan(grid(50, 20), 1e-3, true);
        assert_eq!(drawing.calls(), 4);
        assert_eq!(drawing.emit(&mut Host::new(&mut mock), 4).unwrap(), 1000);
        assert_eq!(mock.0.len(), 4);
        assert_eq!(mock.0[1].0, "sketch.pattern.rectangular");
        assert_eq!(mock.0[1].1["entities"], json!(["c1"]));
        assert_eq!(mock.0[1].1["count"], 20);
        assert_eq!(mock.0[1].1["count2"], 25);
    }

    #[test]
    fn nonuniform_blocks_and_one_call_budget() {
        let mut cells = grid(2, 3);
        cells[5].center[0] += 0.5;
        let ops = plan(cells, 1e-3);
        assert_eq!(ops.len(), 3);
        assert_eq!((ops[0].cols, ops[0].rows), (2, 2));
        let mut mock = Mock::default();
        let drawing = sketch::plan(grid(3, 2), 1e-3, true);
        assert_eq!(drawing.emit(&mut Host::new(&mut mock), 1).unwrap(), 1);
        assert_eq!(mock.0.len(), 1);
        assert_eq!(mock.0[0].0, "sketch.circle.center");
    }

    #[test]
    fn dense_singles_sample_across_domain() {
        let mut cells = grid(1, 10);
        for c in &mut cells {
            c.lattice = None
        }
        let mut mock = Mock::default();
        let drawing = sketch::plan(cells, 1e-3, true);
        assert_eq!(drawing.emit(&mut Host::new(&mut mock), 3).unwrap(), 3);
        assert_eq!(
            mock.0
                .iter()
                .map(|v| v.1["center"][0].as_f64().unwrap())
                .collect::<Vec<_>>(),
            vec![0., 6., 12.]
        );
    }

    #[test]
    fn seigaiha_and_quatrefoil_patterns_use_exact_arcs() {
        let domain = crate::cells::Domain2D {
            u_min: 0.,
            u_max: 80.,
            v_min: 0.,
            v_max: 60.,
        };
        let seigaiha = crate::cells::generate_cells(
            domain,
            &crate::cells::GridSpec {
                shape: crate::cells::CellShape::Seigaiha,
                ..Default::default()
            },
            1.5,
        );
        let total = seigaiha.len();
        let drawing = sketch::plan(seigaiha, 1e-3, true);
        let calls = drawing.calls();
        let mut mock = Mock::default();
        assert_eq!(
            drawing.emit(&mut Host::new(&mut mock), calls).unwrap(),
            total
        );
        assert_eq!(mock.0.len(), calls);
        assert!(
            mock.0
                .iter()
                .any(|(cmd, _)| cmd == "sketch.arc.three_point"),
            "seigaiha preview should emit exact arcs"
        );
        assert!(
            mock.0.iter().all(|(cmd, _)| cmd != "sketch.line"),
            "patterned seigaiha preview should not emit tessellated lines"
        );

        let mut quads = grid(2, 3);
        for c in &mut quads {
            c.kind = CellKind::Quatrefoil;
            c.diameter = 4.;
        }
        let drawing = sketch::plan(quads.clone(), 1e-3, true);
        assert_eq!(drawing.calls(), 5);
        let mut mock = Mock::default();
        assert_eq!(drawing.emit(&mut Host::new(&mut mock), 5).unwrap(), 6);
        assert_eq!(
            mock.0
                .iter()
                .filter(|(cmd, _)| cmd == "sketch.arc.three_point")
                .count(),
            4
        );
        assert_eq!(mock.0[4].0, "sketch.pattern.rectangular");
        assert_eq!(mock.0[4].1["entities"], json!(["c1", "c1", "c1", "c1"]));

        // Tight budget falls back to polyline seed + pattern (2 calls).
        let drawing = sketch::plan(quads, 1e-3, true);
        let mut mock = Mock::default();
        assert_eq!(drawing.emit(&mut Host::new(&mut mock), 2).unwrap(), 6);
        assert_eq!(mock.0.len(), 2);
        assert_eq!(mock.0[0].0, "sketch.line");
        assert_eq!(mock.0[1].0, "sketch.pattern.rectangular");
    }
}
