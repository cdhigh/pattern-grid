//! Plan radial cuts along the recovered meridian of a revolved spline.
use super::*;
use analytic::{pattern, procedural, sag, scaled_cell, turn};
use profile::Profile;
use revolution_axis::Axis;
mod profile;

#[derive(Clone, Copy)]
struct Sample {
    pos: Vec2,
    n: Vec2,
    t: Vec2,
}
impl Sample {
    fn converges(self, p: &Params) -> bool {
        if p.raised {
            self.n[0] < -0.05
        } else {
            self.n[0] > 0.05
        }
    }
    fn frame(self, a: &Axis, p: &Params, angle: f64) -> (Plane, f64, Vec3) {
        let rad = norm3(turn(a.radial, cross3(a.dir, a.radial), angle)).unwrap_or(a.radial);
        let to3 = |[r, z]: Vec2| add3(scale3(rad, r), scale3(a.dir, z));
        let pt = add3(a.origin, to3(self.pos));
        let n = norm3(to3(self.n)).unwrap_or(rad);
        let x = norm3(cross3(a.dir, rad)).unwrap_or(ortho_basis(a.dir).y);
        let y = norm3(cross3(n, x)).unwrap_or(a.dir);
        let mut off = if p.raised {
            (p.depth + 0.5).max(2.)
        } else {
            2.
        };
        if self.n[0] < -0.1 {
            off = off.min((self.pos[0] * 0.65).max(0.3))
        }
        (Plane::rounded(add3(pt, scale3(n, off)), x, y), off, y)
    }
}
pub(super) fn analyze(ctx: &mut Context, i: &FaceInput, p: &Params) -> Result<Option<Plan>> {
    let Some(a) = revolution_axis::detect(ctx, i)? else {
        return Ok(None);
    };
    let Some(profile) = profile::trace(ctx, i, &a)? else {
        return Ok(None);
    };
    let b = ortho_basis(a.dir);
    let plane = Plane::rounded(add3(i.face.point, scale3(a.radial, 2.)), b.x, b.y);
    let spec = p.spec(&plane, None, false);
    let r = profile.points.iter().map(|pt| pt[0]).fold(0., f64::max);
    let ops = if procedural(&spec) {
        profile.bands(&a, p, &spec)
    } else {
        profile.rings(ctx, &a, p, &spec)
    };
    Ok(Some(Plan {
        plane,
        kind: Kind::Revolved,
        domain: Domain2D {
            u_min: -r,
            u_max: r,
            v_min: -profile.length / 2.,
            v_max: profile.length / 2.,
        },
        face_pick_point: round3(i.face.point),
        ops: Some(ops),
        plane_clearance: 2.,
        extrude_sweep_distance: r * 1.5,
        ..Default::default()
    }))
}

#[derive(Clone, Copy)]
struct Row {
    s: f64,
    pt: Sample,
    count: usize,
    scale: f64,
    sag: f64,
    phase: f64,
}
impl Profile {
    fn bands(&self, a: &Axis, p: &Params, s: &GridSpec) -> Vec<RingOp> {
        let lo = if self.first { p.margin } else { 0. };
        let hi = if self.last {
            self.length - p.margin
        } else {
            self.length
        };
        let mut ops = vec![];
        if hi - lo < s.size * 0.5 {
            return ops;
        }
        let mut edges = vec![lo];
        let mut start = lo;
        let mut normal = self.sample(lo).n;
        let max_len = ((s.size + s.web) * 2.4).max(12.);
        let steps = ((hi - lo) / 1.5).ceil().max(8.) as usize;
        for k in 1..=steps {
            let pos = lo + (hi - lo) * k as f64 / steps as f64;
            let n = self.sample(pos).n;
            if k == steps
                || pos - start >= max_len
                || dot2(n, normal) <= std::f64::consts::FRAC_1_SQRT_2
            {
                if pos - start >= s.size * 0.5 {
                    edges.push(pos);
                    start = pos;
                    normal = n
                } else if k == steps {
                    *edges.last_mut().unwrap() = pos
                }
            }
        }
        let mut left = p.multi_cap();
        for (k, w) in edges.windows(2).enumerate() {
            let len = w[1] - w[0];
            if len < s.size * 0.45 {
                continue;
            }
            let p0 = self.sample(w[0]).pos;
            let p1 = self.sample(w[1]).pos;
            let mid = self.sample((w[0] + w[1]) * 0.5);
            let r_max = p0[0].max(p1[0]).max(mid.pos[0]);
            if r_max < s.size * 0.6 {
                continue;
            }
            let count = (TAU * r_max / ((s.size + s.web) * 3.2).max(12.))
                .round()
                .clamp(4., 8.) as usize;
            if left < count && !ops.is_empty() {
                break;
            }
            let half = (PI / count as f64).min(42_f64.to_radians());
            let inset = (s.web * 0.5).max(0.5)
                + if mid.converges(p) {
                    (p.depth * mid.n[0].abs() * 0.5).min(r_max * 0.15)
                } else {
                    0.
                };
            let width = |r: f64| (r * half.sin() - inset).max(0.25);
            let (mut wa, mut wb) = (width(p0[0]), width(p1[0]));
            let width = wa.max(wb);
            if width < s.size * 0.35 {
                continue;
            }
            let (plane, off, y) = mid.frame(a, p, 0.);
            let mut bottom = if k > 0 { s.web * 0.5 } else { 0. };
            let mut top = if k + 2 < edges.len() { s.web * 0.5 } else { 0. };
            if dot2(sub2(p1, p0), [dot3(y, a.radial), dot3(y, a.dir)]) < 0. {
                std::mem::swap(&mut wa, &mut wb);
                std::mem::swap(&mut bottom, &mut top);
            }
            let lo = -len * 0.5 + bottom;
            let hi = len * 0.5 - top;
            if hi - lo < s.size * 0.35 {
                continue;
            }
            let dom = Domain2D {
                u_min: -width,
                u_max: width,
                v_min: lo,
                v_max: hi,
            };
            let poly = [[-wa, lo], [wa, lo], [wb, hi], [-wb, hi]];
            let patch_spec = GridSpec {
                clip: CellClip::Free,
                ..*s
            };
            let mut cells = clip_cells_to_boundary(
                generate_cells(dom, &patch_spec, 0.),
                &poly,
                &[],
                &patch_spec,
                0.,
                false,
            );
            if cells.is_empty() {
                continue;
            }
            cells.truncate((left / count).max(1));
            left = left.saturating_sub(cells.len() * count);
            let sag = r_max * (1. - half.cos()) * mid.n[0].abs().max(0.2) + len * 0.12;
            let r_min = p0[0].min(p1[0]).min(mid.pos[0]).max(1.5);
            ops.push(RingOp {
                plane,
                cells,
                cut_distance: (off + r_min * 0.95).min(off + p.depth + sag + 0.3),
                raised_start_offset: (off - p.depth).max(0.),
                raised_distance: p.depth + sag + 2.,
                circular_pattern: pattern(a.origin, a.dir, count, 360.),
                ..Default::default()
            });
        }
        ops
    }

    fn rings(&self, ctx: &mut Context, a: &Axis, p: &Params, s: &GridSpec) -> Vec<RingOp> {
        let lattice = lattice_pitch(s);
        let ext = cell_extents(s, false);
        let height = ext.ext_up + ext.ext_down;
        let step = height + s.web;
        let stagger = lattice.stagger > 0.;
        let lo = if self.first {
            p.margin + ext.ext_down
        } else {
            0.
        };
        let hi = if self.last {
            self.length - p.margin - ext.ext_up
        } else {
            self.length
        };
        let mut ops = vec![];
        if hi < lo - 1e-6 {
            return ops;
        }
        let fit = |pos, keep: Option<usize>| {
            let pt = self.sample(pos);
            let r = pt.pos[0];
            if r < ext.half_u + s.web * 0.4 {
                return None;
            }
            let nr = pt.n[0].abs();
            let curvature = if nr > 0.05 { r / nr } else { f64::INFINITY };
            let sag = if curvature.is_finite() {
                sag(curvature, ext.outer_radius)
            } else {
                0.
            };
            let depth = if pt.converges(p) { p.depth + sag } else { 0. };
            let spacing = rings::Spacing::new(s, ext.half_u, lattice.pitch_x, curvature, depth, 1.);
            let (count, scale) = spacing.fit(TAU * r, s.seamless_wrap, keep)?;
            Some(Row {
                s: pos,
                pt,
                count,
                scale,
                sag,
                phase: 0.,
            })
        };
        let scan = ((hi - lo) / 0.75).ceil().max(16.) as usize;
        let (mut start, mut best) = (lo, -1.);
        for k in 0..=scan {
            let pos = lo + (hi - lo) * k as f64 / scan as f64;
            let r = self.sample(pos).pos[0];
            if r > best {
                start = pos;
                best = r
            }
        }
        let Some(first) = fit(start, None) else {
            return ops;
        };
        let valid = |t: f64| t >= lo - 1e-6 && t <= hi + 1e-6;
        let walk = |dir: f64| {
            let mut rows = vec![];
            let mut prev = first;
            let mut cursor = start;
            for _ in 0..120 {
                let probe = clamp(cursor + dir * step, lo, hi);
                let span = (probe - cursor).abs();
                let mut conv = 1.;
                if span > 0.5 {
                    let n = self.sample(probe).n;
                    let turn = dot2(prev.pt.n, n).clamp(-1., 1.).acos();
                    let convex = dot2(sub2(n, prev.pt.n), prev.pt.t) * dir >= 0.;
                    if turn > 0.02 && convex != p.raised {
                        conv = rings::convergence(span / turn, p.depth + prev.sag)
                    }
                }
                let mut placed = None;
                if stagger && s.shape != CellShape::Triangle && (cursor - prev.s).abs() < 1e-4 {
                    let pos = prev.s + dir * (lattice.pitch_y * conv);
                    if valid(pos) {
                        placed = fit(pos, Some(prev.count))
                            .filter(|r| len2(sub2(r.pt.pos, prev.pt.pos)) >= lattice.pitch_y * 0.92)
                    }
                }
                if placed.is_none() {
                    let mut pos = cursor + dir * (step * conv);
                    for _ in 0..6 {
                        if !valid(pos)
                            || len2(sub2(self.sample(pos).pos, prev.pt.pos))
                                >= height + s.web * 0.85
                        {
                            break;
                        }
                        pos += dir * (step * 0.25);
                    }
                    if !valid(pos) {
                        break;
                    }
                    cursor = pos;
                    placed = fit(pos, None);
                }
                if let Some(mut row) = placed {
                    if stagger {
                        row.phase = 0.5 - prev.phase
                    }
                    prev = row;
                    cursor = row.s;
                    rows.push(row)
                }
            }
            rows
        };
        let (pos, neg) = (walk(1.), walk(-1.));
        let ordered = std::iter::once(&first).chain(
            (0..pos.len().max(neg.len())).flat_map(|k| pos.get(k).into_iter().chain(neg.get(k))),
        );
        let mut used = 0;
        for row in ordered {
            if used > 0 && used + row.count > p.multi_cap() {
                ctx.warn(&format!(
                    "Stopped revolved pattern at {used} cells to stay within the cell cap."
                ));
                break;
            }
            let (plane, off, _) = row.pt.frame(a, p, row.phase * (TAU / row.count as f64));
            let drop = |ds: f64| {
                dot2(
                    sub2(row.pt.pos, self.sample(row.s + ds * row.scale).pos),
                    row.pt.n,
                )
            };
            let merid = drop(-ext.ext_down)
                .max(drop(ext.ext_up))
                .max(0.)
                .min(p.depth * 0.75 + 0.8);
            let nr = row.pt.n[0];
            let sag = merid + if nr > 0.05 { row.sag } else { 0. };
            let safe = if nr > 0.15 {
                off + row.pt.pos[0] / nr * 0.85
            } else {
                f64::INFINITY
            };
            ops.push(RingOp {
                plane,
                cells: vec![scaled_cell(s, row.scale)],
                cut_distance: safe.min(off + p.depth + sag + 0.08),
                raised_start_offset: (off - p.depth).max(0.),
                raised_distance: p.depth + sag + 1.5,
                circular_pattern: pattern(a.origin, a.dir, row.count, 360.),
                ..Default::default()
            });
            used += row.count;
        }
        ops
    }
}

#[cfg(test)]
mod tests;
