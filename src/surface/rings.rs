//! Adaptive ring spacing shared by cones, spheres and tori.
use super::*;

pub(super) fn convergence(r: f64, d: f64) -> f64 {
    if !r.is_finite() || r <= 1e-3 || d <= 0. {
        1.
    } else {
        (r / (r - d.min(0.55 * r)).max(0.35 * r)).min(1.65)
    }
}
#[derive(Clone, Copy, Debug)]
pub(super) struct Ring {
    pub param: f64,
    pub count: usize,
    pub scale: f64,
    pub phase: f64,
}

pub(super) struct Layout<'a> {
    pub spec: &'a GridSpec,
    pub min: f64,
    pub max: f64,
    pub arc_unit: f64,
    pub curvature: f64,
    pub depth: f64,
    pub full: bool,
    pub seam: bool,
    pub boost: f64,
}
pub(super) struct Spacing {
    base: f64,
    safe: f64,
    conv: f64,
    half: f64,
    web: f64,
}
impl Spacing {
    pub(super) fn new(
        spec: &GridSpec,
        half: f64,
        pitch: f64,
        r: f64,
        depth: f64,
        boost: f64,
    ) -> Self {
        let web = spec.web;
        let conv = convergence(r, depth);
        let base = pitch.max(2. * half + web);
        let safe = base.max((2. * half + web.min(0.45)) * conv) * boost;
        Self {
            base: base * boost,
            safe,
            conv,
            half,
            web,
        }
    }
    pub fn fit(&self, len: f64, seamless: bool, keep: Option<usize>) -> Option<(usize, f64)> {
        if let Some(count) = keep {
            let actual = len / count as f64;
            if count < 3 || actual > self.base * 1.42 {
                return None;
            }
            let scale = self.scale(actual);
            if scale < 0.86 || (!seamless && actual < self.safe - 1e-6) {
                return None;
            }
            return Some((count, scale));
        }
        let ideal = len / self.safe;
        if seamless {
            let rounded = ideal.round().max(3.) as usize;
            let s = self.scale(len / rounded as f64);
            if s >= 0.85 {
                return Some((rounded, s));
            }
        }
        let count = ideal.floor() as usize;
        (count >= 3).then_some((count, 1.))
    }
    fn scale(&self, actual: f64) -> f64 {
        if actual >= self.safe - 1e-6 {
            return 1.;
        }
        ((actual - self.web).min(actual / self.conv - self.web.min(0.45)) * 0.5 / self.half).min(1.)
    }
}

pub(super) fn partial_count(spec: &GridSpec, half: f64, r: f64, arc: f64, depth: f64) -> usize {
    let spacing = Spacing::new(spec, half, lattice_pitch(spec).pitch_x, r, depth, 1.);
    (r * arc / spacing.safe).floor() as usize + 1
}

impl Layout<'_> {
    pub fn plan(
        &self,
        start: f64,
        radius: impl Fn(f64) -> f64,
        sag: impl Fn(f64) -> f64,
    ) -> Vec<Ring> {
        let spec = self.spec;
        let ext = cell_extents(spec, false);
        let lattice = lattice_pitch(spec);
        let depth = |r| {
            if self.depth > 0. {
                self.depth + sag(r)
            } else {
                0.
            }
        };
        let conv = convergence(self.curvature, depth(radius(start)));
        let inter = lattice.pitch_y * conv * self.boost / self.arc_unit;
        let height = ext.ext_up + ext.ext_down;
        let step = (height + spec.web).max((height + spec.web.min(0.45)) * conv) * self.boost
            / self.arc_unit;
        let stagger = lattice.stagger > 0.;
        let interlock = stagger && self.full && spec.shape != CellShape::Triangle;
        let fit = |param: f64, prev: Option<Ring>, keep: bool| -> Option<Ring> {
            if param < self.min - 1e-6 || param > self.max + 1e-6 {
                return None;
            }
            let r = radius(param);
            if r < ext.half_u + spec.web * 0.4 {
                return None;
            }
            let spacing = Spacing::new(spec, ext.half_u, lattice.pitch_x, r, depth(r), self.boost);
            let len = TAU * r;
            let (count, scale) = if self.full {
                spacing.fit(
                    len,
                    spec.seamless_wrap && (keep || self.boost <= 1.01),
                    if keep { Some(prev?.count) } else { None },
                )?
            } else {
                ((len / spacing.safe).floor() as usize + 1, 1.)
            };
            let phase = prev
                .filter(|p| p.count == count && stagger)
                .map_or(0., |p| 0.5 - p.phase);
            Some(Ring {
                param,
                count,
                scale,
                phase,
            })
        };
        let Some(first) = fit(start, None, false) else {
            return vec![];
        };
        let walk = |dir: f64| {
            let mut rings = vec![];
            let mut prev = first;
            for _ in 0..120 {
                let next = if interlock {
                    fit(prev.param + dir * inter, Some(prev), true)
                } else {
                    None
                };
                let Some(row) = next.or_else(|| fit(prev.param + dir * step, Some(prev), false))
                else {
                    break;
                };
                rings.push(row);
                prev = row;
            }
            rings
        };
        let (mut pos, mut neg) = (walk(1.), walk(-1.));
        if self.seam {
            while let (Some(a), Some(b)) = (pos.last(), neg.last()) {
                let gap = TAU - (a.param - b.param);
                let same = interlock && a.count == b.count && (a.phase - b.phase).abs() > 0.25;
                if gap >= (if same { inter } else { step }) - 1e-4 {
                    break;
                }
                if pos.len() >= neg.len() {
                    pos.pop();
                } else {
                    neg.pop();
                }
            }
        }
        let mut rows = Vec::with_capacity(1 + pos.len() + neg.len());
        rows.push(first);
        for i in 0..pos.len().max(neg.len()) {
            rows.extend(pos.get(i));
            rows.extend(neg.get(i));
        }
        rows
    }
}
