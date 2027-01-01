//! Stencil Sudoku (`SquareStyle::Sudoku`) pattern generator.
//!
//! Renders a continuous dashed-slot square grid (`#`) where every intersection
//! keeps a solid bridge of exact minimum width `web`, and each square block holds
//! a rounded-arc paint-stencil digit (`1`–`9`) whose closed counters (`4`, `6`,
//! `8`, `9`) are bridged by at least `web` so nothing drops out in Cut /
//! Through-All / 3D-printed parts.
//!
//! A seeded constraint solver assigns `1`–`9` such that:
//! - No two 8-adjacent cells (orthogonal or diagonal, including across seamless
//!   360° cylinder wraps) share a digit.
//! - Every aligned 3×3 block (9 squares) contains distinct digits from `1`–`9`.
//! - Every 9-cell row segment and 9-cell column segment within each 9×9 block
//!   contains distinct digits from `1`–`9`.
use super::*;

#[derive(Clone, Copy, Debug)]
pub(crate) struct SudokuDims {
    pub pitch: f64,
    pub bridge_w: f64,
    pub grid_slot_w: f64,
    pub grid_slot_len: f64,
    pub stroke: f64,
    pub r_in: f64,
    pub r_out: f64,
    pub flat_x: f64,
    pub digit_w: f64,
    pub digit_h: f64,
}

/// Compute exact stencil dimensions from `(size, web)` so every solid bridge,
/// counter opening, digit-to-slot clearance, and intersection gap is `>= web`.
pub(crate) fn dims(size: f64, web: f64) -> SudokuDims {
    let stroke = 0.22 * size;
    let grid_slot_w = 0.18 * size;
    let r_in = (0.55 * web).max(0.16 * size);
    let r_out = r_in + stroke;
    let flat_x = (0.5 * web).max(0.06 * size);
    let digit_h = 4.0 * r_in + 3.0 * stroke;
    let digit_w = 2.0 * (r_out + flat_x);
    let pitch = digit_h + 2.0 * web + grid_slot_w;
    let grid_slot_len = pitch - grid_slot_w - SQRT_2 * web;
    SudokuDims {
        pitch,
        bridge_w: web,
        grid_slot_w,
        grid_slot_len,
        stroke,
        r_in,
        r_out,
        flat_x,
        digit_w,
        digit_h,
    }
}

/// Exact inverse of `dims(s, web).pitch = pitch` so seamless 360° cylinder wraps
/// preserve exact rib width `web`.
fn solve_size_for_pitch(pitch: f64, web: f64) -> Option<f64> {
    let threshold_pitch = 7.0875 * web;
    let s = if pitch >= threshold_pitch {
        (pitch - 2.0 * web) / 1.48
    } else {
        (pitch - 4.20 * web) / 0.84
    };
    (s.is_finite() && s >= 0.4).then_some(s)
}

#[inline]
pub(crate) fn pitch(size: f64, web: f64) -> f64 {
    dims(size, web).pitch
}

/// Effective minimum cutout feature width used by boundary clipping thresholds.
#[inline]
pub(crate) fn min_feature_width(size: f64) -> f64 {
    (0.18 * size).max(0.15)
}

// ---------------------------------------------------------------------------
// Seeded 1–9 Anti-King Sudoku solver (MRV + forward checking)
// ---------------------------------------------------------------------------

/// Count how many constraints `val` (`1..=9`) violates at `(c, r)`:
/// 1. 8-neighbor distinctness (including across `periodic_x` seam when `cols >= 2`),
/// 2. Aligned 3×3 block distinctness,
/// 3. Aligned 9-cell row segment and 9-cell column segment distinctness.
#[cfg(test)]
pub(crate) fn count_conflicts(
    board: &[u8],
    cols: usize,
    rows: usize,
    periodic_x: bool,
    c: usize,
    r: usize,
    val: u8,
) -> usize {
    let mut conflicts = 0usize;
    let ci = c as isize;
    let ri = r as isize;

    for dr in -1isize..=1 {
        let rr = ri + dr;
        if rr < 0 || rr >= rows as isize {
            continue;
        }
        for dc in -1isize..=1 {
            if dr == 0 && dc == 0 {
                continue;
            }
            let cc = ci + dc;
            let wc = if periodic_x {
                if cols < 2 {
                    continue;
                }
                cc.rem_euclid(cols as isize) as usize
            } else if cc >= 0 && cc < cols as isize {
                cc as usize
            } else {
                continue;
            };
            if wc == c && rr as usize == r {
                continue;
            }
            if board[rr as usize * cols + wc] == val {
                conflicts += 1;
            }
        }
    }

    let bc0 = (c / 3) * 3;
    let br0 = (r / 3) * 3;
    let bc1 = (bc0 + 3).min(cols);
    let br1 = (br0 + 3).min(rows);
    for rr in br0..br1 {
        for cc in bc0..bc1 {
            if cc == c && rr == r {
                continue;
            }
            if board[rr * cols + cc] == val {
                conflicts += 1;
            }
        }
    }

    let rc0 = (c / 9) * 9;
    let rc1 = (rc0 + 9).min(cols);
    for cc in rc0..rc1 {
        if cc != c && board[r * cols + cc] == val {
            conflicts += 1;
        }
    }
    let cr0 = (r / 9) * 9;
    let cr1 = (cr0 + 9).min(rows);
    for rr in cr0..cr1 {
        if rr != r && board[rr * cols + c] == val {
            conflicts += 1;
        }
    }

    conflicts
}

/// Build deduplicated constraint-neighbor adjacency lists for every cell.
fn build_neighbors(cols: usize, rows: usize, periodic_x: bool) -> Vec<Vec<usize>> {
    let total = cols * rows;
    let mut nbrs = vec![Vec::with_capacity(26); total];
    for r in 0..rows {
        for c in 0..cols {
            let idx = r * cols + c;
            let list = &mut nbrs[idx];
            let mut push_unique = |j: usize| {
                if j != idx && !list.contains(&j) {
                    list.push(j);
                }
            };
            let ci = c as isize;
            let ri = r as isize;
            for dr in -1isize..=1 {
                let rr = ri + dr;
                if rr < 0 || rr >= rows as isize {
                    continue;
                }
                for dc in -1isize..=1 {
                    if dr == 0 && dc == 0 {
                        continue;
                    }
                    let cc = ci + dc;
                    let wc = if periodic_x {
                        if cols < 2 {
                            continue;
                        }
                        cc.rem_euclid(cols as isize) as usize
                    } else if cc >= 0 && cc < cols as isize {
                        cc as usize
                    } else {
                        continue;
                    };
                    push_unique(rr as usize * cols + wc);
                }
            }
            let bc0 = (c / 3) * 3;
            let br0 = (r / 3) * 3;
            for rr in br0..(br0 + 3).min(rows) {
                for cc in bc0..(bc0 + 3).min(cols) {
                    push_unique(rr * cols + cc);
                }
            }
            let rc0 = (c / 9) * 9;
            for cc in rc0..(rc0 + 9).min(cols) {
                push_unique(r * cols + cc);
            }
            let cr0 = (r / 9) * 9;
            for rr in cr0..(cr0 + 9).min(rows) {
                push_unique(rr * cols + c);
            }
        }
    }
    nbrs
}

/// Seeded MRV + forward-checking backtracking solver for 1–9 Anti-King Sudoku.
fn solve_mrv(nbrs: &[Vec<usize>], seed: i32, max_nodes: usize) -> Option<Vec<u8>> {
    const FULL_MASK: u16 = 0x3FE; // bits 1..=9
    let total = nbrs.len();
    if total == 0 {
        return Some(vec![]);
    }
    let mut rng = mulberry32((seed as f64 * 2654435761.0 + 1315423911.0) as i64 as i32);
    let mut board = vec![0u8; total];
    let mut dom = vec![FULL_MASK; total];
    let mut trail: Vec<(usize, u16)> = Vec::with_capacity(total * 8);
    let mut nodes = 0usize;

    #[allow(clippy::too_many_arguments)]
    fn dfs(
        filled: usize,
        nbrs: &[Vec<usize>],
        board: &mut [u8],
        dom: &mut [u16],
        trail: &mut Vec<(usize, u16)>,
        rng: &mut impl FnMut() -> f64,
        nodes: &mut usize,
        max_nodes: usize,
    ) -> bool {
        let total = board.len();
        if filled == total {
            return true;
        }
        *nodes += 1;
        if *nodes > max_nodes {
            return false;
        }

        let mut best = usize::MAX;
        let mut best_cnt = u32::MAX;
        for i in 0..total {
            if board[i] == 0 {
                let cnt = dom[i].count_ones();
                if cnt == 0 {
                    return false;
                }
                if cnt < best_cnt {
                    best_cnt = cnt;
                    best = i;
                    if cnt == 1 {
                        break;
                    }
                }
            }
        }

        let mut cands = [0u8; 9];
        let mut n_cand = 0usize;
        let mask = dom[best];
        for d in 1..=9u8 {
            if (mask & (1u16 << d)) != 0 {
                cands[n_cand] = d;
                n_cand += 1;
            }
        }
        for i in (1..n_cand).rev() {
            let j = ((rng() * (i + 1) as f64).floor() as usize).min(i);
            cands.swap(i, j);
        }

        let mark = trail.len();
        for &d in &cands[..n_cand] {
            let bit = 1u16 << d;
            board[best] = d;
            let mut ok = true;
            for &j in &nbrs[best] {
                if board[j] == 0 && (dom[j] & bit) != 0 {
                    dom[j] ^= bit;
                    trail.push((j, bit));
                    if dom[j] == 0 {
                        ok = false;
                        break;
                    }
                }
            }
            if ok && dfs(filled + 1, nbrs, board, dom, trail, rng, nodes, max_nodes) {
                return true;
            }
            while trail.len() > mark {
                let (j, b) = trail.pop().unwrap();
                dom[j] |= b;
            }
            board[best] = 0;
        }
        false
    }

    dfs(
        0, nbrs, &mut board, &mut dom, &mut trail, &mut rng, &mut nodes, max_nodes,
    )
    .then_some(board)
}

/// Guaranteed zero-conflict toroidal Anti-King 9×9 Sudoku constructive fallback
/// over digits `1..=9`, randomized by symbol permutation, orientation, and band shift.
fn solve_toroidal_fallback(cols: usize, rows: usize, seed: i32) -> Vec<u8> {
    const ROW_SHIFT: [usize; 9] = [0, 3, 6, 2, 5, 8, 1, 4, 7];
    let total = cols * rows;
    if total == 0 {
        return vec![];
    }
    let mut rng = mulberry32((seed as f64 * 2654435761.0 + 374761393.0) as i64 as i32);
    let mut perm = [1u8, 2, 3, 4, 5, 6, 7, 8, 9];
    for i in (1..9).rev() {
        let j = ((rng() * (i + 1) as f64).floor() as usize).min(i);
        perm.swap(i, j);
    }
    let flip_x = rng() < 0.5;
    let flip_y = rng() < 0.5;
    let band_off = (((rng() * 3.0).floor() as usize).min(2)) * 3;
    let stack_off = (((rng() * 3.0).floor() as usize).min(2)) * 3;

    let mut board = vec![1u8; total];
    for r in 0..rows {
        let rr = if flip_y { rows - 1 - r } else { r };
        let sh = ROW_SHIFT[(rr + band_off) % 9];
        for c in 0..cols {
            let cc = if flip_x { cols - 1 - c } else { c };
            board[r * cols + c] = perm[(sh + cc + stack_off) % 9];
        }
    }
    board
}

/// Generate a seeded `cols x rows` 1–9 Anti-King Sudoku board where:
/// - No two 8-adjacent cells share a digit (including across `periodic_x` seams),
/// - Every aligned 3×3 block has distinct digits in `1..=9`,
/// - Every aligned 9-cell row segment and 9-cell column segment has distinct digits in `1..=9`.
pub(crate) fn solve_board(cols: usize, rows: usize, periodic_x: bool, seed: i32) -> Vec<u8> {
    let total = cols * rows;
    if total == 0 {
        return vec![];
    }
    // Keep MRV search strictly bounded in WASM fuel even on dense/large boards.
    if total <= 360 {
        let nbrs = build_neighbors(cols, rows, periodic_x);
        let budget = (total.saturating_mul(60)).clamp(4_000, 18_000);
        for &salt in &[0i32, 17, 43, 97, 193] {
            if let Some(board) = solve_mrv(&nbrs, seed.wrapping_add(salt), budget) {
                return board;
            }
        }
    }
    solve_toroidal_fallback(cols, rows, seed)
}

/// Mask a solved valid Sudoku board by omitting roughly `empty_ratio` of its
/// digits while guaranteeing at least one visible digit in every aligned 3×3
/// block (including partial edge blocks).
///
/// The protected cell per 3×3 block and the removal priority order depend only
/// on `(cols, rows, seed)`, so increasing `empty_ratio` monotonically hides
/// more digits on the exact same valid Sudoku solution.
pub(crate) fn mask_board(
    board: &[u8],
    cols: usize,
    rows: usize,
    seed: i32,
    empty_ratio: f64,
) -> Vec<Option<u8>> {
    let total = board.len();
    let mut masked: Vec<Option<u8>> = board.iter().map(|&d| Some(d)).collect();
    let e = empty_ratio.clamp(0.0, 1.0);
    if total == 0 || e <= 1e-6 {
        return masked;
    }

    let mut rng = mulberry32((seed as f64 * 1597334677.0 + 2246822519.0) as i64 as i32);
    let mut protected = vec![false; total];
    let bcols = cols.div_ceil(3);
    let brows = rows.div_ceil(3);
    let mut block_cells = Vec::with_capacity(9);
    for br in 0..brows {
        let r0 = br * 3;
        let r1 = (r0 + 3).min(rows);
        for bc in 0..bcols {
            let c0 = bc * 3;
            let c1 = (c0 + 3).min(cols);
            block_cells.clear();
            for r in r0..r1 {
                for c in c0..c1 {
                    block_cells.push(r * cols + c);
                }
            }
            if !block_cells.is_empty() {
                let pick = ((rng() * block_cells.len() as f64).floor() as usize)
                    .min(block_cells.len() - 1);
                protected[block_cells[pick]] = true;
            }
        }
    }

    let mut removable: Vec<usize> = (0..total).filter(|&i| !protected[i]).collect();
    for i in (1..removable.len()).rev() {
        let j = ((rng() * (i + 1) as f64).floor() as usize).min(i);
        removable.swap(i, j);
    }

    let target_empty = (e * removable.len() as f64).round() as usize;
    for &idx in &removable[..target_empty] {
        masked[idx] = None;
    }
    masked
}

// ---------------------------------------------------------------------------
// Exact-arc paint-stencil glyph builders (1–9)
// ---------------------------------------------------------------------------

/// Segment primitive for building exact-arc `CellCandidate` outlines cleanly.
enum PathOp {
    /// Straight edge ending at `to`.
    Line(Vec2),
    /// Circular arc around `center` with `radius` from `a0` to `a1` (radians,
    /// `a1 > a0` is CCW, `a1 < a0` is CW).
    Arc {
        center: Vec2,
        radius: f64,
        a0: f64,
        a1: f64,
    },
}

#[inline]
fn arc_pt(center: Vec2, radius: f64, angle: f64) -> Vec2 {
    let (s, c) = angle.sin_cos();
    [center[0] + radius * c, center[1] + radius * s]
}

/// Build a `Template` from a closed loop of straight lines and exact circular arcs,
/// applying optional `(mirror_x, mirror_y)` reflection and rotation `rad`.
///
/// The loop is specified in local digit coordinates (`x` right, `y` up) in **CCW**
/// winding. If `mirror_x ^ mirror_y` is true (orientation-reversing), the loop is
/// automatically reversed back to CCW so DXF bulges and polygon normals stay exact.
fn build_path_template(
    ops: &[PathOp],
    stroke: f64,
    mirror_x: bool,
    mirror_y: bool,
    rad: f64,
) -> Template {
    // First collect oriented `(start, end, bulge, arc_info)` edges in local CCW order.
    struct Edge {
        p0: Vec2,
        p1: Vec2,
        bulge: f64,
        arc: Option<(Vec2, f64, f64, f64)>,
    }

    let endpoint = |op: &PathOp| -> Vec2 {
        match *op {
            PathOp::Line(p) => p,
            PathOp::Arc {
                center, radius, a1, ..
            } => arc_pt(center, radius, a1),
        }
    };

    let mut edges: Vec<Edge> = Vec::with_capacity(ops.len());
    let mut prev = endpoint(ops.last().expect("non-empty path"));
    for op in ops {
        match *op {
            PathOp::Line(p1) => {
                if dist_sq2(prev, p1) > 1e-10 {
                    edges.push(Edge {
                        p0: prev,
                        p1,
                        bulge: 0.0,
                        arc: None,
                    });
                    prev = p1;
                }
            }
            PathOp::Arc {
                center,
                radius,
                a0,
                a1,
            } => {
                let p0 = arc_pt(center, radius, a0);
                if dist_sq2(prev, p0) > 1e-10 {
                    edges.push(Edge {
                        p0: prev,
                        p1: p0,
                        bulge: 0.0,
                        arc: None,
                    });
                }
                let p1 = arc_pt(center, radius, a1);
                let sweep = a1 - a0;
                if sweep.abs() > 1e-7 {
                    edges.push(Edge {
                        p0,
                        p1,
                        bulge: (sweep * 0.25).tan(),
                        arc: Some((center, radius, a0, a1)),
                    });
                }
                prev = p1;
            }
        }
    }

    let flip_winding = mirror_x ^ mirror_y;
    let xform = |[x, y]: Vec2| -> Vec2 {
        let mx = if mirror_x { -x } else { x };
        let my = if mirror_y { -y } else { y };
        rot2([mx, my], rad)
    };

    let mut has_arc = false;
    let mut arc_outline: Vec<(Vec2, f64)> = Vec::with_capacity(edges.len());
    let mut vertices: Vec<Vec2> = Vec::with_capacity(edges.len() * 6);

    let emit_edge = |e: &Edge,
                     rev: bool,
                     has_arc: &mut bool,
                     arc_outline: &mut Vec<(Vec2, f64)>,
                     vertices: &mut Vec<Vec2>| {
        if let Some((center, radius, a0, a1)) = e.arc {
            *has_arc = true;
            let (sa, ea, bulge) = if rev {
                (a1, a0, e.bulge)
            } else {
                (a0, a1, e.bulge)
            };
            // Reflecting flips arc handedness, and reversing flips it back!
            // Specifically: when `rev == flip_winding`, the resulting CCW bulge has the SAME sign as `e.bulge`!
            let p_start = xform(arc_pt(center, radius, sa));
            arc_outline.push((p_start, bulge));
            let sweep = ea - sa;
            let steps = ((sweep.abs() / (PI / 10.0)).ceil() as usize).clamp(3, 18);
            for i in 0..steps {
                let a = sa + sweep * (i as f64 / steps as f64);
                let pt = xform(arc_pt(center, radius, a));
                if vertices.last().is_none_or(|&q| dist_sq2(pt, q) > 1e-10) {
                    vertices.push(pt);
                }
            }
        } else {
            let p_start = xform(if rev { e.p1 } else { e.p0 });
            arc_outline.push((p_start, 0.0));
            if vertices
                .last()
                .is_none_or(|&q| dist_sq2(p_start, q) > 1e-10)
            {
                vertices.push(p_start);
            }
        }
    };

    if flip_winding {
        for e in edges.iter().rev() {
            emit_edge(e, true, &mut has_arc, &mut arc_outline, &mut vertices);
        }
    } else {
        for e in &edges {
            emit_edge(e, false, &mut has_arc, &mut arc_outline, &mut vertices);
        }
    }
    if vertices.len() > 1 && dist_sq2(vertices[0], *vertices.last().unwrap()) <= 1e-10 {
        vertices.pop();
    }

    let center = centroid(&vertices);
    let outer_radius = radius_sq(&vertices, center).sqrt();
    let sides = if has_arc { 0 } else { vertices.len() };
    let cell = CellCandidate {
        kind: CellKind::FreePoly,
        center,
        diameter: stroke,
        outer_radius,
        sides,
        vertices,
        arc_outline: if has_arc { arc_outline } else { Vec::new() },
        ..Default::default()
    };
    Template::new(cell)
}

fn make_rect_slot(cx: f64, cy: f64, w: f64, h: f64, rad: f64) -> Template {
    let hw = 0.5 * w;
    let hh = 0.5 * h;
    let local = [
        [cx - hw, cy - hh],
        [cx + hw, cy - hh],
        [cx + hw, cy + hh],
        [cx - hw, cy + hh],
    ];
    let verts: Vec<Vec2> = local.into_iter().map(|p| rot2(p, rad)).collect();
    let mut cell = free_poly(verts, w.min(h));
    cell.sides = 4;
    Template::new(cell)
}

/// Rounded corner hook (top-left quadrant when `mirror_x == false, mirror_y == false`),
/// ending at the vertical center bridge `x = -hb` and clipped cleanly at `y_tip` so its
/// vertical gap to the middle bar (`y = +0.5*t`) is strictly `>= web`.
fn make_corner_hook(d: &SudokuDims, mirror_x: bool, mirror_y: bool, rad: f64) -> Template {
    let hb = 0.5 * d.bridge_w;
    let fx = d.flat_x;
    let t = d.stroke;
    let ri = d.r_in;
    let ro = d.r_out;
    let hh = 0.5 * d.digit_h;
    let yc = ri + 0.5 * t;

    let y_tip = yc.max(0.5 * t + d.bridge_w).min(hh - t - 0.05 * t);
    let dy = y_tip - yc;
    let a_out = PI - (dy / ro).clamp(-0.98, 0.98).asin();
    let a_in = PI - (dy / ri).clamp(-0.98, 0.98).asin();
    let p_in_tip = arc_pt([-fx, yc], ri, a_in);

    // CCW winding for top-left hook:
    let ops = [
        PathOp::Line([-hb, hh - t]),
        PathOp::Line([-hb, hh]),
        PathOp::Line([-fx, hh]),
        PathOp::Arc {
            center: [-fx, yc],
            radius: ro,
            a0: 0.5 * PI,
            a1: a_out,
        },
        PathOp::Line(p_in_tip),
        PathOp::Arc {
            center: [-fx, yc],
            radius: ri,
            a0: a_in,
            a1: 0.5 * PI,
        },
    ];
    build_path_template(&ops, t, mirror_x, mirror_y, rad)
}

/// Digit `1`: bold vertical stem with classic stencil top-left angled nose (no base
/// serif, so zero trapped cantilevers).
fn make_digit_1(d: &SudokuDims, rad: f64) -> Vec<Template> {
    let t = d.stroke;
    let hw = 0.5 * d.digit_w;
    let hh = 0.5 * d.digit_h;
    let sx = 0.12 * t;
    let sl = sx - 0.5 * t;
    let sr = sx + 0.5 * t;
    let flag_l = (sl - 0.95 * t).max(-hw);
    let flag_y_hi = hh - 0.65 * t;
    let flag_y_lo = (flag_y_hi - 0.85 * t).max(0.5 * t);
    let flag_join_y = (hh - 1.05 * t).max(flag_y_lo);

    let ops = [
        PathOp::Line([sr, -hh]),
        PathOp::Line([sr, hh]),
        PathOp::Line([sl, hh]),
        PathOp::Line([flag_l, flag_y_hi]),
        PathOp::Line([flag_l, flag_y_lo]),
        PathOp::Line([sl, flag_join_y]),
        PathOp::Line([sl, -hh]),
    ];
    vec![build_path_template(&ops, t, false, false, rad)]
}

/// Digit `2`: 3-piece reinforced stencil `2` with a vertical top-center bridge (`web`)
/// and a diagonal bottom bridge (`web`) separating the horizontal base bar from the
/// diagonal leg, eliminating both upper and lower cantilevered solid peninsulas.
fn make_digit_2(d: &SudokuDims, rad: f64) -> Vec<Template> {
    let hb = 0.5 * d.bridge_w;
    let fx = d.flat_x;
    let t = d.stroke;
    let ri = d.r_in;
    let ro = d.r_out;
    let hh = 0.5 * d.digit_h;
    let hw = 0.5 * d.digit_w;
    let yc = ri + 0.5 * t;

    // Solve exact tangent angle `-phi` (4th quadrant) so the inner tangent line from
    // circle `(C_r, ri)` hits `Q = (-hw, -hh + t)`.
    let cx = fx;
    let cy = yc;
    let vx = -hw - cx;
    let vy = (-hh + t) - cy;
    let v_len = vx.hypot(vy);
    let beta = (-vx).atan2(-vy);
    let phi = beta + (ri / v_len).clamp(-0.95, 0.95).asin();
    let (sp, cp) = phi.sin_cos();
    let a_tan = -phi;

    let x_notch = (-hw + t / cp).min(hw - 0.25 * t);
    let x_foot_r = (x_notch - t * sp / cp).max(-hw + 0.2 * t);

    // Piece 1: top-left rounded hook (anchored by top-center bridge `[-hb, +hb]`).
    let hook = make_corner_hook(d, false, false, rad);

    // Piece 2: top-right circular arch sweeping tangentially down-left to `(-hw, -hh)`.
    let body_ops = [
        PathOp::Line([x_foot_r, -hh]),
        PathOp::Arc {
            center: [cx, cy],
            radius: ro,
            a0: a_tan,
            a1: 0.5 * PI,
        },
        PathOp::Line([hb, hh]),
        PathOp::Line([hb, hh - t]),
        PathOp::Line([cx, hh - t]),
        PathOp::Arc {
            center: [cx, cy],
            radius: ri,
            a0: 0.5 * PI,
            a1: a_tan,
        },
        PathOp::Line([-hw, -hh + t]),
        PathOp::Line([-hw, -hh]),
    ];
    let body = build_path_template(&body_ops, t, false, false, rad);

    // Piece 3: bottom-right horizontal base bar offset parallel to the outer diagonal
    // by exact perpendicular distance `web`.
    let diag_shift = d.bridge_w / cp;
    let bar_top_l = x_notch + diag_shift;
    let bar_bot_l = x_foot_r + diag_shift;
    let mut out = vec![hook, body];
    if bar_top_l < hw - 0.15 * t {
        let bar_ops = [
            PathOp::Line([hw, -hh]),
            PathOp::Line([hw, -hh + t]),
            PathOp::Line([bar_top_l, -hh + t]),
            PathOp::Line([bar_bot_l, -hh]),
        ];
        out.push(build_path_template(&bar_ops, t, false, false, rad));
    }
    out
}

/// Digit `3`: 3-piece reinforced stencil `3` with top-center and bottom-center vertical
/// bridges (`web`) anchoring both upper and lower cavities so no solid tongues protrude.
fn make_digit_3(d: &SudokuDims, rad: f64) -> Vec<Template> {
    let hb = 0.5 * d.bridge_w;
    let fx = d.flat_x;
    let t = d.stroke;
    let ri = d.r_in;
    let ro = d.r_out;
    let hh = 0.5 * d.digit_h;
    let hw = 0.5 * d.digit_w;
    let yc = ri + 0.5 * t;

    let waist_dx = (ro * ro - yc * yc).max(0.0).sqrt();
    let alpha = yc.atan2(waist_dx);
    let x_mid = (-0.20 * hw).min(fx);

    let top_hook = make_corner_hook(d, false, false, rad);
    let bot_hook = make_corner_hook(d, false, true, rad);

    // Piece 3: right double-bowl spine + short central tongue.
    let right_ops = [
        PathOp::Line([fx, -hh]),
        PathOp::Arc {
            center: [fx, -yc],
            radius: ro,
            a0: -0.5 * PI,
            a1: alpha,
        },
        PathOp::Arc {
            center: [fx, yc],
            radius: ro,
            a0: -alpha,
            a1: 0.5 * PI,
        },
        PathOp::Line([hb, hh]),
        PathOp::Line([hb, hh - t]),
        PathOp::Line([fx, hh - t]),
        PathOp::Arc {
            center: [fx, yc],
            radius: ri,
            a0: 0.5 * PI,
            a1: -0.5 * PI,
        },
        PathOp::Line([x_mid, 0.5 * t]),
        PathOp::Line([x_mid, -0.5 * t]),
        PathOp::Line([fx, -0.5 * t]),
        PathOp::Arc {
            center: [fx, -yc],
            radius: ri,
            a0: 0.5 * PI,
            a1: -0.5 * PI,
        },
        PathOp::Line([hb, -hh + t]),
        PathOp::Line([hb, -hh]),
    ];
    let right_body = build_path_template(&right_ops, t, false, false, rad);
    vec![top_hook, bot_hook, right_body]
}

/// Digit `4`: 2-piece military stencil `4` with a full-height vertical bridge (`web`)
/// separating the left `∠` (diagonal + crossbar) from the flush-right vertical stem,
/// anchoring the inner triangle cleanly at both top and bottom.
fn make_digit_4(d: &SudokuDims, rad: f64) -> Vec<Template> {
    let t = d.stroke;
    let hw = 0.5 * d.digit_w;
    let hh = 0.5 * d.digit_h;
    let b = d.bridge_w;

    // Piece 1: flush-right vertical stem.
    let x_sr = hw;
    let x_sl = x_sr - t;
    let stem_ops = [
        PathOp::Line([x_sr, -hh]),
        PathOp::Line([x_sr, hh]),
        PathOp::Line([x_sl, hh]),
        PathOp::Line([x_sl, -hh]),
    ];
    let stem = build_path_template(&stem_ops, t, false, false, rad);

    // Piece 2: left angled diagonal + horizontal crossbar, cut vertically at `x_cut = x_sl - b`.
    let x_cut = x_sl - b;
    let y_bar_lo = -hh + (0.22 * d.digit_h).max(0.8 * t);
    let y_bar_hi = y_bar_lo + t;
    let dy = hh - y_bar_lo;
    let dx = (x_cut - (-hw)).max(0.4 * t);
    let theta = dy.atan2(dx);
    let t_vert = t / theta.cos();
    let t_horiz = t / theta.sin();
    let y_diag_under = (hh - t_vert).max(y_bar_hi + b);
    let slope = dy / dx;
    let x_inner_bar = (-hw + t_horiz + t / slope).min(x_cut - 0.1 * t);

    let wedge_ops = [
        PathOp::Line([x_cut, y_bar_lo]),
        PathOp::Line([x_cut, y_bar_hi]),
        PathOp::Line([x_inner_bar, y_bar_hi]),
        PathOp::Line([x_cut, y_diag_under]),
        PathOp::Line([x_cut, hh]),
        PathOp::Line([-hw, y_bar_lo]),
    ];
    let wedge = build_path_template(&wedge_ops, t, false, false, rad);
    vec![stem, wedge]
}

/// Digit `5`: 3-piece reinforced stencil `5` with a vertical middle bridge (`web`)
/// separating the top-left `Γ` from the lower-right bowl and a bottom-center bridge
/// (`web`) anchoring both cavities to the outer frame.
fn make_digit_5(d: &SudokuDims, rad: f64) -> Vec<Template> {
    let hb = 0.5 * d.bridge_w;
    let fx = d.flat_x;
    let t = d.stroke;
    let ri = d.r_in;
    let ro = d.r_out;
    let hh = 0.5 * d.digit_h;
    let hw = 0.5 * d.digit_w;
    let yc = ri + 0.5 * t;
    let top_r = (hw - 0.08 * t).max(fx);
    // Exact `web` horizontal clearance from left stem inner wall `-hw + t == -fx - ri`.
    let mid_l = (-fx - ri + d.bridge_w).min(fx);

    // Piece 1: top-left `Γ` (top bar + left vertical stem down to middle).
    let top_ops = [
        PathOp::Line([-hw + t, -0.5 * t]),
        PathOp::Line([-hw + t, hh - t]),
        PathOp::Line([top_r, hh - t]),
        PathOp::Line([top_r, hh]),
        PathOp::Line([-hw, hh]),
        PathOp::Line([-hw, -0.5 * t]),
    ];
    let top_gamma = build_path_template(&top_ops, t, false, false, rad);

    // Piece 2: bottom-left rounded hook (exact `>= web` below left stem and left of bowl).
    let bot_hook = make_corner_hook(d, false, true, rad);

    // Piece 3: lower-right rounded-arc bowl.
    let bowl_ops = [
        PathOp::Line([fx, -hh]),
        PathOp::Arc {
            center: [fx, -yc],
            radius: ro,
            a0: -0.5 * PI,
            a1: 0.5 * PI,
        },
        PathOp::Line([mid_l, 0.5 * t]),
        PathOp::Line([mid_l, -0.5 * t]),
        PathOp::Line([fx, -0.5 * t]),
        PathOp::Arc {
            center: [fx, -yc],
            radius: ri,
            a0: 0.5 * PI,
            a1: -0.5 * PI,
        },
        PathOp::Line([hb, -hh + t]),
        PathOp::Line([hb, -hh]),
    ];
    let bowl = build_path_template(&bowl_ops, t, false, false, rad);
    vec![top_gamma, bot_hook, bowl]
}

/// Digit `6` (and `9` when rotated 180°): 3-piece reinforced stencil with vertical
/// bridges (`web`) at top-center, bottom-center, and the middle spine junction so
/// neither the lower counter nor the upper cavity cantilevers.
fn make_digit_6_or_9(d: &SudokuDims, rad: f64, is_nine: bool) -> Vec<Template> {
    let hb = 0.5 * d.bridge_w;
    let fx = d.flat_x;
    let t = d.stroke;
    let ri = d.r_in;
    let ro = d.r_out;
    let hh = 0.5 * d.digit_h;
    let hw = 0.5 * d.digit_w;
    let yc = ri + 0.5 * t;
    let mid_l = (-fx - ri + d.bridge_w).min(fx);

    let rot = if is_nine { rad + PI } else { rad };

    // Piece 1: full left C-spine (`x <= -hb`), exact mirror of right half of `0`.
    let right_half_ops = [
        PathOp::Line([fx, -hh]),
        PathOp::Arc {
            center: [fx, -yc],
            radius: ro,
            a0: -0.5 * PI,
            a1: 0.0,
        },
        PathOp::Line([hw, yc]),
        PathOp::Arc {
            center: [fx, yc],
            radius: ro,
            a0: 0.0,
            a1: 0.5 * PI,
        },
        PathOp::Line([hb, hh]),
        PathOp::Line([hb, hh - t]),
        PathOp::Line([fx, hh - t]),
        PathOp::Arc {
            center: [fx, yc],
            radius: ri,
            a0: 0.5 * PI,
            a1: 0.0,
        },
        PathOp::Line([fx + ri, -yc]),
        PathOp::Arc {
            center: [fx, -yc],
            radius: ri,
            a0: 0.0,
            a1: -0.5 * PI,
        },
        PathOp::Line([hb, -hh + t]),
        PathOp::Line([hb, -hh]),
    ];
    let left_spine = build_path_template(&right_half_ops, t, true, false, rot);

    // Piece 2: top-right rounded hook separated from left spine by `web` at top-center.
    let top_hook = make_corner_hook(d, true, false, rot);

    // Piece 3: lower-right rounded-arc bowl.
    let bowl_ops = [
        PathOp::Line([fx, -hh]),
        PathOp::Arc {
            center: [fx, -yc],
            radius: ro,
            a0: -0.5 * PI,
            a1: 0.5 * PI,
        },
        PathOp::Line([mid_l, 0.5 * t]),
        PathOp::Line([mid_l, -0.5 * t]),
        PathOp::Line([fx, -0.5 * t]),
        PathOp::Arc {
            center: [fx, -yc],
            radius: ri,
            a0: 0.5 * PI,
            a1: -0.5 * PI,
        },
        PathOp::Line([hb, -hh + t]),
        PathOp::Line([hb, -hh]),
    ];
    let bowl = build_path_template(&bowl_ops, t, false, false, rot);

    vec![left_spine, top_hook, bowl]
}

/// Digit `7`: 2-piece reinforced stencil `7` with a horizontal bridge (`web`) separating
/// the top bar from the slanted diagonal leg so the solid wedge under the bar is braced
/// on both left and right.
fn make_digit_7(d: &SudokuDims, rad: f64) -> Vec<Template> {
    let t = d.stroke;
    let hw = 0.5 * d.digit_w;
    let hh = 0.5 * d.digit_h;

    // Piece 1: horizontal top bar.
    let top_ops = [
        PathOp::Line([hw, hh - t]),
        PathOp::Line([hw, hh]),
        PathOp::Line([-hw, hh]),
        PathOp::Line([-hw, hh - t]),
    ];
    let top_bar = build_path_template(&top_ops, t, false, false, rad);

    // Piece 2: slanted diagonal leg starting `web` below the top bar.
    let y_leg_top = hh - t - d.bridge_w;
    let foot_l = (-0.42 * hw).max(-hw + 0.15 * t);
    let dy = (y_leg_top - (-hh)).max(0.4 * t);
    let dx = (hw - foot_l - t).max(0.35 * t);
    let theta = dy.atan2(dx);
    let t_horiz = t / theta.sin();
    let foot_r = (foot_l + t_horiz).min(hw - 0.1 * t);
    let x_top_l = (hw - t_horiz).max(-hw + 0.1 * t);

    let leg_ops = [
        PathOp::Line([foot_r, -hh]),
        PathOp::Line([hw, y_leg_top]),
        PathOp::Line([x_top_l, y_leg_top]),
        PathOp::Line([foot_l, -hh]),
    ];
    let leg = build_path_template(&leg_ops, t, false, false, rad);
    vec![top_bar, leg]
}

/// Digit `8`: symmetric left & right double-bowl halves with exact circular arcs,
/// separated by a vertical `web`-wide center bridge anchoring both counters.
fn make_digit_8(d: &SudokuDims, rad: f64) -> Vec<Template> {
    let hb = 0.5 * d.bridge_w;
    let fx = d.flat_x;
    let t = d.stroke;
    let ri = d.r_in;
    let ro = d.r_out;
    let hh = 0.5 * d.digit_h;
    let yc = ri + 0.5 * t;

    let waist_dx = (ro * ro - yc * yc).max(0.0).sqrt();
    let alpha = yc.atan2(waist_dx);

    // Right half (CCW).
    let ops = [
        PathOp::Line([fx, -hh]),
        PathOp::Arc {
            center: [fx, -yc],
            radius: ro,
            a0: -0.5 * PI,
            a1: alpha,
        },
        PathOp::Arc {
            center: [fx, yc],
            radius: ro,
            a0: -alpha,
            a1: 0.5 * PI,
        },
        PathOp::Line([hb, hh]),
        PathOp::Line([hb, hh - t]),
        PathOp::Line([fx, hh - t]),
        PathOp::Arc {
            center: [fx, yc],
            radius: ri,
            a0: 0.5 * PI,
            a1: -0.5 * PI,
        },
        PathOp::Line([hb, 0.5 * t]),
        PathOp::Line([hb, -0.5 * t]),
        PathOp::Line([fx, -0.5 * t]),
        PathOp::Arc {
            center: [fx, -yc],
            radius: ri,
            a0: 0.5 * PI,
            a1: -0.5 * PI,
        },
        PathOp::Line([hb, -hh + t]),
        PathOp::Line([hb, -hh]),
    ];
    vec![
        build_path_template(&ops, t, false, false, rad),
        build_path_template(&ops, t, true, false, rad),
    ]
}

pub(crate) fn make_digit_templates(d: &SudokuDims, rad: f64) -> [Vec<Template>; 9] {
    [
        make_digit_1(d, rad),
        make_digit_2(d, rad),
        make_digit_3(d, rad),
        make_digit_4(d, rad),
        make_digit_5(d, rad),
        make_digit_6_or_9(d, rad, false),
        make_digit_7(d, rad),
        make_digit_8(d, rad),
        make_digit_6_or_9(d, rad, true),
    ]
}

pub(super) fn generate(domain: Domain2D, spec: &GridSpec, margin: f64) -> Vec<CellCandidate> {
    let wrap = spec.wrap_width.filter(|&w| w > 1e-3);
    let aligned = ((spec.angle_deg % 90.0 + 90.0) % 90.0) < 0.5;
    let seamless = wrap.is_some() && spec.seamless_wrap && aligned;

    let base_dims = dims(spec.size, spec.web);
    let (d, wrap_cols) = if let Some(w) = wrap.filter(|_| seamless) {
        let cols = (w / base_dims.pitch).round().max(3.0) as usize;
        let target_pitch = w / cols as f64;
        let eff_dims = solve_size_for_pitch(target_pitch, spec.web)
            .map(|s| dims(s, spec.web))
            .unwrap_or_else(|| {
                let scale = target_pitch / base_dims.pitch;
                SudokuDims {
                    pitch: target_pitch,
                    bridge_w: base_dims.bridge_w * scale,
                    grid_slot_w: base_dims.grid_slot_w * scale,
                    grid_slot_len: base_dims.grid_slot_len * scale,
                    stroke: base_dims.stroke * scale,
                    r_in: base_dims.r_in * scale,
                    r_out: base_dims.r_out * scale,
                    flat_x: base_dims.flat_x * scale,
                    digit_w: base_dims.digit_w * scale,
                    digit_h: base_dims.digit_h * scale,
                }
            });
        (eff_dims, Some(cols))
    } else {
        (base_dims, None)
    };

    if d.grid_slot_w < 0.12 || d.grid_slot_len < 0.12 || d.stroke < 0.12 {
        return vec![];
    }

    let rad = if seamless {
        0.0
    } else {
        radians(spec.angle_deg)
    };
    let (sa, ca) = rad.sin_cos();
    let rot_grid = |[x, y]: Vec2| [x * ca - y * sa, x * sa + y * ca];

    let digit_tpls = make_digit_templates(&d, rad);
    let v_slot_tpl = make_rect_slot(-0.5 * d.pitch, 0.0, d.grid_slot_w, d.grid_slot_len, rad);
    let h_slot_tpl = make_rect_slot(0.0, -0.5 * d.pitch, d.grid_slot_len, d.grid_slot_w, rad);

    let domain_mid = [
        (domain.u_min + domain.u_max) * 0.5,
        (domain.v_min + domain.v_max) * 0.5,
    ];
    let origin = if let Some(anchor) = spec.anchor_uv {
        if seamless { [0.0, anchor[1]] } else { anchor }
    } else {
        [if seamless { 0.0 } else { domain_mid[0] }, domain_mid[1]]
    };

    let partial = spec.clip != CellClip::Whole;
    let p = d.pitch;
    let reach = p * SQRT_2 + 1.0;

    let (col_start, cols, row_start, rows, x_base, y_base) = if let Some(wc) = wrap_cols {
        let w = wrap.unwrap();
        let phase_x = spec.anchor_uv.map_or(0.0, |a| a[0].rem_euclid(p));
        let v_lo = domain.v_min - origin[1] - reach;
        let v_hi = domain.v_max - origin[1] + reach;
        let r_min = (v_lo / p).floor() as i32;
        let r_max = (v_hi / p).ceil() as i32;
        let rows = (r_max - r_min + 1).max(1) as usize;
        (
            0i32,
            wc,
            r_min,
            rows,
            -0.5 * w + 0.5 * p + phase_x,
            origin[1],
        )
    } else {
        let corners = [
            [domain.u_min - reach, domain.v_min - reach],
            [domain.u_max + reach, domain.v_min - reach],
            [domain.u_max + reach, domain.v_max + reach],
            [domain.u_min - reach, domain.v_max + reach],
        ];
        let local = bounds(&corners.map(|pt| rot2(sub2(pt, origin), -rad)));
        let c_min = (local.u_min / p).floor() as i32;
        let c_max = (local.u_max / p).ceil() as i32;
        let r_min = (local.v_min / p).floor() as i32;
        let r_max = (local.v_max / p).ceil() as i32;
        let cols = (c_max - c_min + 1).max(1) as usize;
        let rows = (r_max - r_min + 1).max(1) as usize;
        (c_min, cols, r_min, rows, origin[0], origin[1])
    };

    let board = solve_board(cols, rows, wrap_cols.is_some(), spec.seed);
    let masked = mask_board(&board, cols, rows, spec.seed, spec.empty_ratio);

    let fits = |place_origin: Vec2, t: &Template| -> bool {
        let u0 = place_origin[0] + t.bbox.u_min;
        let u1 = place_origin[0] + t.bbox.u_max;
        let v0 = place_origin[1] + t.bbox.v_min;
        let v1 = place_origin[1] + t.bbox.v_max;
        let x_ok = if let Some(w) = wrap {
            let cx = place_origin[0] + t.cell.center[0];
            cx >= -w * 0.5 - 1e-6 && cx < w * 0.5 - 1e-6
        } else if partial {
            u1 >= domain.u_min + margin - 0.5 && u0 <= domain.u_max - margin + 0.5
        } else {
            u0 >= domain.u_min + margin - 0.5 && u1 <= domain.u_max - margin + 0.5
        };
        let y_ok = if partial {
            v1 >= domain.v_min + margin - 0.5 && v0 <= domain.v_max - margin + 0.5
        } else {
            v0 >= domain.v_min + margin - 0.5 && v1 <= domain.v_max - margin + 0.5
        };
        x_ok && y_ok
    };

    let mut out = Vec::with_capacity(cols * rows * 4);
    for ri in 0..rows {
        let row = row_start + ri as i32;
        for ci in 0..cols {
            let col = col_start + ci as i32;
            let place_origin = if let Some(w) = wrap.filter(|_| seamless) {
                let mut x = x_base + ci as f64 * p;
                while x >= 0.5 * w {
                    x -= w;
                }
                while x < -0.5 * w {
                    x += w;
                }
                [x, y_base + row as f64 * p]
            } else {
                add2([x_base, y_base], rot_grid([col as f64 * p, row as f64 * p]))
            };
            let lat = Lattice {
                parity: false,
                row,
                col,
                pitch_x: p,
                pitch_y: p,
            };

            let mut emit = |t: &Template| {
                let mut po = place_origin;
                if let Some(w) = wrap.filter(|_| seamless) {
                    let cx = po[0] + t.cell.center[0];
                    if cx < -0.5 * w - 1e-6 {
                        po[0] += w;
                    } else if cx >= 0.5 * w - 1e-6 {
                        po[0] -= w;
                    }
                }
                if fits(po, t) {
                    out.push(t.place(po, lat));
                }
            };

            // Grid divider slots around this block.
            emit(&v_slot_tpl);
            emit(&h_slot_tpl);

            // Stencil digit (1–9), omitted when masked by `empty_ratio`.
            if let Some(digit) = masked[ri * cols + ci] {
                let d_idx = digit.clamp(1, 9) as usize - 1;
                for tpl in &digit_tpls[d_idx] {
                    emit(tpl);
                }
            }
        }
    }
    out
}
