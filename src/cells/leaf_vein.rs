//! Rooted leaf venation with closed loops, tapered ribs and rounded junctions.
//! The midrib grows first. Staggered laterals and successive generations of
//! fine veins can join only older paths or the frame. A signed distance field
//! blends the junctions, then closed contours are fitted with DXF arcs.
use super::*;
use std::f64::consts::PI;

const MAX_FINE_CELLS: usize = 200_000;
const NO_CHAIN: u16 = u16::MAX;

#[derive(Clone, Copy)]
struct Seg {
    ax: f64,
    ay: f64,
    ra: f64,
    bx: f64,
    by: f64,
    rb: f64,
    chain: u16,
}

fn rng_for(seed: i32) -> impl FnMut() -> f64 {
    mulberry32((seed as f64 * 2654435761. + 314159265.) as i64 as i32)
}

fn rand_range(rng: &mut impl FnMut() -> f64, lo: f64, hi: f64) -> f64 {
    lo + (hi - lo) * rng()
}

#[inline]
fn smin_f32(a: f32, b: f32, k: f32) -> f32 {
    if k <= 1e-6 {
        return a.min(b);
    }
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

#[inline]
fn wrap_dx(dx: f64, wrap_w: f64) -> f64 {
    if wrap_w <= 0.0 {
        return dx;
    }
    let half = 0.5 * wrap_w;
    let mut d = (dx + half).rem_euclid(wrap_w) - half;
    if d < -half {
        d += wrap_w;
    }
    d
}

#[inline]
fn wrap_x(x: f64, x0: f64, wrap_w: f64) -> f64 {
    if wrap_w <= 0.0 {
        x
    } else {
        x0 + (x - x0).rem_euclid(wrap_w)
    }
}

// Grow in units of one cell pitch. All chains advance on the same scanlines,
// so a new tip only needs to check the existing edges in its current strip.
const RISE: f64 = 0.125;

#[derive(Clone, Copy)]
struct Bud {
    p: Vec2,
    incoming: f64,
    outgoing: f64, // radians clockwise from the local growth axis (+Y)
    order: usize,
}

struct Step {
    // Intersection parameter along a single step. Values above one are clear.
    hit: f64,
    approach: f64,
    clearance: [f64; 2],
}

// A panel has two side edges to grow towards. On contoured and wrapped
// faces a branch may have to turn either way to find its neighbour.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Layout {
    Panel,
    Contour,
    Wrapped,
}

impl Layout {
    // Give the openings more room along the growth axis. Widths are still
    // measured on the physical face, as are all fork and merge angles.
    fn transverse_scale(self) -> f64 {
        if self == Self::Panel { 0.876 } else { 1. }
    }
}

#[derive(Clone, Copy)]
struct RowSeg {
    ax: f64,
    dy_limit: f64,
    hypot: f64,
    slope_rise: f64,
    scaled_atan: f64,
}

struct Veins {
    layout: Layout,
    w: f64,
    h: f64,
    period: f64,
    rise: f64,
    rows: Vec<Vec<RowSeg>>,
    segments: Vec<Seg>,
    buds: Vec<Bud>,
    chain: u16,
    irr: f64,
}
impl Veins {
    fn new(w: f64, h: f64, layout: Layout, irr: f64) -> Self {
        let n = (h / RISE).ceil().clamp(2., 4096.) as usize;
        Self {
            w,
            h,
            layout,
            period: if layout == Layout::Wrapped { w } else { 0. },
            rise: h / n as f64,
            rows: vec![Vec::new(); n],
            segments: vec![],
            buds: vec![],
            chain: 0,
            irr,
        }
    }
    fn row(&self, y: f64) -> usize {
        (y / self.rise).round() as usize
    }

    // Only commit complete paths. Every end is either on the frame or on
    // an older vein. Width changes continuously along the whole curve.
    fn commit(&mut self, path: &[Vec2], order: usize) {
        let start = self.row(path[0][1]);
        let length = path.windows(2).map(|p| len2(sub2(p[1], p[0]))).sum::<f64>();
        let height = path[0][1] / self.h;
        let (base, end) = match (self.layout, order) {
            (Layout::Panel, 0) => (1.46, 0.68),
            (Layout::Panel, 1) => (0.73 + 0.32 * (1. - height) * (length / 3.).min(1.), 0.55),
            (Layout::Panel, 2) => (0.56 + 0.07 * (length / 3.).min(1.), 0.54),
            (_, 0) => (1.56, 0.70),
            (_, 1) => (0.73 + 0.37 * (1. - height) * (length / 4.).min(1.), 0.55),
            (_, 2) => (0.56 + 0.12 * (length / 4.).min(1.), 0.55),
            (_, _) => (0.56, 0.53),
        };
        let scale = self.layout.transverse_scale();
        let mut arc = 0.;
        let mut ra = base;
        let mut last_fork = 0.;
        let mut previous = 0.;
        for (k, pts) in path.windows(2).enumerate() {
            let [ax, ay] = pts[0];
            let [bx, by] = pts[1];
            arc += (bx - ax).hypot(by - ay);
            let rb = end + (base - end) * (1. - arc / length).max(0.).powf(0.82);
            let angle = (bx - ax).atan2(by - ay);
            if k > 0 && arc - last_fork >= 0.35 && length - arc > 0.18 {
                self.buds.push(Bud {
                    p: [ax, ay],
                    outgoing: angle,
                    incoming: previous,
                    order,
                });
                last_fork = arc;
            }
            previous = angle;
            let dy = by - ay;
            let slope = (bx - ax) / dy;
            self.rows[start + k].push(RowSeg {
                ax,
                dy_limit: dy + 1e-8,
                hypot: slope.hypot(1.),
                slope_rise: slope * self.rise,
                scaled_atan: (scale * slope).atan(),
            });
            self.segments.push(Seg {
                ax,
                ay,
                bx,
                by,
                ra,
                rb,
                chain: self.chain,
            });
            ra = rb;
        }
        self.chain += 1;
    }

    // Return the first intersection and the open space on each side of
    // this step. Test in the tip's winding on a periodic face.
    fn advance(&self, i: usize, x: f64, dx: f64) -> Step {
        let mut t = f64::INFINITY;
        let mut best_atan = None;
        let mut shared = false;
        let (mut left, mut right) = if self.period > 0. {
            (self.w, self.w)
        } else {
            (x, self.w - x)
        };
        if self.period == 0. {
            if dx < 0. {
                t = -left / dx;
            }
            if dx > 0. {
                t = right / dx;
            }
        }
        for &s in &self.rows[i] {
            let offset = wrap_dx(s.ax - x, self.period);
            if offset.abs() < 1e-8 {
                // An occupied fork would create a four-way crossing.
                if shared {
                    return Step {
                        hit: 0.,
                        approach: 0.,
                        clearance: [0.; 2],
                    };
                }
                shared = true;
                continue;
            }
            let perp = offset.abs() / s.hypot;
            if offset < 0. {
                left = left.min(perp);
            } else {
                right = right.min(perp);
            }
            let relative = dx - s.slope_rise;
            if offset * relative > 0. {
                let hit = offset / relative;
                if hit * self.rise <= s.dy_limit && hit < t {
                    t = hit;
                    best_atan = Some(s.scaled_atan);
                }
            }
        }
        let approach = if t <= 1.0 {
            if let Some(a) = best_atan {
                (a - (self.layout.transverse_scale() * dx / self.rise).atan()).abs()
            } else {
                0.
            }
        } else {
            0.
        };
        Step {
            hit: t,
            approach,
            clearance: [left, right],
        }
    }

    // A fork inherits the parent's heading. Steer gradually while the new
    // vein seeks open space, allowing it to arch back into a neighbour.
    fn shoot(
        &self,
        bud: Bud,
        side: f64,
        order: usize,
        rng: &mut impl FnMut() -> f64,
    ) -> Option<Vec<Vec2>> {
        let start = self.row(bud.p[1]);
        let lateral = order == 1;
        // Choose the fork relative to the local tangent, then check both
        // incident segments so a bend cannot hide a right angle or a reversal.
        let panel = self.layout == Layout::Panel;
        let fork = if panel {
            rand_range(rng, 0.57, 1.07)
        } else {
            rand_range(rng, 0.60, 1.09)
        };
        let angle = (bud.outgoing + bud.incoming) * 0.5 + side * fork;
        let min_departure = if panel { 0.18 } else { 0.36 };
        if (lateral && angle * side < min_departure) || angle.abs() > 1.28 {
            return None;
        }
        let physical = |a: f64| {
            if panel {
                (self.layout.transverse_scale() * a.tan()).atan()
            } else {
                a
            }
        };
        let fork_angle = physical(angle);
        if [bud.incoming, bud.outgoing]
            .iter()
            .any(|&a| !(0.46..1.21).contains(&(fork_angle - physical(a)).abs()))
        {
            return None;
        }

        // The midrib is committed first, one segment per row. Follow its
        // bends when deciding which side a daughter should fan out towards.
        let outward = if panel && !lateral {
            (bud.p[0] - self.segments[start].ax).signum()
        } else {
            side
        };
        if panel && !lateral && start > 0 && angle * outward < -0.30 {
            return None;
        }
        let mut heading = angle;
        let (drift, amp, relax) = match (panel, lateral) {
            (true, true) => (rand_range(rng, 0.83, 1.13), 0.34 + self.irr * 0.48, 1.63),
            (true, false) => (rand_range(rng, 0.29, 0.95), 0.77 + self.irr * 0.55, 1.71),
            (false, true) => (
                side * rand_range(rng, 0.73, 1.09),
                (0.57 + self.irr * 0.48) * 0.60,
                0.83,
            ),
            (false, false) => (
                angle * 0.53 + rand_range(rng, -0.76, 0.76),
                0.57 + self.irr * 0.48,
                1.41,
            ),
        };
        let phase = rng() * TAU;
        let freq = rand_range(rng, 1.18, 2.16);
        let mut path = vec![bud.p];
        let mut x = bud.p[0];
        let mut length = 0.;
        let mut room = [0.0_f64; 2];
        let mut gap = 0.0_f64;
        let mut area = [0.0_f64; 2];
        let mut crowded = 0.;
        for i in start..self.rows.len() {
            let dx = heading.tan() * self.rise;
            let Step {
                hit,
                approach,
                clearance,
            } = self.advance(i, x, dx);
            let t = hit.min(1.);
            if t < 1e-6 || (hit <= 1. && approach > 1.43) {
                return None;
            }
            let distance = dx.hypot(self.rise);
            length += t * distance;
            // A short neck at a fork is natural. Reject paths that hug
            // another vein for most of a cell, leaving a parallel slit.
            if i > start {
                let near = clearance[0].min(clearance[1]);
                gap = gap.max(near);
                if near < 0.30 {
                    crowded += t * distance;
                } else {
                    crowded = 0.;
                }
                if crowded > 0.76 {
                    return None;
                }

                for (k, d) in clearance.into_iter().enumerate() {
                    room[k] = room[k].max(d);
                    area[k] += self.rise * d.min(1.5);
                }
            }
            x += t * dx;
            path.push([x, (i as f64 + t) * self.rise]);
            if hit <= 1. {
                break;
            }
            // A lateral sweeps out first and then turns towards the crown.
            // Fine veins can close a loop on either side of the lateral.
            let target = match (panel, lateral) {
                (true, true) => {
                    side * (drift + amp * (length * freq - 0.36).sin() - 0.098 * length.min(5.))
                }
                (true, false) => outward * (drift + amp * (phase + length * freq).sin()).max(-0.37),
                _ => drift + amp * (phase + length * freq).sin(),
            };
            let target = angle + (target - angle) * (length * 1.55).min(1.);
            heading += (target - heading).clamp(-0.85, 0.85) * relax * distance;
            if length < 1.2 {
                heading = heading.clamp(bud.outgoing - 1.30, bud.outgoing + 1.30);
            }
            if panel && lateral {
                heading = side * (side * heading).max(0.12);
            }
            heading = heading.clamp(-1.28, 1.28);
        }
        let min_gap = if lateral {
            0.84
        } else if panel {
            rand_range(rng, 0.71, 0.95)
        } else {
            rand_range(rng, 0.58, 0.80)
        };
        let (neck, min_area) = if panel { (0.565, 0.54) } else { (0.47, 0.43) };
        if length < 1.05
            || gap < neck
            || room[0].min(room[1]) < min_gap
            || area[0].min(area[1]) < min_area
        {
            return None;
        }
        Some(path)
    }

    fn midrib(
        &self,
        rng: &mut impl FnMut() -> f64,
        inside: impl Fn(Vec2) -> bool,
    ) -> (Vec<Vec2>, f64, f64) {
        let w = self.w;
        let h = self.h;
        let side = if rng() < 0.5 { -1. } else { 1. };
        let root = w * (0.50 + side * rand_range(rng, 0.07, 0.20));
        let crown = w * (0.50 - side * rand_range(rng, 0.05, 0.19));
        let phase = rng() * TAU;
        let bends = rand_range(rng, 0.83, 1.33);
        let (sway, ripple, freq) = if self.layout == Layout::Panel {
            (rand_range(rng, 0.093, 0.149), 0.192, 1.24)
        } else {
            (rand_range(rng, 0.10, 0.16), 0.18, 1.26)
        };
        let swing = w.min(h * 0.64) * sway;
        // When the nominal midrib runs through a cut-out, try smooth
        // lateral offsets. The sine envelope preserves both endpoints.
        let mut main = Vec::new();
        let mut best = usize::MAX;
        for offset in [0., 0.12, -0.12, 0.24, -0.24, 0.34, -0.34] {
            let candidate: Vec<_> = (0..=self.rows.len())
                .map(|i| {
                    let y = self.rise * i as f64;
                    let t = y / h;
                    let x = root
                        + (crown - root) * t
                        + swing * (t * TAU * bends + phase).sin() * (PI * t).sin()
                        + ripple * (y * freq + phase).sin()
                        + offset * w.min(h) * (PI * t).sin();
                    [x.clamp(w * 0.07, w * 0.93), y]
                })
                .collect();
            let outside = candidate.iter().step_by(3).filter(|&&p| !inside(p)).count();
            if outside < best {
                best = outside;
                main = candidate;
            }
            if best == 0 {
                break;
            }
        }
        (main, root, side)
    }

    fn grow(mut self, rng: &mut impl FnMut() -> f64, inside: impl Fn(Vec2) -> bool) -> Vec<Seg> {
        let (main, root, side) = self.midrib(rng, inside);
        let w = self.w;
        self.commit(&main, 0);
        // Independent, staggered buds on each side instead of mirrored ribs.
        let panel = self.layout == Layout::Panel;
        let main_buds = self.buds.len();
        let (mut next, spacing, basal_attempts) = if panel {
            (
                [rand_range(rng, 0.31, 0.62), rand_range(rng, 1.14, 1.58)],
                (1.85, 2.81),
                6.,
            )
        } else {
            (
                [rand_range(rng, 0.32, 0.72), rand_range(rng, 1.18, 1.67)],
                (2.6, 4.8),
                4.,
            )
        };
        if side > 0. {
            next.swap(0, 1);
        }
        let mut last_y = -1.;
        for i in 0..main_buds {
            let bud = self.buds[i];
            for (k, y) in next.iter_mut().enumerate() {
                if bud.p[1] - last_y < 0.56 || bud.p[1] < *y {
                    continue;
                }
                let sign = if k == 0 { -1. } else { 1. };
                for _ in 0..4 {
                    if let Some(path) = self.shoot(bud, sign, 1, rng) {
                        self.commit(&path, 1);
                        last_y = bud.p[1];
                        *y = bud.p[1] + rand_range(rng, spacing.0, spacing.1);
                        break;
                    }
                }
            }
        }
        // Give the laterals first choice of space. Allowing every bud on
        // the trunk to compete here obscures it with short, heavy forks.
        let reserved = if panel {
            self.buds.drain(..main_buds).collect::<Vec<_>>()
        } else {
            vec![]
        };
        // Fill the space under the basal branches from the bottom frame.
        for _ in 0..(w * basal_attempts).min(200.) as usize {
            let x = rng() * w;
            let sign =
                if rng() < 0.24 { -1. } else { 1. } * wrap_dx(x - root, self.period).signum();
            let bud = Bud {
                p: [x, 0.],
                outgoing: 0.,
                incoming: 0.,
                order: 1,
            };
            if let Some(path) = self.shoot(bud, sign, 2, rng) {
                self.commit(&path, 2);
            }
        }
        // Work one generation at a time. Random bud order avoids a regular
        // ladder, while the fixed pass count bounds work on dense panels.
        for _ in 0..5 {
            let mut buds = std::mem::take(&mut self.buds);
            if buds.is_empty() {
                break;
            }
            while !buds.is_empty() {
                let i = (rng() * buds.len() as f64) as usize;
                let bud = buds.swap_remove(i);
                let sign = if rng() < 0.5 { -1. } else { 1. };
                for k in 0..4 {
                    let side = if k % 2 == 0 { sign } else { -sign };
                    let order = (bud.order + 1).max(2);
                    if let Some(path) = self.shoot(bud, side, order, rng) {
                        self.commit(&path, order);
                        break;
                    }
                }
            }
        }
        // A large gap may remain on the inside of a bend. Only bridge it
        // if a full lateral fits, and keep the bridge at the finer weight.
        for bud in reserved {
            for side in [-1., 1.] {
                if let Some(path) = self.shoot(bud, side, 1, rng) {
                    self.commit(&path, 2);
                }
            }
        }
        self.segments
    }
}

#[derive(Default)]
struct ContourScratch {
    next_edge: Vec<u32>,
    edge_pt: Vec<[f32; 2]>,
    visited: Vec<bool>,
    active_edges: Vec<u32>,
}

/// Exact per-chain `(d1, d2)` SDF grid: tracks the closest chain `(d1, c1)` and
/// the closest *distinct* chain `d2` at every pixel. Consecutive segments of the
/// same vein merge with exact `min` (zero bloat), and `smin(d1, d2, k)` is applied
/// once at resolution time to form clean webbed junctions.
struct SdfGrid {
    x0: f64,
    y0: f64,
    dx: f64,
    dy: f64,
    nx: usize,
    ny: usize,
    periodic_x: bool,
    wrap_w: f64,
    xs: Vec<f32>,
    ys: Vec<f32>,
    d1: Vec<f32>,
    d2: Vec<f32>,
    c1: Vec<u16>,
    /// Resolved scalar field `smin(smin(d1, d2, k_vein), d_frame, k_frame)`.
    field: Vec<f32>,
}

impl SdfGrid {
    fn new(
        x0: f64,
        x1: f64,
        y0: f64,
        y1: f64,
        target_res: f64,
        max_cells: usize,
        periodic_x: bool,
    ) -> Self {
        let w = (x1 - x0).max(1e-3);
        let h = (y1 - y0).max(1e-3);
        let mut res = target_res.max(1e-3);
        let est = (w / res + 1.0) * (h / res + 1.0);
        if est > max_cells as f64 {
            res *= (est / max_cells as f64).sqrt();
        }
        let nx = if periodic_x {
            (w / res).round().clamp(16.0, 2000.0) as usize
        } else {
            (w / res).ceil().clamp(16.0, 2000.0) as usize + 1
        };
        let ny = (h / res).ceil().clamp(16.0, 2000.0) as usize + 1;
        let dx = if periodic_x {
            w / nx as f64
        } else {
            w / (nx - 1) as f64
        };
        let dy = h / (ny - 1) as f64;
        let n = nx * ny;
        let xs = (0..nx).map(|ix| (x0 + ix as f64 * dx) as f32).collect();
        let ys = (0..ny).map(|iy| (y0 + iy as f64 * dy) as f32).collect();
        Self {
            x0,
            y0,
            dx,
            dy,
            nx,
            ny,
            periodic_x,
            wrap_w: if periodic_x { w } else { 0.0 },
            xs,
            ys,
            d1: vec![1e4_f32; n],
            d2: vec![1e4_f32; n],
            c1: vec![NO_CHAIN; n],
            field: vec![1e4_f32; n],
        }
    }

    fn splat_segment(&mut self, seg: Seg, influence_pad: f64) {
        let rmax = seg.ra.max(seg.rb);
        let pad = rmax + influence_pad + self.dx.max(self.dy) * 2.0 + 0.25;
        let pad2 = pad * pad;

        let seg_y_lo = seg.ay.min(seg.by);
        let seg_y_hi = seg.ay.max(seg.by);
        let iy0 = ((seg_y_lo - pad - self.y0) / self.dy).floor().max(0.0) as usize;
        let iy1 = (((seg_y_hi + pad - self.y0) / self.dy).ceil() as isize)
            .clamp(0, self.ny as isize - 1) as usize;
        if iy0 > iy1 {
            return;
        }

        let bax = wrap_dx(seg.bx - seg.ax, self.wrap_w);
        let bay = seg.by - seg.ay;
        let ax = wrap_x(seg.ax, self.x0, self.wrap_w);
        let bx = ax + bax;
        let seg_x_lo = ax.min(bx);
        let seg_x_hi = ax.max(bx);
        let l2 = (bax * bax + bay * bay) as f32;
        let ax_f = ax as f32;
        let ay_f = seg.ay as f32;
        let bax_f = bax as f32;
        let bay_f = bay as f32;
        let ra_f = seg.ra as f32;
        let dr_f = (seg.rb - seg.ra) as f32;
        let rmax_f = rmax as f32;
        let ch = seg.chain;
        let nx = self.nx;
        let nx_i = nx as isize;
        let wrap_f = self.wrap_w as f32;
        let inv_dx = 1.0 / self.dx;

        // Helper to split the row's horizontal reach into 1 or 2 contiguous slices
        // inside 0..nx (zero modulo arithmetic and zero branch in the inner loop).
        let row_spans = |x_pad: f64| -> ([(usize, usize, f32); 2], usize) {
            let ix0_i = ((seg_x_lo - x_pad - self.x0) * inv_dx).floor() as isize;
            let ix1_i = ((seg_x_hi + x_pad - self.x0) * inv_dx).ceil() as isize;
            let (start_x, end_x) = if self.periodic_x {
                if (ix1_i - ix0_i + 1) as usize >= nx {
                    (0isize, nx_i - 1)
                } else {
                    (ix0_i, ix1_i)
                }
            } else {
                (ix0_i.max(0), ix1_i.min(nx_i - 1))
            };
            if start_x > end_x {
                return ([(0, 0, ax_f); 2], 0);
            }
            let mut spans = [(0usize, 0usize, ax_f); 2];
            if self.periodic_x {
                let len = (end_x - start_x + 1) as usize;
                let k0 = start_x.div_euclid(nx_i);
                let rem0 = start_x.rem_euclid(nx_i) as usize;
                let first_end = (rem0 + len).min(nx);
                spans[0] = (rem0, first_end, ax_f - k0 as f32 * wrap_f);
                if rem0 + len > nx {
                    spans[1] = (0, rem0 + len - nx, ax_f - (k0 + 1) as f32 * wrap_f);
                    (spans, 2)
                } else {
                    (spans, 1)
                }
            } else {
                spans[0] = (start_x as usize, end_x as usize + 1, ax_f);
                (spans, 1)
            }
        };

        let xs = &self.xs;
        let ys = &self.ys;
        if l2 < 1e-10 {
            let r_const = rmax_f;
            for (iy, &y) in ys.iter().enumerate().take(iy1 + 1).skip(iy0) {
                let y64 = self.y0 + iy as f64 * self.dy;
                let dy_out = (seg_y_lo - y64).max(0.0).max(y64 - seg_y_hi);
                if dy_out >= pad {
                    continue;
                }
                let (spans, n_spans) = row_spans((pad2 - dy_out * dy_out).sqrt());
                if n_spans == 0 {
                    continue;
                }
                let pay = y - ay_f;
                let pay2 = pay * pay;
                let row = iy * nx;
                let d1_row = &mut self.d1[row..row + nx];
                let d2_row = &mut self.d2[row..row + nx];
                let c1_row = &mut self.c1[row..row + nx];
                for &(lo, hi, ax_shift) in &spans[..n_spans] {
                    for ix in lo..hi {
                        let cur_c1 = c1_row[ix];
                        let limit = if cur_c1 == ch { d1_row[ix] } else { d2_row[ix] };
                        let thresh = limit + r_const;
                        if thresh <= 0.0 {
                            continue;
                        }
                        let pax = xs[ix] - ax_shift;
                        let dist_sq = pax * pax + pay2;
                        if dist_sq >= thresh * thresh {
                            continue;
                        }
                        let sd = dist_sq.sqrt() - r_const;
                        if cur_c1 == ch {
                            d1_row[ix] = sd;
                        } else {
                            let cur_d1 = d1_row[ix];
                            if sd < cur_d1 {
                                if cur_c1 != NO_CHAIN && cur_d1 < limit {
                                    d2_row[ix] = cur_d1;
                                }
                                d1_row[ix] = sd;
                                c1_row[ix] = ch;
                            } else {
                                d2_row[ix] = sd;
                            }
                        }
                    }
                }
            }
            return;
        }

        let inv_l2 = 1.0 / l2;
        for (iy, &y) in ys.iter().enumerate().take(iy1 + 1).skip(iy0) {
            let y64 = self.y0 + iy as f64 * self.dy;
            let dy_out = (seg_y_lo - y64).max(0.0).max(y64 - seg_y_hi);
            if dy_out >= pad {
                continue;
            }
            let (spans, n_spans) = row_spans((pad2 - dy_out * dy_out).sqrt());
            if n_spans == 0 {
                continue;
            }
            let pay = y - ay_f;
            let pay_bay = pay * bay_f;
            let row = iy * nx;
            let d1_row = &mut self.d1[row..row + nx];
            let d2_row = &mut self.d2[row..row + nx];
            let c1_row = &mut self.c1[row..row + nx];
            for &(lo, hi, ax_shift) in &spans[..n_spans] {
                for ix in lo..hi {
                    let cur_c1 = c1_row[ix];
                    let limit = if cur_c1 == ch { d1_row[ix] } else { d2_row[ix] };
                    if limit + rmax_f <= 0.0 {
                        continue;
                    }
                    let pax = xs[ix] - ax_shift;
                    let t = ((pax * bax_f + pay_bay) * inv_l2).clamp(0.0, 1.0);
                    let r = ra_f + dr_f * t;
                    let thresh = limit + r;
                    if thresh <= 0.0 {
                        continue;
                    }
                    let dx = pax - bax_f * t;
                    let dy = pay - bay_f * t;
                    let dist_sq = dx * dx + dy * dy;
                    if dist_sq >= thresh * thresh {
                        continue;
                    }
                    let sd = dist_sq.sqrt() - r;
                    if cur_c1 == ch {
                        d1_row[ix] = sd;
                    } else {
                        let cur_d1 = d1_row[ix];
                        if sd < cur_d1 {
                            if cur_c1 != NO_CHAIN && cur_d1 < limit {
                                d2_row[ix] = cur_d1;
                            }
                            d1_row[ix] = sd;
                            c1_row[ix] = ch;
                        } else {
                            d2_row[ix] = sd;
                        }
                    }
                }
            }
        }
    }

    // Span catches large openings. The perimeter/area ratio also catches
    // a narrow slit that curls back on itself inside a short bounding box.
    fn divide_openings(
        &mut self,
        loops: &[Vec<Vec2>],
        size: f64,
        radius: f64,
        mut chain: u16,
        blend: f32,
        rng: &mut impl FnMut() -> f64,
    ) -> Option<u16> {
        let initial = chain;
        for lp in loops {
            let shape = Aperture::measure(lp);
            // SolidCraft projects a cylindrical pocket along a single radial
            // axis. Constrain its circumferential span even across the seam.
            let b = bounds(lp);
            let wide = self.periodic_x && b.u_max - b.u_min > 1.2 * self.wrap_w / TAU;
            let oversized = shape.area > 1.88 * size * size
                || shape.length > 2.57 * size
                || (shape.slenderness > 6.85 && shape.length > 1.23 * size);
            if !wide && !oversized {
                continue;
            }
            let along = if wide { [1., 0.] } else { shape.axis };
            let across = [-along[1], along[0]];
            let (lo, hi) = lp
                .iter()
                .map(|&p| dot2(p, along))
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
                    (lo.min(v), hi.max(v))
                });
            // Angle each connection into its parent instead of cutting a
            // straight rung. A slight bow eases the join at the other end.
            let offset = dot2(shape.center, across);
            let middle =
                dot2(shape.center, along).clamp(lo + 0.4 * (hi - lo), hi - 0.4 * (hi - lo));
            let outward =
                (shape.center[0] - self.x0 - 0.5 * self.dx * (self.nx - 1) as f64).signum();
            let mut best = f64::INFINITY;
            let mut bridge = None;
            // Try several oblique connections around the waist. Prefer a
            // short crossing with room for a usable opening on both sides.
            let mut hits = Vec::new();
            for j in 0..if wide { 3 } else { 9 } {
                let mid = middle + (hi - lo) * ((j % 3) as f64 - 1.) * 0.09;
                let slope = if wide {
                    0.
                } else {
                    let sign = if along[0].abs() > 0.62 {
                        (along[0] * along[1]).signum()
                    } else {
                        -outward
                    };
                    match j / 3 {
                        0 => sign * rand_range(rng, 0.67, 1.02),
                        1 => sign * rand_range(rng, 1.16, 1.7),
                        _ => -sign * rand_range(rng, 0.65, 1.32),
                    }
                };
                let axis = |v: f64| mid + slope * (v - offset);
                hits.clear();
                let mut low = 0.0_f64;
                let mut high = 0.0_f64;
                for (a, b) in edges2(lp) {
                    let va = dot2(a, across);
                    let vb = dot2(b, across);
                    let da = dot2(a, along) - axis(va);
                    let db = dot2(b, along) - axis(vb);
                    low = low.min(da);
                    high = high.max(da);
                    if (da > 0.) != (db > 0.) {
                        hits.push((va + (vb - va) * da / (da - db), sub2(b, a)));
                    }
                }
                if hits.len() != 2 {
                    continue;
                }
                let v0 = hits[0].0.min(hits[1].0);
                let v1 = hits[0].0.max(hits[1].0);
                let length = (v1 - v0) * slope.hypot(1.);
                let direction = add2(across, along.map(|d| slope * d));
                let backward = direction[0] * direction[1] * outward < 0.;
                let turn = |k: usize| {
                    let v = hits[k].1;
                    let cosine = (dot2(v, direction) / (len2(v) * slope.hypot(1.)).max(1e-8)).abs();
                    // A crossing close to perpendicular makes a rectangular
                    // rung. Grazing the border produces a long pointed slit.
                    (cosine - 0.65).abs()
                };
                let cost = 0.63 * length
                    + 0.35 * (high + low).abs()
                    + 0.38 * (mid - middle).abs()
                    + size * (0.72 * (turn(0) + turn(1)) + if backward { 0.62 } else { 0. });
                if cost < best {
                    best = cost;
                    bridge = Some((mid, slope, v0, v1));
                }
            }
            if let Some((mid, slope, v0, v1)) = bridge {
                let axis = |v: f64| mid + slope * (v - offset);
                if v1 - v0 < 1e-6 {
                    continue;
                }
                // Keep Y monotone even on the inside of the arc.
                let rise = (across[1] + slope * along[1]).abs();
                let max_bend = 0.95 * rise / (PI * along[1].abs().max(1e-8));
                let bend = (v1 - v0)
                    * rand_range(rng, 0.16, 0.26).min(max_bend)
                    * if rng() < 0.5 { -1. } else { 1. };
                let point = |t: f64| {
                    let v = v0 + t * (v1 - v0);
                    let u = axis(v) + bend * (t * PI).sin();
                    add2(along.map(|c| c * u), across.map(|c| c * v))
                };
                let mut a = point(0.);
                for step in 1..=8 {
                    let b = point(step as f64 / 8.);
                    self.splat_segment(
                        Seg {
                            ax: a[0],
                            ay: a[1],
                            bx: b[0],
                            by: b[1],
                            ra: radius,
                            rb: radius,
                            chain,
                        },
                        f64::from(blend),
                    );
                    a = b;
                }
                chain += 1;
            }
        }
        (chain != initial).then_some(chain)
    }

    fn resolve_rect_frame(&mut self, margin: f64, smin_k: f32, frame_k: f32) {
        let w = if self.periodic_x {
            self.wrap_w
        } else {
            (self.nx - 1) as f64 * self.dx
        };
        let h = (self.ny - 1) as f64 * self.dy;
        let x_hi = self.x0 + w;
        let y_hi = self.y0 + h;
        for iy in 0..self.ny {
            let y = self.y0 + iy as f64 * self.dy;
            let dy_wall = (y - (self.y0 + margin)).min((y_hi - margin) - y);
            let row = iy * self.nx;
            for ix in 0..self.nx {
                let idx = row + ix;
                let d_frame = if self.periodic_x {
                    dy_wall
                } else {
                    let x = self.x0 + ix as f64 * self.dx;
                    let dx_wall = (x - (self.x0 + margin)).min((x_hi - margin) - x);
                    dx_wall.min(dy_wall)
                } as f32;
                let dv = smin_f32(self.d1[idx], self.d2[idx], smin_k);
                self.field[idx] = smin_f32(dv, d_frame, frame_k);
            }
        }
    }

    fn polygon_frame(
        &self,
        outer: &[Vec2],
        holes: &[Vec<Vec2>],
        margin: f64,
        max_band: f64,
    ) -> Vec<f32> {
        let n = self.nx * self.ny;
        let mut d_outer_unsigned = vec![max_band as f32; n];
        // Pixels farther than `max_band` can never beat the `max_band` initial value.
        splat_poly_unsigned_dist(self, outer, max_band, &mut d_outer_unsigned);

        let mut x_hits = Vec::with_capacity(32);
        let mut d_frame = vec![-1e3_f32; n];
        for iy in 0..self.ny {
            let y = self.y0 + iy as f64 * self.dy;
            scanline_intersections(outer, y, &mut x_hits);
            let row = iy * self.nx;
            let mut hit_idx = 0usize;
            let mut inside = false;
            for ix in 0..self.nx {
                let x = self.x0 + ix as f64 * self.dx;
                while hit_idx < x_hits.len() && x_hits[hit_idx] <= x {
                    inside = !inside;
                    hit_idx += 1;
                }
                let udist = d_outer_unsigned[row + ix] as f64;
                let sdist = if inside { udist } else { -udist };
                d_frame[row + ix] = (sdist - margin) as f32;
            }
        }

        if !holes.is_empty() {
            let mut d_hole_unsigned = vec![max_band as f32; n];
            for hole in holes {
                if hole.len() < 3 {
                    continue;
                }
                d_hole_unsigned.fill(max_band as f32);
                splat_poly_unsigned_dist(self, hole, max_band, &mut d_hole_unsigned);
                for iy in 0..self.ny {
                    let y = self.y0 + iy as f64 * self.dy;
                    scanline_intersections(hole, y, &mut x_hits);
                    let row = iy * self.nx;
                    let mut hit_idx = 0usize;
                    let mut inside_hole = false;
                    for ix in 0..self.nx {
                        let x = self.x0 + ix as f64 * self.dx;
                        while hit_idx < x_hits.len() && x_hits[hit_idx] <= x {
                            inside_hole = !inside_hole;
                            hit_idx += 1;
                        }
                        let udist = d_hole_unsigned[row + ix] as f64;
                        let s_outside = if inside_hole { -udist } else { udist };
                        let dh = (s_outside - margin) as f32;
                        if dh < d_frame[row + ix] {
                            d_frame[row + ix] = dh;
                        }
                    }
                }
            }
        }

        d_frame
    }

    fn extract_contours(&self, scratch: &mut ContourScratch) -> Vec<Vec<Vec2>> {
        let nx = self.nx;
        let ny = self.ny;
        let n_cells_x = if self.periodic_x { nx } else { nx - 1 };
        let stride = nx * ny;
        if scratch.next_edge.len() != 2 * stride {
            scratch.next_edge.clear();
            scratch.next_edge.resize(2 * stride, u32::MAX);
            scratch.edge_pt.resize(2 * stride, [0.0_f32; 2]);
            scratch.visited.clear();
            scratch.visited.resize(2 * stride, false);
            scratch.active_edges.clear();
        } else {
            for &e in &scratch.active_edges {
                let idx = e as usize;
                scratch.next_edge[idx] = u32::MAX;
                scratch.visited[idx] = false;
            }
            scratch.active_edges.clear();
        }
        let next_edge = &mut scratch.next_edge;
        let edge_pt = &mut scratch.edge_pt;
        let visited = &mut scratch.visited;
        let active_edges = &mut scratch.active_edges;

        let x0 = self.x0;
        let y0 = self.y0;
        let dx = self.dx;
        let dy = self.dy;
        let set_h = |edge_pt: &mut [[f32; 2]], iy: usize, ix: usize, v0: f32, v1: f32| -> u32 {
            let id = iy * nx + ix;
            let t = if (v0 - v1).abs() > 1e-8 {
                (v0 / (v0 - v1)).clamp(1e-4, 1.0 - 1e-4)
            } else {
                0.5
            };
            edge_pt[id] = [
                (x0 + (ix as f64 + t as f64) * dx) as f32,
                (y0 + iy as f64 * dy) as f32,
            ];
            id as u32
        };
        let set_v = |edge_pt: &mut [[f32; 2]], iy: usize, ix: usize, v0: f32, v1: f32| -> u32 {
            let id = stride + iy * nx + ix;
            let t = if (v0 - v1).abs() > 1e-8 {
                (v0 / (v0 - v1)).clamp(1e-4, 1.0 - 1e-4)
            } else {
                0.5
            };
            edge_pt[id] = [
                (x0 + ix as f64 * dx) as f32,
                (y0 + (iy as f64 + t as f64) * dy) as f32,
            ];
            id as u32
        };

        for iy in 0..(ny - 1) {
            let r0 = iy * nx;
            let r1 = (iy + 1) * nx;
            for ix in 0..n_cells_x {
                let ix1 = if ix + 1 < nx { ix + 1 } else { 0 };
                let v0 = self.field[r0 + ix];
                let v1 = self.field[r0 + ix1];
                let v2 = self.field[r1 + ix1];
                let v3 = self.field[r1 + ix];
                let mask = (u8::from(v0 > 0.0))
                    | (u8::from(v1 > 0.0) << 1)
                    | (u8::from(v2 > 0.0) << 2)
                    | (u8::from(v3 > 0.0) << 3);
                if mask == 0 || mask == 15 {
                    continue;
                }
                let segs: &[(u8, u8)] = match mask {
                    1 => &[(3, 0)],
                    2 => &[(0, 1)],
                    3 => &[(3, 1)],
                    4 => &[(1, 2)],
                    5 => {
                        if v0 + v1 + v2 + v3 > 0.0 {
                            &[(3, 2), (1, 0)]
                        } else {
                            &[(3, 0), (1, 2)]
                        }
                    }
                    6 => &[(0, 2)],
                    7 => &[(3, 2)],
                    8 => &[(2, 3)],
                    9 => &[(2, 0)],
                    10 => {
                        if v0 + v1 + v2 + v3 > 0.0 {
                            &[(0, 3), (2, 1)]
                        } else {
                            &[(0, 1), (2, 3)]
                        }
                    }
                    11 => &[(2, 1)],
                    12 => &[(1, 3)],
                    13 => &[(1, 0)],
                    14 => &[(0, 3)],
                    _ => continue,
                };
                let mut edge_id = |e: u8| -> u32 {
                    match e {
                        0 => set_h(edge_pt, iy, ix, v0, v1),
                        1 => set_v(edge_pt, iy, ix1, v1, v2),
                        2 => set_h(edge_pt, iy + 1, ix, v3, v2),
                        _ => set_v(edge_pt, iy, ix, v0, v3),
                    }
                };
                for &(a, b) in segs {
                    let ea = edge_id(a);
                    let eb = edge_id(b);
                    if next_edge[ea as usize] == u32::MAX {
                        active_edges.push(ea);
                    }
                    next_edge[ea as usize] = eb;
                }
            }
        }

        // Preserve exact ascending edge order so loop order matches a full scan.
        active_edges.sort_unstable();
        let mut loops = Vec::new();
        for &start in active_edges.iter() {
            if visited[start as usize] {
                continue;
            }
            let mut loop_pts = Vec::with_capacity(32);
            let mut cur = start;
            let mut closed = false;
            while cur != u32::MAX && !visited[cur as usize] {
                let nxt = next_edge[cur as usize];
                if nxt == u32::MAX {
                    break;
                }
                visited[cur as usize] = true;
                let p = edge_pt[cur as usize];
                loop_pts.push([p[0] as f64, p[1] as f64]);
                cur = nxt;
                if cur == start {
                    closed = true;
                    break;
                }
            }
            if !closed || loop_pts.len() < 4 {
                continue;
            }
            if self.periodic_x && self.wrap_w > 0.0 {
                for i in 1..loop_pts.len() {
                    let prev_x = loop_pts[i - 1][0];
                    let dx = wrap_dx(loop_pts[i][0] - prev_x, self.wrap_w);
                    loop_pts[i][0] = prev_x + dx;
                }
                let close_dx = (loop_pts[0][0] - loop_pts.last().unwrap()[0]).abs();
                if close_dx > self.wrap_w * 0.4 {
                    continue;
                }
                let mean_x = loop_pts.iter().map(|p| p[0]).sum::<f64>() / loop_pts.len() as f64;
                let x_hi = self.x0 + self.wrap_w;
                let shift = if mean_x < self.x0 {
                    ((self.x0 - mean_x) / self.wrap_w).ceil() * self.wrap_w
                } else if mean_x >= x_hi {
                    -((mean_x - x_hi) / self.wrap_w).floor() * self.wrap_w - self.wrap_w
                } else {
                    0.0
                };
                if shift.abs() > 1e-6 {
                    for p in &mut loop_pts {
                        p[0] += shift;
                    }
                }
            }
            loops.push(loop_pts);
        }
        loops
    }
}

fn scanline_intersections(poly: &[Vec2], y: f64, out: &mut Vec<f64>) {
    out.clear();
    let n = poly.len();
    for i in 0..n {
        let [ax, ay] = poly[i];
        let [bx, by] = poly[(i + 1) % n];
        if (ay > y) != (by > y) {
            let t = (y - ay) / (by - ay);
            out.push(ax + t * (bx - ax));
        }
    }
    out.sort_by(f64::total_cmp);
}

fn splat_poly_unsigned_dist(grid: &SdfGrid, poly: &[Vec2], pad: f64, dist_buf: &mut [f32]) {
    let n = poly.len();
    let xs = &grid.xs;
    let ys = &grid.ys;
    let nx = grid.nx;
    for i in 0..n {
        let [ax, ay] = poly[i];
        let [bx, by] = poly[(i + 1) % n];
        let ix0 = ((ax.min(bx) - pad - grid.x0) / grid.dx).floor().max(0.0) as usize;
        let ix1 = (((ax.max(bx) + pad - grid.x0) / grid.dx).ceil() as isize)
            .clamp(0, grid.nx as isize - 1) as usize;
        let iy0 = ((ay.min(by) - pad - grid.y0) / grid.dy).floor().max(0.0) as usize;
        let iy1 = (((ay.max(by) + pad - grid.y0) / grid.dy).ceil() as isize)
            .clamp(0, grid.ny as isize - 1) as usize;
        if ix0 > ix1 || iy0 > iy1 {
            continue;
        }
        let ax_f = ax as f32;
        let ay_f = ay as f32;
        let bax_f = (bx - ax) as f32;
        let bay_f = (by - ay) as f32;
        let l2 = bax_f * bax_f + bay_f * bay_f;
        if l2 < 1e-10 {
            for iy in iy0..=iy1 {
                let pay = ys[iy] - ay_f;
                let pay2 = pay * pay;
                let row = &mut dist_buf[iy * nx..iy * nx + nx];
                for ix in ix0..=ix1 {
                    let cur = row[ix];
                    let pax = xs[ix] - ax_f;
                    let d2 = pax * pax + pay2;
                    if d2 < cur * cur {
                        row[ix] = d2.sqrt();
                    }
                }
            }
            continue;
        }
        let inv_l2 = 1.0 / l2;
        for (iy, &y) in ys.iter().enumerate().take(iy1 + 1).skip(iy0) {
            let pay = y - ay_f;
            let pay_bay = pay * bay_f;
            let row = &mut dist_buf[iy * nx..iy * nx + nx];
            for ix in ix0..=ix1 {
                let cur = row[ix];
                let pax = xs[ix] - ax_f;
                let t = ((pax * bax_f + pay_bay) * inv_l2).clamp(0.0, 1.0);
                let dx = pax - bax_f * t;
                let dy = pay - bay_f * t;
                let d2 = dx * dx + dy * dy;
                if d2 < cur * cur {
                    row[ix] = d2.sqrt();
                }
            }
        }
    }
}

fn chaikin_closed(poly: &[Vec2], iters: usize) -> Vec<Vec2> {
    let mut cur = poly.to_vec();
    for _ in 0..iters {
        let n = cur.len();
        if n < 3 {
            break;
        }
        let mut nxt = Vec::with_capacity(n * 2);
        for i in 0..n {
            let [x0, y0] = cur[i];
            let [x1, y1] = cur[(i + 1) % n];
            nxt.push([0.75 * x0 + 0.25 * x1, 0.75 * y0 + 0.25 * y1]);
            nxt.push([0.25 * x0 + 0.75 * x1, 0.25 * y0 + 0.75 * y1]);
        }
        cur = nxt;
    }
    cur
}

fn rdp_open(pts: &[Vec2], eps: f64, out: &mut Vec<Vec2>) {
    if pts.len() <= 2 {
        out.push(pts[0]);
        return;
    }
    let [ax, ay] = pts[0];
    let [bx, by] = *pts.last().unwrap();
    let dx = bx - ax;
    let dy = by - ay;
    let l2 = dx * dx + dy * dy;
    let mut max_d2 = -1.0;
    let mut split = 0usize;
    for (i, &[px, py]) in pts.iter().enumerate().skip(1).take(pts.len() - 2) {
        let d2 = if l2 < 1e-12 {
            (px - ax).powi(2) + (py - ay).powi(2)
        } else {
            let t = (((px - ax) * dx + (py - ay) * dy) / l2).clamp(0.0, 1.0);
            (px - (ax + t * dx)).powi(2) + (py - (ay + t * dy)).powi(2)
        };
        if d2 > max_d2 {
            max_d2 = d2;
            split = i;
        }
    }
    if max_d2 > eps * eps {
        rdp_open(&pts[..=split], eps, out);
        rdp_open(&pts[split..], eps, out);
    } else {
        out.push(pts[0]);
    }
}

fn rdp_closed(poly: &[Vec2], eps: f64) -> Vec<Vec2> {
    let n = poly.len();
    if n <= 5 {
        return poly.to_vec();
    }
    let p0 = poly[0];
    let mut far = 1;
    let mut best_d2 = -1.0;
    for (i, &p) in poly.iter().enumerate().skip(1) {
        let d2 = dist_sq2(p, p0);
        if d2 > best_d2 {
            best_d2 = d2;
            far = i;
        }
    }
    let mut res = Vec::with_capacity(16);
    rdp_open(&poly[..=far], eps, &mut res);
    let mut second = Vec::with_capacity(n - far + 1);
    second.extend_from_slice(&poly[far..]);
    second.push(poly[0]);
    rdp_open(&second, eps, &mut res);
    if res.len() >= 3 { res } else { poly.to_vec() }
}

fn test_line_between(pts: &[Vec2], i0: usize, i1: usize, line_eps: f64) -> bool {
    let n = pts.len();
    let a = pts[i0];
    let b = pts[i1 % n];
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let chord = (dx * dx + dy * dy).sqrt();
    if chord < 1e-6 {
        return false;
    }
    let ux = dx / chord;
    let uy = dy / chord;
    let rx = uy;
    let ry = -ux;
    let h = 0.5 * chord;
    let mx = 0.5 * (a[0] + b[0]);
    let my = 0.5 * (a[1] + b[1]);
    let mut prev_lx = -h;
    for k in (i0 + 1)..i1 {
        let p = pts[k % n];
        let px = p[0] - mx;
        let py = p[1] - my;
        let lx = px * ux + py * uy;
        let ly = px * rx + py * ry;
        if ly.abs() > line_eps || lx < prev_lx - line_eps || lx > h + line_eps {
            return false;
        }
        prev_lx = lx;
    }
    h >= prev_lx - line_eps
}

fn test_arc_between(
    pts: &[Vec2],
    i0: usize,
    i1: usize,
    eps: f64,
    line_eps: f64,
    local: &mut Vec<Vec2>,
) -> Option<f64> {
    let n = pts.len();
    let a = pts[i0];
    let b = pts[i1 % n];
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let chord = (dx * dx + dy * dy).sqrt();
    if chord < 1e-6 {
        return None;
    }
    let ux = dx / chord;
    let uy = dy / chord;
    let rx = uy;
    let ry = -ux;
    let h = 0.5 * chord;
    let h2 = h * h;
    let mx = 0.5 * (a[0] + b[0]);
    let my = 0.5 * (a[1] + b[1]);

    local.clear();
    let mut num = 0.0;
    let mut den = 0.0;
    for k in (i0 + 1)..i1 {
        let p = pts[k % n];
        let px = p[0] - mx;
        let py = p[1] - my;
        let lx = px * ux + py * uy;
        let ly = px * rx + py * ry;
        local.push([lx, ly]);
        let w = lx * lx + ly * ly - h2;
        num += w * ly;
        den += w * w;
    }
    if local.is_empty() {
        return Some(0.0);
    }
    if den < 1e-12 {
        return test_line_between(pts, i0, i1, eps).then_some(0.0);
    }
    let alpha = num / den;
    let ah = alpha * h;
    let bulge = if ah.abs() < 1e-9 {
        -ah
    } else {
        (1.0 - (1.0 + 4.0 * ah * ah).sqrt()) / (2.0 * ah)
    };
    if bulge.abs() > 0.72 {
        return None;
    }
    let s = bulge * h;
    if s.abs() <= line_eps {
        return test_line_between(pts, i0, i1, eps).then_some(0.0);
    }
    let yc = (s * s - h2) / (2.0 * s);
    let r = (h2 + yc * yc).sqrt();
    let sign_s = s.signum();
    let mut prev_lx = -h;
    for &[lx, ly] in local.iter() {
        if ly * sign_s < -eps || lx < prev_lx - eps || lx > h + eps {
            return None;
        }
        let dy_c = ly - yc;
        if ((lx * lx + dy_c * dy_c).sqrt() - r).abs() > eps {
            return None;
        }
        prev_lx = lx;
    }
    if h < prev_lx - eps {
        return None;
    }
    let mid_eps = eps * 1.15;
    let mut prev = [-h, 0.0];
    for &cur in local.iter().chain(std::iter::once(&[h, 0.0])) {
        let ml_x = 0.5 * (prev[0] + cur[0]);
        let ml_y = 0.5 * (prev[1] + cur[1]) - yc;
        if ((ml_x * ml_x + ml_y * ml_y).sqrt() - r).abs() > mid_eps {
            return None;
        }
        prev = cur;
    }
    Some(bulge)
}

/// Fit a smooth closed curve directly with a compact sequence of circular arcs
/// and straight segments within `fit_eps`, preferring straight sides whenever
/// they cover most of an arc span so downstream curved-surface B-rep booleans
/// stay compact and fast without losing the rounded organic silhouette.
fn fit_arc_outline(
    pts: &[Vec2],
    fit_eps: f64,
    line_eps: f64,
    tolerance: f64,
    local: &mut Vec<Vec2>,
) -> Outline {
    let n = pts.len();
    if n < 3 {
        return (vec![], vec![]);
    }
    // Start at the sharpest corner so segmentation aligns with junctions.
    let mut best_k = 0usize;
    let mut best_dot = 2.0_f64;
    for i in 0..n {
        let a = pts[(i + n - 1) % n];
        let b = pts[i];
        let c = pts[(i + 1) % n];
        let ux = b[0] - a[0];
        let uy = b[1] - a[1];
        let vx = c[0] - b[0];
        let vy = c[1] - b[1];
        let denom = ((ux * ux + uy * uy) * (vx * vx + vy * vy)).sqrt();
        if denom > 1e-12 {
            let dot = ((ux * vx + uy * vy) / denom).clamp(-1.0, 1.0);
            if dot < best_dot {
                best_dot = dot;
                best_k = i;
            }
        }
    }
    let mut rot = Vec::with_capacity(n);
    rot.extend_from_slice(&pts[best_k..]);
    rot.extend_from_slice(&pts[..best_k]);

    let mut outline: Vec<(Vec2, f64)> = Vec::with_capacity(12);
    let mut cur = 0usize;
    while cur < n {
        let hi = if cur == 0 {
            n.saturating_sub(2)
        } else if outline.len() == 1 {
            n.saturating_sub(1)
        } else {
            n
        };
        // Galloping + binary search for the longest straight line span.
        let mut line_end = cur + 1;
        if cur + 2 <= hi && test_line_between(&rot, cur, cur + 2, line_eps) {
            line_end = cur + 2;
            let mut step = 2usize;
            while line_end + step <= hi && test_line_between(&rot, cur, line_end + step, line_eps) {
                line_end += step;
                step *= 2;
            }
            let mut lo = line_end;
            let mut upper = (line_end + step).min(hi + 1);
            while lo + 1 < upper {
                let mid = lo + (upper - lo) / 2;
                if test_line_between(&rot, cur, mid, line_eps) {
                    lo = mid;
                } else {
                    upper = mid;
                }
            }
            line_end = lo;
        }
        let mut arc_end = line_end;
        let mut arc_bulge = 0.0;
        let mut fails = 0usize;
        let arc_start = (line_end + 1).max(cur + 2);
        for end in arc_start..=hi {
            if let Some(b) = test_arc_between(&rot, cur, end, fit_eps, line_eps, local) {
                arc_end = end;
                arc_bulge = b;
                fails = 0;
            } else {
                fails += 1;
                if fails >= 4 {
                    break;
                }
            }
        }
        let (chosen_end, chosen_bulge) =
            if line_end >= cur + 2 && (line_end - cur) as f64 >= 0.55 * (arc_end - cur) as f64 {
                (line_end, 0.0)
            } else {
                (arc_end, arc_bulge)
            };
        outline.push((rot[cur], chosen_bulge));
        cur = chosen_end;
    }

    // Drop degenerate tiny straight connectors if any formed at loop closure.
    let mut clean: Vec<(Vec2, f64)> = Vec::with_capacity(outline.len());
    for (pt, bulge) in outline {
        if let Some(last) = clean.last_mut()
            && last.1.abs() < 1e-9
            && dist_sq2(last.0, pt) < 0.035 * 0.035
        {
            last.0 = [0.5 * (last.0[0] + pt[0]), 0.5 * (last.0[1] + pt[1])];
            last.1 = bulge;
            continue;
        }
        clean.push((pt, bulge));
    }
    if clean.len() >= 2
        && clean.last().unwrap().1.abs() < 1e-9
        && dist_sq2(clean.last().unwrap().0, clean[0].0) < 0.035 * 0.035
    {
        let last_pt = clean.pop().unwrap().0;
        clean[0].0 = [
            0.5 * (clean[0].0[0] + last_pt[0]),
            0.5 * (clean[0].0[1] + last_pt[1]),
        ];
    }

    let mut sampled = Vec::with_capacity(clean.len() * 4);
    for (i, &(a, bulge)) in clean.iter().enumerate() {
        sample_arc(
            a,
            clean[(i + 1) % clean.len()].0,
            bulge,
            tolerance,
            &mut sampled,
        );
    }
    (clean, sampled)
}

// Tessellate the *final* DXF segments, including endpoints moved by the
// short-edge cleanup. The sagitta of every chord is at most tolerance.
fn sample_arc(a: Vec2, b: Vec2, bulge: f64, tolerance: f64, out: &mut Vec<Vec2>) {
    let [dx, dy] = sub2(b, a);
    if bulge.abs() * dx.hypot(dy) <= 2. * tolerance {
        out.push(a);
        return;
    }
    let m = [
        (a[0] + b[0] + bulge * dy) * 0.5,
        (a[1] + b[1] - bulge * dx) * 0.5,
    ];
    let half = bulge / (1. + bulge.hypot(1.));
    sample_arc(a, m, half, tolerance, out);
    sample_arc(m, b, half, tolerance, out);
}

fn web_clear(a: &[Vec2], b: &[Vec2], shift: f64, gap: f64) -> bool {
    let gap_sq = gap * gap;
    let near = |p, x, y| dist_sq2(p, closest_on_segment2(x, y, p)) < gap_sq;
    let side =
        |u: Vec2, v: Vec2, p: Vec2| (v[0] - u[0]) * (p[1] - u[1]) - (v[1] - u[1]) * (p[0] - u[0]);
    let ba = bounds(a);
    let bb = bounds(b);
    let overlap_u0 = ba.u_min.max(bb.u_min + shift) - gap;
    let overlap_u1 = ba.u_max.min(bb.u_max + shift) + gap;
    let overlap_v0 = ba.v_min.max(bb.v_min) - gap;
    let overlap_v1 = ba.v_max.min(bb.v_max) + gap;
    if overlap_u0 > overlap_u1 || overlap_v0 > overlap_v1 {
        return true;
    }
    let mut b_edges: Vec<(Vec2, Vec2)> = Vec::new();
    for (mut x, mut y) in edges2(b) {
        x[0] += shift;
        y[0] += shift;
        if x[0].max(y[0]) < overlap_u0
            || x[0].min(y[0]) > overlap_u1
            || x[1].max(y[1]) < overlap_v0
            || x[1].min(y[1]) > overlap_v1
        {
            continue;
        }
        b_edges.push((x, y));
    }
    if b_edges.is_empty() {
        return true;
    }
    for (p, q) in edges2(a) {
        let p_min_x = p[0].min(q[0]);
        let p_max_x = p[0].max(q[0]);
        let p_min_y = p[1].min(q[1]);
        let p_max_y = p[1].max(q[1]);
        if p_max_x < overlap_u0
            || p_min_x > overlap_u1
            || p_max_y < overlap_v0
            || p_min_y > overlap_v1
        {
            continue;
        }
        let left = p_min_x - gap;
        let right = p_max_x + gap;
        let bottom = p_min_y - gap;
        let top = p_max_y + gap;
        for &(x, y) in &b_edges {
            if x[0].max(y[0]) < left
                || x[0].min(y[0]) > right
                || x[1].max(y[1]) < bottom
                || x[1].min(y[1]) > top
            {
                continue;
            }
            if near(p, x, y)
                || near(q, x, y)
                || near(x, p, q)
                || near(y, p, q)
                || (side(p, q, x) * side(p, q, y) < 0. && side(x, y, p) * side(x, y, q) < 0.)
            {
                return false;
            }
        }
    }
    true
}

// Diameter estimate and an isoperimetric measure for fast split decisions.
// Exact caliper limits are applied after rounding, before emitting any cut.
struct Aperture {
    center: Vec2,
    axis: Vec2,
    length: f64,
    area: f64,
    slenderness: f64,
}

impl Aperture {
    // Bound the caliper aspect ratio independently of rotation. The
    // minimum width occurs perpendicular to a convex hull edge, and the
    // diameter joins two hull vertices. Chords can undershoot the diameter
    // of the fitted arcs by at most one sagitta at each end.
    fn fits(&self, poly: &[Vec2], size: f64, tolerance: f64) -> bool {
        if self.area < 0.15 * size * size
            || self.area > 1.95 * size * size
            || self.slenderness > 7.4
        {
            return false;
        }
        let hull = convex_hull2(poly);
        let mut span_sq = 0.0_f64;
        let mut width = f64::INFINITY;
        for (a, b) in edges2(&hull) {
            let d = sub2(b, a);
            let n = [-d[1], d[0]];
            let mut height = 0.0_f64;
            for &p in &hull {
                span_sq = span_sq.max(dist_sq2(a, p));
                height = height.max(dot2(sub2(p, a), n));
            }
            width = width.min(height / len2(d).max(1e-10));
        }
        let length = span_sq.sqrt() + 2. * tolerance;
        length <= 2.65 * size && length <= 4.8 * width && self.area >= 0.20 * size * length
    }

    fn measure(lp: &[Vec2]) -> Self {
        let center = centroid(lp);
        let far = |a| {
            lp.iter()
                .copied()
                .max_by(|&u, &v| dist_sq2(a, u).total_cmp(&dist_sq2(a, v)))
                .unwrap()
        };
        let a = far(center);
        let b = far(a);
        let length = len2(sub2(b, a)).max(1e-8);
        let axis = sub2(b, a).map(|v| v / length);
        let area = poly_area2(lp).abs();
        let perimeter = edges2(lp).map(|(a, b)| len2(sub2(a, b))).sum::<f64>();
        Self {
            center,
            axis,
            length,
            area,
            slenderness: perimeter * perimeter / (4. * area.max(1e-9)),
        }
    }
}

type Outline = (Vec<(Vec2, f64)>, Vec<Vec2>);

fn build_leaf_veins_local(
    local: Domain2D,
    layout: Layout,
    boundary: Option<(&[Vec2], &[Vec<Vec2>])>,
    spec: &GridSpec,
    margin: f64,
) -> Vec<Outline> {
    let wrap = spec.wrap_width.filter(|&w| w > 1e-3);
    let periodic_x = wrap.is_some();
    let (x0, x1) = wrap.map_or((local.u_min, local.u_max), |w| (-w * 0.5, w * 0.5));
    let (y0, y1) = (local.v_min, local.v_max);
    let width = x1 - x0;
    let height = y1 - y0;
    let size = spec.size.max(0.4);
    let web = spec.web.max(0.2);
    let irr = spec.irregularity.clamp(0.0, 1.0);
    let eff_w = if periodic_x {
        width
    } else {
        width - 2.0 * margin
    };
    let eff_h = height - 2.0 * margin;
    if eff_w < size * 0.7 || eff_h < size * 0.7 {
        return vec![];
    }

    let mut rng = rng_for(spec.seed);
    // Bound the number of strips and the number of active tips per strip
    // independently, including on very thin, high-aspect-ratio panels.
    // Wider fine veins need room on both sides of a fork.
    let pitch = (size + web * 1.18)
        .max((width * height / 1250.).sqrt())
        .max(width / 128.)
        .max(height / 256.);
    let pitch_x = pitch * layout.transverse_scale();
    let inside = |[x, y]: Vec2| {
        let p = [x0 + x * pitch_x, y0 + y * pitch];
        boundary.is_none_or(|(outer, holes)| {
            (point_in_poly2(outer, p) || poly_edge_within_dist2(outer, p, 1e-5))
                && !holes.iter().any(|hole| point_in_poly2(hole, p))
        })
    };
    let segments = Veins::new(width / pitch_x, height / pitch, layout, irr).grow(&mut rng, inside);
    let blend = if layout == Layout::Panel { 1.23 } else { 1.08 };
    let smin_k_base = (web * blend).min(0.46 * size).max(0.45 * web);
    let smin_k_fine = if spec.corner_radius > 1e-4 {
        (smin_k_base + spec.corner_radius * 1.4).min((0.92 * size).max(smin_k_base))
    } else {
        smin_k_base
    } as f32;
    let frame_k_fine = (smin_k_fine * 0.78).max(0.35 * web as f32);
    let splat_pad_fine = f64::from(smin_k_fine);

    let res_fine = (web * 0.20).clamp(0.16, 0.50);
    let mut fine = SdfGrid::new(x0, x1, y0, y1, res_fine, MAX_FINE_CELLS, periodic_x);
    // Keep even the finest connection continuous on a resolution-limited
    // grid. Otherwise a sub-pixel gap can leave a spur on a large panel.
    // Allow for grid interpolation and smoothing. The independent
    // final arc check below enforces the actual minimum.
    let min_radius = (0.51 * fine.dx.hypot(fine.dy)).max(web * 0.54 + 0.025);
    let mut next_chain = segments.last().map_or(0, |s| s.chain + 1);
    for seg in segments {
        fine.splat_segment(
            Seg {
                ax: x0 + seg.ax * pitch_x,
                ay: y0 + seg.ay * pitch,
                ra: (seg.ra * web).max(min_radius),
                bx: x0 + seg.bx * pitch_x,
                by: y0 + seg.by * pitch,
                rb: (seg.rb * web).max(min_radius),
                chain: seg.chain,
            },
            splat_pad_fine,
        );
    }
    let min_area = (0.15 * size * size).max(0.50);
    let (fit_eps, line_eps) = fit_tolerances(size, web);
    // Offset the SDF border inward by the extra arc-fitting slack so relaxed
    // arcs never bow outside the requested margin.
    let frame_margin = margin + (fit_eps - 0.06).max(0.0);
    // Only the vein distances change when adding bridges. Rasterize
    // the polygon and its cutouts once, including on dense CAD contours.
    let frame =
        boundary.map(|(outer, holes)| fine.polygon_frame(outer, holes, frame_margin, size * 1.4));
    let mut contour_scratch = ContourScratch::default();
    let mut pass = 0;
    let loops = loop {
        if let Some(dist) = &frame {
            for (i, &wall) in dist.iter().enumerate() {
                let dv = smin_f32(fine.d1[i], fine.d2[i], smin_k_fine);
                fine.field[i] = smin_f32(dv, wall, frame_k_fine);
            }
        } else {
            fine.resolve_rect_frame(frame_margin, smin_k_fine, frame_k_fine);
        }
        let loops = fine.extract_contours(&mut contour_scratch);
        if pass == 4 {
            break loops;
        }
        let Some(next) =
            fine.divide_openings(&loops, size, min_radius, next_chain, smin_k_fine, &mut rng)
        else {
            break loops;
        };
        next_chain = next;
        pass += 1;
    };
    drop(contour_scratch);
    drop(frame);

    let tolerance = (web * 0.005).min(0.012);
    let gap = web + 2. * tolerance;
    let mut boxes: Vec<Domain2D> = Vec::with_capacity(loops.len());
    let mut out: Vec<Outline> = Vec::with_capacity(loops.len());
    let mut local_scratch: Vec<Vec2> = Vec::with_capacity(64);
    for mut lp in loops {
        let area = poly_area2(&lp);
        if area.abs() < min_area {
            continue;
        }
        if area < 0.0 {
            lp.reverse();
        }

        let smoothed = chaikin_closed(&rdp_closed(&lp, (size * 0.017).min(0.090 * web)), 2);
        if smoothed.len() < 3 {
            continue;
        }
        let (arc_outline, sampled) =
            fit_arc_outline(&smoothed, fit_eps, line_eps, tolerance, &mut local_scratch);
        if arc_outline.len() < 3 || sampled.len() < 3 {
            continue;
        }
        let shape = Aperture::measure(&sampled);
        if !shape.fits(&sampled, size, tolerance) {
            continue;
        }
        // Test the finished outlines, not the centreline radius. AABB
        // rejection keeps the chord checks local, including at the seam.
        let b = bounds(&sampled);
        if periodic_x && b.u_max - b.u_min + 2. * tolerance > 1.2 * fine.wrap_w / TAU {
            continue;
        }
        if boxes.iter().zip(&out).any(|(other, (_, vertices))| {
            if b.v_max + gap < other.v_min || other.v_max + gap < b.v_min {
                return false;
            }
            let dx = 0.5 * (b.u_min + b.u_max - other.u_min - other.u_max);
            let shift = dx - wrap_dx(dx, fine.wrap_w);
            b.u_max + gap >= other.u_min + shift
                && other.u_max + shift + gap >= b.u_min
                && !web_clear(&sampled, vertices, shift, gap)
        }) {
            continue;
        }
        boxes.push(b);
        out.push((arc_outline, sampled));
    }
    out
}

const MAX_FOLIAGE_CELLS: usize = 72_000;
const FOLIAGE_LUT_N: usize = 64;

/// Precomputed `(hw_norm, dhw_ds)` lookup table for the pointed botanical leaf
/// envelope `sin(pi * s^0.78)^0.85` on `s in [0, 1]`, eliminating per-pixel `powf`/`sin`.
struct FoliageLut {
    hw: [f32; FOLIAGE_LUT_N + 1],
    dhw: [f32; FOLIAGE_LUT_N + 1],
}

impl FoliageLut {
    fn new() -> Self {
        let mut hw = [0.0_f32; FOLIAGE_LUT_N + 1];
        let mut dhw = [0.0_f32; FOLIAGE_LUT_N + 1];
        let raw = |s: f64| -> f64 {
            if s <= 0.0 || s >= 1.0 {
                0.0
            } else {
                (PI * s.powf(0.78)).sin().powf(0.85)
            }
        };
        for i in 0..=FOLIAGE_LUT_N {
            let s = i as f64 / FOLIAGE_LUT_N as f64;
            hw[i] = raw(s) as f32;
            let s0 = (s - 0.008).max(1e-4);
            let s1 = (s + 0.008).min(1.0 - 1e-4);
            dhw[i] = ((raw(s1) - raw(s0)) / (s1 - s0)) as f32;
        }
        Self { hw, dhw }
    }

    #[inline]
    fn sample(&self, s: f32) -> (f32, f32) {
        let u = (s * FOLIAGE_LUT_N as f32).clamp(0.0, FOLIAGE_LUT_N as f32);
        let i = (u as usize).min(FOLIAGE_LUT_N - 1);
        let f = u - i as f32;
        (
            self.hw[i] + (self.hw[i + 1] - self.hw[i]) * f,
            self.dhw[i] + (self.dhw[i + 1] - self.dhw[i]) * f,
        )
    }
}

#[derive(Clone, Copy)]
struct FoliageLeaf {
    cx: f32,
    cy: f32,
    len: f32,
    inv_len: f32,
    hw: f32,
    inv_hw: f32,
    cos_t: f32,
    sin_t: f32,
    bend4: f32,
    arch_vp: f32,
    z_order: f64,
}

/// Fast `f32` evaluation of one veined leaf at `(dx, dy)` (zero `powf`, zero `sin`,
/// hardware `f32::sqrt`). Returns `None` when safely outside the leaf's influence band.
#[inline]
#[allow(clippy::too_many_arguments)]
fn eval_foliage_leaf(
    dx: f32,
    dy: f32,
    leaf: &FoliageLeaf,
    lut: &FoliageLut,
    vein_pitch: f32,
    inv_vein_pitch: f32,
    half_rim: f32,
    half_mid: f32,
    half_vein: f32,
    k: f32,
    pad_out: f32,
) -> Option<(bool, f32)> {
    let lx = dx * leaf.cos_t + dy * leaf.sin_t;
    let ly = -dx * leaf.sin_t + dy * leaf.cos_t;
    let half_l = 0.5 * leaf.len;
    if ly < -half_l - pad_out || ly > half_l + pad_out {
        return None;
    }
    let max_x = leaf.hw + 0.25 * leaf.bend4.abs() + pad_out;
    if lx.abs() > max_x {
        return None;
    }

    let s = (ly + half_l) * leaf.inv_len;
    let sc = s.clamp(0.0, 1.0);
    let x_mid = leaf.bend4 * sc * (1.0 - sc);
    let w = lx - x_mid;
    let aw = w.abs();
    let dxm_dy = leaf.bend4 * (1.0 - 2.0 * sc) * leaf.inv_len;

    let d_edge = if s > 0.0 && s < 1.0 {
        let (hw_n, dhw_ds) = lut.sample(s);
        let hw_s = leaf.hw * hw_n;
        let dhw_dy = leaf.hw * dhw_ds * leaf.inv_len;
        let slope = dhw_dy - if w >= 0.0 { dxm_dy } else { -dxm_dy };
        let d_side = (aw - hw_s) / (1.0 + slope * slope).sqrt();
        if d_side < 0.0 {
            d_side
        } else if d_side > pad_out {
            let db2 = lx * lx + (ly + half_l) * (ly + half_l);
            let dt2 = lx * lx + (ly - half_l) * (ly - half_l);
            let d_end2 = db2.min(dt2);
            if d_end2 > pad_out * pad_out {
                return None;
            }
            d_side.min(d_end2.sqrt())
        } else {
            let db2 = lx * lx + (ly + half_l) * (ly + half_l);
            let dt2 = lx * lx + (ly - half_l) * (ly - half_l);
            d_side.min(db2.min(dt2).sqrt())
        }
    } else {
        let ey = if s <= 0.0 { ly + half_l } else { ly - half_l };
        let d2 = lx * lx + ey * ey;
        if d2 > pad_out * pad_out {
            return None;
        }
        d2.sqrt()
    };

    if d_edge >= 0.0 {
        return Some((true, d_edge - half_rim));
    }

    let from_rim = -d_edge - half_rim;
    let from_mid = aw / (1.0 + dxm_dy * dxm_dy).sqrt() - half_mid;

    // Smooth algebraic arch `0.35*u + 0.65*u^2` (matches `u^1.45` with zero `powf`).
    let u_norm = (aw * leaf.inv_hw).min(1.25);
    let arch_term = u_norm * (0.35 + 0.65 * u_norm);
    let phi = s * leaf.len - leaf.arch_vp * arch_term;
    let dphi_dw = -leaf.arch_vp * (0.35 + 1.30 * u_norm) * leaf.inv_hw;
    let q = (phi * inv_vein_pitch).round();
    let vein_dist = (phi - q * vein_pitch).abs() / (1.0 + dphi_dw * dphi_dw).sqrt();
    let from_vein = vein_dist - half_vein;

    let d_pocket = smin_f32(smin_f32(from_rim, from_mid, k), from_vein, k);
    Some((false, d_pocket))
}

/// Overlapping veined-leaf canopy (`LeafVeinStyle::Foliage`) built via back-to-front
/// Painter's-Order SDF compositing on `SdfGrid`, then contoured and fitted to exact DXF arcs.
fn build_foliage_local(
    local: Domain2D,
    boundary: Option<(&[Vec2], &[Vec<Vec2>])>,
    spec: &GridSpec,
    margin: f64,
) -> Vec<Outline> {
    let wrap = spec.wrap_width.filter(|&w| w > 1e-3);
    let periodic_x = wrap.is_some();
    let (x0, x1) = wrap.map_or((local.u_min, local.u_max), |w| (-w * 0.5, w * 0.5));
    let (y0, y1) = (local.v_min, local.v_max);
    let width = x1 - x0;
    let height = y1 - y0;
    let size = spec.size.max(0.4);
    let web = spec.web.max(0.2);
    let irr = spec.irregularity.clamp(0.0, 1.0);
    let eff_w = if periodic_x {
        width
    } else {
        width - 2.0 * margin
    };
    let eff_h = height - 2.0 * margin;
    if eff_w < size * 0.7 || eff_h < size * 0.7 {
        return vec![];
    }

    let mut rng = rng_for(spec.seed.wrapping_add(104_729));
    // Scale vein pitch gently on very large panels so cell density stays crisp and bounded.
    let vein_pitch = (size + web)
        .max((width * height / 1800.0).sqrt())
        .max(width / 128.0)
        .max(height / 192.0);
    let leaf_len = vein_pitch * 6.2;
    let leaf_hw = leaf_len * 0.255;

    let res_fine = (web * 0.28).clamp(0.20, 0.60);
    let mut fine = SdfGrid::new(x0, x1, y0, y1, res_fine, MAX_FOLIAGE_CELLS, periodic_x);
    let min_w = (1.02 * fine.dx.hypot(fine.dy)).max(web * 1.06 + 0.04);
    let rim_w = (web * 1.32).max(min_w);
    let mid_w = (web * 1.18).max(min_w);
    let vein_w = min_w;

    let smin_k_base = (web * 0.45).min(0.40 * size).max(0.22 * web);
    let smin_k = if spec.corner_radius > 1e-4 {
        (smin_k_base + spec.corner_radius * 1.25).min((0.85 * size).max(smin_k_base))
    } else {
        smin_k_base
    } as f32;
    let frame_k = (smin_k * 0.85).max(0.22 * web as f32);

    // Dense staggered leaf lattice covering the panel + overhang padding so zero bare voids appear.
    let step_x_nom = leaf_hw * 1.38;
    let step_y = leaf_len * 0.50;
    let (nx, step_x, start_x) = if periodic_x {
        let cols = (width / step_x_nom).round().max(3.0) as usize;
        (cols, width / cols as f64, x0)
    } else {
        let pad_x = 0.65 * leaf_len;
        let cols = (((width + 2.0 * pad_x) / step_x_nom).ceil().max(2.0)) as usize;
        (cols, step_x_nom, x0 - pad_x)
    };
    let pad_y = 0.65 * leaf_len;
    let ny = (((height + 2.0 * pad_y) / step_y).ceil().max(2.0)) as usize;
    let start_y = y0 - pad_y;

    let mut leaves = Vec::with_capacity(nx * ny);
    for r in 0..ny {
        let stagger = if r % 2 == 1 { 0.5 * step_x } else { 0.0 };
        for c in 0..nx {
            let jx = (rng() - 0.5) * step_x * 0.58 * irr;
            let jy = (rng() - 0.5) * step_y * 0.58 * irr;
            let cx_raw = start_x + c as f64 * step_x + stagger + jx;
            let cx = if periodic_x {
                wrap_x(cx_raw, x0, fine.wrap_w)
            } else {
                cx_raw
            };
            let cy = start_y + r as f64 * step_y + jy;
            let scale = 1.0 + (rng() - 0.5) * 0.30 * irr;
            let len = leaf_len * scale;
            let hw = leaf_hw * scale * (1.0 + (rng() - 0.5) * 0.18 * irr);
            // Natural alternating botanical fan tilt (more uniform when irr -> 0).
            let base_tilt = if (r + c) % 2 == 0 { 0.34 } else { -0.34 };
            let theta = base_tilt + (rng() - 0.5) * 0.88 * irr;
            let (sin_t, cos_t) = theta.sin_cos();
            let bend = (rng() - 0.5) * 0.28 * hw * (0.35 + 0.65 * irr);
            let arch = 1.38 + (rng() - 0.5) * 0.36 * irr;
            let z_order = cy + (rng() - 0.5) * step_y * (0.4 + 1.1 * irr);
            leaves.push(FoliageLeaf {
                cx: cx as f32,
                cy: cy as f32,
                len: len as f32,
                inv_len: (1.0 / len) as f32,
                hw: hw as f32,
                inv_hw: (1.0 / hw.max(1e-4)) as f32,
                cos_t: cos_t as f32,
                sin_t: sin_t as f32,
                bend4: (4.0 * bend) as f32,
                arch_vp: (arch * vein_pitch) as f32,
                z_order,
            });
        }
    }
    leaves.sort_by(|a, b| a.z_order.total_cmp(&b.z_order));

    let lut = FoliageLut::new();
    let vp_f = vein_pitch as f32;
    let inv_vp_f = (1.0 / vein_pitch) as f32;
    let half_rim = (0.5 * rim_w) as f32;
    let half_mid = (0.5 * mid_w) as f32;
    let half_vein = (0.5 * vein_w) as f32;
    let pad_out = half_rim + smin_k + 0.1;

    // Rasterize leaves in back-to-front painter's order into `fine.field`.
    fine.field.fill(-1e4_f32);
    let gnx = fine.nx;
    let gny = fine.ny;
    let dx_g = fine.dx;
    let dy_g = fine.dy;
    let wrap_w = fine.wrap_w;
    let wrap_wf = wrap_w as f32;
    let half_wrap_f = 0.5 * wrap_wf;
    let xs: Vec<f32> = (0..gnx).map(|ix| (x0 + ix as f64 * dx_g) as f32).collect();
    let ys: Vec<f32> = (0..gny).map(|iy| (y0 + iy as f64 * dy_g) as f32).collect();

    for leaf in &leaves {
        // Tight rotated bounding box of the leaf + rim/fillet pad.
        let half_l = 0.5 * leaf.len + pad_out;
        let half_w = leaf.hw + 0.25 * leaf.bend4.abs() + pad_out;
        let rx = (half_w * leaf.cos_t.abs() + half_l * leaf.sin_t.abs()) as f64;
        let ry = (half_w * leaf.sin_t.abs() + half_l * leaf.cos_t.abs()) as f64;
        let lcx = leaf.cx as f64;
        let lcy = leaf.cy as f64;
        if lcy + ry < y0 || lcy - ry > y1 {
            continue;
        }
        if !periodic_x && (lcx + rx < x0 || lcx - rx > x1) {
            continue;
        }
        let iy0 = (((lcy - ry - y0) / dy_g).floor().max(0.0) as usize).min(gny - 1);
        let iy1 = (((lcy + ry - y0) / dy_g).ceil().max(0.0) as usize).min(gny - 1);
        let mut x_spans = [(0usize, 0usize); 2];
        let n_spans = if periodic_x && wrap_w > 0.0 {
            if 2.0 * rx >= wrap_w {
                x_spans[0] = (0, gnx - 1);
                1
            } else {
                let lo = lcx - rx - x0;
                let hi = lcx + rx - x0;
                if lo < 0.0 {
                    x_spans[0] = (0, ((hi / dx_g).ceil().max(0.0) as usize).min(gnx - 1));
                    x_spans[1] = (
                        (((lo + wrap_w) / dx_g).floor().max(0.0) as usize).min(gnx - 1),
                        gnx - 1,
                    );
                    2
                } else if hi > wrap_w {
                    x_spans[0] = (
                        ((lo / dx_g).floor().max(0.0) as usize).min(gnx - 1),
                        gnx - 1,
                    );
                    x_spans[1] = (
                        0,
                        (((hi - wrap_w) / dx_g).ceil().max(0.0) as usize).min(gnx - 1),
                    );
                    2
                } else {
                    x_spans[0] = (
                        ((lo / dx_g).floor().max(0.0) as usize).min(gnx - 1),
                        ((hi / dx_g).ceil().max(0.0) as usize).min(gnx - 1),
                    );
                    1
                }
            }
        } else {
            let ix0 = (((lcx - rx - x0) / dx_g).floor().max(0.0) as usize).min(gnx - 1);
            let ix1 = (((lcx + rx - x0) / dx_g).ceil().max(0.0) as usize).min(gnx - 1);
            x_spans[0] = (ix0, ix1);
            1
        };

        for (offset, &y) in ys[iy0..=iy1].iter().enumerate() {
            let iy = iy0 + offset;
            let dy = y - leaf.cy;
            let row = iy * gnx;
            let field_row = &mut fine.field[row..row + gnx];
            for &(ix0, ix1) in &x_spans[..n_spans] {
                for ix in ix0..=ix1 {
                    let mut dx = xs[ix] - leaf.cx;
                    if periodic_x && wrap_wf > 0.0 {
                        if dx > half_wrap_f {
                            dx -= wrap_wf;
                        } else if dx < -half_wrap_f {
                            dx += wrap_wf;
                        }
                    }
                    if let Some((outside, val)) = eval_foliage_leaf(
                        dx, dy, leaf, &lut, vp_f, inv_vp_f, half_rim, half_mid, half_vein, smin_k,
                        pad_out,
                    ) {
                        if outside {
                            field_row[ix] = smin_f32(field_row[ix], val, smin_k);
                        } else {
                            field_row[ix] = val;
                        }
                    }
                }
            }
        }
    }

    // Apply outer face border / hole boundary frame cleanly with smooth junction fillet.
    let (fit_eps, line_eps) = fit_tolerances(size, web);
    let frame_margin = margin + (fit_eps - 0.06).max(0.0);
    if let Some((outer, holes)) = boundary {
        let wall = fine.polygon_frame(outer, holes, frame_margin, size * 1.4);
        for (f, &w_val) in fine.field.iter_mut().zip(&wall) {
            *f = smin_f32(*f, w_val, frame_k);
        }
    } else {
        let fw = if periodic_x {
            wrap_w
        } else {
            (gnx - 1) as f64 * dx_g
        };
        let fh = (gny - 1) as f64 * dy_g;
        let x_hi = x0 + fw;
        let y_hi = y0 + fh;
        for iy in 0..gny {
            let py = y0 + iy as f64 * dy_g;
            let dy_wall = (py - (y0 + frame_margin)).min((y_hi - frame_margin) - py);
            let row = iy * gnx;
            for ix in 0..gnx {
                let d_frame = if periodic_x {
                    dy_wall
                } else {
                    let px = x0 + ix as f64 * dx_g;
                    let dx_wall = (px - (x0 + frame_margin)).min((x_hi - frame_margin) - px);
                    dx_wall.min(dy_wall)
                } as f32;
                fine.field[row + ix] = smin_f32(fine.field[row + ix], d_frame, frame_k);
            }
        }
    }

    let mut contour_scratch = ContourScratch::default();
    let loops = fine.extract_contours(&mut contour_scratch);
    drop(contour_scratch);

    let min_area = (0.08 * size * size).max(0.28);
    let tolerance = (web * 0.005).min(0.012);
    let gap = web + 2.0 * tolerance;
    let mut boxes: Vec<Domain2D> = Vec::with_capacity(loops.len());
    let mut out: Vec<Outline> = Vec::with_capacity(loops.len());
    let mut local_scratch: Vec<Vec2> = Vec::with_capacity(64);
    for mut lp in loops {
        let area = poly_area2(&lp);
        if area.abs() < min_area {
            continue;
        }
        if area < 0.0 {
            lp.reverse();
        }
        let smoothed = chaikin_closed(&rdp_closed(&lp, (size * 0.017).min(0.090 * web)), 2);
        if smoothed.len() < 3 {
            continue;
        }
        let (arc_outline, sampled) =
            fit_arc_outline(&smoothed, fit_eps, line_eps, tolerance, &mut local_scratch);
        if arc_outline.len() < 3 || sampled.len() < 3 {
            continue;
        }
        if poly_area2(&sampled) < min_area || poly_self_intersects(&sampled) {
            continue;
        }
        let b = bounds(&sampled);
        if periodic_x && b.u_max - b.u_min + 2.0 * tolerance > 1.2 * fine.wrap_w / TAU {
            continue;
        }
        if boxes.iter().zip(&out).any(|(other, (_, vertices))| {
            if b.v_max + gap < other.v_min || other.v_max + gap < b.v_min {
                return false;
            }
            let dx = 0.5 * (b.u_min + b.u_max - other.u_min - other.u_max);
            let shift = dx - wrap_dx(dx, fine.wrap_w);
            b.u_max + gap >= other.u_min + shift
                && other.u_max + shift + gap >= b.u_min
                && !web_clear(&sampled, vertices, shift, gap)
        }) {
            continue;
        }
        boxes.push(b);
        out.push((arc_outline, sampled));
    }
    out
}

const MAX_PALM_TILE_CELLS: usize = 20_000;

/// Smooth organic S-waved flat-top hexagon SDF (`> 0` inside inset tile, `< 0` outside).
/// Each edge is displaced by an odd sine wave `amp * sin(pi * u)` (`u in [-1, 1]`),
/// so across every shared edge in the 3-colored hex tiling (`0° / +120° / -120°`),
/// both neighboring tiles trace the exact same world curve with uniform `>= web` border wall.
#[inline]
fn palm_organic_hex_sdf(x: f32, y: f32, r_hex: f32, hw_hex: f32, k_hex: f32) -> f32 {
    const SQRT3_HALF: f32 = 0.866_025_4;
    const NORMALS: [(f32, f32); 6] = [
        (0.0, 1.0),
        (SQRT3_HALF, 0.5),
        (SQRT3_HALF, -0.5),
        (0.0, -1.0),
        (-SQRT3_HALF, -0.5),
        (-SQRT3_HALF, 0.5),
    ];
    let r_ap = r_hex * SQRT3_HALF;
    let inv_half_edge = 2.0 / r_hex;
    let amp = 0.055 * r_hex;
    let pi_f = std::f32::consts::PI;
    let slope_scale = amp * pi_f * inv_half_edge;

    let mut d = 1e6_f32;
    for (idx, &(nx, ny)) in NORMALS.iter().enumerate() {
        let tx = -ny;
        let ty = nx;
        let dn = x * nx + y * ny;
        let s = x * tx + y * ty;
        let u = (s * inv_half_edge).clamp(-1.0, 1.0);
        let (su, cu) = (pi_f * u).sin_cos();
        let wave = amp * su;
        let dwave_ds = slope_scale * cu;
        let d_edge = (r_ap + wave - dn) / (1.0 + dwave_ds * dwave_ds).sqrt() - hw_hex;
        d = if idx == 0 {
            d_edge
        } else {
            smin_f32(d, d_edge, k_hex)
        };
    }
    d
}

/// Evaluate one canonical Palm-Fan hex motif (main fan pointing DOWN `-Y`, off-center
/// smiling crescent eye hub at `+0.26*R`, 10 curving front rays + 3 broad back pockets).
#[inline]
fn eval_palm_tile_sdf(
    x: f32,
    y: f32,
    r_hex: f32,
    hw_hex: f32,
    hw_spoke: f32,
    collar_pad: f32,
    k_fillet: f32,
) -> f32 {
    let pi_f = std::f32::consts::PI;
    let tau_f = std::f32::consts::TAU;
    let d_hex = palm_organic_hex_sdf(x, y, r_hex, hw_hex, hw_hex * 2.2);
    if d_hex < -k_fillet * 2.0 {
        return d_hex;
    }

    let hy = 0.26 * r_hex;
    let dx = x;
    let dy = y - hy;
    let r = (dx * dx + dy * dy).sqrt();

    // 1. Off-center smiling crescent eye cutout facing UP inside the solid hub.
    let r_eo = 0.195 * r_hex;
    let r_ei = 0.165 * r_hex;
    let c_out_y = hy - 0.01 * r_hex;
    let c_in_y = hy + 0.095 * r_hex;
    let dist_out = (dx * dx + (y - c_out_y) * (y - c_out_y)).sqrt();
    let dist_in = (dx * dx + (y - c_in_y) * (y - c_in_y)).sqrt();
    let d_eye_out = r_eo - dist_out;
    let d_eye_in = dist_in - r_ei;
    let k_eye = (0.35 * (2.0 * hw_spoke)).max(0.035 * r_hex);
    let d_eye = smin_f32(d_eye_out, d_eye_in, k_eye);

    // 2. Solid collar around crescent eye (`>= web` clearance).
    let d_collar = dist_out - (r_eo + collar_pad);

    // 3. Gracefully sweeping radiating palm spokes (denser in front 220°, broader in back 140°).
    let ang = dy.atan2(dx);
    let rel = (ang + 1.5 * pi_f).rem_euclid(tau_f) - pi_f;
    let r_start = r_eo + collar_pad * 0.95;
    let inv_span = 1.0 / (1.05 * r_hex);
    let r_norm = ((r - r_start) * inv_span).max(0.0);
    // Smooth algebraic bend curve `r_norm * sqrt(r_norm)` (~ `r_norm^1.5`, zero `powf`).
    let rn_sqrt = r_norm.sqrt();
    let rn_bend = r_norm * rn_sqrt;
    let drn_bend = 1.5 * rn_sqrt * inv_span;

    const BEND_AMP: f32 = 0.52;
    let (s_rel, c_rel) = rel.sin_cos();
    let bend = BEND_AMP * s_rel * rn_bend;
    let u_rel = rel - bend;

    const C_WARP: f32 = 0.44;
    let (su_rel, cu_rel) = u_rel.sin_cos();
    let u_warped = u_rel + C_WARP * su_rel;
    let du_drel = 1.0 + C_WARP * cu_rel;

    const N_RAYS: f32 = 13.0;
    let sector = tau_f / N_RAYS;
    let spoke_idx = (u_warped / sector - 0.5).round() + 0.5;
    let ang_to_spoke = (u_warped - spoke_idx * sector).abs();

    let dbend_dr = BEND_AMP * s_rel * drn_bend;
    let dbend_drel = BEND_AMP * c_rel * rn_bend;
    let du_dtheta = du_drel * (1.0 - dbend_drel);
    let du_dr = -du_drel * dbend_dr;
    let grad_mag = ((du_dtheta / r.max(1e-3)).powi(2) + du_dr * du_dr).sqrt();
    let d_spoke = ang_to_spoke / grad_mag.max(1e-6) - hw_spoke;

    let d_rays = smin_f32(smin_f32(d_hex, d_collar, k_fillet), d_spoke, k_fillet);
    d_eye.max(d_rays)
}

/// Build the ~14 exact DXF-arc pockets of ONE canonical Palm-Fan hex tile centered at `(0, 0)`.
fn build_palm_tile(r_hex: f64, size: f64, web: f64, corner_radius: f64) -> Vec<Outline> {
    let extent = 1.12 * r_hex;
    let target_res = (web * 0.16).clamp(0.10, 0.35);
    let mut tile = SdfGrid::new(
        -extent,
        extent,
        -extent,
        extent,
        target_res,
        MAX_PALM_TILE_CELLS,
        false,
    );
    let cell_diag = tile.dx.hypot(tile.dy);
    let hw_hex = (0.5 * web + 0.45 * cell_diag + 0.03) as f32;
    let hw_spoke = (0.5 * web + 0.35 * cell_diag + 0.03) as f32;
    let collar_pad = (web * 1.08 + 0.35 * cell_diag + 0.03) as f32;
    let k_fillet = (web * 0.72 + (corner_radius.max(0.0) * 1.1).min(0.65 * size.max(0.4))) as f32;
    let r_f = r_hex as f32;

    let nx = tile.nx;
    let ny = tile.ny;
    for iy in 0..ny {
        let y = tile.ys[iy];
        let row = iy * nx;
        for ix in 0..nx {
            let x = tile.xs[ix];
            tile.field[row + ix] =
                eval_palm_tile_sdf(x, y, r_f, hw_hex, hw_spoke, collar_pad, k_fillet);
        }
    }

    let mut scratch = ContourScratch::default();
    let loops = tile.extract_contours(&mut scratch);
    drop(scratch);

    let (fit_eps, line_eps) = fit_tolerances(size, web);
    let tolerance = (web * 0.005).min(0.012);
    let min_area = (0.04 * size * size).max(0.20);
    let gap = web + 2.0 * tolerance;
    let mut boxes: Vec<Domain2D> = Vec::with_capacity(loops.len());
    let mut out: Vec<Outline> = Vec::with_capacity(loops.len());
    let mut local_scratch: Vec<Vec2> = Vec::with_capacity(64);
    for mut lp in loops {
        let area = poly_area2(&lp);
        if area.abs() < min_area {
            continue;
        }
        if area < 0.0 {
            lp.reverse();
        }
        let smoothed = chaikin_closed(&rdp_closed(&lp, (size * 0.015).min(0.085 * web)), 2);
        if smoothed.len() < 3 {
            continue;
        }
        let (arc_outline, sampled) =
            fit_arc_outline(&smoothed, fit_eps, line_eps, tolerance, &mut local_scratch);
        if arc_outline.len() < 3 || sampled.len() < 3 {
            continue;
        }
        if poly_area2(&sampled) < min_area || poly_self_intersects(&sampled) {
            continue;
        }
        let b = bounds(&sampled);
        if boxes.iter().zip(&out).any(|(other, (_, vertices))| {
            b.v_max + gap >= other.v_min
                && other.v_max + gap >= b.v_min
                && b.u_max + gap >= other.u_min
                && other.u_max + gap >= b.u_min
                && !web_clear(&sampled, vertices, 0.0, gap)
        }) {
            continue;
        }
        boxes.push(b);
        out.push((arc_outline, sampled));
    }
    out
}

/// 3-way 120°-rotated Palm-Fan hexagonal tiling (`LeafVeinStyle::Palm`): computes ONE
/// canonical organic-hex fan tile and stamps its 3 rotations (`0°`, `+120°`, `-120°`)
/// across the 3-colored flat-top hexagonal lattice, then clips cleanly to boundary & margin.
fn build_palm_local(
    local: Domain2D,
    boundary: Option<(&[Vec2], &[Vec<Vec2>])>,
    spec: &GridSpec,
    margin: f64,
) -> Vec<CellCandidate> {
    let wrap = spec.wrap_width.filter(|&w| w > 1e-3);
    let periodic_x = wrap.is_some();
    let (x0, x1) = wrap.map_or((local.u_min, local.u_max), |w| (-w * 0.5, w * 0.5));
    let (y0, y1) = (local.v_min, local.v_max);
    let width = x1 - x0;
    let height = y1 - y0;
    let size = spec.size.max(0.4);
    let web = spec.web.max(0.2);
    let eff_w = if periodic_x {
        width
    } else {
        width - 2.0 * margin
    };
    let eff_h = height - 2.0 * margin;
    if eff_w < size * 0.7 || eff_h < size * 0.7 {
        return vec![];
    }

    let r_nom = 2.6 * size + 3.2 * web;
    let (r_hex, wrap_cols) = if let Some(w) = wrap {
        let cols = (w / (3.0 * r_nom)).round().max(1.0) as i32;
        (w / (3.0 * cols as f64), cols)
    } else {
        (r_nom, 0)
    };
    let canonical = build_palm_tile(r_hex, size, web, spec.corner_radius);
    if canonical.is_empty() {
        return vec![];
    }

    // Precompute the 3 rotations (0°, +120°, -120°) with cached local bounding boxes.
    let angles = [0.0_f64, TAU / 3.0, -TAU / 3.0];
    let templates: Vec<Vec<(Outline, Domain2D)>> = angles
        .iter()
        .map(|&ang| {
            canonical
                .iter()
                .map(|(arc, verts)| {
                    let rot_arc: Vec<(Vec2, f64)> = arc
                        .iter()
                        .map(|&(p, b)| (if ang == 0.0 { p } else { rot2(p, ang) }, b))
                        .collect();
                    let rot_verts: Vec<Vec2> = verts
                        .iter()
                        .map(|&p| if ang == 0.0 { p } else { rot2(p, ang) })
                        .collect();
                    let bb = bounds(&rot_verts);
                    ((rot_arc, rot_verts), bb)
                })
                .collect()
        })
        .collect();

    let sq3 = 3.0_f64.sqrt();
    let pad = 1.15 * r_hex;
    let (q_min, q_max) = if periodic_x {
        (0, 2 * wrap_cols - 1)
    } else {
        (
            ((x0 - pad) / (1.5 * r_hex)).floor() as i32,
            ((x1 + pad) / (1.5 * r_hex)).ceil() as i32,
        )
    };

    let mut stamped = Vec::new();
    let max_cyl_span = wrap.map_or(f64::INFINITY, |w| 1.2 * w / TAU);
    for q in q_min..=q_max {
        let cx_raw = 1.5 * r_hex * q as f64;
        let cx = if let Some(w) = wrap {
            wrap_x(cx_raw, -w * 0.5, w)
        } else {
            cx_raw
        };
        let r_min = ((y0 - pad) / (sq3 * r_hex) - 0.5 * q as f64).floor() as i32;
        let r_max = ((y1 + pad) / (sq3 * r_hex) - 0.5 * q as f64).ceil() as i32;
        for r in r_min..=r_max {
            let cy = sq3 * r_hex * (r as f64 + 0.5 * q as f64);
            let color = (q - r).rem_euclid(3) as usize;
            for ((arc, verts), bb) in &templates[color] {
                if cy + bb.v_max < y0 + margin - 1e-3 || cy + bb.v_min > y1 - margin + 1e-3 {
                    continue;
                }
                let mut ox = cx;
                if let Some(w) = wrap {
                    let mid_x = ox + 0.5 * (bb.u_min + bb.u_max);
                    if mid_x < -w * 0.5 {
                        ox += w;
                    } else if mid_x >= w * 0.5 {
                        ox -= w;
                    }
                    if bb.u_max - bb.u_min > max_cyl_span {
                        continue;
                    }
                } else if ox + bb.u_max < x0 + margin - 1e-3 || ox + bb.u_min > x1 - margin + 1e-3 {
                    continue;
                }
                let shifted_arc: Vec<(Vec2, f64)> = arc
                    .iter()
                    .map(|&(p, b)| ([p[0] + ox, p[1] + cy], b))
                    .collect();
                let shifted_verts: Vec<Vec2> =
                    verts.iter().map(|&p| [p[0] + ox, p[1] + cy]).collect();
                stamped.push(candidate_from_outline(shifted_arc, shifted_verts, size));
            }
        }
    }

    if stamped.is_empty() {
        return vec![];
    }
    let rect = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
    let (outer, holes) = boundary.unwrap_or((&rect, &[]));
    let local_spec = GridSpec {
        angle_deg: 0.0,
        ..*spec
    };
    clip::clip_cells_to_boundary(stamped, outer, holes, &local_spec, margin, periodic_x)
}

fn candidate_from_outline(
    arc_outline: Vec<(Vec2, f64)>,
    vertices: Vec<Vec2>,
    size: f64,
) -> CellCandidate {
    let center = centroid(&vertices);
    let outer_radius = radius_sq(&vertices, center).sqrt();
    CellCandidate {
        kind: CellKind::FreePoly,
        center,
        diameter: size,
        outer_radius,
        vertices,
        arc_outline,
        ..Default::default()
    }
}

/// Generate leaf-vein cells inside a rectangular (or periodic cylindrical) domain.
pub(super) fn generate(domain: Domain2D, spec: &GridSpec, margin: f64) -> Vec<CellCandidate> {
    generate_with_boundary(domain, None, spec, margin)
}

fn fit_tolerances(size: f64, web: f64) -> (f64, f64) {
    let fit_eps = (0.032 * size).clamp(0.08, 0.40).min(0.14 * web);
    let line_eps = fit_eps * 0.90;
    (fit_eps, line_eps)
}

fn poly_self_intersects(poly: &[Vec2]) -> bool {
    let n = poly.len();
    if n < 4 {
        return false;
    }
    let orient =
        |a: Vec2, b: Vec2, c: Vec2| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    for i in 0..n {
        let a = poly[i];
        let b = poly[(i + 1) % n];
        for j in (i + 2)..n {
            if i == 0 && j + 1 == n {
                continue;
            }
            let c = poly[j];
            let d = poly[(j + 1) % n];
            if a[0].max(b[0]) < c[0].min(d[0])
                || c[0].max(d[0]) < a[0].min(b[0])
                || a[1].max(b[1]) < c[1].min(d[1])
                || c[1].max(d[1]) < a[1].min(b[1])
            {
                continue;
            }
            if orient(a, b, c) * orient(a, b, d) <= 0.0 && orient(c, d, a) * orient(c, d, b) <= 0.0
            {
                return true;
            }
        }
    }
    false
}

fn fit_poly_outline(pts: &[Vec2], eps: f64) -> Vec<Vec2> {
    let n = pts.len();
    if n < 3 {
        return vec![];
    }
    let mut best_k = 0usize;
    let mut best_dot = 2.0_f64;
    for i in 0..n {
        let a = pts[(i + n - 1) % n];
        let b = pts[i];
        let c = pts[(i + 1) % n];
        let ux = b[0] - a[0];
        let uy = b[1] - a[1];
        let vx = c[0] - b[0];
        let vy = c[1] - b[1];
        let denom = ((ux * ux + uy * uy) * (vx * vx + vy * vy)).sqrt();
        if denom > 1e-12 {
            let dot = ((ux * vx + uy * vy) / denom).clamp(-1.0, 1.0);
            if dot < best_dot {
                best_dot = dot;
                best_k = i;
            }
        }
    }
    let mut rot = Vec::with_capacity(n);
    rot.extend_from_slice(&pts[best_k..]);
    rot.extend_from_slice(&pts[..best_k]);

    let mut poly: Vec<Vec2> = Vec::with_capacity(12);
    let mut cur = 0usize;
    while cur < n {
        let hi = if cur == 0 {
            n.saturating_sub(2)
        } else if poly.len() == 1 {
            n.saturating_sub(1)
        } else {
            n
        };
        let mut line_end = cur + 1;
        if cur + 2 <= hi && test_line_between(&rot, cur, cur + 2, eps) {
            line_end = cur + 2;
            let mut step = 2usize;
            while line_end + step <= hi && test_line_between(&rot, cur, line_end + step, eps) {
                line_end += step;
                step *= 2;
            }
            let mut lo = line_end;
            let mut upper = (line_end + step).min(hi + 1);
            while lo + 1 < upper {
                let mid = lo + (upper - lo) / 2;
                if test_line_between(&rot, cur, mid, eps) {
                    lo = mid;
                } else {
                    upper = mid;
                }
            }
            line_end = lo;
        }
        poly.push(rot[cur]);
        cur = line_end;
    }

    let mut clean: Vec<Vec2> = Vec::with_capacity(poly.len());
    for pt in poly {
        if let Some(last) = clean.last_mut()
            && dist_sq2(*last, pt) < 0.035 * 0.035
        {
            *last = [0.5 * (last[0] + pt[0]), 0.5 * (last[1] + pt[1])];
            continue;
        }
        clean.push(pt);
    }
    if clean.len() >= 2 && dist_sq2(*clean.last().unwrap(), clean[0]) < 0.035 * 0.035 {
        let last_pt = clean.pop().unwrap();
        clean[0] = [
            0.5 * (clean[0][0] + last_pt[0]),
            0.5 * (clean[0][1] + last_pt[1]),
        ];
    }
    clean
}

/// Convert LeafVein cells into compact straight-sided polygons for spherical
/// extrusions so side walls are planar (analytic Plane∩Sphere circles instead
/// of 4th-degree Cylinder∩Sphere NURBS SSI).
pub fn simplify_for_sphere(cells: &mut [CellCandidate], size: f64, web: f64) {
    let size = size.max(0.4);
    let web = web.max(0.2);
    let base_eps = (0.045 * size).clamp(0.12, 0.45).min(0.18 * web);
    for cell in cells {
        if cell.vertices.len() < 3 {
            continue;
        }
        let orig_area = poly_area2(&cell.vertices).abs();
        let mut chosen = None;
        for scale in [1.0, 0.5, 0.25] {
            let poly = fit_poly_outline(&cell.vertices, base_eps * scale);
            if poly.len() >= 3
                && poly_area2(&poly).abs() >= 0.5 * orig_area
                && !poly_self_intersects(&poly)
            {
                chosen = Some(poly);
                break;
            }
        }
        if let Some(mut poly) = chosen {
            if poly_area2(&poly) < 0.0 {
                poly.reverse();
            }
            let center = centroid(&poly);
            cell.outer_radius = radius_sq(&poly, center).sqrt();
            cell.center = center;
            cell.vertices = poly;
            cell.arc_outline.clear();
        }
    }
}

/// Re-fit a clipped LeafVein boundary polygon into compact DXF arcs and lines
/// so clipped border cells don't emit dense tessellated polylines.
pub(super) fn refit_clipped(poly: &[Vec2], size: f64, web: f64) -> Vec<(Vec2, f64)> {
    let size = size.max(0.4);
    let web = web.max(0.2);
    let (fit_eps, line_eps) = fit_tolerances(size, web);
    let tolerance = (web * 0.005).min(0.012);
    let mut local = Vec::with_capacity(64);
    let (outline, _) = fit_arc_outline(poly, fit_eps, line_eps, tolerance, &mut local);
    if outline.len() >= 3 { outline } else { vec![] }
}

/// Generate leaf-vein cells whose organic SDF frame directly conforms to an
/// arbitrary outer polygon and interior holes (planar faces with curves or bolt holes).
pub fn generate_bounded(
    domain: Domain2D,
    outer: &[Vec2],
    holes: &[Vec<Vec2>],
    spec: &GridSpec,
    margin: f64,
) -> Vec<CellCandidate> {
    let bound = if outer.len() >= 3 {
        Some((outer, holes))
    } else {
        None
    };
    generate_with_boundary(domain, bound, spec, margin)
}

fn generate_with_boundary(
    domain: Domain2D,
    boundary: Option<(&[Vec2], &[Vec<Vec2>])>,
    spec: &GridSpec,
    margin: f64,
) -> Vec<CellCandidate> {
    let wrap = spec.wrap_width.filter(|&w| w > 1e-3);
    // Align default growth along the face's longer dimension on non-wrapped faces
    // so veins ALWAYS flow lengthwise even when SolidCraft's face U-axis is longer than V.
    let base_dom = boundary.map(|(o, _)| bounds(o)).unwrap_or(domain);
    let auto_turn = if wrap.is_none()
        && (base_dom.u_max - base_dom.u_min) > (base_dom.v_max - base_dom.v_min) * 1.15
    {
        -PI * 0.5
    } else {
        0.0
    };
    let angle = if wrap.is_some() {
        0.0
    } else {
        radians(spec.angle_deg) + auto_turn
    };
    let center = [
        if wrap.is_some() {
            0.0
        } else {
            (base_dom.u_min + base_dom.u_max) * 0.5
        },
        (base_dom.v_min + base_dom.v_max) * 0.5,
    ];

    let to_local = |p: Vec2| -> Vec2 {
        let d = sub2(p, center);
        if angle.abs() < 1e-6 {
            d
        } else {
            rot2(d, -angle)
        }
    };
    let from_local = |p: Vec2| -> Vec2 {
        let r = if angle.abs() < 1e-6 {
            p
        } else {
            rot2(p, angle)
        };
        add2(center, r)
    };

    let (local_outer, local_holes, local_dom) = if let Some((outer, holes)) = boundary {
        let lo: Vec<Vec2> = outer.iter().copied().map(to_local).collect();
        let lh: Vec<Vec<Vec2>> = holes
            .iter()
            .map(|h| h.iter().copied().map(to_local).collect())
            .collect();
        let b = bounds(&lo);
        (Some(lo), lh, b)
    } else {
        let Domain2D {
            u_min,
            u_max,
            v_min,
            v_max,
        } = domain;
        let corners = [
            [u_min, v_min],
            [u_max, v_min],
            [u_max, v_max],
            [u_min, v_max],
        ]
        .map(to_local);
        let border = (wrap.is_none() && angle.sin().abs() > 1e-6 && angle.cos().abs() > 1e-6)
            .then(|| corners.to_vec());
        (border, vec![], bounds(&corners))
    };

    let bound_ref = local_outer.as_deref().map(|o| (o, local_holes.as_slice()));
    // Classify before rotating the growth axis. Area also handles CAD
    // edges split into collinear segments and slightly rounded corners.
    let box_area = (base_dom.u_max - base_dom.u_min) * (base_dom.v_max - base_dom.v_min);
    let layout = if wrap.is_some() {
        Layout::Wrapped
    } else if boundary.is_none_or(|(outer, _)| poly_area2(outer).abs() >= 0.98 * box_area) {
        Layout::Panel
    } else {
        Layout::Contour
    };
    if spec.leaf_vein_style == LeafVeinStyle::Palm {
        let mut cells = build_palm_local(local_dom, bound_ref, spec, margin);
        let need_xform = angle.abs() >= 1e-6 || center != [0.0; 2];
        if need_xform {
            for cell in &mut cells {
                for (p, _) in &mut cell.arc_outline {
                    *p = from_local(*p);
                }
                for p in &mut cell.vertices {
                    *p = from_local(*p);
                }
                cell.center = from_local(cell.center);
            }
        }
        return cells;
    }
    let raw = if spec.leaf_vein_style == LeafVeinStyle::Foliage {
        build_foliage_local(local_dom, bound_ref, spec, margin)
    } else {
        build_leaf_veins_local(local_dom, layout, bound_ref, spec, margin)
    };

    let need_xform = angle.abs() >= 1e-6 || center != [0.0; 2];
    raw.into_iter()
        .map(|(mut arc_outline, mut vertices)| {
            if need_xform {
                for (p, _) in &mut arc_outline {
                    *p = from_local(*p);
                }
                for p in &mut vertices {
                    *p = from_local(*p);
                }
            }
            candidate_from_outline(arc_outline, vertices, spec.size)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sketch;

    fn rect_domain(w: f64, h: f64) -> Domain2D {
        Domain2D {
            u_min: 0.0,
            u_max: w,
            v_min: 0.0,
            v_max: h,
        }
    }

    #[test]
    fn vein_network_is_closed_and_has_one_tapered_root() {
        let (w, h) = (12., 20.);
        for (layout, seed) in [Layout::Panel, Layout::Contour, Layout::Wrapped]
            .into_iter()
            .flat_map(|layout| (0..16).map(move |seed| (layout, seed)))
        {
            let wrap = layout == Layout::Wrapped;
            let period = if wrap { w } else { 0. };
            let irr = (seed % 3) as f64 * 0.5;
            let veins = Veins::new(w, h, layout, irr).grow(&mut rng_for(seed), |_| true);
            let curves: Vec<_> = veins.chunk_by(|a, b| a.chain == b.chain).collect();
            assert_eq!(
                curves
                    .iter()
                    .filter(|c| c[0].ay == 0. && c[0].ra > 1.)
                    .count(),
                1
            );
            let trunk = curves[0];
            assert!(trunk[0].ra > 2. * trunk.last().unwrap().rb);
            assert!(curves.iter().any(|c| (0.68..1.25).contains(&c[0].ra)));
            assert!(curves.iter().any(|c| c[0].ra < 0.62));
            let mut forks = 0;
            let mut joins = 0;
            let heading = |s: &Seg| (layout.transverse_scale() * (s.bx - s.ax)).atan2(s.by - s.ay);
            for curve in curves {
                // No growth step can run back down the panel.
                for s in curve {
                    assert!(s.by > s.ay && s.ra >= s.rb && s.rb >= 0.5);
                }
                let first = curve[0];
                if first.ay > 0. {
                    let parent = veins
                        .iter()
                        .find(|s| {
                            s.chain < first.chain
                                && s.ay == first.ay
                                && wrap_dx(s.ax - first.ax, period).abs() < 1e-8
                        })
                        .expect("a fork must start on an older vein");
                    let angle = (heading(&first) - heading(parent)).abs().to_degrees();
                    assert!(
                        (26.0..70.0).contains(&angle),
                        "seed {seed}: {angle} degree fork"
                    );
                    forks += 1;
                }
                let last = curve.last().unwrap();
                if last.by >= h - 1e-8 || (!wrap && last.bx.min(w - last.bx) < 1e-8) {
                    continue;
                }
                // Interior ends must meet the older segment itself, including
                // across the seam. A near miss hidden by web thickness fails.
                assert!(
                    veins.iter().any(|s| {
                        if s.chain >= last.chain || last.by < s.ay - 1e-8 || last.by > s.by + 1e-8 {
                            return false;
                        }
                        let t = (last.by - s.ay) / (s.by - s.ay);
                        let x = s.ax + (s.bx - s.ax) * t;
                        wrap_dx(x - last.bx, period).abs() < 1e-7
                            && (heading(s) - heading(last)).abs().to_degrees() < 82.
                    }),
                    "seed {seed}: vein {} has a free end or joins against the flow",
                    last.chain
                );
                joins += 1;
            }
            assert!(
                forks > 30 && joins > 20,
                "seed {seed}: {forks} forks, {joins} joins"
            );
        }
    }

    #[test]
    fn rounded_cuts_keep_web_and_size_variation() {
        for (w, h, seed, size, web, wrap) in [
            (40., 80., 0, 6., 1.5, false),
            (50., 100., 7, 7., 1.1, false),
            (80., 50., 11, 6., 2.0, false),
            (TAU * 16., 32., 12, 7., 1.5, true),
        ] {
            let spec = GridSpec {
                shape: CellShape::LeafVein,
                size,
                web,
                seed,
                irregularity: 0.7,
                wrap_width: wrap.then_some(w),
                ..Default::default()
            };
            let cells = generate(rect_domain(w, h), &spec, 1.5);
            assert!(cells.len() >= 15);
            let mut areas = Vec::new();
            for (i, cell) in cells.iter().enumerate() {
                let p = &cell.vertices;
                let area = poly_area2(p).abs();
                assert!((0.15 * size * size..=1.95 * size * size).contains(&area));
                areas.push(area);
                // Independent caliper sweep, including non-axis-aligned slits.
                let (mut shortest, mut longest) = (f64::INFINITY, 0.0_f64);
                for step in 0..180 {
                    let a = PI * step as f64 / 180.;
                    let dir = [a.cos(), a.sin()];
                    let (lo, hi) = p
                        .iter()
                        .map(|&v| dot2(v, dir))
                        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
                            (lo.min(v), hi.max(v))
                        });
                    shortest = shortest.min(hi - lo);
                    longest = longest.max(hi - lo);
                }
                assert!(longest <= 4.8 * shortest && longest <= 2.65 * size);
                for other in &cells[..i] {
                    let delta = sub2(cell.center, other.center);
                    let dx = wrap_dx(delta[0], spec.wrap_width.unwrap_or(0.));
                    if dx.hypot(delta[1]) > cell.outer_radius + other.outer_radius + web + 0.1 {
                        continue;
                    }
                    let shift = [delta[0] - dx, 0.];
                    let gap = web + 2. * (web * 0.005).min(0.012);
                    for &v in p {
                        assert!(!poly_edge_within_dist2(
                            &other.vertices,
                            sub2(v, shift),
                            gap
                        ));
                    }
                    for &v in &other.vertices {
                        assert!(!poly_edge_within_dist2(p, add2(v, shift), gap));
                    }
                }
            }
            areas.sort_by(f64::total_cmp);
            assert!(areas[areas.len() * 3 / 4] > 1.5 * areas[areas.len() / 4]);
        }
    }

    #[test]
    fn web_check_follows_the_arc_between_its_endpoints() {
        // The chord clears the neighbour by two mm, the arc only by one.
        let mut arc = Vec::new();
        sample_arc([-2., 0.], [2., 0.], 0.5, 0.005, &mut arc);
        arc.push([2., 0.]);
        let neighbour = [[-1., -2.], [1., -2.], [0., -3.]];
        assert!(!web_clear(&arc, &neighbour, 0., 1.5));
        assert!(web_clear(&arc, &neighbour, 0., 0.99));
        assert!(web_clear(&arc, &neighbour, 10., 1.5));
    }

    #[test]
    fn narrow_panel_openings_follow_the_outward_sweep() {
        let dom = rect_domain(40., 80.);
        let outer = [[0., 0.], [40., 0.], [40., 80.], [0., 80.]];
        for seed in [0, 1, 7, 42] {
            let spec = GridSpec {
                shape: CellShape::LeafVein,
                size: 6.,
                web: 1.5,
                irregularity: 0.7,
                seed,
                ..Default::default()
            };
            let raw = generate_bounded(dom, &outer, &[], &spec, 1.5);
            let cells = clip_cells_to_boundary(raw, &outer, &[], &spec, 1.5, false);
            // XY covariance gives the tilt of each finished aperture. Most
            // should lean left on the left half, right on the right half.
            // Allow local exceptions where the midrib crosses the centre.
            let outward = cells
                .iter()
                .filter(|cell| {
                    let p = &cell.vertices;
                    let n = p.len() as f64;
                    let x = p.iter().map(|v| v[0]).sum::<f64>() / n;
                    let y = p.iter().map(|v| v[1]).sum::<f64>() / n;
                    let xy = p.iter().map(|v| (v[0] - x) * (v[1] - y)).sum::<f64>();
                    (x - 20.) * xy > 0.
                })
                .count();
            assert!(
                cells.len() >= 25 && outward * 5 >= cells.len() * 4,
                "seed {seed}: {outward}/{} openings lean outwards",
                cells.len()
            );
        }
    }

    #[test]
    fn leaf_vein_rectangular_produces_valid_dxf_arcs_and_respects_margin() {
        let dom = rect_domain(120.0, 200.0);
        let spec = GridSpec {
            shape: CellShape::LeafVein,
            size: 9.0,
            web: 1.6,
            seed: 42,
            irregularity: 0.7,
            ..Default::default()
        };
        let margin = 3.2;
        let cells = generate(dom, &spec, margin);
        assert!(
            cells.len() >= 50 && cells.len() <= 320,
            "unexpected cell count: {}",
            cells.len()
        );
        let cells2 = generate(dom, &spec, margin);
        assert_eq!(cells.len(), cells2.len());
        for (a, b) in cells.iter().zip(&cells2) {
            assert_eq!(a.arc_outline, b.arc_outline);
        }

        for cell in &cells {
            assert!(cell.arc_outline.len() >= 3);
            assert!(cell.vertices.len() >= 3);
            for &(p, b) in &cell.arc_outline {
                assert!(p[0].is_finite() && p[1].is_finite() && b.is_finite());
                assert!(b.abs() < 1.5, "excessive bulge {b}");
                assert!(
                    p[0] >= dom.u_min + margin - 0.35
                        && p[0] <= dom.u_max - margin + 0.35
                        && p[1] >= dom.v_min + margin - 0.35
                        && p[1] <= dom.v_max - margin + 0.35,
                    "point {p:?} outside margin"
                );
            }
        }

        let chunks = sketch::plan(cells);
        assert!(!chunks.is_empty());
    }

    #[test]
    fn leaf_vein_bounded_respects_circle_and_bolt_hole() {
        let r_outer = 55.0;
        let r_hole = 14.0;
        let outer: Vec<Vec2> = (0..64)
            .map(|i| {
                let a = i as f64 * TAU / 64.0;
                [r_outer * a.cos(), r_outer * a.sin()]
            })
            .collect();
        let hole: Vec<Vec2> = (0..32)
            .map(|i| {
                let a = i as f64 * TAU / 32.0;
                [r_hole * a.cos(), r_hole * a.sin()]
            })
            .collect();
        let dom = bounds(&outer);
        let margin = 2.5;
        let spec = GridSpec {
            shape: CellShape::LeafVein,
            size: 8.0,
            web: 1.5,
            seed: 7,
            irregularity: 0.7,
            ..Default::default()
        };
        let raw = generate_bounded(dom, &outer, std::slice::from_ref(&hole), &spec, margin);
        assert!(raw.len() >= 25, "expected >= 25 cells, got {}", raw.len());
        for cell in &raw {
            assert!(!cell.arc_outline.is_empty());
            for &p in &cell.vertices {
                let d = p[0].hypot(p[1]);
                assert!(
                    d <= r_outer - margin + 0.45,
                    "vertex radius {d} exceeds outer margin"
                );
                assert!(
                    d >= r_hole + margin - 0.45,
                    "vertex radius {d} violates hole margin"
                );
            }
        }
        let kept = clip_cells_to_boundary(raw.clone(), &outer, &[hole], &spec, margin, false);
        assert!(kept.len() >= raw.len() * 3 / 4);
        assert!(kept.iter().any(|c| !c.arc_outline.is_empty()));
    }

    #[test]
    fn leaf_vein_cylinder_wrap_is_periodic_and_clean() {
        let w = 160.0;
        let dom = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: -50.0,
            v_max: 50.0,
        };
        let spec = GridSpec {
            shape: CellShape::LeafVein,
            size: 9.0,
            web: 1.6,
            seed: 12,
            irregularity: 0.7,
            wrap_width: Some(w),
            ..Default::default()
        };
        let margin = 2.5;
        let cells = generate(dom, &spec, margin);
        assert!(cells.len() >= 30, "got {} cells", cells.len());
        let near_seam = cells
            .iter()
            .filter(|c| c.center[0].abs() > w * 0.5 - 12.0)
            .count();
        assert!(near_seam >= 2, "expected cells near cylinder seam");
        for cell in &cells {
            assert!(cell.arc_outline.len() >= 3);
            for &p in &cell.vertices {
                assert!(
                    p[1] >= dom.v_min + margin - 0.4 && p[1] <= dom.v_max - margin + 0.4,
                    "y={} outside top/bottom margin",
                    p[1]
                );
            }
        }
    }

    #[test]
    fn cylinder_limits_the_span_of_each_pocket_including_seam_crossings() {
        let radius = 16.;
        let w = TAU * radius;
        let domain = Domain2D {
            u_min: -w / 2.,
            u_max: w / 2.,
            v_min: 0.,
            v_max: 32.,
        };
        // Seed 12 used to generate a 35.63 mm wide winding pocket that
        // SolidCraft could not project onto a 32 mm cylinder at 2 mm depth.
        for seed in [12, 0, 7, 26] {
            let spec = GridSpec {
                shape: CellShape::LeafVein,
                size: 7.,
                web: 1.5,
                seed,
                wrap_width: Some(w),
                ..Default::default()
            };
            let cells = generate(domain, &spec, 1.5);
            assert!(cells.len() >= 15);
            for cell in cells {
                let b = bounds(&cell.vertices);
                assert!(
                    b.u_max - b.u_min <= 1.2 * radius + 0.05,
                    "seed {seed}: excessive circumferential span"
                );
            }
        }
    }

    #[test]
    fn leaf_vein_handles_rotation_and_edge_cases() {
        let dom = rect_domain(80.0, 80.0);
        let rotated = GridSpec {
            shape: CellShape::LeafVein,
            size: 7.0,
            web: 1.4,
            angle_deg: 35.0,
            seed: 3,
            irregularity: 0.5,
            ..Default::default()
        };
        let cells = generate(dom, &rotated, 2.0);
        assert!(cells.len() >= 15);
        for cell in &cells {
            assert!(
                cell.vertices
                    .iter()
                    .flatten()
                    .all(|&x| (1.9..=78.1).contains(&x)),
                "rotation escaped the original frame"
            );
        }

        let tiny = generate(rect_domain(3.0, 3.0), &rotated, 2.0);
        assert!(tiny.is_empty());

        let heavy = generate(
            rect_domain(60.0, 60.0),
            &GridSpec {
                shape: CellShape::LeafVein,
                size: 4.0,
                web: 3.5,
                seed: 1,
                irregularity: 1.0,
                ..Default::default()
            },
            1.5,
        );
        for c in &heavy {
            assert!(c.arc_outline.len() >= 3);
        }
    }

    #[test]
    fn leaf_vein_has_no_dangling_cantilever_tips() {
        // A dangling dead-end vein poking into a hole forces the hole contour to make
        // a tight ~160°-180° concave U-turn (strongly negative bulge / sharp reflex cap).
        let r = 27.0;
        let circ: Vec<Vec2> = (0..64)
            .map(|i| {
                let a = i as f64 * TAU / 64.0;
                [30.0 + r * a.cos(), 30.0 + r * a.sin()]
            })
            .collect();
        for seed in 0..6 {
            let spec = GridSpec {
                shape: CellShape::LeafVein,
                size: 6.0,
                web: 1.5,
                seed,
                irregularity: 0.7,
                ..Default::default()
            };
            let rect_cells = generate(rect_domain(50.0, 100.0), &spec, 1.5);
            let circ_cells = generate_bounded(bounds(&circ), &circ, &[], &spec, 1.5);
            assert!(
                rect_cells.len() >= 25,
                "seed {seed}: rect cells={}",
                rect_cells.len()
            );
            assert!(
                circ_cells.len() >= 14,
                "seed {seed}: circ cells={}",
                circ_cells.len()
            );
            for cell in rect_cells.iter().chain(circ_cells.iter()) {
                for &(_, b) in &cell.arc_outline {
                    assert!(
                        b > -0.78,
                        "seed {seed}: sharp concave U-turn (bulge={b:.3}) suggests a dangling vein tip"
                    );
                }
            }
        }
    }

    #[test]
    fn corner_radius_smooths_leaf_vein_junctions() {
        let base_spec = GridSpec {
            shape: CellShape::LeafVein,
            size: 8.0,
            web: 1.5,
            seed: 2,
            irregularity: 0.6,
            corner_radius: 0.0,
            ..Default::default()
        };
        let rounded_spec = GridSpec {
            corner_radius: 2.5,
            ..base_spec
        };
        let d = rect_domain(60.0, 90.0);
        let base_cells = generate(d, &base_spec, 1.5);
        let rounded_cells = generate(d, &rounded_spec, 1.5);
        assert!(base_cells.len() >= 15 && rounded_cells.len() >= 15);
        let base_area: f64 = base_cells.iter().map(cell_area).sum();
        let rounded_area: f64 = rounded_cells.iter().map(cell_area).sum();
        assert!(
            rounded_area < base_area * 0.99,
            "larger junction fillet should measurably round corners and trim corner area ({rounded_area} vs {base_area})"
        );
        for c in &rounded_cells {
            assert!(c.arc_outline.len() >= 3);
        }
    }

    #[test]
    fn foliage_produces_valid_dxf_arcs_respects_margin_web_holes_and_wrap() {
        let web = 1.5;
        let margin = 1.5;
        let spec = GridSpec {
            shape: CellShape::LeafVein,
            leaf_vein_style: LeafVeinStyle::Foliage,
            size: 5.0,
            web,
            seed: 7,
            irregularity: 0.7,
            ..Default::default()
        };
        let d = rect_domain(60.0, 90.0);
        let cells = generate(d, &spec, margin);
        assert!(cells.len() >= 25, "got only {} foliage cells", cells.len());
        let mut min_gap = f64::INFINITY;
        for i in 0..cells.len() {
            assert!(cells[i].arc_outline.len() >= 3);
            assert!(poly_area2(&cells[i].vertices) > 0.25);
            for &[x, y] in &cells[i].vertices {
                assert!(
                    x >= margin - 0.15
                        && x <= 60.0 - margin + 0.15
                        && y >= margin - 0.15
                        && y <= 90.0 - margin + 0.15,
                    "foliage vertex ({x}, {y}) violated margin"
                );
            }
            for j in (i + 1)..cells.len() {
                if dist_sq2(cells[i].center, cells[j].center) > 25.0 * 25.0 {
                    continue;
                }
                for &p in &cells[i].vertices {
                    min_gap = min_gap.min(dist_to_poly_edges2(&cells[j].vertices, p));
                }
                for &p in &cells[j].vertices {
                    min_gap = min_gap.min(dist_to_poly_edges2(&cells[i].vertices, p));
                }
            }
        }
        assert!(
            min_gap >= web - 0.05,
            "foliage min_gap={min_gap} < web={web}"
        );

        // Circular boundary + center bolt hole.
        let disc: Vec<Vec2> = (0..48)
            .map(|k| {
                let a = TAU * k as f64 / 48.0;
                [35.0 * a.cos(), 35.0 * a.sin()]
            })
            .collect();
        let hole: Vec<Vec2> = (0..24)
            .map(|k| {
                let a = TAU * k as f64 / 24.0;
                [8.0 * a.cos(), 8.0 * a.sin()]
            })
            .collect();
        let bounded = generate_bounded(
            Domain2D {
                u_min: -35.0,
                u_max: 35.0,
                v_min: -35.0,
                v_max: 35.0,
            },
            &disc,
            &[hole],
            &spec,
            margin,
        );
        assert!(bounded.len() >= 12);
        for c in &bounded {
            for &[x, y] in &c.vertices {
                let r = x.hypot(y);
                assert!(
                    r <= 35.0 - margin + 0.2 && r >= 8.0 + margin - 0.2,
                    "bounded foliage vertex r={r} violated outer/hole margin"
                );
            }
        }

        // Seamless 360-degree cylinder wrap.
        let w = TAU * 20.0;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: 0.0,
            v_max: 60.0,
        };
        let cyl_spec = GridSpec {
            wrap_width: Some(w),
            ..spec
        };
        let cyl_cells = generate(cyl, &cyl_spec, margin);
        assert!(cyl_cells.len() >= 25);
        for c in &cyl_cells {
            assert!(c.arc_outline.len() >= 3);
            let b = bounds(&c.vertices);
            assert!(b.u_max - b.u_min <= 1.25 * (w / TAU));
        }
    }

    #[test]
    fn palm_produces_valid_dxf_arcs_respects_margin_web_holes_and_wrap() {
        let web = 1.5;
        let margin = 1.5;
        let spec = GridSpec {
            shape: CellShape::LeafVein,
            leaf_vein_style: LeafVeinStyle::Palm,
            size: 5.0,
            web,
            ..Default::default()
        };
        let d = rect_domain(60.0, 100.0);
        let cells = generate(d, &spec, margin);
        assert!(cells.len() >= 40, "got only {} palm cells", cells.len());
        let mut min_gap = f64::INFINITY;
        for i in 0..cells.len() {
            assert!(cells[i].arc_outline.len() >= 3);
            assert!(poly_area2(&cells[i].vertices) > 0.20);
            for &[x, y] in &cells[i].vertices {
                assert!(
                    x >= margin - 0.15
                        && x <= 60.0 - margin + 0.15
                        && y >= margin - 0.15
                        && y <= 100.0 - margin + 0.15,
                    "palm vertex ({x}, {y}) violated margin"
                );
            }
            for j in (i + 1)..cells.len() {
                if dist_sq2(cells[i].center, cells[j].center) > 25.0 * 25.0 {
                    continue;
                }
                for &p in &cells[i].vertices {
                    min_gap = min_gap.min(dist_to_poly_edges2(&cells[j].vertices, p));
                }
                for &p in &cells[j].vertices {
                    min_gap = min_gap.min(dist_to_poly_edges2(&cells[i].vertices, p));
                }
            }
        }
        assert!(min_gap >= web - 0.08, "palm min_gap={min_gap} < web={web}");

        // Circular boundary + center bolt hole.
        let disc: Vec<Vec2> = (0..48)
            .map(|k| {
                let a = TAU * k as f64 / 48.0;
                [40.0 * a.cos(), 40.0 * a.sin()]
            })
            .collect();
        let hole: Vec<Vec2> = (0..24)
            .map(|k| {
                let a = TAU * k as f64 / 24.0;
                [9.0 * a.cos(), 9.0 * a.sin()]
            })
            .collect();
        let bounded = generate_bounded(
            Domain2D {
                u_min: -40.0,
                u_max: 40.0,
                v_min: -40.0,
                v_max: 40.0,
            },
            &disc,
            &[hole],
            &spec,
            margin,
        );
        assert!(bounded.len() >= 20);
        for c in &bounded {
            for &[x, y] in &c.vertices {
                let r = x.hypot(y);
                assert!(
                    r <= 40.0 - margin + 0.2 && r >= 9.0 + margin - 0.2,
                    "bounded palm vertex r={r} violated outer/hole margin"
                );
            }
        }

        // Seamless 360-degree cylinder wrap.
        let w = TAU * 22.0;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: 0.0,
            v_max: 60.0,
        };
        let cyl_spec = GridSpec {
            wrap_width: Some(w),
            ..spec
        };
        let cyl_cells = generate(cyl, &cyl_spec, margin);
        assert!(cyl_cells.len() >= 40);
        for c in &cyl_cells {
            assert!(c.arc_outline.len() >= 3);
            let b = bounds(&c.vertices);
            assert!(b.u_max - b.u_min <= 1.25 * (w / TAU));
        }
    }
}
