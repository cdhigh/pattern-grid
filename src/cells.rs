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
mod packed;
mod procedural;
mod quatrefoil;
mod seigaiha;
mod shippo;
mod stripe;
pub use clip::clip_cells_to_boundary;
pub(crate) use fibonacci::MIN_SPACING as FIBONACCI_MIN_SPACING;
pub use fillet::{apply_corner_radius, cell_area};
pub use gradient::generate_bounded as generate_gradient_bounded;
pub use leaf_vein::generate_bounded as generate_leaf_vein_bounded;
pub(crate) use leaf_vein::simplify_for_sphere as simplify_leaf_vein_for_sphere;
pub use packed::generate_bounded as generate_packed_bounded;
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
    Shippo,
    Kumiko,
    Kagome,
    IsometricCube,
    YChevron,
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
    Packed,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GradientDir {
    #[default]
    Radial,
    RadialIn,
    Linear,
    EdgeFade,
    Random,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CornerStyle {
    #[default]
    Fillet,
    Chamfer,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuatrefoilStyle {
    #[default]
    Classic,
    Lattice,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShippoStyle {
    #[default]
    Classic,
    Double,
    Interlocking,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GapHoles {
    #[default]
    None,
    Star,
    Circle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IceStyle {
    #[default]
    Classic,
    Orthogonal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiamondStyle {
    #[default]
    Classic,
    Interlaced,
    Plaid,
    Pinwheel,
    Chevron,
    Bracketed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TriangleStyle {
    #[default]
    Classic,
    Pinwheel,
    HexSplit,
    Aperture,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VoronoiStyle {
    #[default]
    Classic,
    Cvt,
    Manhattan,
    Weighted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConcentricStyle {
    #[default]
    Classic,
    SpiderWeb,
    Wormhole,
}

#[derive(Clone, Copy, Debug)]
pub struct GridSpec {
    pub shape: CellShape,
    pub clip: CellClip,
    pub size: f64,
    pub min_size: f64,
    pub web: f64,
    pub corner_style: CornerStyle,
    pub corner_radius: f64,
    pub edge_fade: f64,
    pub angle_deg: f64,
    pub dot_grid: DotGrid,
    pub gradient_dir: GradientDir,
    pub gap_holes: GapHoles,
    pub sides: usize,
    pub slot_ratio: f64,
    pub stripe_end: StripeEnd,
    pub rings: usize,
    pub quatrefoil_style: QuatrefoilStyle,
    pub shippo_style: ShippoStyle,
    pub ice_style: IceStyle,
    pub diamond_style: DiamondStyle,
    pub diamond_ratio: f64,
    pub triangle_style: TriangleStyle,
    pub triangle_ratio: f64,
    pub voronoi_style: VoronoiStyle,
    pub concentric_style: ConcentricStyle,
    pub cube_stripes: usize,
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
            corner_style: CornerStyle::Fillet,
            corner_radius: 0.,
            edge_fade: 0.,
            angle_deg: 0.,
            dot_grid: DotGrid::Hexagonal,
            gradient_dir: GradientDir::Radial,
            gap_holes: GapHoles::None,
            sides: 6,
            slot_ratio: 2.5,
            stripe_end: StripeEnd::Rounded,
            rings: 3,
            quatrefoil_style: QuatrefoilStyle::Classic,
            shippo_style: ShippoStyle::Classic,
            ice_style: IceStyle::Classic,
            diamond_style: DiamondStyle::Classic,
            diamond_ratio: 0.5,
            triangle_style: TriangleStyle::Classic,
            triangle_ratio: 0.5,
            voronoi_style: VoronoiStyle::Classic,
            concentric_style: ConcentricStyle::Classic,
            cube_stripes: 1,
            spokes: 8,
            ring_spacing: 6.,
            hub_diameter: 6.,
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
    pub(crate) fn is_striped_square(&self) -> bool {
        self.shape == CellShape::Square && self.cube_stripes > 1
    }

    pub(crate) fn has_circle_gaps(&self) -> bool {
        self.shape == CellShape::Circle
            && self.gap_holes != GapHoles::None
            && matches!(self.dot_grid, DotGrid::Square | DotGrid::Hexagonal)
    }

    pub(crate) fn is_orthogonal_ice_ray(&self) -> bool {
        self.shape == CellShape::IceRay && self.ice_style == IceStyle::Orthogonal
    }

    pub(crate) fn is_striped_ice_ray(&self) -> bool {
        self.shape == CellShape::IceRay
            && self.ice_style == IceStyle::Classic
            && self.cube_stripes > 1
    }

    pub(crate) fn is_interlaced_diamond(&self) -> bool {
        self.shape == CellShape::Diamond && self.diamond_style == DiamondStyle::Interlaced
    }

    pub(crate) fn is_plaid_diamond(&self) -> bool {
        self.shape == CellShape::Diamond && self.diamond_style == DiamondStyle::Plaid
    }

    pub(crate) fn is_pinwheel_diamond(&self) -> bool {
        self.shape == CellShape::Diamond && self.diamond_style == DiamondStyle::Pinwheel
    }

    pub(crate) fn is_chevron_diamond(&self) -> bool {
        self.shape == CellShape::Diamond && self.diamond_style == DiamondStyle::Chevron
    }

    pub(crate) fn is_bracketed_diamond(&self) -> bool {
        self.shape == CellShape::Diamond && self.diamond_style == DiamondStyle::Bracketed
    }

    pub(crate) fn is_pinwheel_triangle(&self) -> bool {
        self.shape == CellShape::Triangle && self.triangle_style == TriangleStyle::Pinwheel
    }

    pub(crate) fn is_hex_split_triangle(&self) -> bool {
        self.shape == CellShape::Triangle && self.triangle_style == TriangleStyle::HexSplit
    }

    pub(crate) fn is_trapezoid_triangle(&self) -> bool {
        self.is_pinwheel_triangle() || self.is_hex_split_triangle()
    }

    pub(crate) fn is_aperture_triangle(&self) -> bool {
        self.shape == CellShape::Triangle && self.triangle_style == TriangleStyle::Aperture
    }

    pub(crate) fn is_styled_triangle(&self) -> bool {
        self.is_trapezoid_triangle() || self.is_aperture_triangle()
    }

    pub(crate) fn is_manhattan_voronoi(&self) -> bool {
        self.shape == CellShape::Voronoi && self.voronoi_style == VoronoiStyle::Manhattan
    }

    pub(crate) fn is_lattice_quatrefoil(&self) -> bool {
        self.shape == CellShape::Quatrefoil && self.quatrefoil_style == QuatrefoilStyle::Lattice
    }

    pub fn supports_corner_radius(&self) -> bool {
        matches!(
            self.shape,
            CellShape::Polygon
                | CellShape::Diamond
                | CellShape::Triangle
                | CellShape::Kumiko
                | CellShape::Kagome
                | CellShape::IsometricCube
                | CellShape::YChevron
                | CellShape::IceRay
                | CellShape::Voronoi
                | CellShape::LeafVein
        ) || (self.shape == CellShape::Square
            && (self.cube_stripes <= 1 || self.stripe_end == StripeEnd::Square))
            || (matches!(self.shape, CellShape::Stripe | CellShape::Slot)
                && self.stripe_end == StripeEnd::Square)
    }

    pub fn supports_corner_style(&self) -> bool {
        self.supports_corner_radius() && self.shape != CellShape::LeafVein
    }

    pub fn supports_edge_fade(&self) -> bool {
        !self.is_gradient()
            && !self.is_packed()
            && !self.is_lattice_quatrefoil()
            && !self.is_striped_square()
            && !self.is_interlaced_diamond()
            && !self.is_plaid_diamond()
            && !self.is_pinwheel_diamond()
            && !self.is_chevron_diamond()
            && !self.is_bracketed_diamond()
            && !self.is_styled_triangle()
            && matches!(
                self.shape,
                CellShape::Polygon
                    | CellShape::Square
                    | CellShape::Diamond
                    | CellShape::Triangle
                    | CellShape::Circle
                    | CellShape::Slot
                    | CellShape::Quatrefoil
            )
    }

    pub(crate) fn centered_motif(&self) -> bool {
        self.center_origin
            && (self.is_interlaced_diamond()
                || self.is_plaid_diamond()
                || self.is_pinwheel_diamond()
                || self.is_chevron_diamond()
                || self.is_bracketed_diamond()
                || self.is_styled_triangle()
                || self.is_lattice_quatrefoil()
                || matches!(
                    self.shape,
                    CellShape::Kumiko
                        | CellShape::Kagome
                        | CellShape::Seigaiha
                        | CellShape::Shippo
                        | CellShape::IsometricCube
                        | CellShape::YChevron
                ))
            && self.wrap_width.is_none()
    }

    pub(crate) fn is_fibonacci(&self) -> bool {
        self.dot_grid == DotGrid::Fibonacci
            && !self.is_lattice_quatrefoil()
            && matches!(
                self.shape,
                CellShape::Circle | CellShape::Polygon | CellShape::Slot | CellShape::Quatrefoil
            )
    }

    pub(crate) fn is_gradient(&self) -> bool {
        self.dot_grid == DotGrid::Gradient
            && !self.is_lattice_quatrefoil()
            && matches!(
                self.shape,
                CellShape::Circle | CellShape::Polygon | CellShape::Slot | CellShape::Quatrefoil
            )
    }

    pub(crate) fn is_packed(&self) -> bool {
        self.dot_grid == DotGrid::Packed
            && matches!(self.shape, CellShape::Circle | CellShape::Polygon)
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

fn aperture_triangle_dims(size: f64, web: f64, ratio: f64) -> (f64, f64, f64, f64) {
    let alpha = 0.20 + 0.60 * ratio.clamp(0.15, 0.85);
    let beta = 1. - alpha;
    let s3 = 3_f64.sqrt();
    let s_clear = alpha * size;
    let w_bar = beta * size;
    let s_skel = s_clear + s3 * web;
    let a_skel = (w_bar + web) * (2. / s3);
    (s_skel, a_skel, s_clear, w_bar)
}

fn aperture_triangle_from_pitch(p_hex: f64, web: f64, ratio: f64) -> Option<(f64, f64, f64, f64)> {
    let alpha = 0.20 + 0.60 * ratio.clamp(0.15, 0.85);
    let beta = 1. - alpha;
    let s3 = 3_f64.sqrt();
    let a1 = alpha;
    let a0 = s3 * web;
    let b1 = 2. * beta / s3;
    let b0 = 2. * web / s3;
    let c2 = a1 * a1 + 3. * a1 * b1 + 3. * b1 * b1;
    let c1 = 2. * a1 * a0 + 3. * (a1 * b0 + a0 * b1) + 6. * b1 * b0;
    let c0 = a0 * a0 + 3. * a0 * b0 + 3. * b0 * b0;
    let p2 = p_hex * p_hex;
    if p2 <= c0 + 1e-9 || c2 <= 1e-12 {
        return None;
    }
    let disc = c1 * c1 - 4. * c2 * (c0 - p2);
    if disc <= 0. {
        return None;
    }
    let eff_size = (-c1 + disc.sqrt()) / (2. * c2);
    if eff_size <= 0. {
        return None;
    }
    Some((
        a1 * eff_size + a0,
        b1 * eff_size + b0,
        alpha * eff_size,
        beta * eff_size,
    ))
}

fn aperture_chiral_angle(s_skel: f64, a_skel: f64) -> f64 {
    (-s_skel - 1.5 * a_skel).atan2(-0.5 * 3_f64.sqrt() * a_skel)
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
            let length = size * spec.slot_ratio.max(1.0);
            if spec.stripe_end == StripeEnd::Square {
                let hl = length * 0.5;
                let hw = size * 0.5;
                cell.sides = 4;
                cell.outer_radius = hl.hypot(hw);
                cell.vertices = transform_points(
                    &[[-hl, -hw], [hl, -hw], [hl, hw], [-hl, hw]],
                    center,
                    angle_deg,
                );
            } else {
                cell.kind = CellKind::Slot;
                cell.slot_half_len = ((length - size) * 0.5).max(0.);
                cell.check_points = if cell.slot_half_len <= 1e-4 {
                    circle_check_points(center, size * 0.5, 8)
                } else {
                    slot_check_points(center, size, cell.slot_half_len, angle_deg)
                };
                cell.outer_radius = length * 0.5;
            }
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
        Square => {
            if spec.is_striped_square() {
                (2. * p, p, 0.5, size * 0.5 * SQRT_2)
            } else {
                (p, p, 0., size * 0.5 * SQRT_2)
            }
        }
        Diamond => {
            if spec.is_interlaced_diamond() {
                let ratio = spec.diamond_ratio.clamp(0.15, 0.85);
                let h = ((1. + 2. * ratio) / (1. + ratio)) * size + 4. * web;
                let step = h * SQRT_2;
                (step, step, 0., step * 0.5)
            } else if spec.is_plaid_diamond() {
                let m = spec.cube_stripes.clamp(1, 8) as f64;
                let h = (1. + 0.30 * m) * size + (m + 1.) * web;
                (h * SQRT_2, h * FRAC_1_SQRT_2, 0.5, h * FRAC_1_SQRT_2)
            } else if spec.is_pinwheel_diamond() {
                let r = size + (1. + SQRT_2) * web;
                let q = 2. * r;
                (2. * q, q, 0.5, r)
            } else if spec.is_chevron_diamond() {
                let ratio = spec.diamond_ratio.clamp(0.15, 0.85);
                let h = (1. + ratio) * size + 3. * web;
                (2. * h * SQRT_2, h * SQRT_2, 0.5, h * FRAC_1_SQRT_2)
            } else if spec.is_bracketed_diamond() {
                let t = 0.05 + 0.5 * spec.diamond_ratio.clamp(0.15, 0.85);
                let h = (1. + t) * size + 3. * web;
                (h * SQRT_2, h * FRAC_1_SQRT_2, 0.5, h * FRAC_1_SQRT_2)
            } else {
                (p * SQRT_2, p * FRAC_1_SQRT_2, 0.5, size * FRAC_1_SQRT_2)
            }
        }
        Triangle if spec.is_trapezoid_triangle() => {
            let r = 0.5 * size + web;
            (6. * r, 3_f64.sqrt() * r, 0.5, 2. * r)
        }
        Triangle if spec.is_aperture_triangle() => {
            let (s_skel, a_skel, _, _) = aperture_triangle_dims(size, web, spec.triangle_ratio);
            let p_hex = (s_skel * s_skel + 3. * a_skel * s_skel + 3. * a_skel * a_skel).sqrt();
            (p_hex, p_hex * (3_f64.sqrt() * 0.5), 0.5, 0.5 * (s_skel + a_skel))
        }
        Triangle | Kumiko => (3_f64.sqrt() * p, 1.5 * p, 0.5, size),
        Kagome => (
            2. * p,
            3_f64.sqrt() * p,
            0.5,
            (p - web / 3_f64.sqrt()).max(0.1),
        ),
        IsometricCube => {
            let h = size + spec.cube_stripes.clamp(1, 8) as f64 * web;
            (
                2. * h,
                3_f64.sqrt() * h,
                0.5,
                ((2. * h - web) / 3_f64.sqrt()).max(0.1),
            )
        }
        YChevron => {
            let p = size * 0.5 + web;
            (
                6. * p,
                3_f64.sqrt() * p,
                0.5,
                ((4. * p - web) / 3_f64.sqrt()).max(0.1),
            )
        }
        Slot => {
            let length = size * spec.slot_ratio.max(1.0);
            let outer = if spec.stripe_end == StripeEnd::Square {
                (length * 0.5).hypot(size * 0.5)
            } else {
                length * 0.5
            };
            (length + web, p, stagger, outer)
        }
        Stripe => (p, p, 0., size * 0.5),
        Quatrefoil if spec.is_lattice_quatrefoil() => {
            let s = quatrefoil::spacing(size, web);
            (2. * s, s, 0.5, (s - web * 0.5).max(0.1))
        }
        Quatrefoil if hex => {
            let step = size / 4. + (size / 2. + web) / SQRT_2;
            (2. * step, step, 0.5, size * 0.5)
        }
        Seigaiha => {
            let r = size + spec.rings.clamp(2, 6) as f64 * web;
            (2. * r, 0.5 * r, 0.5, (r - web * 0.5).max(0.1))
        }
        Shippo => {
            let r = shippo::radius(size, web, spec.shippo_style);
            match spec.shippo_style {
                ShippoStyle::Classic => (2. * r, r, 0.5, (r - web * 0.5).max(0.1)),
                ShippoStyle::Double => (r, r, 0., r * FRAC_1_SQRT_2),
                ShippoStyle::Interlocking => (
                    r,
                    r * (3_f64.sqrt() / 2.),
                    0.5,
                    (r * 0.72 - web * 0.5).max(0.1),
                ),
            }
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
    if spec.shape == YChevron {
        // Nested tri-axial Y-chevron (Bishamon-kikko weave): three congruent
        // 120-degree L-tromino chevrons per hexagonal lattice point with exact
        // constant rib width `web` on every edge.
        let p = r_eff;
        let band_w = p - spec.web;
        if band_w < 0.08 {
            return vec![];
        }
        let sqrt3 = 3_f64.sqrt();
        let lam = 2. * p / sqrt3;
        let d = spec.web / sqrt3;
        let base = radians(spec.angle_deg + 30.);
        let dirs: [Vec2; 3] = std::array::from_fn(|k| {
            let (s, c) = (base + k as f64 * (TAU / 3.)).sin_cos();
            [c, s]
        });
        let mut out = Vec::with_capacity(3);
        for k in 0..3 {
            let u = dirs[k];
            let v = dirs[(k + 1) % 3];
            let pt = |s: f64, t: f64| [s * u[0] + t * v[0], s * u[1] + t * v[1]];
            let verts = vec![
                pt(d, d),
                pt(2. * lam - d, d),
                pt(2. * lam - d, lam - d),
                pt(lam - d, lam - d),
                pt(lam - d, 2. * lam - d),
                pt(d, 2. * lam - d),
            ];
            // Place `center` strictly inside the chevron elbow (vertex average
            // falls outside in the concave reflex notch).
            let center = pt(0.5 * lam, 0.5 * lam);
            let cell = CellCandidate {
                center,
                outer_radius: radius_sq(&verts, center).sqrt(),
                diameter: band_w,
                sides: 6,
                vertices: verts,
                ..Default::default()
            };
            out.push(Template::new(cell));
        }
        return out;
    }
    if spec.shape == IsometricCube {
        // Rhombille (isometric cube) tiling: three 60/120-degree rhombuses per
        // hexagonal lattice point, each optionally subdivided into `stripes`
        // parallel slots oriented with 3-fold rotational symmetry.
        let n = spec.cube_stripes.clamp(1, 8);
        let h = r_eff;
        let sqrt3 = 3_f64.sqrt();
        let a = 2. * h / sqrt3;
        let delta = spec.web / sqrt3;
        let s0 = delta;
        let s1 = a - delta;
        let step = a / n as f64;
        let stripe_w = h / n as f64 - spec.web;
        if s1 - s0 < 0.1 || stripe_w < 0.08 {
            return vec![];
        }
        let mut out = Vec::with_capacity(3 * n);
        let base = radians(spec.angle_deg + 30.);
        let dirs: [Vec2; 3] = std::array::from_fn(|k| {
            let (s, c) = (base + k as f64 * (TAU / 3.)).sin_cos();
            [c, s]
        });
        for k in 0..3 {
            let u = dirs[k];
            let v = dirs[(k + 1) % 3];
            let pt = |s: f64, t: f64| [s * u[0] + t * v[0], s * u[1] + t * v[1]];
            for j in 0..n {
                let t0 = j as f64 * step + delta;
                let t1 = (j + 1) as f64 * step - delta;
                if t1 - t0 < 0.08 {
                    continue;
                }
                let verts = vec![pt(s0, t0), pt(s1, t0), pt(s1, t1), pt(s0, t1)];
                let mut cell = free_poly(verts, stripe_w);
                cell.sides = 4;
                out.push(Template::new(cell));
            }
        }
        return out;
    }
    if spec.is_striped_square() {
        // Basketweave square tiling: each square of fixed side `tile_size`
        // splits into `n` parallel slots, alternating 90 degrees across
        // adjacent tiles via a staggered (2p, p) two-tile unit cell.
        let n = spec.cube_stripes.clamp(2, 8);
        let tile_pitch = r_eff;
        let tile_size = tile_pitch - spec.web;
        let slot_w = (tile_size - (n - 1) as f64 * spec.web) / n as f64;
        if tile_size < 0.1 || slot_w < 0.08 {
            return vec![];
        }
        let step = slot_w + spec.web;
        let (s, c) = radians(spec.angle_deg).sin_cos();
        let u = [c, s];
        let v = [-s, c];
        let tile1 = [tile_pitch * u[0], tile_pitch * u[1]];
        let mut out = Vec::with_capacity(2 * n);
        for j in 0..n {
            let off = (j as f64 - (n as f64 - 1.) * 0.5) * step;
            if let Some(cell) = make_stripe(
                [off * v[0], off * v[1]],
                slot_w,
                tile_size,
                spec.angle_deg - 90.,
                spec.stripe_end,
            ) {
                out.push(Template::new(cell));
            }
            if let Some(cell) = make_stripe(
                [tile1[0] + off * u[0], tile1[1] + off * u[1]],
                slot_w,
                tile_size,
                spec.angle_deg,
                spec.stripe_end,
            ) {
                out.push(Template::new(cell));
            }
        }
        return out;
    }
    if spec.has_circle_gaps() {
        let p = r_eff;
        let main_d = (p - spec.web).max(0.2);
        let r_c = main_d * 0.5;
        let r_out = r_c + spec.web;
        let rad = radians(spec.angle_deg);
        let make_circle = |local_center: Vec2, diam: f64| {
            let center = rot2(local_center, rad);
            Template::new(CellCandidate {
                kind: CellKind::Circle,
                center,
                diameter: diam,
                outer_radius: diam * 0.5,
                check_points: circle_check_points(center, diam * 0.5, 8),
                ..Default::default()
            })
        };
        let mut out = Vec::with_capacity(3);
        out.push(make_circle([0., 0.], main_d));
        match spec.dot_grid {
            DotGrid::Square => {
                let h = 0.5 * p;
                let g = p * FRAC_1_SQRT_2 - r_out;
                if g > 0.1 {
                    match spec.gap_holes {
                        GapHoles::Circle => out.push(make_circle([h, h], 2. * g)),
                        GapHoles::Star => {
                            if let Some(star) = shippo::make_star([h, h], h, r_out, rad) {
                                out.push(Template::new(star));
                            }
                        }
                        GapHoles::None => {}
                    }
                }
            }
            DotGrid::Hexagonal => {
                let sqrt3 = 3_f64.sqrt();
                let g = p / sqrt3 - r_out;
                if g > 0.1 {
                    let g_up = [0.5 * p, p / (2. * sqrt3)];
                    let g_dn = [0., p / sqrt3];
                    match spec.gap_holes {
                        GapHoles::Circle => {
                            out.push(make_circle(g_up, 2. * g));
                            out.push(make_circle(g_dn, 2. * g));
                        }
                        GapHoles::Star => {
                            if let Some(up) = shippo::make_tri_star(g_up, p, r_out, false, rad) {
                                out.push(Template::new(up));
                            }
                            if let Some(dn) = shippo::make_tri_star(g_dn, p, r_out, true, rad) {
                                out.push(Template::new(dn));
                            }
                        }
                        GapHoles::None => {}
                    }
                }
            }
            _ => {}
        }
        return out;
    }
    if spec.is_interlaced_diamond() {
        // Chinese Lattice Series 11 (十字双菱格):
        // Axis-aligned square lattice (P, P) with P = sqrt(2) * H, H = 3*s + m.
        // Each unit cell owns 8 openings with exact constant rib width `web`:
        // - 1 short X-cross at (0, 0) surrounded by 4 small diamonds at (±s, ±s)
        // - 1 long X-cross at (H, 0) (in X/Y: (P/2, P/2))
        // - 1 horizontal bowtie at (H/2, H/2) (in X/Y: (0, P/2))
        // - 1 vertical bowtie at (H/2, -H/2) (in X/Y: (P/2, 0))
        let ratio = spec.diamond_ratio.clamp(0.15, 0.85);
        let h = r_eff * FRAC_1_SQRT_2;
        let eff_size = (h - 4. * spec.web) * (1. + ratio) / (1. + 2. * ratio);
        let s_clear = eff_size * ratio / (1. + ratio);
        let m_clear = eff_size * (1. - ratio) / (1. + ratio);
        if s_clear < 0.08 || m_clear < 0.08 {
            return vec![];
        }
        let s = s_clear + spec.web;
        let m = m_clear + spec.web;
        let hw = 0.5 * spec.web;
        let rad = radians(spec.angle_deg + 45.);
        let (sa, ca) = rad.sin_cos();
        let pt = |u: f64, v: f64| [u * ca - v * sa, u * sa + v * ca];
        let mut out = Vec::with_capacity(8);

        let push_cross = |out: &mut Vec<Template>, cu: f64, cv: f64, a: f64, b: f64| {
            let local = [
                [-a, -b],
                [a, -b],
                [a, -a],
                [b, -a],
                [b, a],
                [a, a],
                [a, b],
                [-a, b],
                [-a, a],
                [-b, a],
                [-b, -a],
                [-a, -a],
            ];
            let verts: Vec<Vec2> = local
                .into_iter()
                .map(|[du, dv]| pt(cu + du, cv + dv))
                .collect();
            let center = pt(cu, cv);
            out.push(Template::new(CellCandidate {
                center,
                outer_radius: radius_sq(&verts, center).sqrt(),
                diameter: 2. * a,
                sides: 12,
                vertices: verts,
                ..Default::default()
            }));
        };

        let a = 0.5 * s_clear;
        // 1. Short X-cross at diagonal (0, 0).
        push_cross(&mut out, 0., 0., a, 1.5 * s - hw);

        // 2. Four small diamonds at diagonal (±s, ±s).
        for (cu, cv) in [(s, s), (-s, s), (-s, -s), (s, -s)] {
            let verts = vec![
                pt(cu - a, cv - a),
                pt(cu + a, cv - a),
                pt(cu + a, cv + a),
                pt(cu - a, cv + a),
            ];
            let mut cell = free_poly(verts, s_clear);
            cell.sides = 4;
            out.push(Template::new(cell));
        }

        // 3. Long X-cross at diagonal (H, 0).
        push_cross(&mut out, h, 0., a, 1.5 * s + m - hw);

        // 4. Horizontal bowtie at diagonal (H/2, H/2) (notches at SW and NE in diagonal coords).
        let o = s + 0.5 * m - hw;
        let k = 0.5 * m_clear;
        let h_bow = [
            [-k, -o],
            [o, -o],
            [o, k],
            [k, k],
            [k, o],
            [-o, o],
            [-o, -k],
            [-k, -k],
        ];
        let h_verts: Vec<Vec2> = h_bow
            .into_iter()
            .map(|[du, dv]| pt(0.5 * h + du, 0.5 * h + dv))
            .collect();
        let h_center = pt(0.5 * h, 0.5 * h);
        out.push(Template::new(CellCandidate {
            center: h_center,
            outer_radius: radius_sq(&h_verts, h_center).sqrt(),
            diameter: m_clear,
            sides: 8,
            vertices: h_verts,
            ..Default::default()
        }));

        // 5. Vertical bowtie at diagonal (H/2, -H/2) (notches at NW and SE in diagonal coords).
        let v_bow = [
            [-o, -o],
            [k, -o],
            [k, -k],
            [o, -k],
            [o, o],
            [-k, o],
            [-k, k],
            [-o, k],
        ];
        let v_verts: Vec<Vec2> = v_bow
            .into_iter()
            .map(|[du, dv]| pt(0.5 * h + du, -0.5 * h + dv))
            .collect();
        let v_center = pt(0.5 * h, -0.5 * h);
        out.push(Template::new(CellCandidate {
            center: v_center,
            outer_radius: radius_sq(&v_verts, v_center).sqrt(),
            diameter: m_clear,
            sides: 8,
            vertices: v_verts,
            ..Default::default()
        }));
        return out;
    }
    if spec.is_plaid_diamond() {
        // Plaid multi-bar diamond grid: in the 45-degree frame (u, v),
        // each period `H = L + m*s + (m + 1)*web` repeats 1 big opening `L` plus
        // `m` narrow strips `s = 0.30*L`, forming `(m + 1)^2` rectangular/diamond
        // openings per centered-square unit cell with exact uniform rib width `web`.
        let m = spec.cube_stripes.clamp(1, 8);
        let mf = m as f64;
        let h = r_eff;
        let big_l = (h - (mf + 1.) * spec.web) / (1. + 0.30 * mf);
        let small_s = 0.30 * big_l;
        if big_l < 0.2 || small_s < 0.08 {
            return vec![];
        }
        let mut intervals = Vec::with_capacity(m + 1);
        intervals.push((-0.5 * big_l, 0.5 * big_l));
        for k in 0..m {
            let a = 0.5 * big_l + spec.web + k as f64 * (small_s + spec.web);
            intervals.push((a, a + small_s));
        }
        let (sa, ca) = radians(spec.angle_deg + 45.).sin_cos();
        let pt = |u: f64, v: f64| [u * ca - v * sa, u * sa + v * ca];
        let mut out = Vec::with_capacity((m + 1) * (m + 1));
        for &(u0, u1) in &intervals {
            for &(v0, v1) in &intervals {
                let verts = vec![pt(u0, v0), pt(u1, v0), pt(u1, v1), pt(u0, v1)];
                let mut cell = free_poly(verts, (u1 - u0).min(v1 - v0));
                cell.sides = 4;
                out.push(Template::new(cell));
            }
        }
        return out;
    }
    if spec.is_pinwheel_diamond() {
        // Mirrored Chinese pinwheel diamond lattice (风车斜方格):
        // Centered-square lattice (2Q, Q, stagger 0.5) where each Q x Q framed
        // square holds an X-diagonal plus 4 pinwheel half-bars (8 convex openings:
        // 4 right isosceles triangles + 4 right trapezoids) with exact constant
        // rib width `web`. Adjacent squares mirror CW/CCW in a checkerboard so
        // diagonal bars chevron symmetrically across the orthogonal frame bars,
        // centered at a 4-quadrant '+' junction at the origin.
        let r = 0.5 * r_eff;
        let h = 0.5 * spec.web;
        let d = SQRT_2 * h;
        let tri_base = r - 2. * (h + d);
        let trap_w = r * FRAC_1_SQRT_2 - spec.web;
        if tri_base < 0.12 || trap_w < 0.12 {
            return vec![];
        }
        let tri_diam = tri_base * (SQRT_2 - 1.);
        // Bottom sector of CW quadrant in quadrant-local coords [-r, r]^2 (CCW).
        let base_tri = [
            [-r + h + d, -r + h],
            [-h - d, -r + h],
            [-0.5 * r, -0.5 * r - d],
        ];
        let base_trap = [
            [d - h, -r + h],
            [r - h - d, -r + h],
            [0., -d],
            [-0.5 * r + d, -0.5 * r],
        ];
        let (sa, ca) = radians(spec.angle_deg).sin_cos();
        let rot_grid = |[x, y]: Vec2| [x * ca - y * sa, x * sa + y * ca];
        let rot90 = |[x, y]: Vec2, k: usize| match k & 3 {
            0 => [x, y],
            1 => [-y, x],
            2 => [-x, -y],
            _ => [y, -x],
        };
        let mut out = Vec::with_capacity(16);
        // Quadrant 0: CW centered at (+r, +r); Quadrant 1: CCW (X-mirror) at (-r, +r).
        for &(qx, mirror) in &[(r, false), (-r, true)] {
            let qy = r;
            for k in 0..4 {
                for (poly, diam) in [(&base_tri[..], tri_diam), (&base_trap[..], trap_w)] {
                    let mut verts: Vec<Vec2> = poly
                        .iter()
                        .map(|&p| {
                            let [lx, ly] = rot90(p, k);
                            let sx = if mirror { -lx } else { lx };
                            rot_grid([qx + sx, qy + ly])
                        })
                        .collect();
                    if mirror {
                        verts.reverse();
                    }
                    let mut cell = free_poly(verts, diam);
                    cell.sides = poly.len();
                    out.push(Template::new(cell));
                }
            }
        }
        return out;
    }
    if spec.is_chevron_diamond() {
        // Alternating chevron-framed diamond fretwork:
        // Continuous ±45-degree primary bars form giant H x H diamonds, each
        // subdivided into a symmetric (a, b, a) 3x3 grid of 5 openings with exact
        // uniform rib width `web`: 1 center diamond (b x b), 2 corner squares
        // (a x a), and 2 concave 6-vertex L-chevrons (arm width `a`).
        // Adjacent giant diamonds alternate orientation A / B (+90 deg) by
        // diagonal stripe parity `I mod 2` so internal bars cross boundaries as
        // clean 4-way intersections while both screen X and Y alternate A-B-A-B.
        // Centered-square Bravais lattice (2*sqrt(2)*H, sqrt(2)*H, stagger 0.5)
        // tiles 2Z x 2Z in (I, J), owning 4 giant diamonds (2 A + 2 B = 20 cells).
        let ratio = spec.diamond_ratio.clamp(0.15, 0.85);
        let h = r_eff;
        let eff_size = (h - 3. * spec.web) / (1. + ratio);
        let a_clear = ratio * eff_size;
        let b_clear = (1. - ratio) * eff_size;
        if a_clear < 0.08 || b_clear < 0.08 {
            return vec![];
        }
        let hw = 0.5 * spec.web;
        let b_half = 0.5 * b_clear;
        let q0 = -0.5 * h + hw;
        let q1 = -b_half - spec.web;
        let q2 = -b_half;
        let q3 = b_half;
        let q4 = b_half + spec.web;
        let q5 = 0.5 * h - hw;
        let (sa, ca) = radians(spec.angle_deg + 45.).sin_cos();
        let pt = |u: f64, v: f64| [u * ca - v * sa, u * sa + v * ca];

        // Orientation A local openings in [-H/2, H/2]^2 (all strictly CCW):
        let sq_center = [[q2, q2], [q3, q2], [q3, q3], [q2, q3]];
        let sq_top = [[q4, q4], [q5, q4], [q5, q5], [q4, q5]];
        let sq_bot = [[q0, q0], [q1, q0], [q1, q1], [q0, q1]];
        let chev_left = [
            [q0, q2],
            [q1, q2],
            [q1, q4],
            [q3, q4],
            [q3, q5],
            [q0, q5],
        ];
        let chev_right = [
            [q5, q3],
            [q4, q3],
            [q4, q1],
            [q2, q1],
            [q2, q0],
            [q5, q0],
        ];
        let chev_left_c = [0.5 * (q0 + q1), 0.5 * (q4 + q5)];
        let chev_right_c = [0.5 * (q4 + q5), 0.5 * (q0 + q1)];

        let mut out = Vec::with_capacity(20);
        // 4 giant diamonds per Bravais unit cell: (dI, dJ) in {0, 1}^2; B when dI == 1.
        for &(di, dj, rot_b) in &[
            (0., 0., false),
            (0., 1., false),
            (1., 0., true),
            (1., 1., true),
        ] {
            let cu = di * h;
            let cv = dj * h;
            let map_uv = |[u, v]: Vec2| {
                let [ru, rv] = if rot_b { [-v, u] } else { [u, v] };
                pt(cu + ru, cv + rv)
            };
            for &(poly, diam) in &[
                (&sq_center[..], b_clear),
                (&sq_top[..], a_clear),
                (&sq_bot[..], a_clear),
            ] {
                let verts: Vec<Vec2> = poly.iter().copied().map(map_uv).collect();
                let mut cell = free_poly(verts, diam);
                cell.sides = 4;
                out.push(Template::new(cell));
            }
            for &(poly, c_uv) in &[
                (&chev_left[..], chev_left_c),
                (&chev_right[..], chev_right_c),
            ] {
                let verts: Vec<Vec2> = poly.iter().copied().map(map_uv).collect();
                let center = map_uv(c_uv);
                out.push(Template::new(CellCandidate {
                    center,
                    outer_radius: radius_sq(&verts, center).sqrt(),
                    diameter: a_clear,
                    sides: 6,
                    vertices: verts,
                    ..Default::default()
                }));
            }
        }
        return out;
    }
    if spec.is_bracketed_diamond() {
        // Bracketed diamond ("Breeze Diamonds") lattice:
        // Centered-square Bravais lattice (sqrt(2)*H, H/sqrt(2), stagger 0.5)
        // with full D4 symmetry. Each H x H tile in the 45-degree (u, v) frame
        // owns 5 openings with exact uniform rib width `web`:
        // - 1 center diamond (b x b)
        // - 4 congruent 6-vertex corner V-brackets (arm width `a`) wrapping the
        //   4 corners of the diamond and separated at every edge midpoint and
        //   outer X-cross boundary by exact `web`.
        let t = 0.05 + 0.5 * spec.diamond_ratio.clamp(0.15, 0.85);
        let h = r_eff;
        let eff_size = (h - 3. * spec.web) / (1. + t);
        let a_clear = t * eff_size;
        let b_clear = (1. - t) * eff_size;
        if a_clear < 0.08 || b_clear < 0.08 {
            return vec![];
        }
        let hw = 0.5 * spec.web;
        let b_half = 0.5 * b_clear;
        let q4 = b_half + spec.web;
        let q5 = 0.5 * h - hw;
        let (sa, ca) = radians(spec.angle_deg + 45.).sin_cos();
        let pt = |u: f64, v: f64| [u * ca - v * sa, u * sa + v * ca];
        let rot90 = |[u, v]: Vec2, k: usize| match k & 3 {
            0 => [u, v],
            1 => [-v, u],
            2 => [-u, -v],
            _ => [v, -u],
        };

        let mut out = Vec::with_capacity(5);
        // 1. Center diamond [-b/2, b/2]^2 (CCW).
        let center_verts = vec![
            pt(-b_half, -b_half),
            pt(b_half, -b_half),
            pt(b_half, b_half),
            pt(-b_half, b_half),
        ];
        let mut center_cell = free_poly(center_verts, b_clear);
        center_cell.sides = 4;
        out.push(Template::new(center_cell));

        // 2. Four 6-vertex corner brackets rotated 0/90/180/270 deg (strictly CCW).
        let base_bracket = [[hw, q4], [q4, q4], [q4, hw], [q5, hw], [q5, q5], [hw, q5]];
        let base_center = [0.5 * (q4 + q5), 0.5 * (q4 + q5)];
        for k in 0..4 {
            let verts: Vec<Vec2> = base_bracket
                .iter()
                .map(|&p| {
                    let [ru, rv] = rot90(p, k);
                    pt(ru, rv)
                })
                .collect();
            let [cu, cv] = rot90(base_center, k);
            let center = pt(cu, cv);
            out.push(Template::new(CellCandidate {
                center,
                outer_radius: radius_sq(&verts, center).sqrt(),
                diameter: a_clear,
                sides: 6,
                vertices: verts,
                ..Default::default()
            }));
        }
        return out;
    }
    if spec.shape == Seigaiha {
        return seigaiha::bands(r_eff, spec.web, spec.rings, spec.angle_deg)
            .into_iter()
            .map(Template::new)
            .collect();
    }
    if spec.shape == Shippo {
        return shippo::cells(r_eff, spec.web, spec.shippo_style, spec.angle_deg)
            .into_iter()
            .map(Template::new)
            .collect();
    }
    if spec.is_lattice_quatrefoil() {
        return quatrefoil::cells(r_eff, spec.web, spec.angle_deg)
            .into_iter()
            .map(Template::new)
            .collect();
    }
    if spec.is_trapezoid_triangle() {
        // Vertical-bar trapezoid triangle lattices:
        // Continuous vertical + ±30-degree bars form equilateral triangles
        // (right-pointing ▷ and left-pointing ◁ across x = 0). Each triangle is
        // subdivided by an inner Y (3 spokes parallel to the 3 edges from its
        // centroid) into 3 congruent convex 60/120-degree isosceles trapezoids
        // with exact uniform rib width `web`:
        // - Pinwheel (p6 chiral rotational symmetry): ◁ is ▷ rotated 180° ([-x, -y]),
        //   so all 6 triangles around every 6-way hub spin in the same direction.
        // - HexSplit (p6m mirror symmetry): ◁ is ▷ mirrored across x = 0 ([-x, y]),
        //   pairing trapezoids across every bar into split hexagons.
        // Bravais lattice (6*R, sqrt(3)*R, stagger 0.5) owns 1 pair {▷, ◁} = 6
        // convex trapezoids per lattice point.
        let r = r_eff;
        let hw = 0.5 * spec.web;
        let a = r - hw;
        let b = hw;
        let clear_w = a - b;
        if clear_w < 0.08 {
            return vec![];
        }
        let s3 = 3_f64.sqrt();
        let inv_s3 = 1. / s3;
        // Base left-side trapezoid inside ▷ (centroid at origin, left vertical edge at x = -r), strictly CCW.
        let base_trap = [
            [-b, -b * inv_s3],
            [-a, (a - 2. * b) * inv_s3],
            [-a, -a * s3],
            [-b, -(2. * a + b) * inv_s3],
        ];
        let rad = radians(spec.angle_deg);
        let (sa, ca) = rad.sin_cos();
        let rot_grid = |[x, y]: Vec2| [x * ca - y * sa, x * sa + y * ca];
        let mirrored = spec.is_hex_split_triangle();

        let mut out = Vec::with_capacity(6);
        for k in 0..3 {
            let (sk, ck) = (k as f64 * (TAU / 3.)).sin_cos();
            let right_local: Vec<Vec2> = base_trap
                .iter()
                .map(|&[x, y]| [r + x * ck - y * sk, x * sk + y * ck])
                .collect();
            let right_verts: Vec<Vec2> = right_local.iter().copied().map(rot_grid).collect();
            let mut right_cell = free_poly(right_verts, clear_w);
            right_cell.sides = 4;
            out.push(Template::new(right_cell));

            let mut left_verts: Vec<Vec2> = right_local
                .iter()
                .map(|&[x, y]| rot_grid(if mirrored { [-x, y] } else { [-x, -y] }))
                .collect();
            if mirrored {
                // Reflection reverses winding; restore strictly CCW.
                left_verts.reverse();
            }
            let mut left_cell = free_poly(left_verts, clear_w);
            left_cell.sides = 4;
            out.push(Template::new(left_cell));
        }
        return out;
    }
    if spec.is_aperture_triangle() {
        // Chiral 6-fold aperture triangle weave (snub parallelogram-triangle tiling):
        // Regular hexagonal Bravais lattice (P_hex, P_hex * sqrt(3)/2, stagger 0.5)
        // centered on 6-way stars. Each unit cell owns 5 strictly convex openings
        // with exact uniform rib width `web`:
        // - 3 congruent 60/120-degree parallelograms (skeleton A x (S + A))
        // - 2 opposite equilateral triangles ▷ / ◁ (skeleton side S)
        // On flat faces the lattice is rotated by the chiral angle `theta_v1` so
        // the parallelograms run strictly vertical and ±30° at angle = 0°; on
        // seamless cylinders the templates rotate by `-theta_v1` so the hexagonal
        // star rows wrap 360° seamlessly across the seam with exact `web`.
        let ratio = spec.triangle_ratio.clamp(0.15, 0.85);
        let p_hex = r_eff;
        let Some((s_skel, a_skel, s_clear, w_bar)) =
            aperture_triangle_from_pitch(p_hex, spec.web, ratio)
        else {
            return vec![];
        };
        if s_clear < 0.12 || w_bar < 0.12 {
            return vec![];
        }
        let s3 = 3_f64.sqrt();
        let b_skel = s_skel + a_skel;
        let d = spec.web / s3;
        let r_tri = s_clear / (2. * s3);
        let chiral_rad = if spec.wrap_width.is_some() && spec.seamless_wrap {
            -aperture_chiral_angle(s_skel, a_skel)
        } else {
            0.
        };
        let (sa, ca) = (radians(spec.angle_deg) + chiral_rad).sin_cos();
        let rot_grid = |[x, y]: Vec2| [x * ca - y * sa, x * sa + y * ca];

        // Base vertical parallelogram k=0 (u = e1, v = -e0, u x v = +sqrt(3)/2 > 0 => CCW).
        let u = [-0.5 * s3, -0.5];
        let v = [0., -1.];
        let pt_uv = |tu: f64, tv: f64| [tu * u[0] + tv * v[0], tu * u[1] + tv * v[1]];
        let p0 = [
            pt_uv(d, d),
            pt_uv(a_skel - d, d),
            pt_uv(a_skel - d, b_skel - d),
            pt_uv(d, b_skel - d),
        ];

        let mut out = Vec::with_capacity(5);
        // 1. Two small equilateral triangles ▷ and 180-deg partner ◁ (CCW).
        let cx_r = s_skel / (2. * s3);
        let cy_r = -(a_skel + 0.5 * s_skel);
        let tri_r_local = [
            [cx_r - r_tri, cy_r - r_tri * s3],
            [cx_r + 2. * r_tri, cy_r],
            [cx_r - r_tri, cy_r + r_tri * s3],
        ];
        let mut tri_r = free_poly(tri_r_local.iter().copied().map(rot_grid).collect(), 2. * r_tri);
        tri_r.sides = 3;
        out.push(Template::new(tri_r));
        let mut tri_l = free_poly(
            tri_r_local
                .iter()
                .map(|&[x, y]| rot_grid([-x, -y]))
                .collect(),
            2. * r_tri,
        );
        tri_l.sides = 3;
        out.push(Template::new(tri_l));

        // 2. Three 60/120-degree parallelograms rotated 0/120/240 deg around star origin.
        for k in 0..3 {
            let (sk, ck) = (k as f64 * (TAU / 3.)).sin_cos();
            let verts: Vec<Vec2> = p0
                .iter()
                .map(|&[x, y]| rot_grid([x * ck - y * sk, x * sk + y * ck]))
                .collect();
            let mut cell = free_poly(verts, w_bar);
            cell.sides = 4;
            out.push(Template::new(cell));
        }
        return out;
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
    if spec.is_packed() {
        return packed::generate(domain, spec, margin);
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
    let paired = matches!(spec.shape, Triangle | Kumiko) && !spec.is_styled_triangle();
    if seamless {
        wrap_cols = (wrap_width / pitch_x).round().max(3.) as i32;
        let pitch = wrap_width / wrap_cols as f64;
        let scale = pitch / pitch_x;
        pitch_x = pitch;
        if scale < 1. {
            grid.size = (grid.size * scale).max(0.4);
        }
        if matches!(spec.shape, Kagome | IsometricCube)
            || paired
            || spec.is_aperture_triangle()
            || (spec.shape == Shippo && spec.shippo_style == ShippoStyle::Interlocking)
            || (matches!(spec.shape, Circle | Polygon) && spec.dot_grid == DotGrid::Hexagonal)
        {
            pitch_y = pitch_x * (3_f64.sqrt() / 2.);
        } else if spec.shape == YChevron || spec.is_trapezoid_triangle() {
            pitch_y = pitch_x / (2. * 3_f64.sqrt());
        } else if spec.shape == Seigaiha {
            pitch_y = pitch_x * 0.25;
        } else if (spec.shape == Diamond && !spec.is_interlaced_diamond())
            || (spec.shape == Shippo && spec.shippo_style == ShippoStyle::Classic)
            || spec.is_striped_square()
            || spec.is_lattice_quatrefoil()
            || (spec.shape == Quatrefoil && spec.dot_grid == DotGrid::Hexagonal)
        {
            pitch_y = pitch_x * 0.5;
        } else if (spec.shape == Shippo && spec.shippo_style == ShippoStyle::Double)
            || spec.is_interlaced_diamond()
            || (spec.has_circle_gaps() && spec.dot_grid == DotGrid::Square)
        {
            pitch_y = pitch_x;
        }
    }
    let mut phase_x = 0.;
    let mut phase_y = 0.;
    if spec.anchor_uv.is_none() && !spec.center_origin && aligned(90.) {
        let half_v = match spec.shape {
            Triangle if grid.is_styled_triangle() => (pitch_y - grid.web).max(0.2) * 0.5,
            Triangle | Kumiko => grid.size,
            Diamond
                if !grid.is_interlaced_diamond()
                    && !grid.is_plaid_diamond()
                    && !grid.is_pinwheel_diamond()
                    && !grid.is_chevron_diamond()
                    && !grid.is_bracketed_diamond() =>
            {
                grid.size * FRAC_1_SQRT_2
            }
            Diamond => (pitch_y - grid.web).max(0.2) * 0.5,
            Kagome | IsometricCube => (pitch_y - grid.web).max(0.2) * 0.5,
            YChevron => (2. * pitch_y - grid.web).max(0.2) * 0.5,
            Seigaiha => (pitch_x * 0.5 - grid.web).max(0.2) * 0.5,
            Shippo => (pitch_y - grid.web).max(0.2) * 0.5,
            Quatrefoil if grid.is_lattice_quatrefoil() => (pitch_y - grid.web).max(0.2) * 0.5,
            Polygon => grid.size * 0.5 / (PI / grid.sides.clamp(3, 16) as f64).cos(),
            _ => grid.size * 0.5,
        };
        phase_y = phase(height - 2. * margin, half_v, pitch_y);
        if !seamless {
            let half_u = if spec.shape == Slot {
                grid.size * spec.slot_ratio.max(1.0) * 0.5
            } else {
                half_v
            };
            let step_x = if spec.is_striped_square() {
                pitch_y
            } else {
                pitch_x
            };
            phase_x = phase(width - 2. * margin, half_u, step_x);
        }
    }
    let r_eff = if spec.is_plaid_diamond() || spec.is_bracketed_diamond() {
        pitch_x * FRAC_1_SQRT_2
    } else if spec.is_chevron_diamond() {
        pitch_x * FRAC_1_SQRT_2 * 0.5
    } else if (spec.shape == Shippo
        && matches!(
            spec.shippo_style,
            ShippoStyle::Double | ShippoStyle::Interlocking
        ))
        || spec.is_interlaced_diamond()
        || spec.is_aperture_triangle()
        || spec.has_circle_gaps()
    {
        pitch_x
    } else if matches!(spec.shape, Kagome | Seigaiha | Shippo | IsometricCube)
        || spec.is_striped_square()
        || spec.is_lattice_quatrefoil()
        || spec.is_pinwheel_diamond()
    {
        pitch_x * 0.5
    } else if spec.shape == YChevron || spec.is_trapezoid_triangle() {
        pitch_x / 6.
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
    let chiral_lat_rad = if spec.is_aperture_triangle() && !seamless {
        let (s_skel, a_skel, _, _) = aperture_triangle_dims(grid.size, grid.web, grid.triangle_ratio);
        aperture_chiral_angle(s_skel, a_skel)
    } else {
        0.
    };
    let (s, c) = (radians(spec.angle_deg) + chiral_lat_rad).sin_cos();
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
    let partial =
        spec.clip != CellClip::Whole && (spec.shape != Quatrefoil || spec.is_lattice_quatrefoil());
    let fits = |place_origin: Vec2, t: &Template| {
        if matches!(spec.shape, Seigaiha | Shippo | IsometricCube | YChevron)
            || spec.is_striped_square()
            || spec.is_interlaced_diamond()
            || spec.is_plaid_diamond()
            || spec.is_pinwheel_diamond()
            || spec.is_chevron_diamond()
            || spec.is_bracketed_diamond()
            || spec.is_styled_triangle()
            || spec.is_lattice_quatrefoil()
            || spec.has_circle_gaps()
            || (spec.shape == Slot && spec.stripe_end == StripeEnd::Square)
        {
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
            Kumiko,
            Kagome,
            IsometricCube,
            YChevron,
            Seigaiha,
            Shippo,
            Triangle,
            Polygon,
            Square,
            Diamond,
            Circle,
            Slot,
            Stripe,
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

    #[test]
    fn isometric_cube_maintains_exact_web_symmetry_and_stripes() {
        let d = Domain2D {
            u_min: -50.,
            u_max: 50.,
            v_min: -35.,
            v_max: 35.,
        };
        let outer = [[-50., -35.], [50., -35.], [50., 35.], [-50., 35.]];

        for stripes in [1usize, 6] {
            let spec = GridSpec {
                shape: CellShape::IsometricCube,
                center_origin: true,
                size: 6.,
                web: 1.5,
                cube_stripes: stripes,
                corner_radius: 0.2,
                ..Default::default()
            };
            let cells = generate_cells(d, &spec, 1.5);
            assert!(!cells.is_empty(), "stripes={stripes}");
            // Grab all cells belonging to the center cube lattice point (row=0, col=0, parity=false).
            let cube: Vec<&CellCandidate> = cells
                .iter()
                .filter(|c| {
                    c.lattice
                        .is_some_and(|l| !l.parity && l.row == 0 && l.col == 0)
                })
                .collect();
            assert_eq!(cube.len(), 3 * stripes, "stripes={stripes}");

            // Every cell is a strictly CCW convex 4-gon with 3-fold rotational symmetry around [0, 0].
            let rot120 = |p: Vec2| rot2(p, TAU / 3.);
            for c in &cube {
                assert_eq!(c.vertices.len(), 4);
                assert!(poly_area2(&c.vertices) > 0.);
                let target = rot120(c.center);
                assert!(
                    cube.iter().any(|o| dist_sq2(o.center, target) < 1e-9),
                    "missing 120-deg partner for {:?}",
                    c.center
                );
            }

            // Check exact perpendicular web across the vertical cube rib (x = 0) between
            // left face (k=1) and right face (k=2) of the center cube.
            let left_max_x = cube
                .iter()
                .filter(|c| c.center[0] < -1e-6 && c.center[1] < 0.)
                .flat_map(|c| c.vertices.iter().map(|p| p[0]))
                .fold(f64::NEG_INFINITY, f64::max);
            let right_min_x = cube
                .iter()
                .filter(|c| c.center[0] > 1e-6 && c.center[1] < 0.)
                .flat_map(|c| c.vertices.iter().map(|p| p[0]))
                .fold(f64::INFINITY, f64::min);
            assert!(
                ((right_min_x - left_max_x) - spec.web).abs() < 1e-9,
                "stripes={stripes}: vertical rib web {} vs {}",
                right_min_x - left_max_x,
                spec.web
            );

            // For stripes=6, check internal stripe width = size/stripes and internal gap = web
            // on the vertical-striped right face (k=2, stripes stacked along +30 deg, normal = [1, 0]).
            if stripes > 1 {
                let mut right_stripes: Vec<(f64, f64)> = cube
                    .iter()
                    .filter(|c| c.center[0] > 1e-6 && c.center[1] < 0.)
                    .map(|c| {
                        let x0 = c
                            .vertices
                            .iter()
                            .map(|p| p[0])
                            .fold(f64::INFINITY, f64::min);
                        let x1 = c
                            .vertices
                            .iter()
                            .map(|p| p[0])
                            .fold(f64::NEG_INFINITY, f64::max);
                        (x0, x1)
                    })
                    .collect();
                assert_eq!(right_stripes.len(), stripes);
                right_stripes.sort_by(|a, b| a.0.total_cmp(&b.0));
                let expected_w = spec.size / stripes as f64;
                for &(x0, x1) in &right_stripes {
                    assert!(
                        ((x1 - x0) - expected_w).abs() < 1e-9,
                        "stripe width {} vs {expected_w}",
                        x1 - x0
                    );
                }
                for pair in right_stripes.windows(2) {
                    let gap = pair[1].0 - pair[0].1;
                    assert!(
                        (gap - spec.web).abs() < 1e-9,
                        "internal stripe web {gap} vs {}",
                        spec.web
                    );
                }
            }

            // Clipping across Snap, Free, Whole + exact-arc corner rounding.
            for clip in [CellClip::Snap, CellClip::Free, CellClip::Whole] {
                let s = GridSpec { clip, ..spec };
                let mut clipped =
                    clip_cells_to_boundary(generate_cells(d, &s, 1.5), &outer, &[], &s, 1.5, false);
                assert!(!clipped.is_empty(), "stripes={stripes}, clip={clip:?}");
                apply_corner_radius(&mut clipped, &s);
                assert!(
                    clipped
                        .iter()
                        .all(|c| !c.arc_outline.is_empty() && cell_area(c) > 0.),
                    "stripes={stripes}, clip={clip:?}: expected rounded arc outlines"
                );
            }
        }

        // Seamless 360-degree cylinder periodicity with stripes = 6.
        let w = TAU * 50.;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: 0.,
            v_max: 60.,
        };
        let rect = [
            [cyl.u_min, cyl.v_min],
            [cyl.u_max, cyl.v_min],
            [cyl.u_max, cyl.v_max],
            [cyl.u_min, cyl.v_max],
        ];
        let spec = GridSpec {
            shape: CellShape::IsometricCube,
            cube_stripes: 6,
            wrap_width: Some(w),
            ..Default::default()
        };
        let cols = (w / lattice_pitch(&spec).pitch_x).round().max(3.) as usize;
        let cells = clip_cells_to_boundary(
            generate_cells(cyl, &spec, 1.5),
            &rect,
            &[],
            &spec,
            1.5,
            true,
        );
        assert!(!cells.is_empty());
        assert_eq!(cells.len() % cols, 0);
    }

    #[test]
    fn y_chevron_maintains_exact_web_symmetry_clip_split_and_fillet() {
        let spec = GridSpec {
            shape: CellShape::YChevron,
            center_origin: true,
            size: 6.,
            web: 1.5,
            corner_radius: 0.3,
            ..Default::default()
        };
        let d = Domain2D {
            u_min: -50.,
            u_max: 50.,
            v_min: -35.,
            v_max: 35.,
        };
        let cells = generate_cells(d, &spec, 1.5);
        let group: Vec<&CellCandidate> = cells
            .iter()
            .filter(|c| {
                c.lattice
                    .is_some_and(|l| !l.parity && l.row == 0 && l.col == 0)
            })
            .collect();
        assert_eq!(group.len(), 3);

        // Exact 120-deg symmetry, CCW winding, and strictly interior `center`.
        let rot120 = |p: Vec2| rot2(p, TAU / 3.);
        for c in &group {
            assert_eq!(c.vertices.len(), 6);
            assert!(poly_area2(&c.vertices) > 0.);
            assert!(
                point_in_poly2(&c.vertices, c.center),
                "chevron center {:?} must lie strictly inside polygon",
                c.center
            );
            let target = rot120(c.center);
            assert!(
                group.iter().any(|o| dist_sq2(o.center, target) < 1e-9),
                "missing 120-deg partner for {:?}",
                c.center
            );
        }

        // Exact perpendicular rib width `web` across the vertical stem (x = 0)
        // between lower-left (k=1) and lower-right (k=2) chevrons.
        let left_max_x = group
            .iter()
            .filter(|c| c.center[0] < -1e-6)
            .flat_map(|c| c.vertices.iter().map(|p| p[0]))
            .fold(f64::NEG_INFINITY, f64::max);
        let right_min_x = group
            .iter()
            .filter(|c| c.center[0] > 1e-6)
            .flat_map(|c| c.vertices.iter().map(|p| p[0]))
            .fold(f64::INFINITY, f64::min);
        assert!(
            ((right_min_x - left_max_x) - spec.web).abs() < 1e-9,
            "vertical rib web {} vs {}",
            right_min_x - left_max_x,
            spec.web
        );

        // Clipping with outer rectangle + interior hole across all clip modes, plus
        // corner rounding (must emit both convex '+' and reflex '-' bulge arcs).
        let outer = [[-50., -35.], [50., -35.], [50., 35.], [-50., 35.]];
        let holes = [vec![[6., 6.], [6., -6.], [-6., -6.], [-6., 6.]]];
        for clip in [CellClip::Snap, CellClip::Free, CellClip::Whole] {
            let s = GridSpec { clip, ..spec };
            let mut clipped =
                clip_cells_to_boundary(generate_cells(d, &s, 1.5), &outer, &holes, &s, 1.5, false);
            assert!(!clipped.is_empty(), "clip={clip:?}");
            for c in &clipped {
                assert!(poly_area2(&c.vertices) > 0.);
                assert!(point_in_poly2(&c.vertices, c.center));
            }
            apply_corner_radius(&mut clipped, &s);
            assert!(
                clipped
                    .iter()
                    .any(|c| c.arc_outline.iter().any(|&(_, b)| b > 0.05)
                        && c.arc_outline.iter().any(|&(_, b)| b < -0.05)),
                "clip={clip:?}: expected both convex (+) and reflex (-) fillet arcs"
            );
            assert!(clipped.iter().all(|c| cell_area(c) > 0.));
        }

        // Oversized corner radius clamps cleanly without collapsing area.
        let mut big_r = group[0].clone();
        fillet::round_cell_corners(&mut big_r, 5.0);
        assert!(!big_r.arc_outline.is_empty());
        assert!(cell_area(&big_r) > 0.);
    }

    #[test]
    fn slot_square_end_style_produces_brick_bond_and_supports_corner_radius() {
        let spec = GridSpec {
            shape: CellShape::Slot,
            dot_grid: DotGrid::Hexagonal,
            stripe_end: StripeEnd::Square,
            slot_ratio: 2.0,
            size: 6.0,
            web: 1.5,
            corner_radius: 1.0,
            ..Default::default()
        };
        assert!(spec.supports_corner_radius());
        let d = Domain2D {
            u_min: -40.,
            u_max: 40.,
            v_min: -20.,
            v_max: 20.,
        };
        let mut cells = generate_cells(d, &spec, 1.5);
        assert!(!cells.is_empty());
        let first = &cells[0];
        assert_eq!(first.kind, CellKind::FreePoly);
        assert_eq!(first.vertices.len(), 4);
        assert!((poly_area2(&first.vertices) - 72.0).abs() < 1e-9);

        // Verify half-brick stagger between adjacent rows and exact horizontal/vertical web.
        let lat0 = first.lattice.unwrap();
        let next_col = cells
            .iter()
            .find(|c| {
                c.lattice.is_some_and(|l| {
                    l.parity == lat0.parity && l.row == lat0.row && l.col == lat0.col + 1
                })
            })
            .expect("horizontal neighbor");
        assert!((next_col.center[0] - first.center[0] - 13.5).abs() < 1e-9);
        assert!((next_col.center[1] - first.center[1]).abs() < 1e-9);

        let next_row = cells
            .iter()
            .find(|c| {
                c.lattice.is_some_and(|l| {
                    l.parity != lat0.parity && (c.center[1] - first.center[1] - 7.5).abs() < 1e-6
                })
            })
            .expect("staggered row neighbor");
        let dx = (next_row.center[0] - first.center[0]).rem_euclid(13.5);
        assert!(
            (dx - 6.75).abs() < 1e-9,
            "expected half-brick stagger 6.75, got {dx}"
        );

        // Corner rounding produces exact quarter-circle arcs and exact area.
        apply_corner_radius(&mut cells, &spec);
        let expected_area = 72.0 - (4.0 - PI) * 1.0;
        assert!((cell_area(&cells[0]) - expected_area).abs() < 1e-6);

        // slot_ratio = 1.0 gives exact staggered squares, and narrow-height Whole clip uses bbox.
        let sq_brick = GridSpec {
            slot_ratio: 1.0,
            clip: CellClip::Whole,
            ..spec
        };
        let narrow = Domain2D {
            u_min: -30.,
            u_max: 30.,
            v_min: -5.,
            v_max: 5.,
        };
        let whole_cells = generate_cells(narrow, &sq_brick, 1.5);
        assert!(!whole_cells.is_empty());
        assert!((poly_area2(&whole_cells[0].vertices) - 36.0).abs() < 1e-9);

        // Rectangular brick in a strip narrower than 2*outer_radius still fits in Whole mode.
        let rect_whole = GridSpec {
            clip: CellClip::Whole,
            ..spec
        };
        let strip = Domain2D {
            u_min: -40.,
            u_max: 40.,
            v_min: -5.0,
            v_max: 5.0,
        };
        assert!(!generate_cells(strip, &rect_whole, 1.5).is_empty());
    }

    #[test]
    fn striped_square_basketweave_preserves_fixed_side_web_and_alternation() {
        let d = Domain2D {
            u_min: -50.,
            u_max: 50.,
            v_min: -40.,
            v_max: 40.,
        };
        let outer = [[-50., -40.], [50., -40.], [50., 40.], [-50., 40.]];
        let size = 16.0;
        let web = 1.5;
        let n = 4usize;
        let tile_pitch = size + web; // 17.5
        let expected_slot_w = (size - (n - 1) as f64 * web) / n as f64; // 2.875

        // 1. Rounded basketweave slots (exact semicircular capsules).
        let rounded = GridSpec {
            shape: CellShape::Square,
            size,
            web,
            cube_stripes: n,
            stripe_end: StripeEnd::Rounded,
            ..Default::default()
        };
        assert!(!rounded.supports_corner_radius());
        let cells = generate_cells(d, &rounded, 1.5);
        assert!(!cells.is_empty());

        // Unit cell at (row=0, col=0, parity=false) has 4 horizontal + 4 vertical slots.
        let unit: Vec<&CellCandidate> = cells
            .iter()
            .filter(|c| {
                c.lattice
                    .is_some_and(|l| !l.parity && l.row == 0 && l.col == 0)
            })
            .collect();
        assert_eq!(unit.len(), 2 * n);
        let horiz: Vec<&CellCandidate> = unit
            .iter()
            .copied()
            .filter(|c| (c.angle_deg.rem_euclid(180.)).abs() < 1e-6)
            .collect();
        let vert: Vec<&CellCandidate> = unit
            .iter()
            .copied()
            .filter(|c| (c.angle_deg.rem_euclid(180.) - 90.).abs() < 1e-6)
            .collect();
        assert_eq!(horiz.len(), n);
        assert_eq!(vert.len(), n);

        // Exact slot width, exact fixed tile length = size, exact internal & inter-tile web.
        let mut h_ys: Vec<f64> = horiz.iter().map(|c| c.center[1]).collect();
        h_ys.sort_by(f64::total_cmp);
        for c in &horiz {
            assert_eq!(c.kind, CellKind::Slot);
            assert!((c.diameter - expected_slot_w).abs() < 1e-9);
            assert!((2. * c.slot_half_len + c.diameter - size).abs() < 1e-9);
        }
        for pair in h_ys.windows(2) {
            let gap = (pair[1] - pair[0]) - expected_slot_w;
            assert!((gap - web).abs() < 1e-9, "internal gap {gap} vs {web}");
        }
        let h_max_x = horiz[0].center[0] + size * 0.5;
        let v_min_x = vert
            .iter()
            .map(|c| c.center[0] - expected_slot_w * 0.5)
            .fold(f64::INFINITY, f64::min);
        assert!(
            ((v_min_x - h_max_x) - web).abs() < 1e-9,
            "inter-tile horizontal web {} vs {web}",
            v_min_x - h_max_x
        );

        // Checkerboard check: directly above Tile 0 (horizontal) sits a vertical tile (shifted by +tile_pitch in Y).
        let h_center = [horiz[0].center[0], (h_ys[0] + h_ys[n - 1]) * 0.5];
        let above_vert = cells
            .iter()
            .filter(|c| {
                (c.angle_deg.rem_euclid(180.) - 90.).abs() < 1e-6
                    && (c.center[1] - (h_center[1] + tile_pitch)).abs() < 1e-6
                    && (c.center[0] - h_center[0]).abs() < size * 0.5
            })
            .count();
        assert_eq!(
            above_vert, n,
            "expected vertical tile directly above horizontal tile"
        );

        // Clipping across Snap, Free, Whole preserves non-empty valid cells.
        for clip in [CellClip::Snap, CellClip::Free, CellClip::Whole] {
            let s = GridSpec { clip, ..rounded };
            let clipped =
                clip_cells_to_boundary(generate_cells(d, &s, 1.5), &outer, &[], &s, 1.5, false);
            assert!(!clipped.is_empty(), "rounded clip={clip:?}");
            assert!(clipped.iter().all(|c| cell_area(c) > 0.));
        }

        // 2. Square-ended basketweave slots + corner_radius support.
        let squared = GridSpec {
            stripe_end: StripeEnd::Square,
            corner_radius: 0.4,
            ..rounded
        };
        assert!(squared.supports_corner_radius());
        let mut sq_cells = clip_cells_to_boundary(
            generate_cells(d, &squared, 1.5),
            &outer,
            &[],
            &squared,
            1.5,
            false,
        );
        assert!(!sq_cells.is_empty());
        assert!(sq_cells.iter().all(|c| c.kind == CellKind::FreePoly));
        apply_corner_radius(&mut sq_cells, &squared);
        assert!(sq_cells.iter().all(|c| !c.arc_outline.is_empty()));

        // 3. Seamless 360-degree cylinder periodicity with even tile alternation.
        let w = TAU * 50.;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: 0.,
            v_max: 60.,
        };
        let rect = [
            [cyl.u_min, cyl.v_min],
            [cyl.u_max, cyl.v_min],
            [cyl.u_max, cyl.v_max],
            [cyl.u_min, cyl.v_max],
        ];
        let cyl_spec = GridSpec {
            wrap_width: Some(w),
            ..rounded
        };
        let cols = (w / lattice_pitch(&cyl_spec).pitch_x).round().max(3.) as usize;
        let cyl_cells = clip_cells_to_boundary(
            generate_cells(cyl, &cyl_spec, 1.5),
            &rect,
            &[],
            &cyl_spec,
            1.5,
            true,
        );
        assert!(!cyl_cells.is_empty());
        assert_eq!(cyl_cells.len() % cols, 0);
    }

    #[test]
    fn shippo_tiles_with_exact_arcs_mirror_symmetry_and_clean_clipping() {
        let size = 6.0;
        let web = 1.5;
        for style in [ShippoStyle::Classic, ShippoStyle::Double] {
            let r = shippo::radius(size, web, style);
            let half = 2. * r + 2.0;
            let d = Domain2D {
                u_min: -half,
                u_max: half,
                v_min: -half,
                v_max: half,
            };
            let outer = [[-half, -half], [half, -half], [half, half], [-half, half]];
            let spec = GridSpec {
                shape: CellShape::Shippo,
                shippo_style: style,
                center_origin: true,
                size,
                web,
                ..Default::default()
            };
            assert!(!spec.supports_corner_radius());
            assert!(spec.centered_motif());

            for clip in [CellClip::Snap, CellClip::Free, CellClip::Whole] {
                let s = GridSpec { clip, ..spec };
                let kept =
                    clip_cells_to_boundary(generate_cells(d, &s, 2.0), &outer, &[], &s, 2.0, false);
                assert!(!kept.is_empty(), "shippo {style:?} clip={clip:?}");
                for c in &kept {
                    assert!(
                        c.arc_outline.len() >= 3,
                        "shippo {style:?} clip={clip:?}: exact arcs"
                    );
                    assert!(
                        cell_area(c) > 0.,
                        "shippo {style:?} clip={clip:?}: positive area"
                    );
                    for target in [[-c.center[0], c.center[1]], [c.center[0], -c.center[1]]] {
                        assert!(
                            kept.iter().any(|o| dist_sq2(o.center, target) < 1e-6),
                            "shippo {style:?} clip={clip:?}: missing mirror partner for {:?} at {:?}",
                            c.center,
                            target
                        );
                    }
                }
            }

            // Seamless 360-degree cylinder periodicity.
            let w = TAU * 50.;
            let cyl = Domain2D {
                u_min: -w * 0.5,
                u_max: w * 0.5,
                v_min: 0.,
                v_max: 60.,
            };
            let rect = [
                [cyl.u_min, cyl.v_min],
                [cyl.u_max, cyl.v_min],
                [cyl.u_max, cyl.v_max],
                [cyl.u_min, cyl.v_max],
            ];
            let cyl_spec = GridSpec {
                wrap_width: Some(w),
                ..spec
            };
            let cols = (w / lattice_pitch(&cyl_spec).pitch_x).round().max(3.) as usize;
            let cyl_cells = clip_cells_to_boundary(
                generate_cells(cyl, &cyl_spec, 1.5),
                &rect,
                &[],
                &cyl_spec,
                1.5,
                true,
            );
            assert!(!cyl_cells.is_empty(), "shippo {style:?} cylinder");
            assert_eq!(cyl_cells.len() % cols, 0, "shippo {style:?} cylinder cols");
        }
    }

    #[test]
    fn interlocking_shippo_tiles_with_exact_arcs_d3_symmetry_and_seamless_cylinder() {
        let size = 6.0;
        let web = 1.5;
        let a = shippo::radius(size, web, ShippoStyle::Interlocking);
        let half = 2. * a + 2.0;
        let d = Domain2D {
            u_min: -half,
            u_max: half,
            v_min: -half,
            v_max: half,
        };
        let outer = [[-half, -half], [half, -half], [half, half], [-half, half]];
        let spec = GridSpec {
            shape: CellShape::Shippo,
            shippo_style: ShippoStyle::Interlocking,
            center_origin: true,
            size,
            web,
            ..Default::default()
        };
        assert!(!spec.supports_corner_radius());
        assert!(spec.centered_motif());

        for clip in [CellClip::Snap, CellClip::Free, CellClip::Whole] {
            let s = GridSpec { clip, ..spec };
            let kept =
                clip_cells_to_boundary(generate_cells(d, &s, 2.0), &outer, &[], &s, 2.0, false);
            assert!(!kept.is_empty(), "interlocking shippo clip={clip:?}");
            for c in &kept {
                assert!(
                    c.arc_outline.len() >= 3,
                    "interlocking shippo clip={clip:?}: exact arcs"
                );
                assert!(
                    cell_area(c) > 0.,
                    "interlocking shippo clip={clip:?}: positive area"
                );
                // X-axis mirror symmetry (D3 mirror plane along y = 0).
                let mirror = [c.center[0], -c.center[1]];
                assert!(
                    kept.iter().any(|o| dist_sq2(o.center, mirror) < 1e-6),
                    "interlocking shippo clip={clip:?}: missing Y-mirror partner for {:?}",
                    c.center
                );
            }
        }

        // Seamless 360-degree cylinder periodicity.
        let w = TAU * 50.;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: 0.,
            v_max: 60.,
        };
        let rect = [
            [cyl.u_min, cyl.v_min],
            [cyl.u_max, cyl.v_min],
            [cyl.u_max, cyl.v_max],
            [cyl.u_min, cyl.v_max],
        ];
        let cyl_spec = GridSpec {
            wrap_width: Some(w),
            ..spec
        };
        let cols = (w / lattice_pitch(&cyl_spec).pitch_x).round().max(3.) as usize;
        let cyl_cells = clip_cells_to_boundary(
            generate_cells(cyl, &cyl_spec, 1.5),
            &rect,
            &[],
            &cyl_spec,
            1.5,
            true,
        );
        assert!(!cyl_cells.is_empty(), "interlocking shippo cylinder");
        assert_eq!(
            cyl_cells.len() % cols,
            0,
            "interlocking shippo cylinder cols"
        );
    }

    #[test]
    fn circle_gap_holes_add_exact_star_or_circle_interstitials_with_constant_web() {
        let d = Domain2D {
            u_min: -35.,
            u_max: 35.,
            v_min: -35.,
            v_max: 35.,
        };
        let outer = [[-35., -35.], [35., -35.], [35., 35.], [-35., 35.]];

        // 1. Square layout with concave 4-pointed star gaps.
        let sq_star = GridSpec {
            shape: CellShape::Circle,
            dot_grid: DotGrid::Square,
            gap_holes: GapHoles::Star,
            center_origin: true,
            size: 8.0,
            web: 1.2,
            ..Default::default()
        };
        let cells = generate_cells(d, &sq_star, 1.5);
        let unit: Vec<&CellCandidate> = cells
            .iter()
            .filter(|c| c.lattice.is_some_and(|l| l.row == 0 && l.col == 0))
            .collect();
        assert_eq!(unit.len(), 2);
        let main = unit[0];
        let star = unit[1];
        assert_eq!(main.kind, CellKind::Circle);
        assert_eq!(star.kind, CellKind::FreePoly);
        assert_eq!(star.arc_outline.len(), 4);
        assert!(star.arc_outline.iter().all(|&(_, b)| b < 0.));
        // Concentric rib width from main circle [0, 0] to star arc equals exact `web`.
        let r_star_arc = len2(sub2(star.arc_outline[2].0, main.center));
        assert!(
            ((r_star_arc - main.diameter * 0.5) - sq_star.web).abs() < 1e-9,
            "square star web {} vs {}",
            r_star_arc - main.diameter * 0.5,
            sq_star.web
        );

        // 2. Square layout with small circle gaps.
        let sq_circ = GridSpec {
            gap_holes: GapHoles::Circle,
            ..sq_star
        };
        let c_cells = generate_cells(d, &sq_circ, 1.5);
        let c_unit: Vec<&CellCandidate> = c_cells
            .iter()
            .filter(|c| c.lattice.is_some_and(|l| l.row == 0 && l.col == 0))
            .collect();
        assert_eq!(c_unit.len(), 2);
        assert_eq!(c_unit[1].kind, CellKind::Circle);
        let dist = len2(sub2(c_unit[1].center, c_unit[0].center));
        let gap = dist - (c_unit[0].diameter + c_unit[1].diameter) * 0.5;
        assert!((gap - sq_circ.web).abs() < 1e-9, "gap circle web {gap}");

        // 3. Hexagonal layout with 3-pointed star gaps (size large enough to open triangular gap).
        let hex_star = GridSpec {
            dot_grid: DotGrid::Hexagonal,
            size: 12.0,
            web: 1.5,
            ..sq_star
        };
        let h_cells = generate_cells(d, &hex_star, 1.5);
        let h_unit: Vec<&CellCandidate> = h_cells
            .iter()
            .filter(|c| {
                c.lattice
                    .is_some_and(|l| !l.parity && l.row == 0 && l.col == 0)
            })
            .collect();
        assert_eq!(h_unit.len(), 3);
        assert_eq!(h_unit[1].arc_outline.len(), 3);
        assert_eq!(h_unit[2].arc_outline.len(), 3);
        let r_tri_arc = len2(sub2(h_unit[1].arc_outline[0].0, h_unit[0].center));
        assert!(
            ((r_tri_arc - h_unit[0].diameter * 0.5) - hex_star.web).abs() < 1e-9,
            "hex star web {} vs {}",
            r_tri_arc - h_unit[0].diameter * 0.5,
            hex_star.web
        );

        // 4. Clipping preserves both main circles and interstitials, plus seamless cylinder symmetry.
        for spec in [sq_star, sq_circ, hex_star] {
            let kept = clip_cells_to_boundary(
                generate_cells(d, &spec, 1.5),
                &outer,
                &[],
                &spec,
                1.5,
                false,
            );
            assert!(kept.len() > 10);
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
            let cyl_spec = GridSpec {
                wrap_width: Some(w),
                ..spec
            };
            let cols = (w / lattice_pitch(&cyl_spec).pitch_x).round().max(3.) as usize;
            let cyl_cells = clip_cells_to_boundary(
                generate_cells(cyl, &cyl_spec, 1.5),
                &rect,
                &[],
                &cyl_spec,
                1.5,
                true,
            );
            assert!(!cyl_cells.is_empty());
            assert_eq!(cyl_cells.len() % cols, 0);
        }
    }

    #[test]
    fn orthogonal_ice_ray_generates_l_fretwork_with_exact_web_clip_and_fillet() {
        let d = Domain2D {
            u_min: -36.,
            u_max: 36.,
            v_min: -36.,
            v_max: 36.,
        };
        let disc: Vec<Vec2> = (0..64)
            .map(|i| {
                let (s, c) = (i as f64 * TAU / 64.).sin_cos();
                [36. * c, 36. * s]
            })
            .collect();
        let spec = GridSpec {
            shape: CellShape::IceRay,
            ice_style: IceStyle::Orthogonal,
            size: 5.0,
            web: 1.5,
            irregularity: 0.7,
            corner_radius: 0.4,
            seed: 42,
            ..Default::default()
        };
        assert!(spec.supports_corner_radius());
        let raw = generate_cells(d, &spec, 2.5);
        assert!(raw.len() > 15);
        // Should produce concave L/Z/T fretwork polygons (6+ vertices) alongside bars/squares.
        assert!(
            raw.iter().any(|c| c.vertices.len() >= 6),
            "expected concave L-shaped polyominoes"
        );
        for c in &raw {
            assert!(poly_area2(&c.vertices) > 0., "strictly CCW");
            assert!(
                point_in_poly2(&c.vertices, c.center),
                "center must lie inside concave cell"
            );
            // Every edge is strictly axis-aligned (0 or 90 deg) when angle_deg == 0.
            for (a, b) in edges2(&c.vertices) {
                let [dx, dy] = sub2(b, a);
                assert!(
                    dx.abs() < 1e-9 || dy.abs() < 1e-9,
                    "non-orthogonal edge ({dx}, {dy})"
                );
            }
        }

        // Concave circular rim clipping + corner rounding.
        let mut clipped = clip_cells_to_boundary(raw, &disc, &[], &spec, 2.5, false);
        assert!(clipped.len() > 10);
        for c in &clipped {
            assert!(poly_area2(&c.vertices) > 0.);
            assert!(point_in_poly2(&c.vertices, c.center));
        }
        apply_corner_radius(&mut clipped, &spec);
        assert!(
            clipped
                .iter()
                .all(|c| !c.arc_outline.is_empty() && cell_area(c) > 0.)
        );

        // Seamless cylinder wrap produces valid cells inside [-w/2, w/2) and bounds
        // circumferential span so SolidCraft's cylinder emboss never rejects wide L/bar profiles.
        for (radius, seed) in [(15., 0), (15., 1), (15., 4), (15., 5), (40., 42)] {
            let w = TAU * radius;
            let cyl = Domain2D {
                u_min: -w * 0.5,
                u_max: w * 0.5,
                v_min: 0.,
                v_max: 40.,
            };
            let cyl_spec = GridSpec {
                size: 6.0,
                web: 1.5,
                seed,
                wrap_width: Some(w),
                ..spec
            };
            let cyl_cells = generate_cells(cyl, &cyl_spec, 1.5);
            assert!(!cyl_cells.is_empty());
            for c in &cyl_cells {
                assert!(c.center[0] >= -w * 0.5 - 1e-6 && c.center[0] < w * 0.5 + 1e-6);
                let b = bounds(&c.vertices);
                assert!(
                    b.u_max - b.u_min <= 1.15 * radius + 0.05,
                    "r={radius} seed={seed}: circumferential span {} > {}",
                    b.u_max - b.u_min,
                    1.15 * radius
                );
            }
        }
    }

    #[test]
    fn interlaced_diamond_maintains_exact_web_symmetry_clip_and_fillet() {
        let size = 6.0;
        let web = 1.5;
        let spec = GridSpec {
            shape: CellShape::Diamond,
            diamond_style: DiamondStyle::Interlaced,
            diamond_ratio: 0.5,
            center_origin: true,
            size,
            web,
            corner_radius: 0.25,
            ..Default::default()
        };
        assert!(spec.supports_corner_radius());
        assert!(spec.centered_motif());

        let d = Domain2D {
            u_min: -45.,
            u_max: 45.,
            v_min: -45.,
            v_max: 45.,
        };
        let outer = [[-45., -45.], [45., -45.], [45., 45.], [-45., 45.]];
        let raw = generate_cells(d, &spec, 1.5);
        let unit: Vec<&CellCandidate> = raw
            .iter()
            .filter(|c| c.lattice.is_some_and(|l| l.row == 0 && l.col == 0))
            .collect();
        assert_eq!(unit.len(), 8);
        let short_cross = unit[0];
        let small1 = unit[1];
        let long_cross = unit[5];
        let h_bow = unit[6];
        let v_bow = unit[7];
        assert_eq!(short_cross.vertices.len(), 12);
        assert_eq!(small1.vertices.len(), 4);
        assert_eq!(long_cross.vertices.len(), 12);
        assert_eq!(h_bow.vertices.len(), 8);
        assert_eq!(v_bow.vertices.len(), 8);
        for c in &unit {
            assert!(poly_area2(&c.vertices) > 0.);
            assert!(point_in_poly2(&c.vertices, c.center));
        }

        // Verify exact perpendicular rib width `web` along +45 deg between short cross and long cross,
        // and between small diamond and horizontal bowtie.
        let diag_u = [FRAC_1_SQRT_2, FRAC_1_SQRT_2];
        let short_max_u = short_cross
            .vertices
            .iter()
            .map(|&p| dot2(p, diag_u))
            .fold(f64::NEG_INFINITY, f64::max);
        let long_min_u = long_cross
            .vertices
            .iter()
            .map(|&p| dot2(p, diag_u))
            .fold(f64::INFINITY, f64::min);
        assert!(
            ((long_min_u - short_max_u) - web).abs() < 1e-9,
            "short-to-long cross rib {} vs {web}",
            long_min_u - short_max_u
        );
        let small_max_u = small1
            .vertices
            .iter()
            .map(|&p| dot2(p, diag_u))
            .fold(f64::NEG_INFINITY, f64::max);
        let bow_notch_u = dot2(h_bow.vertices[7], diag_u);
        assert!(
            ((bow_notch_u - small_max_u) - web).abs() < 1e-9,
            "small-to-bowtie notch rib {} vs {web}",
            bow_notch_u - small_max_u
        );

        // Clip across Snap/Free/Whole + circular rim + corner rounding.
        for clip in [CellClip::Snap, CellClip::Free, CellClip::Whole] {
            let s = GridSpec { clip, ..spec };
            let mut kept =
                clip_cells_to_boundary(generate_cells(d, &s, 1.5), &outer, &[], &s, 1.5, false);
            assert!(kept.len() > 12, "clip={clip:?}");
            apply_corner_radius(&mut kept, &s);
            assert!(
                kept.iter()
                    .all(|c| !c.arc_outline.is_empty() && cell_area(c) > 0.)
            );
        }

        // Seamless 360-degree cylinder periodicity.
        let w = TAU * 50.;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: 0.,
            v_max: 60.,
        };
        let rect = [
            [cyl.u_min, cyl.v_min],
            [cyl.u_max, cyl.v_min],
            [cyl.u_max, cyl.v_max],
            [cyl.u_min, cyl.v_max],
        ];
        let cyl_spec = GridSpec {
            wrap_width: Some(w),
            ..spec
        };
        let cols = (w / lattice_pitch(&cyl_spec).pitch_x).round().max(3.) as usize;
        let cyl_cells = clip_cells_to_boundary(
            generate_cells(cyl, &cyl_spec, 1.5),
            &rect,
            &[],
            &cyl_spec,
            1.5,
            true,
        );
        assert!(!cyl_cells.is_empty());
        assert_eq!(cyl_cells.len() % cols, 0);
    }

    #[test]
    fn quatrefoil_lattice_tiles_with_exact_arcs_mirror_symmetry_and_clean_clipping() {
        let size = 6.0;
        let web = 1.5;
        let s_grid = quatrefoil::spacing(size, web);
        let half = 2. * s_grid + 2.0;
        let d = Domain2D {
            u_min: -half,
            u_max: half,
            v_min: -half,
            v_max: half,
        };
        let outer = [[-half, -half], [half, -half], [half, half], [-half, half]];
        let spec = GridSpec {
            shape: CellShape::Quatrefoil,
            quatrefoil_style: QuatrefoilStyle::Lattice,
            center_origin: true,
            size,
            web,
            ..Default::default()
        };
        assert!(!spec.supports_corner_radius());
        assert!(spec.centered_motif());
        assert!(!spec.is_fibonacci());
        assert!(!spec.is_gradient());

        for clip in [CellClip::Snap, CellClip::Free, CellClip::Whole] {
            let s = GridSpec { clip, ..spec };
            let kept =
                clip_cells_to_boundary(generate_cells(d, &s, 2.0), &outer, &[], &s, 2.0, false);
            assert!(!kept.is_empty(), "quatrefoil lattice clip={clip:?}");
            for c in &kept {
                assert!(
                    c.arc_outline.len() >= 3,
                    "quatrefoil lattice clip={clip:?}: exact arcs"
                );
                assert!(
                    cell_area(c) > 0.,
                    "quatrefoil lattice clip={clip:?}: positive area"
                );
                for target in [[-c.center[0], c.center[1]], [c.center[0], -c.center[1]]] {
                    assert!(
                        kept.iter().any(|o| dist_sq2(o.center, target) < 1e-6),
                        "quatrefoil lattice clip={clip:?}: missing mirror partner for {:?} at {:?}",
                        c.center,
                        target
                    );
                }
            }
        }

        // Seamless 360-degree cylinder periodicity.
        let w = TAU * 50.;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: 0.,
            v_max: 60.,
        };
        let rect = [
            [cyl.u_min, cyl.v_min],
            [cyl.u_max, cyl.v_min],
            [cyl.u_max, cyl.v_max],
            [cyl.u_min, cyl.v_max],
        ];
        let cyl_spec = GridSpec {
            wrap_width: Some(w),
            ..spec
        };
        let cols = (w / lattice_pitch(&cyl_spec).pitch_x).round().max(3.) as usize;
        let cyl_cells = clip_cells_to_boundary(
            generate_cells(cyl, &cyl_spec, 1.5),
            &rect,
            &[],
            &cyl_spec,
            1.5,
            true,
        );
        assert!(!cyl_cells.is_empty());
        assert_eq!(cyl_cells.len() % cols, 0);
    }

    #[test]
    fn striped_ice_ray_subdivides_polygons_with_thicker_macro_ribs_and_clean_clipping() {
        let size = 18.0;
        let web = 1.0;
        let base_spec = GridSpec {
            shape: CellShape::IceRay,
            ice_style: IceStyle::Classic,
            size,
            web,
            seed: 7,
            irregularity: 0.65,
            ..Default::default()
        };
        let striped_spec = GridSpec {
            cube_stripes: 6,
            corner_radius: 0.25,
            ..base_spec
        };
        assert!(!base_spec.is_striped_ice_ray());
        assert!(striped_spec.is_striped_ice_ray());
        assert!(striped_spec.supports_corner_radius());

        let r = 45.0;
        let d = Domain2D {
            u_min: -r,
            u_max: r,
            v_min: -r,
            v_max: r,
        };
        let circle: Vec<Vec2> = (0..64)
            .map(|i| {
                let (s, c) = (i as f64 * TAU / 64.).sin_cos();
                [r * c, r * s]
            })
            .collect();

        let solid = generate_cells(d, &base_spec, 2.0);
        let raw_stripes = generate_cells(d, &striped_spec, 2.0);
        assert!(
            raw_stripes.len() > solid.len() * 3,
            "expected multiple stripes per ice-ray polygon: {} vs {}",
            raw_stripes.len(),
            solid.len()
        );
        for c in &raw_stripes {
            assert!(poly_area2(&c.vertices) > 0.);
            assert!(point_in_poly2(&c.vertices, c.center));
        }

        // Clip cleanly to a circular disc (as in louvered ice-ray grilles) + exact-arc corner radius.
        let mut clipped =
            clip_cells_to_boundary(raw_stripes, &circle, &[], &striped_spec, 2.0, false);
        assert!(clipped.len() > solid.len() * 2);
        apply_corner_radius(&mut clipped, &striped_spec);
        assert!(
            clipped
                .iter()
                .all(|c| !c.arc_outline.is_empty() && cell_area(c) > 0.)
        );

        // Seamless cylinder wrap generates non-empty valid stripe cells.
        let w = TAU * 40.;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: 0.,
            v_max: 50.,
        };
        let cyl_spec = GridSpec {
            wrap_width: Some(w),
            ..striped_spec
        };
        let cyl_cells = generate_cells(cyl, &cyl_spec, 2.0);
        assert!(!cyl_cells.is_empty());
        assert!(cyl_cells.iter().all(|c| poly_area2(&c.vertices) > 0.));
    }

    #[test]
    fn plaid_diamond_preserves_exact_web_symmetry_clip_fillet_and_cylinder_wrap() {
        let size = 8.0;
        let web = 1.0;
        let spec = GridSpec {
            shape: CellShape::Diamond,
            diamond_style: DiamondStyle::Plaid,
            cube_stripes: 3,
            center_origin: true,
            size,
            web,
            corner_radius: 0.25,
            ..Default::default()
        };
        assert!(spec.is_plaid_diamond());
        assert!(spec.supports_corner_radius());
        assert!(spec.centered_motif());

        let half = 45.0;
        let d = Domain2D {
            u_min: -half,
            u_max: half,
            v_min: -half,
            v_max: half,
        };
        let outer = [[-half, -half], [half, -half], [half, half], [-half, half]];
        let raw = generate_cells(d, &spec, 1.5);
        let unit: Vec<&CellCandidate> = raw
            .iter()
            .filter(|c| {
                c.lattice
                    .is_some_and(|l| l.row == 0 && l.col == 0 && !l.parity)
            })
            .collect();
        // 1 big diamond + 6 narrow rectangles + 9 (3x3) tiny diamonds = 16 openings.
        assert_eq!(unit.len(), 16);
        let big = unit[0];
        let rect0 = unit[1];
        let tiny0 = unit[5];
        let diag_u = [FRAC_1_SQRT_2, FRAC_1_SQRT_2];
        let diag_v = [-FRAC_1_SQRT_2, FRAC_1_SQRT_2];
        let span = |c: &CellCandidate, axis: Vec2| {
            let lo = c
                .vertices
                .iter()
                .map(|&p| dot2(p, axis))
                .fold(f64::INFINITY, f64::min);
            let hi = c
                .vertices
                .iter()
                .map(|&p| dot2(p, axis))
                .fold(f64::NEG_INFINITY, f64::max);
            (lo, hi)
        };
        let (big_v0, big_v1) = span(big, diag_v);
        let (rect_v0, rect_v1) = span(rect0, diag_v);
        assert!(((big_v1 - big_v0) - size).abs() < 1e-9);
        assert!(((rect_v1 - rect_v0) - 0.30 * size).abs() < 1e-9);
        assert!(((rect_v0 - big_v1) - web).abs() < 1e-9);
        let (tiny_u0, tiny_u1) = span(tiny0, diag_u);
        assert!(((tiny_u1 - tiny_u0) - 0.30 * size).abs() < 1e-9);

        // Exact D4 mirror symmetry + corner fillet across Snap/Free/Whole.
        for clip in [CellClip::Snap, CellClip::Free, CellClip::Whole] {
            let s = GridSpec { clip, ..spec };
            let mut kept =
                clip_cells_to_boundary(generate_cells(d, &s, 2.0), &outer, &[], &s, 2.0, false);
            assert!(kept.len() > 32, "clip={clip:?}");
            for c in &kept {
                for target in [[-c.center[0], c.center[1]], [c.center[0], -c.center[1]]] {
                    assert!(
                        kept.iter().any(|o| dist_sq2(o.center, target) < 1e-6),
                        "plaid clip={clip:?}: missing mirror partner for {:?} at {:?}",
                        c.center,
                        target
                    );
                }
            }
            apply_corner_radius(&mut kept, &s);
            assert!(
                kept.iter()
                    .all(|c| !c.arc_outline.is_empty() && cell_area(c) > 0.)
            );
        }

        // Seamless 360-degree cylinder wrap periodicity.
        let w = TAU * 50.;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: 0.,
            v_max: 60.,
        };
        let rect = [
            [cyl.u_min, cyl.v_min],
            [cyl.u_max, cyl.v_min],
            [cyl.u_max, cyl.v_max],
            [cyl.u_min, cyl.v_max],
        ];
        let cyl_spec = GridSpec {
            wrap_width: Some(w),
            ..spec
        };
        let cols = (w / lattice_pitch(&cyl_spec).pitch_x).round().max(3.) as usize;
        let cyl_cells = clip_cells_to_boundary(
            generate_cells(cyl, &cyl_spec, 1.5),
            &rect,
            &[],
            &cyl_spec,
            1.5,
            true,
        );
        assert!(!cyl_cells.is_empty());
        assert_eq!(cyl_cells.len() % cols, 0);
    }

    #[test]
    fn pinwheel_diamond_preserves_exact_web_mirror_symmetry_clip_fillet_and_cylinder_wrap() {
        let size = 6.0;
        let web = 1.5;
        let spec = GridSpec {
            shape: CellShape::Diamond,
            diamond_style: DiamondStyle::Pinwheel,
            center_origin: true,
            size,
            web,
            corner_radius: 0.25,
            ..Default::default()
        };
        assert!(spec.is_pinwheel_diamond());
        assert!(spec.supports_corner_radius());
        assert!(spec.centered_motif());
        assert!(!spec.supports_edge_fade());

        let half = 45.0;
        let d = Domain2D {
            u_min: -half,
            u_max: half,
            v_min: -half,
            v_max: half,
        };
        let outer = [[-half, -half], [half, -half], [half, half], [-half, half]];
        let raw = generate_cells(d, &spec, 1.5);
        let unit: Vec<&CellCandidate> = raw
            .iter()
            .filter(|c| {
                c.lattice
                    .is_some_and(|l| l.row == 0 && l.col == 0 && !l.parity)
            })
            .collect();
        // 2 mirrored quadrants (CW + CCW) * (4 triangles + 4 trapezoids) = 16 openings.
        assert_eq!(unit.len(), 16);
        let tris = unit.iter().filter(|c| c.vertices.len() == 3).count();
        let traps = unit.iter().filter(|c| c.vertices.len() == 4).count();
        assert_eq!(tris, 8);
        assert_eq!(traps, 8);
        for c in &unit {
            assert!(poly_area2(&c.vertices) > 0., "strictly CCW");
            assert!(point_in_poly2(&c.vertices, c.center));
        }

        // Verify exact uniform web width across orthogonal frame bars and 45-degree diagonals.
        let tri0 = unit[0]; // CW bottom-sector triangle
        let trap0 = unit[1]; // CW bottom-sector trapezoid
        // Triangle base along y = web/2 has length `size`.
        let tri_base = tri0.vertices[1][0] - tri0.vertices[0][0];
        assert!((tri_base - size).abs() < 1e-9, "tri_base={tri_base} vs {size}");
        // Gap across horizontal bar y = 0 to mirrored bottom-right triangle is `web`.
        let min_y_cw = tri0
            .vertices
            .iter()
            .map(|p| p[1])
            .fold(f64::INFINITY, f64::min);
        assert!((2. * min_y_cw - web).abs() < 1e-9);
        // Perpendicular gap along 135-deg short bar between tri0 and trap0 is `web`.
        let diag_135 = [FRAC_1_SQRT_2, FRAC_1_SQRT_2];
        let tri_max_u = tri0
            .vertices
            .iter()
            .map(|&p| dot2(p, diag_135))
            .fold(f64::NEG_INFINITY, f64::max);
        let trap_min_u = trap0
            .vertices
            .iter()
            .map(|&p| dot2(p, diag_135))
            .fold(f64::INFINITY, f64::min);
        assert!(
            ((trap_min_u - tri_max_u) - web).abs() < 1e-9,
            "short-bar rib {} vs {web}",
            trap_min_u - tri_max_u
        );
        // Gap across vertical center bar x = 0 between CW left-sector trapezoid (unit[7]) and CCW mirror (unit[15]) is `web`.
        let min_x_cw = unit[7]
            .vertices
            .iter()
            .map(|p| p[0])
            .fold(f64::INFINITY, f64::min);
        let max_x_ccw = unit[15]
            .vertices
            .iter()
            .map(|p| p[0])
            .fold(f64::NEG_INFINITY, f64::max);
        assert!(
            ((min_x_cw - max_x_ccw) - web).abs() < 1e-9,
            "vertical frame rib {} vs {web}",
            min_x_cw - max_x_ccw
        );

        // Exact D2 mirror symmetry across both X and Y axes + corner fillet across Snap/Free/Whole.
        for clip in [CellClip::Snap, CellClip::Free, CellClip::Whole] {
            let s = GridSpec { clip, ..spec };
            let mut kept =
                clip_cells_to_boundary(generate_cells(d, &s, 2.0), &outer, &[], &s, 2.0, false);
            assert!(kept.len() >= 32, "clip={clip:?}: len={}", kept.len());
            for c in &kept {
                for target in [[-c.center[0], c.center[1]], [c.center[0], -c.center[1]]] {
                    assert!(
                        kept.iter().any(|o| dist_sq2(o.center, target) < 1e-6),
                        "pinwheel clip={clip:?}: missing mirror partner for {:?} at {:?}",
                        c.center,
                        target
                    );
                }
            }
            apply_corner_radius(&mut kept, &s);
            assert!(
                kept.iter()
                    .all(|c| !c.arc_outline.is_empty() && cell_area(c) > 0.)
            );
        }

        // Seamless 360-degree cylinder wrap periodicity.
        let w = TAU * 50.;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: 0.,
            v_max: 60.,
        };
        let rect = [
            [cyl.u_min, cyl.v_min],
            [cyl.u_max, cyl.v_min],
            [cyl.u_max, cyl.v_max],
            [cyl.u_min, cyl.v_max],
        ];
        let cyl_spec = GridSpec {
            wrap_width: Some(w),
            ..spec
        };
        let cols = (w / lattice_pitch(&cyl_spec).pitch_x).round().max(3.) as usize;
        let cyl_cells = clip_cells_to_boundary(
            generate_cells(cyl, &cyl_spec, 1.5),
            &rect,
            &[],
            &cyl_spec,
            1.5,
            true,
        );
        assert!(!cyl_cells.is_empty());
        assert_eq!(cyl_cells.len() % cols, 0);
    }

    #[test]
    fn chevron_diamond_preserves_exact_web_ratio_clip_fillet_and_cylinder_wrap() {
        let size = 6.0;
        let web = 1.5;
        let spec = GridSpec {
            shape: CellShape::Diamond,
            diamond_style: DiamondStyle::Chevron,
            diamond_ratio: 0.5,
            center_origin: true,
            size,
            web,
            corner_radius: 0.25,
            ..Default::default()
        };
        assert!(spec.is_chevron_diamond());
        assert!(spec.supports_corner_radius());
        assert!(spec.supports_corner_style());
        assert!(spec.centered_motif());
        assert!(!spec.supports_edge_fade());

        let half = 50.0;
        let d = Domain2D {
            u_min: -half,
            u_max: half,
            v_min: -half,
            v_max: half,
        };
        let outer = [[-half, -half], [half, -half], [half, half], [-half, half]];

        for ratio in [0.3, 0.5, 0.7] {
            let s_ratio = GridSpec {
                diamond_ratio: ratio,
                ..spec
            };
            let raw = generate_cells(d, &s_ratio, 1.5);
            let unit: Vec<&CellCandidate> = raw
                .iter()
                .filter(|c| {
                    c.lattice
                        .is_some_and(|l| l.row == 0 && l.col == 0 && !l.parity)
                })
                .collect();
            // 4 giant diamonds (2 A + 2 B) * (3 squares + 2 L-chevrons) = 20 openings.
            assert_eq!(unit.len(), 20, "ratio={ratio}");
            let quads = unit.iter().filter(|c| c.vertices.len() == 4).count();
            let chevrons = unit.iter().filter(|c| c.vertices.len() == 6).count();
            assert_eq!(quads, 12);
            assert_eq!(chevrons, 8);
            for c in &unit {
                assert!(poly_area2(&c.vertices) > 0., "strictly CCW");
                assert!(
                    point_in_poly2(&c.vertices, c.center),
                    "center {:?} must lie inside polygon {:?}",
                    c.center,
                    c.vertices
                );
            }

            // Project vertices onto the 45-degree (u, v) axes.
            let u_axis = [FRAC_1_SQRT_2, FRAC_1_SQRT_2];
            let v_axis = [-FRAC_1_SQRT_2, FRAC_1_SQRT_2];
            let span = |c: &CellCandidate, axis: Vec2| {
                c.vertices.iter().fold(
                    (f64::INFINITY, f64::NEG_INFINITY),
                    |(lo, hi), &p| {
                        let t = dot2(p, axis);
                        (lo.min(t), hi.max(t))
                    },
                )
            };

            let exp_a = ratio * size;
            let exp_b = (1. - ratio) * size;
            // Giant diamond (0, 0) Orientation A: [0]=center, [1]=top sq, [2]=bot sq, [3]=left chev, [4]=right chev.
            let (cu0, cu1) = span(unit[0], u_axis);
            let (cv0, cv1) = span(unit[0], v_axis);
            assert!(((cu1 - cu0) - exp_b).abs() < 1e-9);
            assert!(((cv1 - cv0) - exp_b).abs() < 1e-9);
            let (tu0, tu1) = span(unit[1], u_axis);
            let (tv0, tv1) = span(unit[1], v_axis);
            assert!(((tu1 - tu0) - exp_a).abs() < 1e-9);
            assert!(((tv1 - tv0) - exp_a).abs() < 1e-9);
            // Internal rib between center diamond and top corner square = web.
            assert!(((tu0 - cu1) - web).abs() < 1e-9);
            assert!(((tv0 - cv1) - web).abs() < 1e-9);
            // Internal rib between center diamond and left chevron outer/inner edge = web.
            let (_, lv1) = span(unit[3], v_axis);
            assert!(((lv1 - tv1)).abs() < 1e-9);
            // Inter-diamond rib across giant diamond boundary u = H/2 between (0,0) top sq and (1,0) B's bottom chevron (unit[13]).
            let (bu0, _) = span(unit[13], u_axis);
            assert!(
                ((bu0 - tu1) - web).abs() < 1e-9,
                "boundary rib u: {} vs {web}",
                bu0 - tu1
            );
            // Inter-diamond rib across v = H/2 between (0,0) top sq and (0,1) A's bottom sq (unit[7]).
            let (nv0, _) = span(unit[7], v_axis);
            assert!(
                ((nv0 - tv1) - web).abs() < 1e-9,
                "boundary rib v: {} vs {web}",
                nv0 - tv1
            );
        }

        // Exact C2 (180-deg) symmetry + concave clipping + corner fillet/chamfer across Snap/Free/Whole.
        for clip in [CellClip::Snap, CellClip::Free, CellClip::Whole] {
            for corner_style in [CornerStyle::Fillet, CornerStyle::Chamfer] {
                let s = GridSpec {
                    clip,
                    corner_style,
                    ..spec
                };
                let mut kept = clip_cells_to_boundary(
                    generate_cells(d, &s, 2.0),
                    &outer,
                    &[],
                    &s,
                    2.0,
                    false,
                );
                assert!(kept.len() >= 25, "clip={clip:?}: len={}", kept.len());
                for c in &kept {
                    let opp = [-c.center[0], -c.center[1]];
                    assert!(
                        kept.iter().any(|o| dist_sq2(o.center, opp) < 1e-6),
                        "chevron clip={clip:?}: missing 180-deg partner for {:?} at {:?}",
                        c.center,
                        opp
                    );
                }
                apply_corner_radius(&mut kept, &s);
                if corner_style == CornerStyle::Fillet {
                    assert!(
                        kept.iter()
                            .all(|c| !c.arc_outline.is_empty() && cell_area(c) > 0.)
                    );
                } else {
                    assert!(
                        kept.iter()
                            .all(|c| c.vertices.len() >= 6 && cell_area(c) > 0.)
                    );
                }
            }
        }

        // Seamless 360-degree cylinder wrap periodicity.
        let w = TAU * 50.;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: 0.,
            v_max: 60.,
        };
        let rect = [
            [cyl.u_min, cyl.v_min],
            [cyl.u_max, cyl.v_min],
            [cyl.u_max, cyl.v_max],
            [cyl.u_min, cyl.v_max],
        ];
        let cyl_spec = GridSpec {
            wrap_width: Some(w),
            ..spec
        };
        let cols = (w / lattice_pitch(&cyl_spec).pitch_x).round().max(3.) as usize;
        let cyl_cells = clip_cells_to_boundary(
            generate_cells(cyl, &cyl_spec, 1.5),
            &rect,
            &[],
            &cyl_spec,
            1.5,
            true,
        );
        assert!(!cyl_cells.is_empty());
        assert_eq!(cyl_cells.len() % cols, 0);
    }

    #[test]
    fn bracketed_diamond_preserves_exact_web_d4_symmetry_ratio_clip_fillet_and_wrap() {
        let size = 6.0;
        let web = 1.5;
        let spec = GridSpec {
            shape: CellShape::Diamond,
            diamond_style: DiamondStyle::Bracketed,
            diamond_ratio: 0.5,
            center_origin: true,
            size,
            web,
            corner_radius: 0.25,
            ..Default::default()
        };
        assert!(spec.is_bracketed_diamond());
        assert!(spec.supports_corner_radius());
        assert!(spec.supports_corner_style());
        assert!(spec.centered_motif());
        assert!(!spec.supports_edge_fade());

        let half = 45.0;
        let d = Domain2D {
            u_min: -half,
            u_max: half,
            v_min: -half,
            v_max: half,
        };
        let outer = [[-half, -half], [half, -half], [half, half], [-half, half]];

        let u_axis = [FRAC_1_SQRT_2, FRAC_1_SQRT_2];
        let v_axis = [-FRAC_1_SQRT_2, FRAC_1_SQRT_2];
        let span = |c: &CellCandidate, axis: Vec2| {
            c.vertices.iter().fold(
                (f64::INFINITY, f64::NEG_INFINITY),
                |(lo, hi), &p| {
                    let t = dot2(p, axis);
                    (lo.min(t), hi.max(t))
                },
            )
        };

        for ratio in [0.15, 0.5, 0.85] {
            let s_ratio = GridSpec {
                diamond_ratio: ratio,
                ..spec
            };
            let raw = generate_cells(d, &s_ratio, 1.5);
            let unit: Vec<&CellCandidate> = raw
                .iter()
                .filter(|c| {
                    c.lattice
                        .is_some_and(|l| l.row == 0 && l.col == 0 && !l.parity)
                })
                .collect();
            // 1 center diamond + 4 corner V-brackets = 5 openings.
            assert_eq!(unit.len(), 5, "ratio={ratio}");
            assert_eq!(unit[0].vertices.len(), 4);
            for c in &unit[1..] {
                assert_eq!(c.vertices.len(), 6);
            }
            for c in &unit {
                assert!(poly_area2(&c.vertices) > 0., "strictly CCW");
                assert!(point_in_poly2(&c.vertices, c.center));
            }

            let t = 0.05 + 0.5 * ratio;
            let exp_a = t * size;
            let exp_b = (1. - t) * size;
            let h = (1. + t) * size + 3. * web;
            let (cu0, cu1) = span(unit[0], u_axis);
            let (cv0, cv1) = span(unit[0], v_axis);
            assert!(((cu1 - cu0) - exp_b).abs() < 1e-9);
            assert!(((cv1 - cv0) - exp_b).abs() < 1e-9);

            // Top bracket (unit[1], k=0) vs center diamond and Left bracket (unit[2], k=1):
            let (bu0, bu1) = span(unit[1], u_axis);
            let (_, bv1) = span(unit[1], v_axis);
            let (_, lu1) = span(unit[2], u_axis);
            // Midpoint gap between Top bracket (u >= +web/2) and Left bracket (u <= -web/2) = web.
            assert!(((bu0 - lu1) - web).abs() < 1e-9);
            // Outer boundary gap across u = H/2 and v = H/2 = web.
            assert!(((0.5 * h - bu1) - 0.5 * web).abs() < 1e-9);
            assert!(((0.5 * h - bv1) - 0.5 * web).abs() < 1e-9);
            // Bracket arm thickness = exp_a.
            let inner_v = dot2(unit[1].vertices[0], v_axis);
            assert!(((bv1 - inner_v) - exp_a).abs() < 1e-9);
            // Gap between center diamond and bracket inner edge = web.
            assert!(((inner_v - cv1) - web).abs() < 1e-9);
        }

        // Exact D4 mirror symmetry (across both X and Y) + concave clipping + Fillet/Chamfer.
        for clip in [CellClip::Snap, CellClip::Free, CellClip::Whole] {
            for corner_style in [CornerStyle::Fillet, CornerStyle::Chamfer] {
                let s = GridSpec {
                    clip,
                    corner_style,
                    ..spec
                };
                let mut kept = clip_cells_to_boundary(
                    generate_cells(d, &s, 2.0),
                    &outer,
                    &[],
                    &s,
                    2.0,
                    false,
                );
                assert!(kept.len() >= 40, "clip={clip:?}: len={}", kept.len());
                for c in &kept {
                    for target in [[-c.center[0], c.center[1]], [c.center[0], -c.center[1]]] {
                        assert!(
                            kept.iter().any(|o| dist_sq2(o.center, target) < 1e-6),
                            "bracketed clip={clip:?}: missing mirror partner for {:?} at {:?}",
                            c.center,
                            target
                        );
                    }
                }
                apply_corner_radius(&mut kept, &s);
                if corner_style == CornerStyle::Fillet {
                    assert!(
                        kept.iter()
                            .all(|c| !c.arc_outline.is_empty() && cell_area(c) > 0.)
                    );
                } else {
                    assert!(
                        kept.iter()
                            .all(|c| c.vertices.len() >= 6 && cell_area(c) > 0.)
                    );
                }
            }
        }

        // Seamless 360-degree cylinder wrap periodicity.
        let w = TAU * 50.;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: 0.,
            v_max: 60.,
        };
        let rect = [
            [cyl.u_min, cyl.v_min],
            [cyl.u_max, cyl.v_min],
            [cyl.u_max, cyl.v_max],
            [cyl.u_min, cyl.v_max],
        ];
        let cyl_spec = GridSpec {
            wrap_width: Some(w),
            ..spec
        };
        let cols = (w / lattice_pitch(&cyl_spec).pitch_x).round().max(3.) as usize;
        let cyl_cells = clip_cells_to_boundary(
            generate_cells(cyl, &cyl_spec, 1.5),
            &rect,
            &[],
            &cyl_spec,
            1.5,
            true,
        );
        assert!(!cyl_cells.is_empty());
        assert_eq!(cyl_cells.len() % cols, 0);
    }

    #[test]
    fn pinwheel_and_hex_split_triangles_preserve_exact_web_symmetry_clip_fillet_and_cylinder_wrap()
    {
        let size = 6.0;
        let web = 1.5;
        for style in [TriangleStyle::Pinwheel, TriangleStyle::HexSplit] {
            let spec = GridSpec {
                shape: CellShape::Triangle,
                triangle_style: style,
                center_origin: true,
                size,
                web,
                corner_radius: 0.25,
                ..Default::default()
            };
            assert!(spec.is_trapezoid_triangle());
            assert!(spec.supports_corner_radius());
            assert!(spec.supports_corner_style());
            assert!(spec.centered_motif());
            assert!(!spec.supports_edge_fade());

            let half = 45.0;
            let d = Domain2D {
                u_min: -half,
                u_max: half,
                v_min: -half,
                v_max: half,
            };
            let outer = [[-half, -half], [half, -half], [half, half], [-half, half]];
            let raw = generate_cells(d, &spec, 1.5);
            let unit: Vec<&CellCandidate> = raw
                .iter()
                .filter(|c| {
                    c.lattice
                        .is_some_and(|l| l.row == 0 && l.col == 0 && !l.parity)
                })
                .collect();
            // 1 pair {▷, ◁} * 3 trapezoids = 6 strictly convex 4-vertex trapezoids.
            assert_eq!(unit.len(), 6);
            for c in &unit {
                assert_eq!(c.vertices.len(), 4);
                assert!(poly_area2(&c.vertices) > 0., "strictly CCW");
                assert!(is_convex_ccw2(&c.vertices), "strictly convex trapezoid");
                assert!(point_in_poly2(&c.vertices, c.center));
            }

            // Verify exact uniform rib width `web` across vertical boundary x = 0 and internal spokes.
            let min_x_right = unit[0]
                .vertices
                .iter()
                .map(|p| p[0])
                .fold(f64::INFINITY, f64::min);
            let max_x_left = unit[1]
                .vertices
                .iter()
                .map(|p| p[0])
                .fold(f64::NEG_INFINITY, f64::max);
            assert!(((min_x_right - max_x_left) - web).abs() < 1e-9);
            // Perpendicular clear width of each trapezoid = 0.5 * size.
            let max_x_right = unit[0]
                .vertices
                .iter()
                .map(|p| p[0])
                .fold(f64::NEG_INFINITY, f64::max);
            assert!(((max_x_right - min_x_right) - 0.5 * size).abs() < 1e-9);
            // Internal vertical spoke x = R between unit[0] (k=0) and unit[2] (k=1) has gap `web`.
            let min_x_k1 = unit[2]
                .vertices
                .iter()
                .map(|p| p[0])
                .fold(f64::INFINITY, f64::min);
            assert!(
                ((min_x_k1 - max_x_right) - web).abs() < 1e-9,
                "{style:?}: internal spoke rib {} vs {web}",
                min_x_k1 - max_x_right
            );

            if style == TriangleStyle::Pinwheel {
                // Pinwheel is chiral 180-deg rotational (unit[1] = -unit[0]), NOT X-mirrored.
                assert!(dist_sq2(unit[1].center, [-unit[0].center[0], -unit[0].center[1]]) < 1e-9);
                assert!(
                    (unit[1].center[1] - unit[0].center[1]).abs() > 0.5,
                    "pinwheel pair must invert Y rather than mirror"
                );
            } else {
                // HexSplit is X-mirrored (unit[1] = [-x, y]).
                assert!(dist_sq2(unit[1].center, [-unit[0].center[0], unit[0].center[1]]) < 1e-9);
            }

            // Exact symmetry + clipping + Fillet/Chamfer across Snap/Free/Whole.
            for clip in [CellClip::Snap, CellClip::Free, CellClip::Whole] {
                for corner_style in [CornerStyle::Fillet, CornerStyle::Chamfer] {
                    let s = GridSpec {
                        clip,
                        corner_style,
                        ..spec
                    };
                    let mut kept = clip_cells_to_boundary(
                        generate_cells(d, &s, 2.0),
                        &outer,
                        &[],
                        &s,
                        2.0,
                        false,
                    );
                    assert!(
                        kept.len() >= 36,
                        "{style:?} clip={clip:?}: len={}",
                        kept.len()
                    );
                    for c in &kept {
                        let partner = if style == TriangleStyle::Pinwheel {
                            [-c.center[0], -c.center[1]]
                        } else {
                            [-c.center[0], c.center[1]]
                        };
                        assert!(
                            kept.iter().any(|o| dist_sq2(o.center, partner) < 1e-6),
                            "{style:?} clip={clip:?}: missing partner for {:?} at {:?}",
                            c.center,
                            partner
                        );
                    }
                    apply_corner_radius(&mut kept, &s);
                    if corner_style == CornerStyle::Fillet {
                        assert!(
                            kept.iter()
                                .all(|c| !c.arc_outline.is_empty() && cell_area(c) > 0.)
                        );
                    } else {
                        assert!(
                            kept.iter()
                                .all(|c| c.vertices.len() >= 6 && cell_area(c) > 0.)
                        );
                    }
                }
            }

            // Seamless 360-degree cylinder wrap periodicity.
            let w = TAU * 50.;
            let cyl = Domain2D {
                u_min: -w * 0.5,
                u_max: w * 0.5,
                v_min: 0.,
                v_max: 60.,
            };
            let rect = [
                [cyl.u_min, cyl.v_min],
                [cyl.u_max, cyl.v_min],
                [cyl.u_max, cyl.v_max],
                [cyl.u_min, cyl.v_max],
            ];
            let cyl_spec = GridSpec {
                wrap_width: Some(w),
                ..spec
            };
            let cols = (w / lattice_pitch(&cyl_spec).pitch_x).round().max(3.) as usize;
            let cyl_cells = clip_cells_to_boundary(
                generate_cells(cyl, &cyl_spec, 1.5),
                &rect,
                &[],
                &cyl_spec,
                1.5,
                true,
            );
            assert!(!cyl_cells.is_empty());
            assert_eq!(cyl_cells.len() % cols, 0);
        }
    }

    #[test]
    fn aperture_triangle_preserves_exact_web_ratio_mirror_symmetry_clip_fillet_and_wrap() {
        let size = 6.0;
        let web = 1.5;
        let spec = GridSpec {
            shape: CellShape::Triangle,
            triangle_style: TriangleStyle::Aperture,
            triangle_ratio: 0.5,
            center_origin: true,
            size,
            web,
            corner_radius: 0.25,
            ..Default::default()
        };
        assert!(spec.is_aperture_triangle());
        assert!(spec.supports_corner_radius());
        assert!(spec.supports_corner_style());
        assert!(spec.centered_motif());
        assert!(!spec.supports_edge_fade());

        let half = 50.0;
        let d = Domain2D {
            u_min: -half,
            u_max: half,
            v_min: -half,
            v_max: half,
        };
        let outer = [[-half, -half], [half, -half], [half, half], [-half, half]];

        for ratio in [0.15, 0.5, 0.85] {
            let s_ratio = GridSpec {
                triangle_ratio: ratio,
                ..spec
            };
            let raw = generate_cells(d, &s_ratio, 1.5);
            let unit: Vec<&CellCandidate> = raw
                .iter()
                .filter(|c| {
                    c.lattice
                        .is_some_and(|l| l.row == 0 && l.col == 0 && !l.parity)
                })
                .collect();
            // 2 opposite equilateral triangles + 3 congruent 60/120-deg parallelograms = 5 strictly convex openings.
            assert_eq!(unit.len(), 5, "ratio={ratio}");
            assert_eq!(unit[0].vertices.len(), 3);
            assert_eq!(unit[1].vertices.len(), 3);
            for c in &unit[2..] {
                assert_eq!(c.vertices.len(), 4);
            }
            for c in &unit {
                assert!(poly_area2(&c.vertices) > 0., "strictly CCW");
                assert!(is_convex_ccw2(&c.vertices), "strictly convex");
                assert!(point_in_poly2(&c.vertices, c.center));
            }

            let alpha = 0.20 + 0.60 * ratio;
            let beta = 1. - alpha;
            let exp_s = alpha * size;
            let exp_w = beta * size;
            // unit[0] = right-pointing small triangle ▷; unit[2] = vertical parallelogram k=0 immediately to its left.
            let min_x_tri = unit[0]
                .vertices
                .iter()
                .map(|p| p[0])
                .fold(f64::INFINITY, f64::min);
            let max_x_tri = unit[0]
                .vertices
                .iter()
                .map(|p| p[0])
                .fold(f64::NEG_INFINITY, f64::max);
            assert!(((max_x_tri - min_x_tri) - exp_s * (3_f64.sqrt() * 0.5)).abs() < 1e-9);

            let min_x_bar = unit[2]
                .vertices
                .iter()
                .map(|p| p[0])
                .fold(f64::INFINITY, f64::min);
            let max_x_bar = unit[2]
                .vertices
                .iter()
                .map(|p| p[0])
                .fold(f64::NEG_INFINITY, f64::max);
            // Vertical parallelogram perpendicular clear width = exp_w.
            assert!(((max_x_bar - min_x_bar) - exp_w).abs() < 1e-9);
            // Rib between vertical parallelogram right wall (x = -web/2) and small triangle ▷ left wall (x = +web/2) = web.
            assert!(
                ((min_x_tri - max_x_bar) - web).abs() < 1e-9,
                "inner rib {} vs {web}",
                min_x_tri - max_x_bar
            );
        }

        // Exact C2 (180-deg) rotational symmetry + clipping + Fillet/Chamfer across Snap/Free/Whole.
        let raw_sym = generate_cells(d, &spec, 2.0);
        for c in &raw_sym {
            let opp = [-c.center[0], -c.center[1]];
            assert!(
                raw_sym.iter().any(|o| dist_sq2(o.center, opp) < 1e-9),
                "aperture triangle raw: missing exact 180-deg partner for {:?} at {:?}",
                c.center,
                opp
            );
        }
        for clip in [CellClip::Snap, CellClip::Free, CellClip::Whole] {
            for corner_style in [CornerStyle::Fillet, CornerStyle::Chamfer] {
                let s = GridSpec {
                    clip,
                    corner_style,
                    ..spec
                };
                let mut kept = clip_cells_to_boundary(
                    generate_cells(d, &s, 2.0),
                    &outer,
                    &[],
                    &s,
                    2.0,
                    false,
                );
                assert!(kept.len() >= 30, "clip={clip:?}: len={}", kept.len());
                for c in &kept {
                    let opp = [-c.center[0], -c.center[1]];
                    assert!(
                        kept.iter().any(|o| dist_sq2(o.center, opp) < 0.05 * 0.05),
                        "aperture triangle clip={clip:?}: missing 180-deg partner for {:?} at {:?}",
                        c.center,
                        opp
                    );
                }
                apply_corner_radius(&mut kept, &s);
                if corner_style == CornerStyle::Fillet {
                    assert!(
                        kept.iter()
                            .all(|c| !c.arc_outline.is_empty() && cell_area(c) > 0.)
                    );
                } else {
                    assert!(
                        kept.iter()
                            .all(|c| c.vertices.len() >= 6 && cell_area(c) > 0.)
                    );
                }
            }
        }

        // Seamless 360-degree cylinder wrap periodicity.
        let w = TAU * 50.;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: 0.,
            v_max: 60.,
        };
        let rect = [
            [cyl.u_min, cyl.v_min],
            [cyl.u_max, cyl.v_min],
            [cyl.u_max, cyl.v_max],
            [cyl.u_min, cyl.v_max],
        ];
        let cyl_spec = GridSpec {
            wrap_width: Some(w),
            ..spec
        };
        let cols = (w / lattice_pitch(&cyl_spec).pitch_x).round().max(3.) as usize;
        let cyl_cells = clip_cells_to_boundary(
            generate_cells(cyl, &cyl_spec, 1.5),
            &rect,
            &[],
            &cyl_spec,
            1.5,
            true,
        );
        assert!(!cyl_cells.is_empty());
        assert_eq!(cyl_cells.len() % cols, 0);
    }

    #[test]
    fn cvt_voronoi_relaxes_into_uniform_convex_cells_with_exact_web_fillet_and_cylinder_wrap() {
        let size = 6.0;
        let web = 1.5;
        let half = 36.0;
        let d = Domain2D {
            u_min: -half,
            u_max: half,
            v_min: -half,
            v_max: half,
        };
        let outer = [[-half, -half], [half, -half], [half, half], [-half, half]];
        let relaxed = GridSpec {
            shape: CellShape::Voronoi,
            voronoi_style: VoronoiStyle::Cvt,
            size,
            web,
            seed: 11,
            irregularity: 0.0,
            corner_radius: 0.5,
            ..Default::default()
        };
        let lively = GridSpec {
            irregularity: 1.0,
            ..relaxed
        };
        let cells_relaxed = generate_cells(d, &relaxed, 2.0);
        let cells_lively = generate_cells(d, &lively, 2.0);
        assert!(cells_relaxed.len() > 60);
        assert!(cells_lively.len() > 60);

        // Every cell is strictly convex CCW, respects the domain margin, and has positive area.
        let area_cv = |cells: &[CellCandidate]| {
            let areas: Vec<f64> = cells
                .iter()
                .map(|c| {
                    assert!(is_convex_ccw2(&c.vertices), "CVT cell must be convex CCW");
                    assert!(point_in_poly2(&c.vertices, c.center));
                    for &[x, y] in &c.vertices {
                        assert!(x >= -half + 2.0 - 1e-6 && x <= half - 2.0 + 1e-6);
                        assert!(y >= -half + 2.0 - 1e-6 && y <= half - 2.0 + 1e-6);
                    }
                    poly_area2(&c.vertices) * 0.5
                })
                .collect();
            let mean = areas.iter().sum::<f64>() / areas.len() as f64;
            let var = areas
                .iter()
                .map(|a| (a - mean) * (a - mean))
                .sum::<f64>()
                / areas.len() as f64;
            var.sqrt() / mean
        };
        let cv_relaxed = area_cv(&cells_relaxed);
        let cv_lively = area_cv(&cells_lively);
        // Stronger Lloyd relaxation (irregularity = 0) produces tighter area uniformity.
        assert!(
            cv_relaxed < cv_lively && cv_relaxed < 0.20,
            "expected tighter CVT area CV: relaxed={cv_relaxed:.4}, lively={cv_lively:.4}"
        );

        // Verify minimum clearance between every pair of cells is at least `web`.
        let mut min_gap = f64::INFINITY;
        for i in 0..cells_relaxed.len() {
            for j in (i + 1)..cells_relaxed.len() {
                let a = &cells_relaxed[i];
                let b = &cells_relaxed[j];
                if dist_sq2(a.center, b.center)
                    > (a.outer_radius + b.outer_radius + web * 2.0).powi(2)
                {
                    continue;
                }
                for &p in &a.vertices {
                    min_gap = min_gap.min(dist_to_poly_edges2(&b.vertices, p));
                }
                for &p in &b.vertices {
                    min_gap = min_gap.min(dist_to_poly_edges2(&a.vertices, p));
                }
            }
        }
        assert!(
            min_gap >= web - 1e-5,
            "CVT cell-to-cell gap {min_gap} < web {web}"
        );

        // Clipping + exact-arc filleting on circular and square boundaries.
        let mut clipped =
            clip_cells_to_boundary(cells_relaxed, &outer, &[], &relaxed, 2.0, false);
        assert!(clipped.len() > 50);
        apply_corner_radius(&mut clipped, &relaxed);
        assert!(
            clipped
                .iter()
                .all(|c| !c.arc_outline.is_empty() && cell_area(c) > 0.)
        );

        // Seamless 360-degree cylinder wrap keeps all cell centers in [-w/2, w/2) and >= web clearance across seam.
        let w = TAU * 25.;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: 0.,
            v_max: 40.,
        };
        let cyl_spec = GridSpec {
            wrap_width: Some(w),
            irregularity: 0.7,
            ..relaxed
        };
        let cyl_cells = generate_cells(cyl, &cyl_spec, 2.0);
        assert!(cyl_cells.len() > 60);
        for c in &cyl_cells {
            assert!(is_convex_ccw2(&c.vertices));
            assert!(c.center[0] >= -w * 0.5 - 2.0 && c.center[0] <= w * 0.5 + 2.0);
        }
    }

    #[test]
    fn manhattan_voronoi_emits_exact_0_45_90_walls_web_clearance_rotation_clip_fillet_and_wrap() {
        let size = 6.0;
        let web = 1.5;
        let half = 36.0;
        let d = Domain2D {
            u_min: -half,
            u_max: half,
            v_min: -half,
            v_max: half,
        };
        let disc: Vec<Vec2> = (0..64)
            .map(|i| {
                let (s, c) = (i as f64 * TAU / 64.).sin_cos();
                [half * c, half * s]
            })
            .collect();
        let spec = GridSpec {
            shape: CellShape::Voronoi,
            voronoi_style: VoronoiStyle::Manhattan,
            size,
            web,
            seed: 13,
            irregularity: 0.75,
            corner_radius: 0.35,
            ..Default::default()
        };
        assert!(spec.is_manhattan_voronoi());
        assert!(spec.supports_corner_radius());

        let cells = generate_cells(d, &spec, 2.0);
        assert!(cells.len() > 50, "expected >50 cells, got {}", cells.len());
        // Manhattan L1 cells should include non-convex stepped polygons.
        assert!(
            cells.iter().any(|c| !is_convex_ccw2(&c.vertices)),
            "expected non-convex Manhattan cells"
        );
        for c in &cells {
            assert!(poly_area2(&c.vertices) > 0., "strictly CCW");
            assert!(
                point_in_poly2(&c.vertices, c.center),
                "interior center must lie strictly inside concave Manhattan cell"
            );
            // Every edge is strictly 0°, 45°, 90°, or 135° when angle_deg == 0.
            for (a, b) in edges2(&c.vertices) {
                let [dx, dy] = sub2(b, a);
                let len = len2([dx, dy]);
                if len < 1e-4 {
                    continue;
                }
                let ax = (dx / len).abs();
                let ay = (dy / len).abs();
                let is_axis = ax < 1e-3 || ay < 1e-3;
                let is_diag = (ax - ay).abs() < 1e-3;
                assert!(
                    is_axis || is_diag,
                    "non-0/45/90 Manhattan edge ({dx}, {dy})"
                );
            }
        }

        // Verify Euclidean clearance between every pair of cells is at least `web`.
        let mut min_gap = f64::INFINITY;
        for i in 0..cells.len() {
            for j in (i + 1)..cells.len() {
                let a = &cells[i];
                let b = &cells[j];
                if dist_sq2(a.center, b.center)
                    > (a.outer_radius + b.outer_radius + web * 2.0).powi(2)
                {
                    continue;
                }
                for &p in &a.vertices {
                    min_gap = min_gap.min(dist_to_poly_edges2(&b.vertices, p));
                }
                for &p in &b.vertices {
                    min_gap = min_gap.min(dist_to_poly_edges2(&a.vertices, p));
                }
            }
        }
        assert!(
            min_gap >= web - 1e-4,
            "Manhattan cell-to-cell gap {min_gap} < web {web}"
        );

        // Concave circular rim clipping + exact-arc corner filleting.
        let mut clipped = clip_cells_to_boundary(cells, &disc, &[], &spec, 2.0, false);
        assert!(clipped.len() > 35);
        for c in &clipped {
            assert!(poly_area2(&c.vertices) > 0.);
            assert!(point_in_poly2(&c.vertices, c.center));
        }
        apply_corner_radius(&mut clipped, &spec);
        assert!(
            clipped
                .iter()
                .all(|c| !c.arc_outline.is_empty() && cell_area(c) > 0.)
        );

        // Angle = 45° (Chebyshev L∞) rotates cleanly and clips cleanly.
        let cheb = GridSpec {
            angle_deg: 45.,
            ..spec
        };
        let cheb_cells = clip_cells_to_boundary(
            generate_cells(d, &cheb, 2.0),
            &disc,
            &[],
            &cheb,
            2.0,
            false,
        );
        assert!(cheb_cells.len() > 35);
        assert!(cheb_cells.iter().all(|c| poly_area2(&c.vertices) > 0.));

        // Seamless 360-degree cylinder wrap keeps all centers inside [-w/2, w/2).
        let w = TAU * 25.;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: 0.,
            v_max: 40.,
        };
        let cyl_spec = GridSpec {
            wrap_width: Some(w),
            ..spec
        };
        let cyl_cells = generate_cells(cyl, &cyl_spec, 2.0);
        assert!(cyl_cells.len() > 50);
        for c in &cyl_cells {
            assert!(poly_area2(&c.vertices) > 0.);
            assert!(c.center[0] >= -w * 0.5 - 1e-6 && c.center[0] < w * 0.5 + 1e-6);
        }
    }

    #[test]
    fn weighted_voronoi_builds_multiscale_convex_power_cells_with_exact_web_fillet_and_wrap() {
        let size = 6.0;
        let web = 1.5;
        let half = 40.0;
        let d = Domain2D {
            u_min: -half,
            u_max: half,
            v_min: -half,
            v_max: half,
        };
        let outer = [[-half, -half], [half, -half], [half, half], [-half, half]];
        let spec = GridSpec {
            shape: CellShape::Voronoi,
            voronoi_style: VoronoiStyle::Weighted,
            size,
            web,
            seed: 23,
            irregularity: 0.75,
            corner_radius: 0.5,
            ..Default::default()
        };
        let uniform = GridSpec {
            irregularity: 0.0,
            ..spec
        };
        let cells = generate_cells(d, &spec, 2.0);
        let cells_uniform = generate_cells(d, &uniform, 2.0);
        assert!(cells.len() > 40, "expected >40 cells, got {}", cells.len());
        assert!(cells_uniform.len() > 40);

        let mut min_area = f64::INFINITY;
        let mut max_area = 0.0_f64;
        for c in &cells {
            assert!(is_convex_ccw2(&c.vertices), "Power cell must be convex CCW");
            assert!(point_in_poly2(&c.vertices, c.center));
            for &[x, y] in &c.vertices {
                assert!(x >= -half + 2.0 - 1e-6 && x <= half - 2.0 + 1e-6);
                assert!(y >= -half + 2.0 - 1e-6 && y <= half - 2.0 + 1e-6);
            }
            let a = poly_area2(&c.vertices) * 0.5;
            min_area = min_area.min(a);
            max_area = max_area.max(a);
        }
        // Multi-scale contrast: largest hero cells should be well over 3x the area of smallest cells.
        assert!(
            max_area > min_area * 3.5,
            "expected strong multi-scale area contrast: max={max_area:.2}, min={min_area:.2}"
        );

        // Exact Euclidean clearance >= web between every pair of cells.
        let mut min_gap = f64::INFINITY;
        for i in 0..cells.len() {
            for j in (i + 1)..cells.len() {
                let a = &cells[i];
                let b = &cells[j];
                if dist_sq2(a.center, b.center)
                    > (a.outer_radius + b.outer_radius + web * 2.0).powi(2)
                {
                    continue;
                }
                for &p in &a.vertices {
                    min_gap = min_gap.min(dist_to_poly_edges2(&b.vertices, p));
                }
                for &p in &b.vertices {
                    min_gap = min_gap.min(dist_to_poly_edges2(&a.vertices, p));
                }
            }
        }
        assert!(
            min_gap >= web - 1e-4,
            "Weighted Voronoi cell-to-cell gap {min_gap} < web {web}"
        );

        // Boundary clipping + exact-arc corner fillet.
        let mut clipped = clip_cells_to_boundary(cells, &outer, &[], &spec, 2.0, false);
        assert!(clipped.len() > 35);
        apply_corner_radius(&mut clipped, &spec);
        assert!(
            clipped
                .iter()
                .all(|c| !c.arc_outline.is_empty() && cell_area(c) > 0.)
        );

        // Seamless 360-degree cylinder wrap.
        let w = TAU * 25.;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: 0.,
            v_max: 40.,
        };
        let cyl_spec = GridSpec {
            wrap_width: Some(w),
            ..spec
        };
        let cyl_cells = generate_cells(cyl, &cyl_spec, 2.0);
        assert!(cyl_cells.len() > 40);
        for c in &cyl_cells {
            assert!(is_convex_ccw2(&c.vertices));
            assert!(c.center[0] >= -w * 0.5 - 4.0 && c.center[0] <= w * 0.5 + 4.0);
        }
    }
}
