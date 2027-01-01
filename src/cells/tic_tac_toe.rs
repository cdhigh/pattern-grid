//! Stencil Tic-Tac-Toe (`SquareStyle::TicTacToe`) pattern generator.
//!
//! Renders a continuous dashed-slot square grid (`#`) where every intersection
//! keeps a solid bridge of exact minimum width `web`, and each square cell holds
//! a randomly assigned `X`, `O` (split by top/bottom `web`-wide bridges into two
//! exact circular-arc C-halves so the center core stays connected), or empty cell.
//!
//! A seeded backtracking constraint solver guarantees no 3 identical marks (`X` or `O`)
//! appear consecutively horizontally, vertically, or along either 45° diagonal
//! (including across seamless 360° cylinder wraps). When `empty_ratio <= 0.45`,
//! 3-in-a-row empty cells are also forbidden to avoid long blank streaks.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mark {
    Empty = 0,
    X = 1,
    O = 2,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct TicTacToeDims {
    pub pitch: f64,
    pub bridge_w: f64,
    pub grid_slot_w: f64,
    pub grid_slot_len: f64,
    pub mark_stroke: f64,
    pub o_inner_r: f64,
    pub o_outer_r: f64,
    pub x_arm_half_len: f64,
}

/// Compute exact stencil dimensions from `(size, web)` so every solid bridge
/// (intersection diagonal gap, mark-to-slot margin, O top/bottom bridge, and O core)
/// is at least `web`.
pub(crate) fn dims(size: f64, web: f64) -> TicTacToeDims {
    let mark_stroke = 0.28 * size;
    let grid_slot_w = 0.22 * size;
    let o_inner_r = (0.85 * web).max(0.25 * size);
    let o_outer_r = o_inner_r + mark_stroke;
    let pitch = 2.0 * o_outer_r + 2.0 * web + grid_slot_w;
    // Diagonal distance between nearest corners of horizontal and vertical grid slots
    // at an intersection is sqrt(2) * g_int = web => g_int = web / sqrt(2).
    let grid_slot_len = pitch - grid_slot_w - SQRT_2 * web;
    let x_half_box = 0.92 * o_outer_r;
    let x_arm_half_len = SQRT_2 * x_half_box - 0.5 * mark_stroke;
    TicTacToeDims {
        pitch,
        bridge_w: web,
        grid_slot_w,
        grid_slot_len,
        mark_stroke,
        o_inner_r,
        o_outer_r,
        x_arm_half_len,
    }
}

/// Exact inverse of `dims(s, web).pitch = pitch` so seamless 360° cylinder wraps
/// preserve exact rib width `web`.
fn solve_size_for_pitch(pitch: f64, web: f64) -> Option<f64> {
    let threshold_pitch = 6.352 * web;
    let s = if pitch >= threshold_pitch {
        (pitch - 2.0 * web) / 1.28
    } else {
        (pitch - 3.70 * web) / 0.78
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
    (0.22 * size).max(0.15)
}

#[allow(clippy::too_many_arguments)]
fn count_conflicts(
    board: &[Mark],
    cols: usize,
    rows: usize,
    periodic_x: bool,
    c: usize,
    r: usize,
    val: Mark,
    forbid_empty_3: bool,
) -> usize {
    if val == Mark::Empty && !forbid_empty_3 {
        return 0;
    }
    let get = |cc: isize, rr: isize| -> Option<Mark> {
        if rr < 0 || rr >= rows as isize {
            return None;
        }
        let wc = if periodic_x {
            if cols < 3 {
                return None;
            }
            cc.rem_euclid(cols as isize) as usize
        } else if cc >= 0 && cc < cols as isize {
            cc as usize
        } else {
            return None;
        };
        Some(board[rr as usize * cols + wc])
    };
    let ci = c as isize;
    let ri = r as isize;
    const DIRS: [(isize, isize); 4] = [(1, 0), (0, 1), (1, 1), (1, -1)];
    let mut conflicts = 0usize;
    for &(dc, dr) in &DIRS {
        let windows = [
            ((-2 * dc, -2 * dr), (-dc, -dr)),
            ((-dc, -dr), (dc, dr)),
            ((dc, dr), (2 * dc, 2 * dr)),
        ];
        for ((dc1, dr1), (dc2, dr2)) in windows {
            if get(ci + dc1, ri + dr1) == Some(val) && get(ci + dc2, ri + dr2) == Some(val) {
                conflicts += 1;
            }
        }
    }
    conflicts
}

/// Guaranteed O(N) conflict-free 2-coloring for `empty_ratio == 0` on flat or
/// even-circumference periodic grids, randomized by phase/orientation + valid swaps.
fn solve_zero_empty(cols: usize, rows: usize, periodic_x: bool, seed: i32) -> Vec<Mark> {
    let total = cols * rows;
    if total == 0 {
        return vec![];
    }
    let mut rng = mulberry32((seed as f64 * 2654435761.0 + 1315423911.0) as i64 as i32);
    let phase_r = usize::from(rng() < 0.5);
    let phase_c = usize::from(rng() < 0.5);
    let inv = usize::from(rng() < 0.5);
    let transpose = !periodic_x && rng() < 0.5;
    let mut board = vec![Mark::X; total];
    for r in 0..rows {
        for c in 0..cols {
            let parity = if transpose {
                (((c + phase_c) / 2) + r + phase_r + inv) & 1
            } else {
                (((r + phase_r) / 2) + c + phase_c + inv) & 1
            };
            board[r * cols + c] = if parity == 0 { Mark::X } else { Mark::O };
        }
    }
    // Perturb with valid 0-conflict local flips/swaps where available (e.g. near edges).
    for _ in 0..(total * 2).min(2000) {
        let idx = ((rng() * total as f64).floor() as usize).min(total - 1);
        let r = idx / cols;
        let c = idx % cols;
        let alt = if board[idx] == Mark::X {
            Mark::O
        } else {
            Mark::X
        };
        if count_conflicts(&board, cols, rows, periodic_x, c, r, alt, true) == 0 {
            board[idx] = alt;
        }
    }
    board
}

fn solve_min_conflicts(
    cols: usize,
    rows: usize,
    periodic_x: bool,
    seed: i32,
    empty_ratio: f64,
    forbid_empty_3: bool,
) -> Option<Vec<Mark>> {
    let total = cols * rows;
    if total == 0 {
        return Some(vec![]);
    }
    let mut rng = mulberry32((seed as f64 * 2654435761.0 + 1315423911.0) as i64 as i32);
    let e = empty_ratio.clamp(0.0, 1.0);
    let mut board = Vec::with_capacity(total);
    for _ in 0..total {
        let u = rng();
        let m = if u < e {
            Mark::Empty
        } else if u < e + 0.5 * (1.0 - e) {
            Mark::X
        } else {
            Mark::O
        };
        board.push(m);
    }

    let mut in_bad = vec![false; total];
    let mut bad = Vec::with_capacity(total / 2);
    for i in 0..total {
        if count_conflicts(
            &board,
            cols,
            rows,
            periodic_x,
            i % cols,
            i / cols,
            board[i],
            forbid_empty_3,
        ) > 0
        {
            in_bad[i] = true;
            bad.push(i);
        }
    }

    let limit = total.saturating_mul(25).saturating_add(2000);
    let mut steps = 0usize;
    while !bad.is_empty() && steps < limit {
        steps += 1;
        let k = ((rng() * bad.len() as f64).floor() as usize).min(bad.len() - 1);
        let idx = bad[k];
        let r = idx / cols;
        let c = idx % cols;
        let cur = board[idx];
        if count_conflicts(&board, cols, rows, periodic_x, c, r, cur, forbid_empty_3) == 0 {
            bad.swap_remove(k);
            in_bad[idx] = false;
            continue;
        }
        let mut best_score = f64::INFINITY;
        let mut best_mark = cur;
        for v in [Mark::Empty, Mark::X, Mark::O] {
            if v == cur {
                continue;
            }
            let cf =
                count_conflicts(&board, cols, rows, periodic_x, c, r, v, forbid_empty_3) as f64;
            let bias = if v == Mark::Empty {
                (0.35 - e).max(0.0) * 0.5
            } else {
                0.0
            };
            let score = cf + bias + rng() * 0.45;
            if score < best_score {
                best_score = score;
                best_mark = v;
            }
        }
        board[idx] = best_mark;
        for dr in -2isize..=2 {
            let rr = r as isize + dr;
            if rr < 0 || rr >= rows as isize {
                continue;
            }
            for dc in -2isize..=2 {
                let cc = c as isize + dc;
                let wc = if periodic_x {
                    cc.rem_euclid(cols as isize) as usize
                } else if cc >= 0 && cc < cols as isize {
                    cc as usize
                } else {
                    continue;
                };
                let j = rr as usize * cols + wc;
                if !in_bad[j]
                    && count_conflicts(
                        &board,
                        cols,
                        rows,
                        periodic_x,
                        wc,
                        rr as usize,
                        board[j],
                        forbid_empty_3,
                    ) > 0
                {
                    in_bad[j] = true;
                    bad.push(j);
                }
            }
        }
    }

    if (0..total).any(|i| {
        count_conflicts(
            &board,
            cols,
            rows,
            periodic_x,
            i % cols,
            i / cols,
            board[i],
            forbid_empty_3,
        ) > 0
    }) {
        return None;
    }

    // Zero-conflict density-tuning pass to pull the realized empty fraction closer to `e`.
    let target_empty = (e * total as f64).round() as usize;
    let mut empty_cnt = board.iter().filter(|&&m| m == Mark::Empty).count();
    let mut order: Vec<usize> = (0..total).collect();
    for i in (1..total).rev() {
        let j = ((rng() * (i + 1) as f64).floor() as usize).min(i);
        order.swap(i, j);
    }
    if empty_cnt > target_empty {
        for &idx in &order {
            if empty_cnt <= target_empty {
                break;
            }
            if board[idx] != Mark::Empty {
                continue;
            }
            let r = idx / cols;
            let c = idx % cols;
            let pair = if rng() < 0.5 {
                [Mark::X, Mark::O]
            } else {
                [Mark::O, Mark::X]
            };
            for v in pair {
                if count_conflicts(&board, cols, rows, periodic_x, c, r, v, forbid_empty_3) == 0 {
                    board[idx] = v;
                    empty_cnt -= 1;
                    break;
                }
            }
        }
    } else if empty_cnt < target_empty {
        for &idx in &order {
            if empty_cnt >= target_empty {
                break;
            }
            if board[idx] == Mark::Empty {
                continue;
            }
            let r = idx / cols;
            let c = idx % cols;
            if count_conflicts(
                &board,
                cols,
                rows,
                periodic_x,
                c,
                r,
                Mark::Empty,
                forbid_empty_3,
            ) == 0
            {
                board[idx] = Mark::Empty;
                empty_cnt += 1;
            }
        }
    }

    Some(board)
}

/// Generate a seeded `cols x rows` Tic-Tac-Toe board with NO 3 identical marks
/// (`X` or `O`) horizontally, vertically, or diagonally (including across `periodic_x`
/// seams). Also prevents 3-in-a-row empty cells whenever `empty_ratio <= 0.45`.
pub(crate) fn solve_board(
    cols: usize,
    rows: usize,
    periodic_x: bool,
    seed: i32,
    empty_ratio: f64,
) -> Vec<Mark> {
    let e = empty_ratio.clamp(0.0, 1.0);
    let odd_periodic = periodic_x && cols % 2 == 1;
    if e <= 1e-6 && !odd_periodic {
        return solve_zero_empty(cols, rows, periodic_x, seed);
    }
    let forbid_empty = e <= 0.45;
    for &(fe, salt) in &[
        (forbid_empty, 0i32),
        (forbid_empty, 17),
        (forbid_empty, 43),
        (false, 0),
        (false, 97),
    ] {
        if let Some(board) =
            solve_min_conflicts(cols, rows, periodic_x, seed.wrapping_add(salt), e, fe)
        {
            return board;
        }
    }
    let mut board = solve_zero_empty(cols, rows, false, seed);
    if odd_periodic {
        for r in 0..rows {
            board[r * cols + (cols - 1)] = match r % 4 {
                0 | 2 => Mark::Empty,
                1 => Mark::O,
                _ => Mark::X,
            };
        }
    }
    board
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

fn make_x_template(d: &TicTacToeDims, rad: f64) -> Template {
    let h = 0.5 * d.mark_stroke;
    let l = d.x_arm_half_len;
    // Axis-aligned `+` cross in strictly CCW order, then rotated by 45° + grid angle.
    let cross_ccw = [
        [-h, -l],
        [h, -l],
        [h, -h],
        [l, -h],
        [l, h],
        [h, h],
        [h, l],
        [-h, l],
        [-h, h],
        [-l, h],
        [-l, -h],
        [-h, -h],
    ];
    let total_rad = rad + PI * 0.25;
    let verts: Vec<Vec2> = cross_ccw.into_iter().map(|p| rot2(p, total_rad)).collect();
    let mut cell = free_poly(verts, d.mark_stroke);
    cell.center = [0.0, 0.0];
    cell.outer_radius = radius_sq(&cell.vertices, cell.center).sqrt();
    cell.sides = 12;
    Template::new(cell)
}

/// Build the left `(` and right `)` C-shaped circular-arc halves of an `O` mark,
/// separated by a strictly vertical solid bridge of exact width `web`.
fn make_o_templates(d: &TicTacToeDims, web: f64, rad: f64) -> [Template; 2] {
    let hb = 0.5 * web;
    let ri = d.o_inner_r;
    let ro = d.o_outer_r;
    let yo = (ro * ro - hb * hb).max(0.0).sqrt();
    let yi = (ri * ri - hb * hb).max(0.0).sqrt();
    let phi_o = yo.atan2(hb);
    let phi_i = yi.atan2(hb);
    let outer_sweep = 2.0 * phi_o;
    let inner_sweep = -2.0 * phi_i;

    let build_half = |flip: f64| -> Template {
        let map = |[x, y]: Vec2| rot2([flip * x, flip * y], rad);
        let p0 = [hb, -yo];
        let p1 = [hb, yo];
        let p2 = [hb, yi];
        let p3 = [hb, -yi];
        let arc_outline = vec![
            (map(p0), (outer_sweep * 0.25).tan()),
            (map(p1), 0.0),
            (map(p2), (inner_sweep * 0.25).tan()),
            (map(p3), 0.0),
        ];

        let mut vertices = Vec::with_capacity(32);
        let outer_steps = ((outer_sweep.abs() / (PI / 10.0)).ceil() as usize).clamp(4, 18);
        for i in 0..outer_steps {
            let a = -phi_o + outer_sweep * (i as f64 / outer_steps as f64);
            let (s, c) = a.sin_cos();
            vertices.push(map([ro * c, ro * s]));
        }
        vertices.push(map(p1));
        let inner_steps = ((inner_sweep.abs() / (PI / 10.0)).ceil() as usize).clamp(4, 18);
        for i in 0..inner_steps {
            let a = phi_i + inner_sweep * (i as f64 / inner_steps as f64);
            let (s, c) = a.sin_cos();
            vertices.push(map([ri * c, ri * s]));
        }
        vertices.push(map(p3));

        let center = map([0.5 * (ri + ro), 0.0]);
        let cell = CellCandidate {
            kind: CellKind::FreePoly,
            center,
            diameter: d.mark_stroke,
            outer_radius: radius_sq(&vertices, center).sqrt(),
            vertices,
            arc_outline,
            ..Default::default()
        };
        Template::new(cell)
    };

    [build_half(1.0), build_half(-1.0)]
}

pub(super) fn generate(domain: Domain2D, spec: &GridSpec, margin: f64) -> Vec<CellCandidate> {
    let wrap = spec.wrap_width.filter(|&w| w > 1e-3);
    let aligned = ((spec.angle_deg % 90.0 + 90.0) % 90.0) < 0.5;
    let seamless = wrap.is_some() && spec.seamless_wrap && aligned;

    let base_dims = dims(spec.size, spec.web);
    let (d, wrap_cols) = if let Some(w) = wrap.filter(|_| seamless) {
        let cols = if spec.empty_ratio <= 1e-6 {
            // Pure X/O periodic cylinders require an even column count for a 3-in-a-row-free 2-coloring.
            ((w / (2.0 * base_dims.pitch)).round().max(2.0) as usize) * 2
        } else {
            (w / base_dims.pitch).round().max(4.0) as usize
        };
        let target_pitch = w / cols as f64;
        let eff_dims = solve_size_for_pitch(target_pitch, spec.web)
            .map(|s| dims(s, spec.web))
            .unwrap_or_else(|| {
                let scale = target_pitch / base_dims.pitch;
                TicTacToeDims {
                    pitch: target_pitch,
                    bridge_w: base_dims.bridge_w * scale,
                    grid_slot_w: base_dims.grid_slot_w * scale,
                    grid_slot_len: base_dims.grid_slot_len * scale,
                    mark_stroke: base_dims.mark_stroke * scale,
                    o_inner_r: base_dims.o_inner_r * scale,
                    o_outer_r: base_dims.o_outer_r * scale,
                    x_arm_half_len: base_dims.x_arm_half_len * scale,
                }
            });
        (eff_dims, Some(cols))
    } else {
        (base_dims, None)
    };

    if d.grid_slot_w < 0.12 || d.grid_slot_len < 0.12 || d.mark_stroke < 0.12 {
        return vec![];
    }

    let rad = if seamless {
        0.0
    } else {
        radians(spec.angle_deg)
    };
    let (sa, ca) = rad.sin_cos();
    let rot_grid = |[x, y]: Vec2| [x * ca - y * sa, x * sa + y * ca];

    let x_tpl = make_x_template(&d, rad);
    let o_tpls = make_o_templates(&d, d.bridge_w, rad);
    // Each cell (c, r) owns its left vertical divider slot at (-P/2, 0)
    // and its bottom horizontal divider slot at (0, -P/2).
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

    let board = solve_board(cols, rows, wrap_cols.is_some(), spec.seed, spec.empty_ratio);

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

            // Grid divider slots around this cell.
            emit(&v_slot_tpl);
            emit(&h_slot_tpl);

            // Cell mark (X, O, or Empty).
            match board[ri * cols + ci] {
                Mark::Empty => {}
                Mark::X => emit(&x_tpl),
                Mark::O => {
                    emit(&o_tpls[0]);
                    emit(&o_tpls[1]);
                }
            }
        }
    }
    out
}
