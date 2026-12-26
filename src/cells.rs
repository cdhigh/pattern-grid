//! Cell geometry and lattice layout in sketch coordinates (millimetres).
use crate::math::*;
use serde::{Deserialize, Serialize};
use std::f64::consts::{FRAC_1_SQRT_2, PI, SQRT_2};

mod clip;
mod concentric;
mod fibonacci;
mod fillet;
mod gradient;
mod leaf_vein;
mod procedural;
mod seigaiha;
mod stripe;
pub use clip::clip_cells_to_boundary;
pub(crate) use fibonacci::MIN_SPACING as FIBONACCI_MIN_SPACING;
pub use fillet::{apply_corner_radius, cell_area};
pub use leaf_vein::generate_bounded as generate_leaf_vein_bounded;
pub(crate) use leaf_vein::simplify_for_sphere as simplify_leaf_vein_for_sphere;
pub(crate) use seigaiha::{
    fan_band_count as seigaiha_fan_count, retain_whole_fans as retain_whole_seigaiha_fans,
};
pub(crate) use stripe::make_stripe;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CellShape {
    #[default]
    Polygon,
    Square,
    Diamond,
    Triangle,
    Circle,
    Concentric,
    Slot,
    Stripe,
    Quatrefoil,
    Seigaiha,
    Kumiko,
    Kagome,
    IceRay,
    Voronoi,
    LeafVein,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DotGrid {
    #[default]
    Hexagonal,
    Square,
    Fibonacci,
    Gradient,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GradientDir {
    #[default]
    Radial,
    RadialIn,
    Linear,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CellClip {
    Whole,
    #[default]
    Snap,
    Free,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StripeEnd {
    #[default]
    Rounded,
    Square,
}

#[derive(Clone, Copy, Debug)]
pub struct GridSpec {
    pub shape: CellShape,
    pub clip: CellClip,
    pub size: f64,
    pub min_size: f64,
    pub web: f64,
    pub corner_radius: f64,
    pub angle_deg: f64,
    pub dot_grid: DotGrid,
    pub gradient_dir: GradientDir,
    pub sides: usize,
    pub slot_ratio: f64,
    pub stripe_end: StripeEnd,
    pub rings: usize,
    pub spokes: usize,
    pub ring_spacing: f64,
    pub hub_diameter: f64,
    pub seed: i32,
    pub irregularity: f64,
    pub wrap_width: Option<f64>,
    pub seamless_wrap: bool,
    pub center_origin: bool,
    pub anchor_uv: Option<Vec2>,
}
impl Default for GridSpec {
    fn default() -> Self {
        Self {
            shape: CellShape::Polygon,
            clip: CellClip::Snap,
            size: 6.,
            min_size: 1.5,
            web: 1.5,
            corner_radius: 0.,
            angle_deg: 0.,
            dot_grid: DotGrid::Hexagonal,
            gradient_dir: GradientDir::Radial,
            sides: 6,
            slot_ratio: 2.5,
            stripe_end: StripeEnd::Rounded,
            rings: 3,
            spokes: 8,
            ring_spacing: 6.,
            hub_diameter: 4.,
            seed: 0,
            irregularity: 0.7,
            wrap_width: None,
            seamless_wrap: true,
            center_origin: false,
            anchor_uv: None,
        }
    }
}

impl GridSpec {
    pub fn supports_corner_radius(&self) -> bool {
        matches!(
            self.shape,
            CellShape::Polygon
                | CellShape::Square
                | CellShape::Diamond
                | CellShape::Triangle
                | CellShape::Kumiko
                | CellShape::Kagome
                | CellShape::IceRay
                | CellShape::Voronoi
        ) || (self.shape == CellShape::Stripe && self.stripe_end == StripeEnd::Square)
    }

    pub(crate) fn centered_motif(&self) -> bool {
        self.center_origin
            && matches!(
                self.shape,
                CellShape::Kumiko | CellShape::Kagome | CellShape::Seigaiha
            )
            && self.wrap_width.is_none()
    }

    pub(crate) fn is_fibonacci(&self) -> bool {
        self.dot_grid == DotGrid::Fibonacci
            && matches!(
                self.shape,
                CellShape::Circle | CellShape::Polygon | CellShape::Slot | CellShape::Quatrefoil
            )
    }

    pub(crate) fn is_gradient(&self) -> bool {
        self.dot_grid == DotGrid::Gradient
            && matches!(
                self.shape,
                CellShape::Circle | CellShape::Polygon | CellShape::Slot | CellShape::Quatrefoil
            )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum CellKind {
    Circle,
    Slot,
    Quatrefoil,
    #[default]
    FreePoly,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Lattice {
    pub parity: bool,
    pub row: i32,
    pub col: i32,
    pub pitch_x: f64,
    pub pitch_y: f64,
}

#[derive(Clone, Debug, Default)]
pub struct CellCandidate {
    pub kind: CellKind,
    pub center: Vec2,
    pub diameter: f64,
    pub sides: usize,
    pub angle_deg: f64,
    pub slot_half_len: f64,
    pub vertices: Vec<Vec2>,
    /// Exact DXF vertices with a bulge for the edge starting at each vertex.
    pub arc_outline: Vec<(Vec2, f64)>,
    pub check_points: Vec<Vec2>,
    pub outer_radius: f64,
    pub lattice: Option<Lattice>,
}

impl CellCandidate {
    /// Boundary probe points: reuses `vertices` for polygon/arc cells to avoid duplicate allocations.
    #[inline]
    pub fn check_points(&self) -> &[Vec2] {
        if self.vertices.is_empty() {
            &self.check_points
        } else {
            &self.vertices
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Domain2D {
    pub u_min: f64,
    pub u_max: f64,
    pub v_min: f64,
    pub v_max: f64,
}
#[derive(Clone, Copy, Debug)]
pub struct CellExtents {
    pub half_u: f64,
    pub half_v: f64,
    pub ext_up: f64,
    pub ext_down: f64,
    pub outer_radius: f64,
}
#[derive(Clone, Copy, Debug)]
pub struct LatticePitch {
    pub pitch_x: f64,
    pub pitch_y: f64,
    pub stagger: f64,
    pub outer_radius: f64,
}

fn radians(deg: f64) -> f64 {
    deg * PI / 180.
}
fn radial_vertices(center: Vec2, radius: f64, sides: usize, base: f64) -> Vec<Vec2> {
    (0..sides)
        .map(|i| {
            let (s, c) = (base + i as f64 * TAU / sides as f64).sin_cos();
            add2(center, [radius * c, radius * s])
        })
        .collect()
}

pub fn regular_poly_vertices(
    center: Vec2,
    diameter: f64,
    sides: usize,
    angle_deg: f64,
) -> Vec<Vec2> {
    radial_vertices(
        center,
        diameter * 0.5 / (PI / sides as f64).cos(),
        sides,
        radians(angle_deg),
    )
}
pub fn circle_check_points(center: Vec2, radius: f64, count: usize) -> Vec<Vec2> {
    radial_vertices(center, radius, count, 0.)
}

fn transform_points(local: &[Vec2], center: Vec2, angle_deg: f64) -> Vec<Vec2> {
    let (s, c) = radians(angle_deg).sin_cos();
    local
        .iter()
        .map(|&[x, y]| add2(center, [x * c - y * s, x * s + y * c]))
        .collect()
}

pub fn slot_check_points(center: Vec2, width: f64, half: f64, angle_deg: f64) -> Vec<Vec2> {
    let r = width * 0.5;
    transform_points(
        &[
            [half + r, 0.],
            [-half - r, 0.],
            [half, r],
            [half, -r],
            [-half, r],
            [-half, -r],
            [0., r],
            [0., -r],
        ],
        center,
        angle_deg,
    )
}

pub fn quatrefoil_check_points(center: Vec2, size: f64, angle_deg: f64) -> Vec<Vec2> {
    let r = size * 0.25;
    let s = r * FRAC_1_SQRT_2;
    transform_points(
        &[
            [r, -r],
            [r + s, -s],
            [2. * r, 0.],
            [r + s, s],
            [r, r],
            [s, r + s],
            [0., 2. * r],
            [-s, r + s],
            [-r, r],
            [-r - s, s],
            [-2. * r, 0.],
            [-r - s, -s],
            [-r, -r],
            [-s, -r - s],
            [0., -2. * r],
            [s, -r - s],
        ],
        center,
        angle_deg,
    )
}

pub fn build_single_cell(center: Vec2, spec: &GridSpec, flip_triangle: bool) -> CellCandidate {
    let GridSpec {
        shape,
        size,
        angle_deg,
        ..
    } = *spec;
    let mut cell = CellCandidate {
        center,
        diameter: size,
        angle_deg,
        outer_radius: size * 0.5,
        ..Default::default()
    };
    use CellShape::*;
    match shape {
        Circle => {
            cell.kind = CellKind::Circle;
            cell.angle_deg = 0.;
            cell.check_points = circle_check_points(center, size * 0.5, 8);
        }
        Slot => {
            cell.kind = CellKind::Slot;
            let length = size * spec.slot_ratio.max(1.2);
            cell.slot_half_len = ((length - size) * 0.5).max(0.1);
            cell.check_points = slot_check_points(center, size, cell.slot_half_len, angle_deg);
            cell.outer_radius = length * 0.5;
        }
        Stripe => {
            if let Some(stripe) = make_stripe(center, size, size * 2., angle_deg, spec.stripe_end) {
                return stripe;
            }
        }
        Diamond => {
            cell.sides = 4;
            cell.outer_radius = size * FRAC_1_SQRT_2;
            cell.vertices = regular_poly_vertices(center, size, 4, cell.angle_deg);
        }
        Quatrefoil => {
            cell.kind = CellKind::Quatrefoil;
            cell.check_points = quatrefoil_check_points(center, size, angle_deg);
        }
        _ => {
            if matches!(shape, Triangle | Kumiko) {
                cell.sides = 3;
                cell.angle_deg += if flip_triangle { -90. } else { 90. };
                cell.outer_radius = size;
            } else {
                cell.sides = match shape {
                    Kagome => 6,
                    Square => 4,
                    _ => spec.sides.clamp(3, 16),
                };
                cell.angle_deg += 180. / cell.sides as f64;
                cell.outer_radius = size * 0.5 / (PI / cell.sides as f64).cos();
            }
            cell.vertices = regular_poly_vertices(center, size, cell.sides, cell.angle_deg);
        }
    }
    cell
}

pub fn cell_extents(spec: &GridSpec, flip_triangle: bool) -> CellExtents {
    let cell = build_single_cell([0.; 2], spec, flip_triangle);
    let (mut half_u, mut ext_up, mut ext_down) = (0.1_f64, 0.1_f64, 0.1_f64);
    for &[x, y] in cell.check_points() {
        half_u = half_u.max(x.abs());
        ext_up = ext_up.max(y);
        ext_down = ext_down.max(-y);
    }
    CellExtents {
        half_u,
        half_v: ext_up.max(ext_down),
        ext_up,
        ext_down,
        outer_radius: cell.outer_radius,
    }
}

pub fn lattice_pitch(spec: &GridSpec) -> LatticePitch {
    use CellShape::*;
    let GridSpec {
        size,
        web,
        shape,
        dot_grid,
        ..
    } = *spec;
    let p = size + web;
    let hex = dot_grid == DotGrid::Hexagonal;
    let stagger = if hex { 0.5 } else { 0. };
    let h = p * (3_f64.sqrt() / 2.);
    let (pitch_x, pitch_y, stagger, outer_radius) = match shape {
        Polygon => (
            p,
            if hex { h } else { p },
            stagger,
            size * 0.5 / (PI / spec.sides.clamp(3, 16) as f64).cos(),
        ),
        Square => (p, p, 0., size * 0.5 * SQRT_2),
        Diamond => (p * SQRT_2, p * FRAC_1_SQRT_2, 0.5, size * FRAC_1_SQRT_2),
        Triangle | Kumiko => (3_f64.sqrt() * p, 1.5 * p, 0.5, size),
        Kagome => (
            2. * p,
            3_f64.sqrt() * p,
            0.5,
            (p - web / 3_f64.sqrt()).max(0.1),
        ),
        Slot => {
            let length = size * spec.slot_ratio.max(1.2);
            (length + web, p, stagger, length * 0.5)
        }
        Stripe => (p, p, 0., size * 0.5),
        Quatrefoil if hex => {
            let step = size / 4. + (size / 2. + web) / SQRT_2;
            (2. * step, step, 0.5, size * 0.5)
        }
        Seigaiha => {
            let r = size + spec.rings.clamp(2, 6) as f64 * web;
            (2. * r, 0.5 * r, 0.5, (r - web * 0.5).max(0.1))
        }
        _ => (p, if hex { h } else { p }, stagger, size * 0.5),
    };
    LatticePitch {
        pitch_x,
        pitch_y,
        stagger,
        outer_radius,
    }
}

fn centroid(poly: &[Vec2]) -> Vec2 {
    poly.iter()
        .copied()
        .fold([0.; 2], add2)
        .map(|n| n / poly.len() as f64)
}
fn radius_sq(poly: &[Vec2], center: Vec2) -> f64 {
    poly.iter().map(|&p| dist_sq2(p, center)).fold(0., f64::max)
}
fn free_poly(vertices: Vec<Vec2>, diameter: f64) -> CellCandidate {
    let center = centroid(&vertices);
    CellCandidate {
        center,
        outer_radius: radius_sq(&vertices, center).sqrt(),
        diameter,
        vertices,
        ..Default::default()
    }
}

fn phase(span: f64, extent: f64, pitch: f64) -> f64 {
    if span >= 2. * extent {
        let fit = ((span - 2. * extent) / pitch).floor() as i64;
        if fit % 2 == 1 {
            return pitch * 0.5;
        }
    }
    0.
}

/// Precompute the repeated cell geometry, including all rotations. Only translate
/// cells whose bounding circles intersect the approximate sketch domain.
struct Template {
    cell: CellCandidate,
    bbox: Domain2D,
}

impl Template {
    fn new(cell: CellCandidate) -> Self {
        let cp = cell.check_points();
        let bbox = if cp.is_empty() {
            Domain2D {
                u_min: cell.center[0] - cell.outer_radius,
                u_max: cell.center[0] + cell.outer_radius,
                v_min: cell.center[1] - cell.outer_radius,
                v_max: cell.center[1] + cell.outer_radius,
            }
        } else {
            bounds(cp)
        };
        Self { cell, bbox }
    }

    fn place(&self, origin: Vec2, lattice: Lattice) -> CellCandidate {
        let cell = &self.cell;
        let (vertices, check_points) = if cell.vertices.is_empty() {
            (
                vec![],
                cell.check_points.iter().map(|&v| add2(origin, v)).collect(),
            )
        } else {
            (
                cell.vertices.iter().map(|&v| add2(origin, v)).collect(),
                vec![],
            )
        };
        CellCandidate {
            center: add2(origin, cell.center),
            kind: cell.kind,
            angle_deg: cell.angle_deg,
            diameter: cell.diameter,
            sides: cell.sides,
            slot_half_len: cell.slot_half_len,
            outer_radius: cell.outer_radius,
            check_points,
            vertices,
            arc_outline: cell
                .arc_outline
                .iter()
                .map(|&(p, b)| (add2(origin, p), b))
                .collect(),
            lattice: Some(lattice),
        }
    }
}

fn templates(spec: &GridSpec, r_eff: f64, flip: bool) -> Vec<Template> {
    use CellShape::*;
    if spec.shape == Kagome {
        // Trihexagonal (3.6.3.6) tiling: one hexagon plus two equilateral
        // triangles per Bravais lattice point, all inset by half the web.
        let a = r_eff;
        let mut out = Vec::with_capacity(3);
        let r_hex = a * (3_f64.sqrt() * 0.5) - spec.web * 0.5;
        if r_hex >= 0.1 {
            let verts = regular_poly_vertices([0.; 2], 2. * r_hex, 6, spec.angle_deg);
            let mut cell = free_poly(verts, 2. * r_hex);
            cell.sides = 6;
            out.push(Template::new(cell));
        }
        let r_tri = a / (2. * 3_f64.sqrt()) - spec.web * 0.5;
        if r_tri >= 0.1 {
            let offset = 2. * a / 3_f64.sqrt();
            let rad = radians(spec.angle_deg);
            for (sign, tri_angle) in [(1., 90.), (-1., -90.)] {
                let center = rot2([0., sign * offset], rad);
                let verts =
                    regular_poly_vertices(center, 2. * r_tri, 3, spec.angle_deg + tri_angle);
                let mut cell = free_poly(verts, 2. * r_tri);
                cell.sides = 3;
                out.push(Template::new(cell));
            }
        }
        return out;
    }
    if spec.shape == Seigaiha {
        return seigaiha::bands(r_eff, spec.web, spec.rings, spec.angle_deg)
            .into_iter()
            .map(Template::new)
            .collect();
    }
    if spec.shape != Kumiko {
        return vec![Template::new(build_single_cell([0.; 2], spec, flip))];
    }
    // Asanoha divides each equilateral triangle into three 120-30-30
    // triangles, inset by half the web on every edge.
    let base = r_eff - spec.web * 0.5;
    let apex = spec.web / 3_f64.sqrt();
    let h = base - apex;
    if h < 0.15 {
        return vec![];
    }
    let half = h * 3_f64.sqrt();
    let rad = radians(spec.angle_deg + if flip { -90. } else { 90. });
    (0..3)
        .map(|k| {
            let (y, x) = (rad + (k as f64 + 0.5) * (TAU / 3.)).sin_cos();
            let verts = vec![
                [apex * x, apex * y],
                [base * x + half * y, base * y - half * x],
                [base * x - half * y, base * y + half * x],
            ];
            let mut cell = free_poly(verts, 2. * h);
            cell.sides = 3;
            Template::new(cell)
        })
        .collect()
}

/// Generate candidates in row-major order before exact contour or solid tests.
pub fn generate_cells(domain: Domain2D, spec: &GridSpec, margin: f64) -> Vec<CellCandidate> {
    use CellShape::*;
    if spec.is_fibonacci() {
        return fibonacci::generate(domain, spec, margin);
    }
    if spec.is_gradient() {
        return gradient::generate(domain, spec, margin);
    }
    match spec.shape {
        Concentric => return concentric::generate(domain, spec, margin),
        Stripe => return stripe::generate(domain, spec, margin),
        Voronoi => return procedural::voronoi(domain, spec, margin),
        IceRay => return procedural::ice_ray(domain, spec, margin),
        LeafVein => return leaf_vein::generate(domain, spec, margin),
        _ => {}
    }
    let width = domain.u_max - domain.u_min;
    let height = domain.v_max - domain.v_min;
    let wrap = spec.wrap_width.filter(|&w| w > 1e-3);
    let aligned = |period: f64| (spec.angle_deg % period + period) % period < 0.5;
    let seamless = wrap.is_some() && spec.seamless_wrap && aligned(180.);
    let wrap_width = wrap.unwrap_or_default();
    let mut grid = *spec;
    let mut wrap_cols = 0;
    let LatticePitch {
        mut pitch_x,
        mut pitch_y,
        stagger,
        ..
    } = lattice_pitch(spec);
    let paired = matches!(spec.shape, Triangle | Kumiko);
    if seamless {
        wrap_cols = (wrap_width / pitch_x).round().max(3.) as i32;
        let pitch = wrap_width / wrap_cols as f64;
        let scale = pitch / pitch_x;
        pitch_x = pitch;
        if scale < 1. {
            grid.size = (grid.size * scale).max(0.4);
        }
        if spec.shape == Kagome
            || paired
            || (matches!(spec.shape, Circle | Polygon) && spec.dot_grid == DotGrid::Hexagonal)
        {
            pitch_y = pitch_x * (3_f64.sqrt() / 2.);
        } else if spec.shape == Seigaiha {
            pitch_y = pitch_x * 0.25;
        } else if spec.shape == Diamond
            || (spec.shape == Quatrefoil && spec.dot_grid == DotGrid::Hexagonal)
        {
            pitch_y = pitch_x * 0.5;
        }
    }
    let mut phase_x = 0.;
    let mut phase_y = 0.;
    if spec.anchor_uv.is_none() && !spec.center_origin && aligned(90.) {
        let half_v = match spec.shape {
            Triangle | Kumiko => grid.size,
            Diamond => grid.size * FRAC_1_SQRT_2,
            Kagome => (pitch_y - grid.web).max(0.2) * 0.5,
            Seigaiha => (pitch_x * 0.5 - grid.web).max(0.2) * 0.5,
            Polygon => grid.size * 0.5 / (PI / grid.sides.clamp(3, 16) as f64).cos(),
            _ => grid.size * 0.5,
        };
        phase_y = phase(height - 2. * margin, half_v, pitch_y);
        if !seamless {
            let half_u = if spec.shape == Slot {
                grid.size * spec.slot_ratio.max(1.2) * 0.5
            } else {
                half_v
            };
            phase_x = phase(width - 2. * margin, half_u, pitch_x);
        }
    }
    let r_eff = if matches!(spec.shape, Kagome | Seigaiha) {
        pitch_x * 0.5
    } else if seamless {
        pitch_x / (2. * 3_f64.sqrt())
    } else {
        (grid.size + grid.web) * 0.5
    };
    if spec.anchor_uv.is_none() && spec.centered_motif() && spec.shape == Kumiko {
        // Opposite rows exchange up and down triangles. Place their shared
        // horizontal symmetry line through the face center.
        phase_y = (pitch_y - r_eff) * 0.5;
    }
    let up = templates(&grid, r_eff, false);
    if up.is_empty() {
        return vec![];
    }
    let down = if paired {
        templates(&grid, r_eff, true)
    } else {
        vec![]
    };
    let (s, c) = radians(spec.angle_deg).sin_cos();
    let rotate = |x: f64, y: f64| [x * c - y * s, x * s + y * c];
    let domain_mid = [
        (domain.u_min + domain.u_max) * 0.5,
        (domain.v_min + domain.v_max) * 0.5,
    ];
    let origin = if let Some(anchor) = spec.anchor_uv {
        if seamless { [0., anchor[1]] } else { anchor }
    } else {
        [if seamless { 0. } else { domain_mid[0] }, domain_mid[1]]
    };
    if seamless && let Some(anchor) = spec.anchor_uv {
        phase_x = anchor[0].rem_euclid(pitch_x);
    }
    let partial = spec.clip != CellClip::Whole && spec.shape != Quatrefoil;
    let fits = |place_origin: Vec2, t: &Template| {
        if spec.shape == Seigaiha {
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
            return x_ok && y_ok;
        }
        let [x, y] = add2(place_origin, t.cell.center);
        let r = t.cell.outer_radius;
        let pad = if partial { -r } else { r };
        let x_ok = if let Some(w) = wrap {
            x >= -w * 0.5 - 1e-6 && x < w * 0.5 - 1e-6
        } else {
            x - pad >= domain.u_min + margin - 0.5 && x + pad <= domain.u_max - margin + 0.5
        };
        x_ok && y - pad >= domain.v_min + margin - 0.5 && y + pad <= domain.v_max - margin + 0.5
    };

    let max_u_dist = (domain.u_min - origin[0])
        .abs()
        .max((domain.u_max - origin[0]).abs());
    let max_v_dist = (domain.v_min - origin[1])
        .abs()
        .max((domain.v_max - origin[1]).abs());
    let diag = max_u_dist.hypot(max_v_dist) + pitch_x + pitch_y;
    let max_col = ((diag / pitch_x).ceil() + 1.) as i32;
    let max_row = ((diag / pitch_y).ceil() + 1.) as i32;
    let mut cells = Vec::new();
    // Intersect each row with an expanded domain before visiting its columns.
    // Narrow/long panels would otherwise require a full diagonal-sized square.
    let reach = up
        .iter()
        .chain(&down)
        .map(|t| len2(t.cell.center) + t.cell.outer_radius)
        .fold(0., f64::max)
        + if paired { pitch_x * 0.5 + r_eff } else { 0. }
        + 1.;
    let half_u = wrap.map_or(max_u_dist, |w| w / 2. + origin[0].abs()) + reach;
    let half_v = max_v_dist + reach;
    for row in -max_row..=max_row {
        let parity = if stagger > 0. { (row & 1) as usize } else { 0 };
        let lattice_row = if stagger > 0. { row.div_euclid(2) } else { row };
        let shift = stagger * pitch_x * parity as f64;
        let ly = row as f64 * pitch_y + phase_y;
        if ly.abs() > s.abs() * half_u + c.abs() * half_v {
            continue;
        }
        let (start, end) = if seamless {
            (0, wrap_cols - 1)
        } else {
            let mut lo = -max_col;
            let mut hi = max_col;
            for (axis, offset, half) in [(c, -s * ly, half_u), (s, c * ly, half_v)] {
                if axis.abs() < 1e-10 {
                    continue;
                }
                let mid = (-offset / axis - shift - phase_x) / pitch_x;
                let radius = half / (axis.abs() * pitch_x);
                lo = lo.max((mid - radius).floor() as i32);
                hi = hi.min((mid + radius).ceil() as i32);
            }
            (lo, hi)
        };
        for col in start..=end {
            let mut lx = if seamless {
                -wrap_width / 2. + (col as f64 + 0.5) * pitch_x + shift + phase_x
            } else {
                col as f64 * pitch_x + shift + phase_x
            };
            if seamless && lx >= wrap_width / 2. - 1e-5 {
                lx -= wrap_width;
            }
            let whole_fan = spec.shape == Seigaiha && spec.clip == CellClip::Whole;
            let mut emit = |templates: &[Template], x: f64, y: f64| {
                let center = add2(origin, rotate(x, y));
                let start_len = cells.len();
                for t in templates {
                    let mut place_origin = center;
                    if seamless {
                        while place_origin[0] + t.cell.center[0] < -wrap_width * 0.5 - 1e-6 {
                            place_origin[0] += wrap_width;
                        }
                        while place_origin[0] + t.cell.center[0] >= wrap_width * 0.5 - 1e-6 {
                            place_origin[0] -= wrap_width;
                        }
                    }
                    if fits(place_origin, t) {
                        cells.push(t.place(
                            place_origin,
                            Lattice {
                                parity: parity != 0,
                                row: lattice_row,
                                col,
                                pitch_x,
                                pitch_y,
                            },
                        ));
                    } else if whole_fan {
                        cells.truncate(start_len);
                        return;
                    }
                }
            };
            emit(&up, lx, ly);
            if paired {
                let mut x = lx + pitch_x / 2.;
                if seamless && x >= wrap_width / 2. - 1e-5 {
                    x -= wrap_width;
                }
                emit(&down, x, ly + r_eff);
            }
        }
    }
    cells
}

pub(crate) fn bounds(poly: &[Vec2]) -> Domain2D {
    let mut b = Domain2D {
        u_min: f64::INFINITY,
        u_max: f64::NEG_INFINITY,
        v_min: f64::INFINITY,
        v_max: f64::NEG_INFINITY,
    };
    for &[x, y] in poly {
        b.u_min = b.u_min.min(x);
        b.u_max = b.u_max.max(x);
        b.v_min = b.v_min.min(y);
        b.v_max = b.v_max.max(y);
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reference_face_with_interior_hole() {
        use CellShape::*;
        // Counts and weighted geometry from ts_src for a 62 x 26 mm face
        // with a clockwise square opening. Order affects sketch grouping.
        let reference = [
            (Circle, 6, 42, 42, 13819.24044),
            (Square, 6, 50, 24, 14216.46611),
            (Polygon, 6, 48, 42, 27701.50141),
            (Slot, 6, 23, 13, 3980.86208),
            (Quatrefoil, 6, 22, 18, 1496.48519),
            (Triangle, 6, 38, 27, 18970.51101),
            (Kumiko, 6, 92, 56, 31903.97316),
            (Polygon, 8, 42, 42, 26488.78566),
            (Voronoi, 6, 27, 27, 15785.55126),
        ];
        let d = Domain2D {
            u_min: -31.,
            u_max: 31.,
            v_min: -14.,
            v_max: 12.,
        };
        let boundary = [[-31., -14.], [31., -14.], [31., 12.], [-31., 12.]];
        let holes = [vec![[2., 2.], [2., -2.], [-2., -2.], [-2., 2.]]];
        for (shape, sides, generated, kept, expected) in reference {
            let spec = GridSpec {
                shape,
                sides,
                seed: -1727182528,
                ..Default::default()
            };
            let raw = generate_cells(d, &spec, 1.2);
            assert_eq!(raw.len(), generated, "{shape:?}({sides})");
            let result = clip_cells_to_boundary(raw, &boundary, &holes, &spec, 1.2, false);
            assert_eq!(result.len(), kept, "{shape:?}({sides})");
            let sum: f64 = result
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    (i + 1) as f64
                        * (c.center[0]
                            + c.center[1] * 0.5
                            + c.outer_radius * 2.
                            + poly_area2(&c.vertices))
                })
                .sum();
            assert!((sum - expected).abs() < 1e-5, "{shape:?}({sides}): {sum}");
        }
    }

    #[test]
    fn seamless_lattice_has_no_repeated_seam() {
        let d = Domain2D {
            u_min: -31.,
            u_max: 31.,
            v_min: -14.,
            v_max: 12.,
        };
        let spec = GridSpec {
            wrap_width: Some(62.),
            ..Default::default()
        };
        let cells = generate_cells(d, &spec, 1.2);
        assert_eq!(cells.len(), 40);
        for row in cells.as_chunks::<8>().0 {
            let mut xs = row.iter().map(|c| c.center[0]).collect::<Vec<_>>();
            xs.sort_by(f64::total_cmp);
            assert!(xs[0] >= -31. && xs[7] < 31.);
            for pair in xs.windows(2) {
                assert!((pair[1] - pair[0] - 7.75).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn seamless_cylinder_100x50_preserves_full_rotational_symmetry() {
        use CellShape::*;
        let w = TAU * 50.;
        let d = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: 0.,
            v_max: 50.,
        };
        let rect = [
            [d.u_min, d.v_min],
            [d.u_max, d.v_min],
            [d.u_max, d.v_max],
            [d.u_min, d.v_max],
        ];
        for shape in [
            Kumiko, Kagome, Seigaiha, Triangle, Polygon, Square, Diamond, Circle, Slot, Stripe,
            Quatrefoil,
        ] {
            for angle_deg in [0., 180.] {
                let spec = GridSpec {
                    shape,
                    angle_deg,
                    wrap_width: Some(w),
                    ..Default::default()
                };
                let nominal = lattice_pitch(&spec);
                let cols = (w / nominal.pitch_x).round().max(3.) as usize;
                let step = w / cols as f64;
                let cells = clip_cells_to_boundary(
                    generate_cells(d, &spec, 1.5),
                    &rect,
                    &[],
                    &spec,
                    1.5,
                    true,
                );
                assert!(!cells.is_empty(), "{shape:?} {angle_deg}°");
                assert_eq!(
                    cells.len() % cols,
                    0,
                    "{shape:?} {angle_deg}°: {} cells not divisible by {cols} columns",
                    cells.len()
                );
                for cell in &cells {
                    assert!(
                        cell.center[0] >= -w * 0.5 - 1e-6 && cell.center[0] < w * 0.5 - 1e-6,
                        "{shape:?} {angle_deg}°: center out of wrap domain {:?}",
                        cell.center
                    );
                    let mut target_x = cell.center[0] + step;
                    if target_x >= w * 0.5 - 1e-6 {
                        target_x -= w;
                    }
                    assert!(
                        cells.iter().any(|other| {
                            (other.center[0] - target_x).abs() < 1e-6
                                && (other.center[1] - cell.center[1]).abs() < 1e-6
                                && other.vertices.len() == cell.vertices.len()
                        }),
                        "{shape:?} {angle_deg}°: missing periodic neighbor for {:?} at ({target_x}, {})",
                        cell.center,
                        cell.center[1]
                    );
                }
            }
        }
    }

    #[test]
    fn planar_kumiko_is_centered_through_clipping_and_rotation() {
        let outer = [[4., 6.], [29., 6.], [29., 63.], [4., 63.]];
        let domain = bounds(&outer);
        let [u, v] = [domain.u_min + domain.u_max, domain.v_min + domain.v_max];
        for shape in [CellShape::Kumiko, CellShape::Kagome] {
            for clip in [CellClip::Snap, CellClip::Free, CellClip::Whole] {
                for angle_deg in [0., 17., 90.] {
                    let spec = GridSpec {
                        shape,
                        center_origin: true,
                        clip,
                        angle_deg,
                        ..Default::default()
                    };
                    let cells = clip_cells_to_boundary(
                        generate_cells(domain, &spec, 1.5),
                        &outer,
                        &[],
                        &spec,
                        1.5,
                        false,
                    );
                    assert!(cells.len() > 10, "{shape:?}");
                    let axes = [(true, true), (true, false), (false, true)];
                    let count = if angle_deg == 17. { 1 } else { axes.len() };
                    for &(horizontal, vertical) in &axes[..count] {
                        let reflected = |[x, y]: Vec2| {
                            [
                                if horizontal { u - x } else { x },
                                if vertical { v - y } else { y },
                            ]
                        };
                        for cell in &cells {
                            assert!(
                                cells.iter().any(|other| {
                                    dist_sq2(other.center, reflected(cell.center)) < 1e-10
                                        && cell.vertices.len() == other.vertices.len()
                                        && cell.vertices.iter().all(|&p| {
                                            other
                                                .vertices
                                                .iter()
                                                .any(|&q| dist_sq2(q, reflected(p)) < 1e-10)
                                        })
                                }),
                                "{shape:?}, {clip:?}, {angle_deg}°, center {:?}",
                                cell.center
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn kagome_maintains_exact_web_between_hexagons_and_triangles() {
        let spec = GridSpec {
            shape: CellShape::Kagome,
            center_origin: true,
            size: 6.,
            web: 1.5,
            ..Default::default()
        };
        let d = Domain2D {
            u_min: -30.,
            u_max: 30.,
            v_min: -30.,
            v_max: 30.,
        };
        let cells = generate_cells(d, &spec, 1.5);
        let hex = cells
            .iter()
            .find(|c| c.vertices.len() == 6 && dist_sq2(c.center, [0., 0.]) < 1e-9)
            .expect("center hexagon");
        let up = cells
            .iter()
            .find(|c| c.vertices.len() == 3 && c.center[0].abs() < 1e-9 && c.center[1] > 0.)
            .expect("upper triangle");
        let hex_top = hex
            .vertices
            .iter()
            .map(|p| p[1])
            .fold(f64::NEG_INFINITY, f64::max);
        let up_bot = up
            .vertices
            .iter()
            .map(|p| p[1])
            .fold(f64::INFINITY, f64::min);
        assert!((up_bot - hex_top - spec.web).abs() < 1e-9);
        assert!(cells.iter().all(|c| c.lattice.is_some()));
    }

    #[test]
    fn seigaiha_tiles_with_exact_arcs_and_safe_clipping() {
        let spec = GridSpec {
            shape: CellShape::Seigaiha,
            size: 6.,
            web: 1.5,
            rings: 3,
            ..Default::default()
        };
        let d = Domain2D {
            u_min: -35.,
            u_max: 35.,
            v_min: -35.,
            v_max: 35.,
        };
        let cells = generate_cells(d, &spec, 1.5);
        assert!(cells.len() > 30);
        for c in &cells {
            assert!((2..=6).contains(&c.arc_outline.len()));
            assert!(poly_area2(&c.vertices) > 0.);
            assert!(c.lattice.is_some());
        }
        let outer = [[-35., -35.], [35., -35.], [35., 35.], [-35., 35.]];
        for angle_deg in [0., 35., 180.] {
            let rot_spec = GridSpec { angle_deg, ..spec };
            let clipped = clip_cells_to_boundary(
                generate_cells(d, &rot_spec, 1.5),
                &outer,
                &[],
                &rot_spec,
                1.5,
                false,
            );
            assert!(!clipped.is_empty(), "angle={angle_deg}");
            assert!(clipped.iter().all(|c| poly_area2(&c.vertices) > 0.));
        }
    }

    #[test]
    fn seigaiha_whole_clip_keeps_only_complete_fans() {
        let w = TAU * 50.;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: 0.,
            v_max: 50.,
        };
        let rect = [
            [cyl.u_min, cyl.v_min],
            [cyl.u_max, cyl.v_min],
            [cyl.u_max, cyl.v_max],
            [cyl.u_min, cyl.v_max],
        ];
        for rings in [2, 3, 4] {
            let spec = GridSpec {
                shape: CellShape::Seigaiha,
                clip: CellClip::Whole,
                rings,
                wrap_width: Some(w),
                ..Default::default()
            };
            let cells = clip_cells_to_boundary(
                generate_cells(cyl, &spec, 1.5),
                &rect,
                &[],
                &spec,
                1.5,
                true,
            );
            assert!(!cells.is_empty(), "rings={rings}");
            assert_eq!(cells.len() % rings, 0, "rings={rings}");
            let mut per_fan = std::collections::BTreeMap::new();
            for c in &cells {
                let lat = c.lattice.as_ref().unwrap();
                *per_fan
                    .entry((lat.parity, lat.row, lat.col))
                    .or_insert(0usize) += 1;
            }
            assert!(
                per_fan.values().all(|&n| n == rings),
                "rings={rings}: found partial fan in Whole mode: {per_fan:?}"
            );
            let mut v_min = f64::INFINITY;
            let mut v_max = f64::NEG_INFINITY;
            for c in &cells {
                for &p in &c.vertices {
                    v_min = v_min.min(p[1]);
                    v_max = v_max.max(p[1]);
                }
            }
            let bot_gap = v_min - cyl.v_min;
            let top_gap = cyl.v_max - v_max;
            let pitch_y = lattice_pitch(&spec).pitch_y;
            assert!(
                (top_gap - bot_gap).abs() < 0.2,
                "rings={rings}: asymmetric vertical margin top={top_gap:.3}, bot={bot_gap:.3}"
            );
            assert!(
                top_gap + bot_gap - 2. * 1.5 < pitch_y + 0.2,
                "rings={rings}: missed a whole row (top={top_gap:.3}, bot={bot_gap:.3}, pitch_y={pitch_y:.3})"
            );
        }
        // In Snap mode, bottom-clipped rainbow arches (4 crossings with disjoint
        // feet on the bottom margin) must survive instead of leaving blank voids.
        let snap_spec = GridSpec {
            shape: CellShape::Seigaiha,
            clip: CellClip::Snap,
            rings: 3,
            wrap_width: Some(w),
            ..Default::default()
        };
        let snap_cells = clip_cells_to_boundary(
            generate_cells(cyl, &snap_spec, 1.5),
            &rect,
            &[],
            &snap_spec,
            1.5,
            true,
        );
        let bottom_clipped: Vec<_> = snap_cells
            .iter()
            .filter(|c| {
                c.center[1] < 10.
                    && (c.arc_outline.is_empty()
                        || c.arc_outline.iter().any(|&(_, b)| b.abs() <= 1e-6))
            })
            .collect();
        // Expect multiple bottom-clipped bands per column (outer + middle arches) with preserved arcs.
        assert!(
            bottom_clipped.len() >= 30,
            "expected bottom-clipped arches across all 15 columns, got {}",
            bottom_clipped.len()
        );
        assert!(
            bottom_clipped
                .iter()
                .all(|c| !c.arc_outline.is_empty() && poly_area2(&c.vertices) > 0.)
        );
    }

    #[test]
    fn concave_outline_and_whole_cells() {
        let outer = [
            [0., 0.],
            [0., 40.],
            [20., 40.],
            [20., 20.],
            [40., 20.],
            [40., 0.],
        ];
        let d = Domain2D {
            u_min: 0.,
            u_max: 40.,
            v_min: 0.,
            v_max: 40.,
        };
        let spec = GridSpec {
            shape: CellShape::Square,
            clip: CellClip::Whole,
            ..Default::default()
        };
        let raw = generate_cells(d, &spec, 1.);
        let cells = clip_cells_to_boundary(raw, &outer, &[], &spec, 1., false);
        assert!(!cells.is_empty());
        for c in cells {
            assert_eq!(c.vertices.len(), 4);
            for p in c.vertices {
                assert!(point_in_poly2(&outer, p) && dist_to_poly_edges2(&outer, p) >= 0.999);
            }
        }
    }

    #[test]
    fn diamond_maintains_exact_diagonal_web_and_zero_angle_tips() {
        let spec = GridSpec {
            shape: CellShape::Diamond,
            size: 4.,
            web: 1.5,
            ..Default::default()
        };
        let d = Domain2D {
            u_min: -30.,
            u_max: 30.,
            v_min: -30.,
            v_max: 30.,
        };
        let cells = generate_cells(d, &spec, 1.);
        let center = cells
            .iter()
            .min_by(|a, b| len2(a.center).total_cmp(&len2(b.center)))
            .expect("center diamond");
        let tip = spec.size * FRAC_1_SQRT_2;
        assert_eq!(center.vertices.len(), 4);
        assert!(
            (center.vertices[0][0] - center.center[0] - tip).abs() < 1e-9
                && (center.vertices[0][1] - center.center[1]).abs() < 1e-9
        );
        // Diagonal neighbor at (+step, +step) has parallel facing edge at exact distance `web`.
        let step = (spec.size + spec.web) * FRAC_1_SQRT_2;
        let neighbor = cells
            .iter()
            .find(|c| {
                (c.center[0] - (center.center[0] + step)).abs() < 1e-6
                    && (c.center[1] - (center.center[1] + step)).abs() < 1e-6
            })
            .expect("diagonal neighbor");
        let n = [FRAC_1_SQRT_2, FRAC_1_SQRT_2];
        let max_c = center
            .vertices
            .iter()
            .map(|&v| dot2(v, n))
            .fold(f64::NEG_INFINITY, f64::max);
        let min_nb = neighbor
            .vertices
            .iter()
            .map(|&v| dot2(v, n))
            .fold(f64::INFINITY, f64::min);
        assert!((min_nb - max_c - spec.web).abs() < 1e-9);
    }
}
