//! Preview cannot import DXF. Combine uniform rectangular blocks, then
//! stride-sample any remaining individual cells if the command budget is tight.
use crate::{
    cells::{CellCandidate, CellKind, quatrefoil_poly_vertices},
    host::{Host, Result},
    math::{add2, dist_sq2, len2, rot2, round_num, round2, sub2},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::BTreeMap, f64::consts::PI};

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
    pub(super) fn calls(&self) -> usize {
        if self.cols * self.rows == 1 { 1 } else { 2 }
    }
    fn draw(&self, host: &mut Host) -> Result<usize> {
        if self.calls() == 1 {
            draw_cell(&self.seed, host, false)?;
            return Ok(1);
        }
        let curves = draw_cell(&self.seed, host, true)?;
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
}

type Group = BTreeMap<(i32, i32), CellCandidate>;

pub(super) fn plan(cells: Vec<CellCandidate>, tol: f64) -> Vec<Op> {
    let mut singles = Vec::new();
    let mut groups: Vec<Group> = Vec::new();
    let mut keys = BTreeMap::new();
    for mut cell in cells {
        cell.check_points = Vec::new();
        cell.arc_outline = Vec::new();
        if cell.kind != CellKind::FreePoly {
            cell.vertices = Vec::new()
        }
        if let Some(meta) = &mut cell.lattice {
            let id = *keys
                .entry(std::mem::take(&mut meta.group_key))
                .or_insert_with(|| {
                    groups.push(Group::new());
                    groups.len() - 1
                });
            groups[id].insert((meta.row, meta.col), cell);
        } else {
            singles.push(Op::single(cell))
        }
    }
    // Stable for equal-sized groups: preserve the seed order used by preview.
    groups.sort_by_key(|g| std::cmp::Reverse(g.len()));
    let mut ops = Vec::new();
    for mut group in groups {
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
                    if dist_sq2(actual, expected) > tol * tol {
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
        if op.calls() == 1 {
            singles.push(op)
        } else if remaining >= 2 {
            drawn += op.draw(host)?;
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
}
