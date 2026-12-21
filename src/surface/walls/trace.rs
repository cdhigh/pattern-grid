//! Adaptive marching squares. Grid-edge IDs replace string keys. Each crossing
//! has a single successor and the solid remains on the left of each contour.
use super::*;

#[derive(Clone)]
pub(super) struct Contour {
    pub(super) poly: Vec<Vec2>,
    pub(super) area: f64,
}
impl Contour {
    pub(super) fn new(poly: Vec<Vec2>) -> Self {
        let area = poly_area2(&poly);
        Self { poly, area }
    }
    pub(super) fn ccw(mut self) -> Vec<Vec2> {
        if self.area < 0. {
            self.poly.reverse()
        }
        self.poly
    }
}

fn simplify(mut pts: Vec<Vec2>, eps: f64) -> Vec<Vec2> {
    if pts.len() <= 4 || eps <= 0. {
        return pts;
    }
    fn rdp(pts: &[Vec2], out: &mut Vec<Vec2>, eps: f64) {
        let a = pts[0];
        let [dx, dy] = sub2(pts[pts.len() - 1], a);
        let len = dx.hypot(dy);
        let mut best = eps;
        let mut split = 0;
        for (i, &p) in pts.iter().enumerate().take(pts.len() - 1).skip(1) {
            let [u, v] = sub2(p, a);
            let d = if len > 1e-9 {
                (u * dy - v * dx).abs() / len
            } else {
                u.hypot(v)
            };
            if d > best {
                split = i;
                best = d
            }
        }
        if split > 0 {
            rdp(&pts[..=split], out, eps);
            out.push(pts[split]);
            rdp(&pts[split..], out, eps);
        }
    }
    let mut far = 1;
    let mut max = -1.;
    for (i, &p) in pts.iter().enumerate().skip(1) {
        let d = sub2(p, pts[0]);
        let d2 = dot2(d, d);
        if d2 > max {
            max = d2;
            far = i
        }
    }
    let mut out = vec![pts[0]];
    pts.push(pts[0]);
    rdp(&pts[..=far], &mut out, eps);
    out.push(pts[far]);
    rdp(&pts[far..], &mut out, eps);
    if out.len() >= 3 {
        out
    } else {
        pts.pop();
        pts
    }
}

// Side indices are bottom, right, top, left. Split diagonal hits into
// disjoint contours to avoid joining disconnected regions at one vertex.
const PAIRS: [&[(usize, usize)]; 16] = [
    &[],
    &[(0, 3)],
    &[(1, 0)],
    &[(1, 3)],
    &[(2, 1)],
    &[(0, 3), (2, 1)],
    &[(2, 0)],
    &[(2, 3)],
    &[(3, 2)],
    &[(0, 2)],
    &[(1, 0), (3, 2)],
    &[(1, 2)],
    &[(3, 1)],
    &[(0, 1)],
    &[(3, 0)],
    &[],
];

pub(super) fn trace(
    bounds: Domain2D,
    eps: f64,
    mut classify: impl FnMut(&[Vec2]) -> Result<Vec<bool>>,
) -> Result<Vec<Contour>> {
    const COARSE: usize = 22;
    const N: usize = 27;
    let mut grid = Vec::with_capacity(N * N);
    let width = bounds.u_max - bounds.u_min;
    let height = bounds.v_max - bounds.v_min;
    let steps = (COARSE - 1) as f64;
    for y in 0..COARSE {
        for x in 0..COARSE {
            grid.push([
                bounds.u_min + width * x as f64 / steps,
                bounds.v_min + height * y as f64 / steps,
            ]);
        }
    }
    let mask = classify(&grid)?;
    let mut fine = empty_box();
    let mut hits = 0;
    for (&p, inside) in grid.iter().zip(mask) {
        if inside {
            hits += 1;
            include_point(&mut fine, p, 0.)
        }
    }
    if hits < 3 || !fine.u_min.is_finite() {
        return Ok(vec![]);
    }
    let pad_x = (width / steps * 1.6).max(2.5);
    let pad_y = (height / steps * 1.6).max(2.5);
    let (x0, y0) = (fine.u_min - pad_x, fine.v_min - pad_y);
    let dx = (fine.u_max + pad_x - x0) / (N - 1) as f64;
    let dy = (fine.v_max + pad_y - y0) / (N - 1) as f64;
    grid.clear();
    for y in 0..N {
        for x in 0..N {
            grid.push([x0 + dx * x as f64, y0 + dy * y as f64])
        }
    }
    let mut mask = classify(&grid)?;
    mask.resize(N * N, false);
    for i in 0..N {
        mask[i] = false;
        mask[N * (N - 1) + i] = false;
        mask[i * N] = false;
        mask[i * N + N - 1] = false;
    }
    // Each grid point owns a horizontal edge (even) and vertical edge (odd).
    let mut ids = [usize::MAX; N * N * 2];
    let mut crossings = Vec::new();
    let mut next = Vec::new();
    let mut order = Vec::new();
    for y in 0..N - 1 {
        for x in 0..N - 1 {
            let i = y * N + x;
            let corners = [i, i + 1, i + N + 1, i + N];
            let code = mask[i] as usize
                + 2 * mask[i + 1] as usize
                + 4 * mask[i + N + 1] as usize
                + 8 * mask[i + N] as usize;
            let keys = [2 * i, 2 * (i + 1) + 1, 2 * (i + N), 2 * i + 1];
            for &(from, to) in PAIRS[code] {
                for side in [from, to] {
                    let key = keys[side];
                    if ids[key] == usize::MAX {
                        let a = corners[side];
                        let b = corners[(side + 1) % 4];
                        ids[key] = crossings.len();
                        crossings.push(if mask[a] {
                            (grid[a], grid[b])
                        } else {
                            (grid[b], grid[a])
                        });
                        next.push(usize::MAX);
                    }
                }
                let id = ids[keys[from]];
                next[id] = ids[keys[to]];
                order.push(id);
            }
        }
    }
    if crossings.len() < 4 {
        return Ok(vec![]);
    }
    let middle = |&(a, b): &(Vec2, Vec2)| [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5];
    for _ in 0..4 {
        grid.clear();
        grid.extend(crossings.iter().map(middle));
        let mask = classify(&grid)?;
        for ((pair, &mid), inside) in crossings.iter_mut().zip(&grid).zip(mask) {
            if inside { pair.0 = mid } else { pair.1 = mid }
        }
    }
    let mut loops = vec![];
    for mut id in order {
        if next[id] == usize::MAX {
            continue;
        }
        let mut poly = vec![];
        while next[id] != usize::MAX {
            poly.push(middle(&crossings[id]));
            id = std::mem::replace(&mut next[id], usize::MAX);
        }
        if poly.len() >= 3 {
            let contour = Contour::new(simplify(poly, eps));
            if contour.area.abs() >= 1.0 {
                loops.push(contour)
            }
        }
    }
    loops.sort_by(|a, b| b.area.abs().total_cmp(&a.area.abs()));
    Ok(loops)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn annulus_has_opposite_windings_and_batched_probes() {
        let bounds = Domain2D {
            u_min: -14.,
            u_max: 14.,
            v_min: -14.,
            v_max: 14.,
        };
        let mut batches = vec![];
        let loops = trace(bounds, 0.18, |pts| {
            batches.push(pts.len());
            Ok(pts
                .iter()
                .map(|&p| (16.0..=100.0).contains(&dot2(p, p)))
                .collect())
        })
        .unwrap();
        assert_eq!(loops.len(), 2);
        assert!((loops[0].area - 314.).abs() < 12.);
        assert!((loops[1].area + 50.).abs() < 5.);
        assert_eq!(batches.len(), 6);
        assert_eq!(batches[..2], [484, 729]);
    }
    #[test]
    fn empty_coarse_scan_stops_early() {
        let mut count = 0;
        let loops = trace(
            Domain2D {
                u_min: 0.,
                u_max: 10.,
                v_min: 0.,
                v_max: 8.,
            },
            0.22,
            |pts| {
                count += 1;
                Ok(vec![false; pts.len()])
            },
        )
        .unwrap();
        assert!(loops.is_empty());
        assert_eq!(count, 1);
    }
}
