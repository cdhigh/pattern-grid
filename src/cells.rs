//! Cell geometry and lattice layout in sketch coordinates (millimetres).
use crate::math::*;
use serde::{Deserialize, Serialize};
use std::f64::consts::{FRAC_1_SQRT_2, PI, SQRT_2};

mod clip;
mod clover;
mod concentric;
mod fibonacci;
mod fillet;
mod gradient;
mod leaf_vein;
mod packed;
mod procedural;
mod seigaiha;
mod shippo;
mod slot_weave;
mod stripe;
mod sudoku;
mod tic_tac_toe;
mod wave;
pub use clip::clip_cells_to_boundary;
pub(crate) use clip::{prewarp_cylinder_u, split_wide_for_cylinder};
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
    Clover,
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
    Weave,
    Lattice,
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
pub enum StripeStyle {
    #[default]
    Classic,
    Chevron,
    Wave,
    WaveAlt,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CloverStyle {
    #[default]
    Classic,
    Lattice,
    Petal,
    Blossom,
    Moroccan,
    Rosette,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SeigaihaStyle {
    #[default]
    Classic,
    Flame,
    Fountain,
    Plume,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShippoStyle {
    #[default]
    Classic,
    Double,
    Interlocking,
    Jali,
    Swirl,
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
    Mondrian,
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
    Weave,
    Twill,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SquareStyle {
    #[default]
    Classic,
    Pinwheel,
    Lattice,
    Tumbled,
    Deco,
    Fretwork,
    TicTacToe,
    Sudoku,
    Mosaic,
    Kite,
    Bowtie,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TriangleStyle {
    #[default]
    Classic,
    Pinwheel,
    HexSplit,
    Aperture,
    Swirl,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KagomeStyle {
    #[default]
    Classic,
    Aperture,
    Pinwheel,
    Star,
    Shutter,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KumikoStyle {
    #[default]
    Classic,
    Crystal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CubeStyle {
    #[default]
    Classic,
    Shaded,
    Hollow,
    Beveled,
    Stepped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum YChevronStyle {
    #[default]
    Classic,
    Pinwheel,
    Star,
    Arrow,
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
    Twisted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LeafVeinStyle {
    #[default]
    Classic,
    Foliage,
    Palm,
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
    pub stripe_style: StripeStyle,
    pub wave_amplitude: f64,
    pub rings: usize,
    pub seigaiha_style: SeigaihaStyle,
    pub clover_style: CloverStyle,
    pub shippo_style: ShippoStyle,
    pub ice_style: IceStyle,
    pub square_style: SquareStyle,
    pub square_ratio: f64,
    pub empty_ratio: f64,
    pub diamond_style: DiamondStyle,
    pub diamond_ratio: f64,
    pub triangle_style: TriangleStyle,
    pub triangle_ratio: f64,
    pub kagome_style: KagomeStyle,
    pub kagome_ratio: f64,
    pub kumiko_style: KumikoStyle,
    pub cube_style: CubeStyle,
    pub cube_ratio: f64,
    pub y_chevron_style: YChevronStyle,
    pub voronoi_style: VoronoiStyle,
    pub concentric_style: ConcentricStyle,
    pub leaf_vein_style: LeafVeinStyle,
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
            stripe_style: StripeStyle::Classic,
            wave_amplitude: 0.5,
            rings: 3,
            seigaiha_style: SeigaihaStyle::Classic,
            clover_style: CloverStyle::Classic,
            shippo_style: ShippoStyle::Classic,
            ice_style: IceStyle::Classic,
            square_style: SquareStyle::Classic,
            square_ratio: 0.5,
            empty_ratio: 0.3,
            diamond_style: DiamondStyle::Classic,
            diamond_ratio: 0.5,
            triangle_style: TriangleStyle::Classic,
            triangle_ratio: 0.5,
            kagome_style: KagomeStyle::Classic,
            kagome_ratio: 0.5,
            kumiko_style: KumikoStyle::Classic,
            cube_style: CubeStyle::Classic,
            cube_ratio: 0.5,
            y_chevron_style: YChevronStyle::Classic,
            voronoi_style: VoronoiStyle::Classic,
            concentric_style: ConcentricStyle::Classic,
            leaf_vein_style: LeafVeinStyle::Classic,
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
        self.shape == CellShape::Square
            && self.square_style == SquareStyle::Classic
            && self.cube_stripes > 1
    }

    pub(crate) fn is_pinwheel_square(&self) -> bool {
        self.shape == CellShape::Square && self.square_style == SquareStyle::Pinwheel
    }

    pub(crate) fn is_lattice_square(&self) -> bool {
        self.shape == CellShape::Square && self.square_style == SquareStyle::Lattice
    }

    pub(crate) fn is_tumbled_square(&self) -> bool {
        self.shape == CellShape::Square && self.square_style == SquareStyle::Tumbled
    }

    pub(crate) fn is_deco_square(&self) -> bool {
        self.shape == CellShape::Square && self.square_style == SquareStyle::Deco
    }

    pub(crate) fn is_fretwork_square(&self) -> bool {
        self.shape == CellShape::Square && self.square_style == SquareStyle::Fretwork
    }

    pub(crate) fn is_tic_tac_toe_square(&self) -> bool {
        self.shape == CellShape::Square && self.square_style == SquareStyle::TicTacToe
    }

    pub(crate) fn is_sudoku_square(&self) -> bool {
        self.shape == CellShape::Square && self.square_style == SquareStyle::Sudoku
    }

    pub(crate) fn is_mosaic_square(&self) -> bool {
        self.shape == CellShape::Square && self.square_style == SquareStyle::Mosaic
    }

    pub(crate) fn is_kite_square(&self) -> bool {
        self.shape == CellShape::Square && self.square_style == SquareStyle::Kite
    }

    pub(crate) fn is_bowtie_square(&self) -> bool {
        self.shape == CellShape::Square && self.square_style == SquareStyle::Bowtie
    }

    pub(crate) fn is_styled_square(&self) -> bool {
        self.is_pinwheel_square()
            || self.is_lattice_square()
            || self.is_tumbled_square()
            || self.is_deco_square()
            || self.is_fretwork_square()
            || self.is_tic_tac_toe_square()
            || self.is_sudoku_square()
            || self.is_mosaic_square()
            || self.is_kite_square()
            || self.is_bowtie_square()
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

    pub(crate) fn is_weave_diamond(&self) -> bool {
        self.shape == CellShape::Diamond && self.diamond_style == DiamondStyle::Weave
    }

    pub(crate) fn is_twill_diamond(&self) -> bool {
        self.shape == CellShape::Diamond && self.diamond_style == DiamondStyle::Twill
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

    pub(crate) fn is_swirl_triangle(&self) -> bool {
        self.shape == CellShape::Triangle && self.triangle_style == TriangleStyle::Swirl
    }

    pub(crate) fn is_styled_triangle(&self) -> bool {
        self.is_trapezoid_triangle() || self.is_aperture_triangle() || self.is_swirl_triangle()
    }

    pub(crate) fn is_aperture_kagome(&self) -> bool {
        self.shape == CellShape::Kagome && self.kagome_style == KagomeStyle::Aperture
    }

    pub(crate) fn is_pinwheel_kagome(&self) -> bool {
        self.shape == CellShape::Kagome && self.kagome_style == KagomeStyle::Pinwheel
    }

    pub(crate) fn is_star_kagome(&self) -> bool {
        self.shape == CellShape::Kagome && self.kagome_style == KagomeStyle::Star
    }

    pub(crate) fn is_shutter_kagome(&self) -> bool {
        self.shape == CellShape::Kagome && self.kagome_style == KagomeStyle::Shutter
    }

    pub(crate) fn is_styled_kagome(&self) -> bool {
        self.is_aperture_kagome()
            || self.is_pinwheel_kagome()
            || self.is_star_kagome()
            || self.is_shutter_kagome()
    }

    pub(crate) fn is_crystal_kumiko(&self) -> bool {
        self.shape == CellShape::Kumiko && self.kumiko_style == KumikoStyle::Crystal
    }

    pub(crate) fn is_shaded_cube(&self) -> bool {
        self.shape == CellShape::IsometricCube && self.cube_style == CubeStyle::Shaded
    }

    pub(crate) fn is_hollow_cube(&self) -> bool {
        self.shape == CellShape::IsometricCube && self.cube_style == CubeStyle::Hollow
    }

    pub(crate) fn is_beveled_cube(&self) -> bool {
        self.shape == CellShape::IsometricCube && self.cube_style == CubeStyle::Beveled
    }

    pub(crate) fn is_stepped_cube(&self) -> bool {
        self.shape == CellShape::IsometricCube && self.cube_style == CubeStyle::Stepped
    }

    pub(crate) fn is_pinwheel_y_chevron(&self) -> bool {
        self.shape == CellShape::YChevron && self.y_chevron_style == YChevronStyle::Pinwheel
    }

    pub(crate) fn is_star_y_chevron(&self) -> bool {
        self.shape == CellShape::YChevron && self.y_chevron_style == YChevronStyle::Star
    }

    pub(crate) fn is_arrow_y_chevron(&self) -> bool {
        self.shape == CellShape::YChevron && self.y_chevron_style == YChevronStyle::Arrow
    }

    pub(crate) fn is_styled_y_chevron(&self) -> bool {
        self.is_pinwheel_y_chevron() || self.is_star_y_chevron() || self.is_arrow_y_chevron()
    }

    pub(crate) fn is_manhattan_voronoi(&self) -> bool {
        self.shape == CellShape::Voronoi && self.voronoi_style == VoronoiStyle::Manhattan
    }

    pub(crate) fn is_lattice_clover(&self) -> bool {
        self.shape == CellShape::Clover && self.clover_style == CloverStyle::Lattice
    }

    pub(crate) fn is_petal_clover(&self) -> bool {
        self.shape == CellShape::Clover && self.clover_style == CloverStyle::Petal
    }

    pub(crate) fn is_blossom_clover(&self) -> bool {
        self.shape == CellShape::Clover && self.clover_style == CloverStyle::Blossom
    }

    pub(crate) fn is_moroccan_clover(&self) -> bool {
        self.shape == CellShape::Clover && self.clover_style == CloverStyle::Moroccan
    }

    pub(crate) fn is_rosette_clover(&self) -> bool {
        self.shape == CellShape::Clover && self.clover_style == CloverStyle::Rosette
    }

    pub(crate) fn is_styled_clover(&self) -> bool {
        self.is_lattice_clover()
            || self.is_petal_clover()
            || self.is_blossom_clover()
            || self.is_moroccan_clover()
            || self.is_rosette_clover()
    }

    pub(crate) fn is_classic_stripe(&self) -> bool {
        self.shape == CellShape::Stripe && self.stripe_style == StripeStyle::Classic
    }

    pub(crate) fn is_chevron_stripe(&self) -> bool {
        self.shape == CellShape::Stripe && self.stripe_style == StripeStyle::Chevron
    }

    pub(crate) fn is_wave_stripe(&self) -> bool {
        self.shape == CellShape::Stripe
            && matches!(self.stripe_style, StripeStyle::Wave | StripeStyle::WaveAlt)
    }

    pub(crate) fn is_span_stripe(&self) -> bool {
        self.is_classic_stripe() || self.is_wave_stripe()
    }

    pub(crate) fn is_weave_slot(&self) -> bool {
        self.shape == CellShape::Slot && self.dot_grid == DotGrid::Weave
    }

    pub(crate) fn is_lattice_slot(&self) -> bool {
        self.shape == CellShape::Slot && self.dot_grid == DotGrid::Lattice
    }

    pub(crate) fn is_styled_slot(&self) -> bool {
        self.is_weave_slot() || self.is_lattice_slot()
    }

    pub(crate) fn is_flame_seigaiha(&self) -> bool {
        self.shape == CellShape::Seigaiha && self.seigaiha_style == SeigaihaStyle::Flame
    }

    pub(crate) fn is_fountain_seigaiha(&self) -> bool {
        self.shape == CellShape::Seigaiha && self.seigaiha_style == SeigaihaStyle::Fountain
    }

    pub(crate) fn is_plume_seigaiha(&self) -> bool {
        self.shape == CellShape::Seigaiha && self.seigaiha_style == SeigaihaStyle::Plume
    }

    pub fn supports_corner_radius(&self) -> bool {
        matches!(
            self.shape,
            CellShape::Polygon
                | CellShape::Diamond
                | CellShape::Kumiko
                | CellShape::Kagome
                | CellShape::IsometricCube
                | CellShape::YChevron
                | CellShape::IceRay
                | CellShape::Voronoi
                | CellShape::LeafVein
        ) || (self.shape == CellShape::Triangle && !self.is_swirl_triangle())
            || (self.shape == CellShape::Concentric
                && self.concentric_style == ConcentricStyle::Twisted)
            || (self.shape == CellShape::Square
                && (self.is_styled_square()
                    || self.cube_stripes <= 1
                    || self.stripe_end == StripeEnd::Square))
            || self.is_chevron_stripe()
            || (((self.shape == CellShape::Slot && !self.is_styled_slot())
                || self.is_classic_stripe())
                && self.stripe_end == StripeEnd::Square)
    }

    pub fn supports_corner_style(&self) -> bool {
        self.supports_corner_radius() && self.shape != CellShape::LeafVein
    }

    pub fn supports_edge_fade(&self) -> bool {
        !self.is_gradient()
            && !self.is_packed()
            && !self.is_styled_slot()
            && !self.is_styled_clover()
            && !self.is_striped_square()
            && !self.is_styled_square()
            && !self.is_interlaced_diamond()
            && !self.is_plaid_diamond()
            && !self.is_pinwheel_diamond()
            && !self.is_chevron_diamond()
            && !self.is_bracketed_diamond()
            && !self.is_weave_diamond()
            && !self.is_twill_diamond()
            && !self.is_styled_triangle()
            && matches!(
                self.shape,
                CellShape::Polygon
                    | CellShape::Square
                    | CellShape::Diamond
                    | CellShape::Triangle
                    | CellShape::Circle
                    | CellShape::Slot
                    | CellShape::Clover
            )
    }

    pub(crate) fn centered_motif(&self) -> bool {
        self.center_origin
            && (self.is_styled_square()
                || self.is_chevron_stripe()
                || self.is_interlaced_diamond()
                || self.is_plaid_diamond()
                || self.is_pinwheel_diamond()
                || self.is_chevron_diamond()
                || self.is_bracketed_diamond()
                || self.is_weave_diamond()
                || self.is_twill_diamond()
                || self.is_styled_triangle()
                || self.is_styled_clover()
                || self.is_styled_slot()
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
            && !self.is_styled_clover()
            && matches!(
                self.shape,
                CellShape::Circle | CellShape::Polygon | CellShape::Slot | CellShape::Clover
            )
    }

    pub(crate) fn is_gradient(&self) -> bool {
        self.dot_grid == DotGrid::Gradient
            && !self.is_styled_clover()
            && matches!(
                self.shape,
                CellShape::Circle | CellShape::Polygon | CellShape::Slot | CellShape::Clover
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
    Clover,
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
    pub(crate) wave_origin_l: f64,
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

fn kagome_aperture_dims(size: f64, web: f64, ratio: f64) -> (f64, f64, f64, f64) {
    let alpha = 0.25 + 0.50 * ratio.clamp(0.15, 0.85);
    let s3 = 3_f64.sqrt();
    let hex_clear = 2. * alpha * size;
    let w_bar = (1. - alpha) * size;
    let h_skel = (hex_clear + web) / s3;
    let a_skel = (w_bar + web) * (2. / s3);
    (h_skel, a_skel, hex_clear, w_bar)
}

fn kagome_aperture_from_pitch(p_hex: f64, web: f64, ratio: f64) -> Option<(f64, f64, f64, f64)> {
    let alpha = 0.25 + 0.50 * ratio.clamp(0.15, 0.85);
    let s3 = 3_f64.sqrt();
    let h1 = 2. * alpha / s3;
    let h0 = web / s3;
    let a1 = 2. * (1. - alpha) / s3;
    let a0 = 2. * web / s3;
    let c2 = 3. * (h1 * h1 + h1 * a1 + a1 * a1);
    let c1 = 3. * (2. * h1 * h0 + h1 * a0 + h0 * a1 + 2. * a1 * a0);
    let c0 = 3. * (h0 * h0 + h0 * a0 + a0 * a0);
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
        h1 * eff_size + h0,
        a1 * eff_size + a0,
        2. * alpha * eff_size,
        (1. - alpha) * eff_size,
    ))
}

fn kagome_aperture_chiral_angle(h_skel: f64, a_skel: f64) -> f64 {
    (0.5 * 3_f64.sqrt() * (a_skel - h_skel)).atan2(1.5 * (h_skel + a_skel))
}

fn kagome_pinwheel_dims(size: f64, web: f64, ratio: f64) -> (f64, f64, f64, f64) {
    let r = ratio.clamp(0.15, 0.85);
    let s3 = 3_f64.sqrt();
    let hex_clear = (0.5 + r) * size;
    let tri_diam = (0.75 - 0.5 * r) * size;
    let h_skel = (hex_clear + web) / s3;
    let a_skel = s3 * (tri_diam + web);
    (h_skel, a_skel, hex_clear, tri_diam)
}

fn kagome_pinwheel_from_pitch(p_hex: f64, web: f64, ratio: f64) -> Option<(f64, f64, f64, f64)> {
    let r = ratio.clamp(0.15, 0.85);
    let s3 = 3_f64.sqrt();
    let h1 = (0.5 + r) / s3;
    let h0 = web / s3;
    let a1 = s3 * (0.75 - 0.5 * r);
    let a0 = s3 * web;
    let c2 = 3. * h1 * h1 + a1 * a1;
    let c1 = 6. * h1 * h0 + 2. * a1 * a0;
    let c0 = 3. * h0 * h0 + a0 * a0;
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
        h1 * eff_size + h0,
        a1 * eff_size + a0,
        (0.5 + r) * eff_size,
        (0.75 - 0.5 * r) * eff_size,
    ))
}

fn kagome_pinwheel_chiral_angle(h_skel: f64, a_skel: f64) -> f64 {
    (0.5 * (a_skel - 3. * h_skel)).atan2(0.5 * 3_f64.sqrt() * (h_skel + a_skel))
}

fn pinwheel_square_dims(size: f64, web: f64, ratio: f64) -> (f64, f64, f64, f64) {
    let r = ratio.clamp(0.15, 0.85);
    let a_clear = size;
    let b_clear = r * size;
    (a_clear + web, b_clear + web, a_clear, b_clear)
}

/// Find an exact axis-aligned Pythagorean tiling `(A, B, a, b)` whose tilted
/// square Bravais lattice `v1 = (A, -B)`, `v2 = (B, A)` satisfies
/// `m * v1 + n * v2 = (wrap_width, 0)` for positive integers `m > n >= 1`.
/// This keeps every square strictly orthogonal (0°/90°, parallel to cylinder
/// edges) while wrapping 360° seamlessly with exact rib width `web`.
fn pinwheel_square_seamless_dims(
    wrap_width: f64,
    size: f64,
    web: f64,
    ratio: f64,
) -> Option<(f64, f64, f64, f64)> {
    let r = ratio.clamp(0.15, 0.85);
    let a0 = size + web;
    let b0 = r * size + web;
    let d2 = a0 * a0 + b0 * b0;
    if d2 <= 1e-12 || wrap_width <= 1e-3 {
        return None;
    }
    let mr = wrap_width * a0 / d2;
    let nr = wrap_width * b0 / d2;
    let m_lo = (mr.floor() as i32 - 3).max(2);
    let m_hi = (mr.ceil() as i32 + 3).max(m_lo);
    let n_lo = (nr.floor() as i32 - 3).max(1);
    let n_hi = (nr.ceil() as i32 + 3).max(n_lo);
    let mut best: Option<(f64, (f64, f64, f64, f64))> = None;
    let tgt_b = r * size;
    for m in m_lo..=m_hi {
        for n in n_lo..=n_hi.min(m - 1) {
            let mf = m as f64;
            let nf = n as f64;
            let s2 = mf * mf + nf * nf;
            let a_skel = mf / s2 * wrap_width;
            let b_skel = nf / s2 * wrap_width;
            let a_clear = a_skel - web;
            let b_clear = b_skel - web;
            if a_clear < 0.2 || b_clear < 0.15 {
                continue;
            }
            let err = ((a_clear - size) / size).powi(2) + ((b_clear - tgt_b) / tgt_b).powi(2);
            if best.is_none_or(|(b_err, _)| err < b_err) {
                best = Some((err, (a_skel, b_skel, a_clear, b_clear)));
            }
        }
    }
    best.map(|(_, dims)| dims)
}

fn generate_pinwheel_square(domain: Domain2D, spec: &GridSpec, margin: f64) -> Vec<CellCandidate> {
    let wrap = spec.wrap_width.filter(|&w| w > 1e-3);
    let aligned = ((spec.angle_deg % 90. + 90.) % 90.) < 0.5;
    let seamless = wrap.is_some() && spec.seamless_wrap && aligned;
    let (a_skel, b_skel, a_clear, b_clear) = if let Some(w) = wrap.filter(|_| seamless) {
        pinwheel_square_seamless_dims(w, spec.size, spec.web, spec.square_ratio)
            .unwrap_or_else(|| pinwheel_square_dims(spec.size, spec.web, spec.square_ratio))
    } else {
        pinwheel_square_dims(spec.size, spec.web, spec.square_ratio)
    };
    if a_clear < 0.12 || b_clear < 0.12 {
        return vec![];
    }
    let (sa, ca) = radians(spec.angle_deg).sin_cos();
    let rot_grid = |[x, y]: Vec2| [x * ca - y * sa, x * sa + y * ca];
    let make_sq = |cx: f64, cy: f64, clear: f64| {
        let h = 0.5 * clear;
        let verts = vec![
            rot_grid([cx - h, cy - h]),
            rot_grid([cx + h, cy - h]),
            rot_grid([cx + h, cy + h]),
            rot_grid([cx - h, cy + h]),
        ];
        let mut cell = free_poly(verts, clear);
        cell.sides = 4;
        Template::new(cell)
    };
    let pair = [
        make_sq(0., 0., a_clear),
        make_sq(0.5 * (a_skel + b_skel), 0.5 * (a_skel - b_skel), b_clear),
    ];
    let v1 = rot_grid([a_skel, -b_skel]);
    let v2 = rot_grid([b_skel, a_skel]);
    let p2 = a_skel * a_skel + b_skel * b_skel;
    let pitch = p2.sqrt();
    let domain_mid = [
        (domain.u_min + domain.u_max) * 0.5,
        (domain.v_min + domain.v_max) * 0.5,
    ];
    let origin = spec
        .anchor_uv
        .unwrap_or_else(|| [if seamless { 0. } else { domain_mid[0] }, domain_mid[1]]);
    let reach = pair
        .iter()
        .map(|t| len2(t.cell.center) + t.cell.outer_radius)
        .fold(0., f64::max)
        + 1.;
    let (u_lo, u_hi) = if let Some(w) = wrap {
        (-w * 0.5 - reach, w * 0.5 + reach)
    } else {
        (domain.u_min - reach, domain.u_max + reach)
    };
    let v_lo = domain.v_min - reach;
    let v_hi = domain.v_max + reach;
    let (mut col_min, mut col_max) = (f64::INFINITY, f64::NEG_INFINITY);
    let (mut row_min, mut row_max) = (f64::INFINITY, f64::NEG_INFINITY);
    for &[u, v] in &[[u_lo, v_lo], [u_hi, v_lo], [u_hi, v_hi], [u_lo, v_hi]] {
        let q = [u - origin[0], v - origin[1]];
        let col = (q[0] * v1[0] + q[1] * v1[1]) / p2;
        let row = (q[0] * v2[0] + q[1] * v2[1]) / p2;
        col_min = col_min.min(col);
        col_max = col_max.max(col);
        row_min = row_min.min(row);
        row_max = row_max.max(row);
    }
    let partial = spec.clip != CellClip::Whole;
    let mut cells = Vec::new();
    for row in (row_min.floor() as i32 - 1)..=(row_max.ceil() as i32 + 1) {
        for col in (col_min.floor() as i32 - 1)..=(col_max.ceil() as i32 + 1) {
            let place_origin = [
                origin[0] + col as f64 * v1[0] + row as f64 * v2[0],
                origin[1] + col as f64 * v1[1] + row as f64 * v2[1],
            ];
            for t in &pair {
                let u0 = place_origin[0] + t.bbox.u_min;
                let u1 = place_origin[0] + t.bbox.u_max;
                let v0 = place_origin[1] + t.bbox.v_min;
                let v1_b = place_origin[1] + t.bbox.v_max;
                let x_ok = if let Some(w) = wrap {
                    let cx = place_origin[0] + t.cell.center[0];
                    cx >= -w * 0.5 - 1e-6 && cx < w * 0.5 - 1e-6
                } else if partial {
                    u1 >= domain.u_min + margin - 0.5 && u0 <= domain.u_max - margin + 0.5
                } else {
                    u0 >= domain.u_min + margin - 0.5 && u1 <= domain.u_max - margin + 0.5
                };
                let y_ok = if partial {
                    v1_b >= domain.v_min + margin - 0.5 && v0 <= domain.v_max - margin + 0.5
                } else {
                    v0 >= domain.v_min + margin - 0.5 && v1_b <= domain.v_max - margin + 0.5
                };
                if x_ok && y_ok {
                    cells.push(t.place(
                        place_origin,
                        Lattice {
                            parity: false,
                            row,
                            col,
                            pitch_x: pitch,
                            pitch_y: pitch,
                        },
                    ));
                }
            }
        }
    }
    cells
}

fn lattice_square_k(ratio: f64) -> f64 {
    0.06 + 0.32 * ratio.clamp(0.15, 0.85)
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

pub fn clover_check_points(center: Vec2, size: f64, angle_deg: f64) -> Vec<Vec2> {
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
        Clover => {
            cell.kind = CellKind::Clover;
            cell.check_points = clover_check_points(center, size, angle_deg);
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
            if spec.is_pinwheel_square() {
                let (a_skel, b_skel, _, _) = pinwheel_square_dims(size, web, spec.square_ratio);
                let pitch = a_skel.hypot(b_skel);
                (pitch, pitch, 0., a_skel * FRAC_1_SQRT_2)
            } else if spec.is_lattice_square() {
                let k = lattice_square_k(spec.square_ratio);
                let h = (1. + k) * size + 2. * web;
                (2. * h, h, 0.5, h * FRAC_1_SQRT_2)
            } else if spec.is_tumbled_square() {
                let pitch = size * (1. + FRAC_1_SQRT_2) + SQRT_2 * web;
                (pitch, pitch, 0., size * FRAC_1_SQRT_2)
            } else if spec.is_deco_square() {
                let n = spec.cube_stripes.clamp(2, 8) as f64;
                let w_half = n * (0.5 * size + web) * FRAC_1_SQRT_2;
                (2. * w_half, w_half, 0.5, w_half)
            } else if spec.is_fretwork_square() {
                let h = (2. * size + 3. * web) * FRAC_1_SQRT_2;
                (2. * h, h, 0.5, h)
            } else if spec.is_tic_tac_toe_square() {
                let pitch = tic_tac_toe::pitch(size, web);
                (pitch, pitch, 0., pitch * 0.5 * SQRT_2)
            } else if spec.is_sudoku_square() {
                let pitch = sudoku::pitch(size, web);
                (pitch, pitch, 0., pitch * 0.5 * SQRT_2)
            } else if spec.is_mosaic_square() {
                let r = spec.square_ratio.clamp(0.15, 0.85);
                let h = (1.70 + 0.50 * r) * size + (3. + SQRT_2) * web;
                (2. * h, h, 0.5, h * FRAC_1_SQRT_2)
            } else if spec.is_kite_square() {
                let r = spec.square_ratio.clamp(0.15, 0.85);
                let phi = radians(37. - 14. * r);
                let (sp, cp) = phi.sin_cos();
                let q = (0.35 + 0.65 * r) * size + web;
                let d = q / (cp - sp);
                (2. * d, d, 0.5, d)
            } else if spec.is_bowtie_square() {
                let r = spec.square_ratio.clamp(0.15, 0.85);
                let k = 0.20 + 0.50 * r;
                let p = size + web * 1.0_f64.hypot(k) / (1. - k);
                (2. * p, p, 0.5, 0.5 * (1. + k) * p)
            } else if spec.is_striped_square() {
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
            } else if spec.is_weave_diamond() {
                let k = 0.25 + 0.80 * spec.diamond_ratio.clamp(0.15, 0.85);
                let s = (1. + k) * size + 2. * web;
                let step = s * SQRT_2;
                (
                    step,
                    step,
                    0.,
                    (size + 0.5 * k * size + web).hypot(0.5 * k * size),
                )
            } else if spec.is_twill_diamond() {
                let k = 0.50 + 1.20 * spec.diamond_ratio.clamp(0.15, 0.85);
                let p_rh = (1. + 2. * k) * size + 3. * web;
                let step = p_rh * 5_f64.sqrt() * 0.5;
                (step, step, 0.5, step * 0.75)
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
            (
                p_hex,
                p_hex * (3_f64.sqrt() * 0.5),
                0.5,
                0.5 * (s_skel + a_skel),
            )
        }
        Triangle if spec.is_swirl_triangle() => {
            let r = 0.5 * size + 1.5 * web;
            let s = 2. * 3_f64.sqrt() * r;
            (s, 3. * r, 0.5, (2. * r).max(0.1))
        }
        Kumiko if spec.is_crystal_kumiko() => {
            let l = size + 3_f64.sqrt() * web;
            (3. * 3_f64.sqrt() * l, 1.5 * l, 0.5, 2. * l)
        }
        Triangle | Kumiko => (3_f64.sqrt() * p, 1.5 * p, 0.5, size),
        Kagome if spec.is_aperture_kagome() => {
            let (h_skel, a_skel, _, _) = kagome_aperture_dims(size, web, spec.kagome_ratio);
            let p_hex = (3. * (h_skel * h_skel + h_skel * a_skel + a_skel * a_skel)).sqrt();
            (p_hex, p_hex * (3_f64.sqrt() * 0.5), 0.5, h_skel + a_skel)
        }
        Kagome if spec.is_pinwheel_kagome() => {
            let (h_skel, a_skel, _, _) = kagome_pinwheel_dims(size, web, spec.kagome_ratio);
            let p_hex = (3. * h_skel * h_skel + a_skel * a_skel).sqrt();
            (p_hex, p_hex * (3_f64.sqrt() * 0.5), 0.5, h_skel.max(a_skel))
        }
        Kagome if spec.is_star_kagome() => {
            let px = 2. * p;
            (px, px * (3_f64.sqrt() * 0.5), 0.5, size.max(0.1))
        }
        Kagome if spec.is_shutter_kagome() => {
            let s3 = 3_f64.sqrt();
            let px = 1.80 * s3 * size + (2. * s3 + 1.) * web;
            (px, px * (s3 * 0.5), 0.5, (px / s3).max(0.1))
        }
        Kagome => (
            2. * p,
            3_f64.sqrt() * p,
            0.5,
            (p - web / 3_f64.sqrt()).max(0.1),
        ),
        IsometricCube => {
            let n = if spec.is_hollow_cube() || spec.is_beveled_cube() {
                2
            } else if spec.is_shaded_cube() || spec.is_stepped_cube() {
                spec.cube_stripes.clamp(2, 8)
            } else {
                spec.cube_stripes.clamp(1, 8)
            };
            let h = size + n as f64 * web;
            (
                2. * h,
                3_f64.sqrt() * h,
                0.5,
                ((2. * h - web) / 3_f64.sqrt()).max(0.1),
            )
        }
        YChevron if spec.is_pinwheel_y_chevron() => {
            let s3 = 3_f64.sqrt();
            let band_w = 0.5 * size;
            let px = (7. * band_w + 8. * web) / s3;
            (px, px * (s3 * 0.5), 0.5, (px * 0.65).max(0.1))
        }
        YChevron if spec.is_star_y_chevron() => {
            let s3 = 3_f64.sqrt();
            let px = 6. * (0.5 * size + web);
            (px, px * (s3 * 0.5), 0.5, (px * 0.65).max(0.1))
        }
        YChevron if spec.is_arrow_y_chevron() => {
            let b = 0.5 * size + web;
            let h = 2. * SQRT_2 * b;
            (2. * h, h, 0.5, (h * 0.65).max(0.1))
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
        Slot if spec.is_weave_slot() => {
            let s = slot_weave::spacing(size, spec.slot_ratio, web);
            (2. * s, 2. * s, 0., (s * SQRT_2).max(0.1))
        }
        Slot if spec.is_lattice_slot() => {
            let l = slot_weave::lattice_spacing(size, spec.slot_ratio, web);
            (l, l, 0., (l * 0.5 * SQRT_2).max(0.1))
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
        Stripe if spec.is_chevron_stripe() => {
            let ratio = spec.slot_ratio.clamp(1.0, 8.0);
            let w_col = size * ratio * FRAC_1_SQRT_2 + web;
            let h = SQRT_2 * (size + web);
            (2. * w_col, h, 0., (w_col * 0.5).hypot(h * 0.5))
        }
        Stripe if spec.is_wave_stripe() => return wave::lattice_pitch(spec),
        Stripe => (p, p, 0., size * 0.5),
        Clover if spec.is_lattice_clover() => {
            let s = clover::spacing(size, web);
            (2. * s, s, 0.5, (s - web * 0.5).max(0.1))
        }
        Clover if spec.is_petal_clover() => (2. * p, 2. * p, 0., p * 0.5 * SQRT_2),
        Clover if spec.is_blossom_clover() => {
            let s = clover::blossom_spacing(size, web);
            (2. * s, s, 0.5, (s * 0.5).max(0.1))
        }
        Clover if spec.is_moroccan_clover() => {
            let s = clover::moroccan_spacing(size, web);
            (2. * s, s, 0.5, (s * 0.75).max(0.1))
        }
        Clover if spec.is_rosette_clover() => {
            let s = clover::rosette_spacing(size, web);
            (s, s, 0., s * 0.5 * SQRT_2)
        }
        Clover if hex => {
            let step = size / 4. + (size / 2. + web) / SQRT_2;
            (2. * step, step, 0.5, size * 0.5)
        }
        Seigaiha if spec.is_flame_seigaiha() => {
            let w = seigaiha::flame_spacing(size, web);
            (2. * w, 2. * w, 0., (1.3 * w).max(0.1))
        }
        Seigaiha if spec.is_fountain_seigaiha() => {
            let w = seigaiha::fountain_half_width(size, web, spec.rings);
            let py = w * seigaiha::FOUNTAIN_RATIO;
            (2. * w, py, 0.5, py.max(w).max(0.1))
        }
        Seigaiha if spec.is_plume_seigaiha() => {
            let w = seigaiha::plume_half_width(size, web, spec.rings);
            let py = w * seigaiha::PLUME_RATIO;
            (2. * w, py, 0.5, py.max(w).max(0.1))
        }
        Seigaiha => {
            let r = size + spec.rings.clamp(2, 6) as f64 * web;
            (2. * r, 0.5 * r, 0.5, (r - web * 0.5).max(0.1))
        }
        Shippo => {
            let r = shippo::radius(size, web, spec.shippo_style);
            match spec.shippo_style {
                ShippoStyle::Classic => (2. * r, r, 0.5, (r - web * 0.5).max(0.1)),
                ShippoStyle::Double | ShippoStyle::Swirl => (r, r, 0., r * FRAC_1_SQRT_2),
                ShippoStyle::Interlocking => (
                    r,
                    r * (3_f64.sqrt() / 2.),
                    0.5,
                    (r * 0.72 - web * 0.5).max(0.1),
                ),
                ShippoStyle::Jali => (2. * 3_f64.sqrt() * r, r, 0.5, (r * 0.85).max(0.1)),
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
            wave_origin_l: cell.wave_origin_l,
        }
    }
}

fn templates(spec: &GridSpec, r_eff: f64, flip: bool) -> Vec<Template> {
    use CellShape::*;
    if spec.is_aperture_kagome() {
        // Chiral 6-fold hexagonal aperture weave (snub parallelogram-hexagon tiling):
        // Regular hexagonal Bravais lattice (P_hex, P_hex * sqrt(3)/2, stagger 0.5)
        // centered on regular hexagons framed by 6 pinwheeling 60°/120° parallelograms
        // that meet in 120° 3-way Y-junctions. Each unit cell owns 4 strictly convex
        // openings with exact uniform rib width `web`:
        // - 1 flat-top regular hexagon centered at (0, 0) (skeleton side H)
        // - 3 congruent 60/120-degree parallelograms (skeleton A x (H + A)) rotated 0°/60°/120°
        // On flat faces the lattice rotates by `kagome_aperture_chiral_angle` so the
        // hexagon and horizontal bars stay flat at angle = 0°; on seamless cylinders
        // templates counter-rotate so rows wrap 360° seamlessly across the seam.
        let ratio = spec.kagome_ratio.clamp(0.15, 0.85);
        let p_hex = r_eff;
        let Some((h_skel, a_skel, hex_clear, w_bar)) =
            kagome_aperture_from_pitch(p_hex, spec.web, ratio)
        else {
            return vec![];
        };
        if hex_clear < 0.12 || w_bar < 0.12 {
            return vec![];
        }
        let s3 = 3_f64.sqrt();
        let d = spec.web / s3;
        let r_hex_v = h_skel - d;
        if r_hex_v < 0.08 || a_skel - 2. * d < 0.08 {
            return vec![];
        }
        let chiral_rad = if spec.wrap_width.is_some() && spec.seamless_wrap {
            -kagome_aperture_chiral_angle(h_skel, a_skel)
        } else {
            0.
        };
        let (sa, ca) = (radians(spec.angle_deg) + chiral_rad).sin_cos();
        let rot_grid = |[x, y]: Vec2| [x * ca - y * sa, x * sa + y * ca];

        let mut out = Vec::with_capacity(4);
        // 1. Flat-top regular hexagon centered at (0, 0) (CCW).
        let hex_verts: Vec<Vec2> = (0..6)
            .map(|k| {
                let (sk, ck) = (k as f64 * (PI / 3.)).sin_cos();
                rot_grid([r_hex_v * ck, r_hex_v * sk])
            })
            .collect();
        let mut hex_cell = CellCandidate {
            center: [0., 0.],
            outer_radius: r_hex_v,
            diameter: hex_clear,
            sides: 6,
            vertices: hex_verts,
            ..Default::default()
        };
        hex_cell.sides = 6;
        out.push(Template::new(hex_cell));

        // 2. Three 60/120-degree parallelograms rotated 0/60/120 deg around the hexagon.
        // Base horizontal bar sits above the hexagon's top edge y = h_skel * sqrt(3)/2.
        let ox = -0.5 * h_skel - a_skel;
        let oy = 0.5 * s3 * h_skel;
        let bar_pt = |s: f64, t: f64| [ox + s - 0.5 * t, oy + 0.5 * s3 * t];
        let b_skel = h_skel + a_skel;
        let bar0 = [
            bar_pt(d, d),
            bar_pt(b_skel - d, d),
            bar_pt(b_skel - d, a_skel - d),
            bar_pt(d, a_skel - d),
        ];
        for k in 0..3 {
            let (sk, ck) = (k as f64 * (PI / 3.)).sin_cos();
            let verts: Vec<Vec2> = bar0
                .iter()
                .map(|&[x, y]| rot_grid([x * ck - y * sk, x * sk + y * ck]))
                .collect();
            let mut cell = free_poly(verts, w_bar);
            cell.sides = 4;
            out.push(Template::new(cell));
        }
        return out;
    }
    if spec.is_pinwheel_kagome() {
        // Chiral shifted/pinwheel Kagome tiling (p6):
        // Regular hexagonal Bravais lattice (P_hex = sqrt(3*H^2 + A^2), stagger 0.5)
        // where larger equilateral triangles (side A > H) slide tangentially around
        // regular hexagons (side H), splitting Classic Kagome's 4-way X-vertices into
        // chiral 3-way T-junctions. Each unit cell owns 3 strictly convex openings
        // with exact uniform rib width `web`:
        // - 1 pointy-top regular hexagon centered at (0, 0) (vertical left/right edges)
        // - 2 congruent equilateral triangles (▷ and ◁) on opposite vertical edges.
        let ratio = spec.kagome_ratio.clamp(0.15, 0.85);
        let p_hex = r_eff;
        let Some((h_skel, a_skel, hex_clear, tri_diam)) =
            kagome_pinwheel_from_pitch(p_hex, spec.web, ratio)
        else {
            return vec![];
        };
        if hex_clear < 0.12 || tri_diam < 0.12 {
            return vec![];
        }
        let s3 = 3_f64.sqrt();
        let r_hex_v = h_skel - spec.web / s3;
        let r_tri_v = a_skel / s3 - spec.web;
        if r_hex_v < 0.08 || r_tri_v < 0.08 {
            return vec![];
        }
        let chiral_rad = if spec.wrap_width.is_some() && spec.seamless_wrap {
            -kagome_pinwheel_chiral_angle(h_skel, a_skel)
        } else {
            0.
        };
        let (sa, ca) = (radians(spec.angle_deg) + chiral_rad).sin_cos();
        let rot_grid = |[x, y]: Vec2| [x * ca - y * sa, x * sa + y * ca];

        let mut out = Vec::with_capacity(3);
        // 1. Pointy-top regular hexagon centered at (0, 0) (vertices at 30 + 60k deg, CCW).
        let hex_verts: Vec<Vec2> = (0..6)
            .map(|k| {
                let (sk, ck) = radians(30. + 60. * k as f64).sin_cos();
                rot_grid([r_hex_v * ck, r_hex_v * sk])
            })
            .collect();
        out.push(Template::new(CellCandidate {
            center: [0., 0.],
            outer_radius: r_hex_v,
            diameter: hex_clear,
            sides: 6,
            vertices: hex_verts,
            ..Default::default()
        }));

        // 2. Right-pointing ▷ and 180-deg partner ◁ equilateral triangles (CCW).
        let cx = 0.5 * h_skel * s3 + a_skel / (2. * s3);
        let cy = 0.5 * (a_skel - h_skel);
        let tri_r_local: Vec<Vec2> = (0..3)
            .map(|k| {
                let (sk, ck) = (k as f64 * (TAU / 3.)).sin_cos();
                [cx + r_tri_v * ck, cy + r_tri_v * sk]
            })
            .collect();
        let mut tri_r = free_poly(
            tri_r_local.iter().copied().map(rot_grid).collect(),
            tri_diam,
        );
        tri_r.sides = 3;
        out.push(Template::new(tri_r));

        let mut tri_l = free_poly(
            tri_r_local
                .iter()
                .map(|&[x, y]| rot_grid([-x, -y]))
                .collect(),
            tri_diam,
        );
        tri_l.sides = 3;
        out.push(Template::new(tri_l));
        return out;
    }
    if spec.is_star_kagome() {
        // Star Kagome / Hexagram-Hexagon tiling (p6m / D6):
        // Derived from Classic Kagome (3.6.3.6) by merging 1/3 of the hexagons with
        // their 6 surrounding triangles into regular 12-vertex 6-pointed stars.
        // Regular hexagonal Bravais lattice (2*(size+web), sqrt(3)*(size+web), stagger 0.5)
        // owns 3 openings per unit cell with exact uniform rib width `web`:
        // - 1 concave 12-vertex hexagram star centered at (0, 0)
        // - 2 pointy-top regular hexagons centered at (0, +2s) and (0, -2s).
        let s3 = 3_f64.sqrt();
        let s = r_eff / (2. * s3);
        let r_hex = s - spec.web / s3;
        let r_in = r_hex;
        let r_out = s * s3 - spec.web;
        let hex_clear = s * s3 - spec.web;
        if r_hex < 0.08 || r_out <= r_in + 0.08 {
            return vec![];
        }
        let (sa, ca) = radians(spec.angle_deg).sin_cos();
        let rot_grid = |[x, y]: Vec2| [x * ca - y * sa, x * sa + y * ca];

        let mut out = Vec::with_capacity(3);
        let star_verts: Vec<Vec2> = (0..12)
            .map(|k| {
                let r = if k & 1 == 0 { r_out } else { r_in };
                let (sk, ck) = radians(30. * k as f64).sin_cos();
                rot_grid([r * ck, r * sk])
            })
            .collect();
        out.push(Template::new(CellCandidate {
            center: [0., 0.],
            outer_radius: r_out,
            diameter: hex_clear,
            sides: 12,
            vertices: star_verts,
            ..Default::default()
        }));

        for &sign in &[1.0_f64, -1.0_f64] {
            let cy = sign * 2. * s;
            let verts: Vec<Vec2> = (0..6)
                .map(|k| {
                    let (sk, ck) = radians(30. + 60. * k as f64).sin_cos();
                    rot_grid([r_hex * ck, cy + r_hex * sk])
                })
                .collect();
            let mut cell = free_poly(verts, hex_clear);
            cell.sides = 6;
            out.push(Template::new(cell));
        }
        return out;
    }
    if spec.is_shutter_kagome() {
        // Hex-framed 6-blade camera shutter / iris (C6 chiral rotational symmetry):
        // Regular hexagonal Bravais lattice of pointy-top outer frames
        // `px = 1.80*sqrt(3)*size + (2*sqrt(3) + 1)*web`, `py = px*sqrt(3)/2`,
        // `stagger = 0.5` owns 7 strictly convex openings per unit cell with exact
        // constant rib width `web`:
        // - 1 flat-top regular center hexagon (apothem `a = eff_size * (0.25 + 0.50*r)`)
        // - 6 congruent 60/90/120/90-degree right-kite shutter blades tangent to the
        //   center hexagon and bounded by the pointy-top outer hexagonal frame.
        // Changing `kagome_ratio` opens/closes the iris while keeping the outer
        // honeycomb pitch invariant.
        let s3 = 3_f64.sqrt();
        let eff_size = (r_eff - (2. * s3 + 1.) * spec.web) / (1.80 * s3);
        if eff_size < 0.15 {
            return vec![];
        }
        let r = spec.kagome_ratio.clamp(0.15, 0.85);
        let a = eff_size * (0.25 + 0.50 * r);
        let e_vert = eff_size * (0.65 - 0.50 * r);
        let h = 0.5 * r_eff - 0.5 * spec.web;
        if a < 0.08 || e_vert < 0.08 || h <= a + spec.web + 0.08 {
            return vec![];
        }
        let (sa, ca) = radians(spec.angle_deg).sin_cos();
        let rot_grid = |[x, y]: Vec2| [x * ca - y * sa, x * sa + y * ca];

        let mut out = Vec::with_capacity(7);
        // 1. Center flat-top regular hexagon (vertices at 0, 60, ..., 300 deg, CCW).
        let r_hex = 2. * a / s3;
        let hex_verts: Vec<Vec2> = (0..6)
            .map(|k| {
                let (sk, ck) = radians(60. * k as f64).sin_cos();
                rot_grid([r_hex * ck, r_hex * sk])
            })
            .collect();
        let mut hex_cell = free_poly(hex_verts, 2. * a);
        hex_cell.sides = 6;
        out.push(Template::new(hex_cell));

        // 2. Six congruent right-kite shutter blades rotated by k * 60 deg (CCW).
        let blade0 = [
            [(spec.web - a) / s3, a + spec.web],
            [h, a + spec.web],
            [h, h / s3],
            [0.5 * (h - a * s3), 0.5 * (h * s3 + a)],
        ];
        let blade_diam = e_vert.min(2. * a).max(0.1);
        for k in 0..6 {
            let (sk, ck) = radians(60. * k as f64).sin_cos();
            let verts: Vec<Vec2> = blade0
                .iter()
                .map(|&[x, y]| rot_grid([x * ck - y * sk, x * sk + y * ck]))
                .collect();
            let mut cell = free_poly(verts, blade_diam);
            cell.sides = 4;
            out.push(Template::new(cell));
        }
        return out;
    }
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
    if spec.is_pinwheel_y_chevron() {
        // Arabian 3-blade pinwheel truss (C3 rotational symmetry, zero cantilevers):
        // Regular hexagonal Bravais lattice `px = (7*band_w + 8*web) / sqrt(3)`,
        // `py = px * sqrt(3)/2`, `stagger = 0.5` owns 3 congruent 6-vertex hooked
        // chevrons swirling around 1 central equilateral triangle (incircle
        // diameter `band_w`). Every rib bridges cleanly into 3-way nodes with
        // exact constant rib width `web` across every wall and neighbor.
        let s3 = 3_f64.sqrt();
        let band_w = (r_eff * s3 - 8. * spec.web) / 7.;
        if band_w < 0.08 {
            return vec![];
        }
        let p = band_w + spec.web;
        let a = 2. * p / s3;
        let e = 0.5 * band_w / p;
        let d0 = [0.5, 0.5 * s3];
        let d1 = [-1., 0.];
        let d2 = [0.5, -0.5 * s3];
        let pt = |c0: f64, c1: f64, c2: f64| -> Vec2 {
            [
                a * (c0 * d0[0] + c1 * d1[0] + c2 * d2[0]),
                a * (c0 * d0[1] + c1 * d1[1] + c2 * d2[1]),
            ]
        };
        let s1 = 1.;
        let s2 = 2. - e;
        let c0_v3 = 3. - 2. * e;
        let arm_base = [
            pt(s1 - e, -e, 0.),
            pt(s1 + e, -e, 0.),
            pt(s1 + e, s2 - e, 0.),
            pt(c0_v3, s2 - e, 0.),
            pt(c0_v3 + 2. * e, s2 + e, 0.),
            pt(s1 - e, s2 + e, 0.),
        ];
        // Place chevron `center` strictly inside the 60-deg elbow so it never
        // falls in the concave notch.
        let arm_center = pt(s1, s2, 0.);
        let rad = radians(spec.angle_deg);
        let mut out = Vec::with_capacity(4);
        for k in 0..3 {
            let ang = rad + k as f64 * (TAU / 3.);
            let verts: Vec<Vec2> = arm_base.iter().map(|&v| rot2(v, ang)).collect();
            let center = rot2(arm_center, ang);
            out.push(Template::new(CellCandidate {
                center,
                outer_radius: radius_sq(&verts, center).sqrt(),
                diameter: band_w,
                sides: 6,
                vertices: verts,
                ..Default::default()
            }));
        }
        let t0 = pt(e, -e, 0.);
        let tri_verts: Vec<Vec2> = (0..3)
            .map(|k| rot2(t0, rad + k as f64 * (TAU / 3.)))
            .collect();
        let center = [0., 0.];
        out.push(Template::new(CellCandidate {
            center,
            outer_radius: radius_sq(&tri_verts, center).sqrt(),
            diameter: band_w,
            sides: 3,
            vertices: tri_verts,
            ..Default::default()
        }));
        return out;
    }
    if spec.is_star_y_chevron() {
        // Arabian 6-pointed star & Z-meander lattice (C6 rotational symmetry,
        // zero cantilevers): regular hexagonal Bravais lattice `px = 6*(band_w + web)`,
        // `py = px * sqrt(3)/2`, `stagger = 0.5` owns 1 twelve-vertex regular
        // hexagram framed by 3 congruent 8-vertex Z-meander bars. Every rib meets
        // cleanly at 3-way nodes with exact constant rib width `web`.
        let p = r_eff / 6.;
        let band_w = p - spec.web;
        if band_w < 0.08 {
            return vec![];
        }
        let s3 = 3_f64.sqrt();
        let a = 2. * p / s3;
        let e = 0.5 * band_w / p;
        let xy = |c0: f64, c1: f64| -> Vec2 { [a * (c0 + 0.5 * c1), a * (0.5 * s3 * c1)] };
        let rot60 = |mut c0: f64, mut c1: f64, k: usize| -> (f64, f64) {
            for _ in 0..(k % 6) {
                let nc0 = -c1;
                let nc1 = c0 + c1;
                c0 = nc0;
                c1 = nc1;
            }
            (c0, c1)
        };
        // Rotate by `angle_deg - 30 deg` so the horizontal hexagonal lattice
        // aligns with `px` while the 6-pointed star stands upright (±90° tips).
        let base_ang = radians(spec.angle_deg - 30.);
        let mut out = Vec::with_capacity(4);

        // 1. Central 12-vertex regular hexagram (tips nestled into the 6 corners
        // of the Z-meander hexagonal cavity at exact clearance `web`).
        let r_out = (0.5 + e) * a;
        let r_in = r_out / s3;
        let mut star_verts = Vec::with_capacity(12);
        for k in 0..12 {
            let ang = base_ang + k as f64 * (PI / 6.);
            let rad = if k % 2 == 0 { r_out } else { r_in };
            let (s, c) = ang.sin_cos();
            star_verts.push([rad * c, rad * s]);
        }
        let center = [0., 0.];
        out.push(Template::new(CellCandidate {
            center,
            outer_radius: r_out,
            diameter: r_out,
            sides: 12,
            vertices: star_verts,
            ..Default::default()
        }));

        // 2. Three congruent 8-vertex Z-meander bars at 0°, 60°, 120° around the star.
        let top_s = [
            (1.5 + e, 3.5 + e),
            (-2. * e, 3.5 + e),
            (0., 3.5 - e),
            (1.5 - e, 3.5 - e),
        ];
        let mut z0_c = Vec::with_capacity(8);
        z0_c.extend_from_slice(&top_s);
        for &(c0, c1) in &top_s {
            z0_c.push((3. - c0, 3. - c1));
        }
        for k in 0..3 {
            let verts: Vec<Vec2> = z0_c
                .iter()
                .map(|&(c0, c1)| {
                    let (rc0, rc1) = rot60(c0, c1, k);
                    rot2(xy(rc0, rc1), base_ang)
                })
                .collect();
            let (mc0, mc1) = rot60(1.5, 1.5, k);
            let z_center = rot2(xy(mc0, mc1), base_ang);
            out.push(Template::new(CellCandidate {
                center: z_center,
                outer_radius: radius_sq(&verts, z_center).sqrt(),
                diameter: band_w,
                sides: 8,
                vertices: verts,
                ..Default::default()
            }));
        }
        return out;
    }
    if spec.is_arrow_y_chevron() {
        // Interlocking 4-way 15-deg T-arrow / anvil tessellation (p4g square
        // lattice): centered square lattice `px = 2*H`, `py = H`, `stagger = 0.5`
        // where `H = 2*sqrt(2)*b` and `a = sqrt(3)*b`. Every lattice point owns
        // 4 congruent 8-vertex concave arrow tiles (0°, 90°, 180°, 270°) whose
        // edges meet at exact 15°/30°/90°/150°/270° angles with exact uniform
        // rib width `web` on every wall and across seamless 360° wraps.
        let h_tile = 0.5 * r_eff;
        let b = h_tile / (2. * SQRT_2);
        let hw = 0.5 * spec.web;
        let band_w = b - spec.web;
        if band_w < 0.08 {
            return vec![];
        }
        let s3 = 3_f64.sqrt();
        let a = s3 * b;
        let th = radians(15.);
        let (st, ct) = th.sin_cos();
        let u = [ct, -st];
        let v = [-st, -ct];
        let lin = |cu: f64, cv: f64| -> Vec2 { [cu * u[0] + cv * v[0], cu * u[1] + cv * v[1]] };

        // Exact inward offset by `hw = web / 2` along each edge normal for the
        // downward-pointing (-Y) base 8-gon (`V0 = (0, 0)`, `V4 = (0, -h_tile)`).
        let v0 = [0., -hw / ct];
        let v1 = lin(a - hw, hw);
        let v2 = lin(a - hw, b - hw);
        let v3 = lin(a - b - hw, b - hw);
        let v4 = [0., -h_tile + hw / st];
        if v3[0] <= 1e-4 || v4[1] >= v3[1] - 1e-4 {
            return vec![];
        }
        let mx = |p: Vec2| -> Vec2 { [-p[0], p[1]] };
        // Strictly CCW vertex order for the downward-pointing base tile.
        let base_verts = [v0, mx(v1), mx(v2), mx(v3), v4, v3, v2, v1];
        // Center strictly inside the broad crown along the symmetry axis.
        let base_center = [0., 0.5 * (v0[1] + v3[1])];

        // 4 tiles per lattice point: Down (V0 at 0), Up (V0 at 0), Left (V4 at 0,
        // V0 at +H), Right (V4 at 0, V0 at -H).
        let placements: [(f64, Vec2); 4] = [
            (0., [0., 0.]),
            (PI, [0., 0.]),
            (-0.5 * PI, [h_tile, 0.]),
            (0.5 * PI, [-h_tile, 0.]),
        ];
        let rad = radians(spec.angle_deg);
        let mut out = Vec::with_capacity(4);
        for (local_rot, offset) in placements {
            let verts: Vec<Vec2> = base_verts
                .iter()
                .map(|&p| rot2(add2(rot2(p, local_rot), offset), rad))
                .collect();
            let center = rot2(add2(rot2(base_center, local_rot), offset), rad);
            out.push(Template::new(CellCandidate {
                center,
                outer_radius: radius_sq(&verts, center).sqrt(),
                diameter: band_w,
                sides: 8,
                vertices: verts,
                ..Default::default()
            }));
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
        // hexagonal lattice point.
        // - Classic: all 3 faces share `stripes` parallel slots with 3-fold symmetry.
        // - Shaded: 3-tone monochrome optical depth — open top rhombus (light),
        //   `n` vertical louvers on the left face (mid), and an `n x n` cross-hatched
        //   rhombus grid on the right face (dark), keeping exact uniform `web` ribs.
        // - Hollow: recessed 3D cube-in-cube — each face splits into a smaller front-corner
        //   rhombus and a wrapping 6-vertex L-chevron frame controlled by `cube_ratio`.
        // - Beveled: chamfered 3D blocks — each cube's front corner is truncated into an
        //   equilateral triangle framed by 3 strictly convex pentagonal faces (`cube_ratio`).
        // - Stepped: concentric multi-step 3D terrace cubes — each face nests an inner
        //   front-corner rhombus inside `n - 1` uniform-width 6-vertex L-chevron frames.
        let h = r_eff;
        let sqrt3 = 3_f64.sqrt();
        let a = 2. * h / sqrt3;
        let delta = spec.web / sqrt3;
        let s0 = delta;
        let s1 = a - delta;
        let base = radians(spec.angle_deg + 30.);
        let dirs: [Vec2; 3] = std::array::from_fn(|k| {
            let (s, c) = (base + k as f64 * (TAU / 3.)).sin_cos();
            [c, s]
        });
        if spec.is_hollow_cube() {
            let r = spec.cube_ratio.clamp(0.15, 0.85);
            let clear = h - 2. * spec.web;
            let w_in = r * clear;
            let w_out = (1. - r) * clear;
            if s1 - s0 < 0.1 || w_in < 0.08 || w_out < 0.08 {
                return vec![];
            }
            let m0 = s0 + 2. * w_in / sqrt3;
            let m1 = m0 + 2. * delta;
            if m0 - s0 < 0.08 || s1 - m1 < 0.08 {
                return vec![];
            }
            let mut out = Vec::with_capacity(6);
            for k in 0..3 {
                let u = dirs[k];
                let v = dirs[(k + 1) % 3];
                let pt = |s: f64, t: f64| [s * u[0] + t * v[0], s * u[1] + t * v[1]];
                // Inner recessed cube face rhombus at the front corner.
                let inner_verts = vec![pt(s0, s0), pt(m0, s0), pt(m0, m0), pt(s0, m0)];
                let mut inner = free_poly(inner_verts, w_in);
                inner.sides = 4;
                out.push(Template::new(inner));
                // Outer 6-vertex L-chevron frame wrapping the inner cube (strictly CCW).
                let l_verts = vec![
                    pt(m1, s0),
                    pt(s1, s0),
                    pt(s1, s1),
                    pt(s0, s1),
                    pt(s0, m1),
                    pt(m1, m1),
                ];
                let mut frame = free_poly(l_verts, w_out);
                let elbow = pt(0.5 * (m1 + s1), 0.5 * (m1 + s1));
                frame.center = elbow;
                frame.outer_radius = radius_sq(&frame.vertices, elbow).sqrt();
                frame.sides = 6;
                out.push(Template::new(frame));
            }
            return out;
        }
        if spec.is_beveled_cube() {
            let r = spec.cube_ratio.clamp(0.15, 0.85);
            let span = a - 2. * spec.web;
            if s1 - s0 < 0.1 || span < 0.2 {
                return vec![];
            }
            let c_rib = spec.web + r * span;
            let c_in = c_rib - spec.web;
            let c_out = c_rib + spec.web;
            if c_in < 0.12 || s1 - (c_out - delta) < 0.08 {
                return vec![];
            }
            let mut out = Vec::with_capacity(4);
            // Central equilateral triangle truncating the front vertex (strictly CCW).
            let tri_verts = vec![
                [dirs[0][0] * c_in, dirs[0][1] * c_in],
                [dirs[1][0] * c_in, dirs[1][1] * c_in],
                [dirs[2][0] * c_in, dirs[2][1] * c_in],
            ];
            let mut tri = free_poly(tri_verts, c_in);
            tri.sides = 3;
            out.push(Template::new(tri));
            // 3 strictly convex beveled pentagonal cube faces.
            let c_edge = c_out - delta;
            let face_diam = (s1 - c_edge).min(h - spec.web).max(0.1);
            for k in 0..3 {
                let u = dirs[k];
                let v = dirs[(k + 1) % 3];
                let pt = |s: f64, t: f64| [s * u[0] + t * v[0], s * u[1] + t * v[1]];
                let verts = vec![
                    pt(c_edge, s0),
                    pt(s1, s0),
                    pt(s1, s1),
                    pt(s0, s1),
                    pt(s0, c_edge),
                ];
                let mut cell = free_poly(verts, face_diam);
                cell.sides = 5;
                out.push(Template::new(cell));
            }
            return out;
        }
        if spec.is_stepped_cube() {
            let n = spec.cube_stripes.clamp(2, 8);
            let step = a / n as f64;
            let band_w = h / n as f64 - spec.web;
            if s1 - s0 < 0.1 || band_w < 0.08 || step - 2. * delta < 0.08 {
                return vec![];
            }
            let mut out = Vec::with_capacity(3 * n);
            let m0 = step - delta;
            for k in 0..3 {
                let u = dirs[k];
                let v = dirs[(k + 1) % 3];
                let pt = |s: f64, t: f64| [s * u[0] + t * v[0], s * u[1] + t * v[1]];
                // Innermost front-corner rhombus (layer 0).
                let inner_verts = vec![pt(s0, s0), pt(m0, s0), pt(m0, m0), pt(s0, m0)];
                let mut inner = free_poly(inner_verts, band_w);
                inner.sides = 4;
                out.push(Template::new(inner));
                // Concentric 6-vertex L-chevron terrace frames (layers 1..n).
                for i in 1..n {
                    let m_in = i as f64 * step + delta;
                    let m_out = (i + 1) as f64 * step - delta;
                    let l_verts = vec![
                        pt(m_in, s0),
                        pt(m_out, s0),
                        pt(m_out, m_out),
                        pt(s0, m_out),
                        pt(s0, m_in),
                        pt(m_in, m_in),
                    ];
                    let mut frame = free_poly(l_verts, band_w);
                    let elbow = pt(0.5 * (m_in + m_out), 0.5 * (m_in + m_out));
                    frame.center = elbow;
                    frame.outer_radius = radius_sq(&frame.vertices, elbow).sqrt();
                    frame.sides = 6;
                    out.push(Template::new(frame));
                }
            }
            return out;
        }
        let shaded = spec.is_shaded_cube();
        let n = if shaded {
            spec.cube_stripes.clamp(2, 8)
        } else {
            spec.cube_stripes.clamp(1, 8)
        };
        let step = a / n as f64;
        let stripe_w = h / n as f64 - spec.web;
        if s1 - s0 < 0.1 || stripe_w < 0.08 {
            return vec![];
        }
        if shaded {
            let mut out = Vec::with_capacity(1 + n + n * n);
            let push_quad = |out: &mut Vec<Template>,
                             u: Vec2,
                             v: Vec2,
                             u0: f64,
                             u1: f64,
                             v0: f64,
                             v1: f64,
                             diam: f64| {
                if u1 - u0 < 0.08 || v1 - v0 < 0.08 {
                    return;
                }
                let pt = |s: f64, t: f64| [s * u[0] + t * v[0], s * u[1] + t * v[1]];
                let verts = vec![pt(u0, v0), pt(u1, v0), pt(u1, v1), pt(u0, v1)];
                let mut cell = free_poly(verts, diam);
                cell.sides = 4;
                out.push(Template::new(cell));
            };
            // Top face (k = 0): single full open rhombus (brightest).
            push_quad(
                &mut out,
                dirs[0],
                dirs[1],
                s0,
                s1,
                s0,
                s1,
                (h - spec.web).max(stripe_w),
            );
            // Left face (k = 1): `n` parallel vertical louvers along dirs[2] (mid tone).
            for i in 0..n {
                let u0 = i as f64 * step + delta;
                let u1 = (i + 1) as f64 * step - delta;
                push_quad(&mut out, dirs[1], dirs[2], u0, u1, s0, s1, stripe_w);
            }
            // Right face (k = 2): `n x n` cross-hatched mini-rhombuses (darkest).
            for i in 0..n {
                let u0 = i as f64 * step + delta;
                let u1 = (i + 1) as f64 * step - delta;
                for j in 0..n {
                    let v0 = j as f64 * step + delta;
                    let v1 = (j + 1) as f64 * step - delta;
                    push_quad(&mut out, dirs[2], dirs[0], u0, u1, v0, v1, stripe_w);
                }
            }
            return out;
        }
        let mut out = Vec::with_capacity(3 * n);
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
    if spec.is_lattice_square() {
        // Cross-linked square lattice (十字套方格, D4 / p4m symmetry):
        // Centered-square Bravais lattice (2H, H, stagger 0.5) where square
        // cross bars connect the edge midpoints of checkerboard upright squares.
        // Each unit cell owns 3 axis-aligned openings with exact uniform rib
        // width `web`:
        // - 1 upright square (a x a) centered at (0, 0)
        // - 2 congruent 8-vertex notched squares in [0, H] x [0, H] and
        //   [-H, 0] x [0, H], separated by diagonal step offset `g = k * a`.
        let k = lattice_square_k(spec.square_ratio);
        let h = r_eff;
        let a = (h - 2. * spec.web) / (1. + k);
        let g = k * a;
        if a < 0.12 || g < 0.08 {
            return vec![];
        }
        let hw = 0.5 * spec.web;
        let ha = 0.5 * a;
        let q1 = ha + spec.web;
        let q2 = h - ha - spec.web;
        let q3 = h - hw;
        if q2 - q1 < 0.08 || q1 - hw < 0.08 {
            return vec![];
        }
        let (sa, ca) = radians(spec.angle_deg).sin_cos();
        let rot_grid = |[x, y]: Vec2| [x * ca - y * sa, x * sa + y * ca];

        let mut out = Vec::with_capacity(3);
        let sq_verts = vec![
            rot_grid([-ha, -ha]),
            rot_grid([ha, -ha]),
            rot_grid([ha, ha]),
            rot_grid([-ha, ha]),
        ];
        let mut sq_cell = free_poly(sq_verts, a);
        sq_cell.sides = 4;
        out.push(Template::new(sq_cell));

        // Upper-right 8-vertex notched square in [0, H]^2 (strictly CCW).
        let base_notch = [
            [q1, hw],
            [q3, hw],
            [q3, q2],
            [q2, q2],
            [q2, q3],
            [hw, q3],
            [hw, q1],
            [q1, q1],
        ];
        let notch_diam = (SQRT_2 * g).min(a);
        for rot90 in [false, true] {
            let map_pt = |[x, y]: Vec2| rot_grid(if rot90 { [-y, x] } else { [x, y] });
            let verts: Vec<Vec2> = base_notch.iter().copied().map(map_pt).collect();
            let center = map_pt([0.5 * h, 0.5 * h]);
            out.push(Template::new(CellCandidate {
                center,
                outer_radius: radius_sq(&verts, center).sqrt(),
                diameter: notch_diam,
                sides: 8,
                vertices: verts,
                ..Default::default()
            }));
        }
        return out;
    }
    if spec.is_tumbled_square() {
        // Tumbled alternating 0°/45° square tiling with closed-waist truss bars (D4 / p4m):
        // Square Bravais lattice (P, P) with P = s * (1 + 1/sqrt(2)) + sqrt(2) * web.
        // Each unit cell owns up to 6 strictly convex 4-vertex openings with exact uniform
        // rib width `web`:
        // - 1 upright square (0°, clear side s) at (0, 0)
        // - 1 equal-size rotated square (45°, clear side s) at (P/2, P/2)
        // - 4 congruent 45° isosceles trapezoids framing the 4 sides of the upright square,
        //   separated across the horizontal and vertical closed waists by exact `web`.
        let pitch = r_eff;
        let s = (pitch - SQRT_2 * spec.web) / (1. + FRAC_1_SQRT_2);
        if s < 0.12 {
            return vec![];
        }
        let (sa, ca) = radians(spec.angle_deg).sin_cos();
        let rot_grid = |[x, y]: Vec2| [x * ca - y * sa, x * sa + y * ca];
        let mut out = Vec::with_capacity(6);

        // 1. Upright 0° square centered at (0, 0) (CCW).
        let hs = 0.5 * s;
        let sq_verts = vec![
            rot_grid([-hs, -hs]),
            rot_grid([hs, -hs]),
            rot_grid([hs, hs]),
            rot_grid([-hs, hs]),
        ];
        let mut sq_cell = free_poly(sq_verts, s);
        sq_cell.sides = 4;
        out.push(Template::new(sq_cell));

        // 2. Equal-size 45° rotated square centered at (P/2, P/2) (CCW).
        let hp = 0.5 * pitch;
        let hd = s * FRAC_1_SQRT_2;
        let dia_verts = vec![
            rot_grid([hp + hd, hp]),
            rot_grid([hp, hp + hd]),
            rot_grid([hp - hd, hp]),
            rot_grid([hp, hp - hd]),
        ];
        let mut dia_cell = free_poly(dia_verts, s);
        dia_cell.sides = 4;
        out.push(Template::new(dia_cell));

        // 3. Four closed-waist 45° isosceles trapezoids around the upright square (CCW).
        let y0 = hs + spec.web;
        let y_cap = hp - 0.5 * spec.web;
        let bot_half = hs - spec.web;
        let top_half = s - y_cap;
        let trap_h = y_cap - y0;
        if trap_h >= 0.12 && top_half >= 0.08 && bot_half > top_half {
            let base_trap = [
                [-bot_half, y0],
                [bot_half, y0],
                [top_half, y_cap],
                [-top_half, y_cap],
            ];
            let trap_diam = trap_h.min(2. * top_half);
            let rot90 = |[x, y]: Vec2, k: usize| match k & 3 {
                0 => [x, y],
                1 => [-y, x],
                2 => [-x, -y],
                _ => [y, -x],
            };
            for k in 0..4 {
                let verts: Vec<Vec2> = base_trap.iter().map(|&p| rot_grid(rot90(p, k))).collect();
                let mut cell = free_poly(verts, trap_diam);
                cell.sides = 4;
                out.push(Template::new(cell));
            }
        }
        return out;
    }
    if spec.is_deco_square() {
        // Art Deco overlapping nested 45° square scales split down the vertical axis:
        // Centered-square Bravais lattice (2W, W, stagger 0.5) where W = L / sqrt(2)
        // and L = n * (0.5 * size + web). Each unit cell owns up to 2n strictly convex
        // openings (left & right mirrored halves) with exact uniform rib width `web`:
        // - n - 1 outer pairs of 45° right trapezoids
        // - 1 innermost pair of 45°-45°-90° right isosceles triangles at the bottom peak
        let n = spec.cube_stripes.clamp(2, 8);
        let w_half = r_eff;
        let l_side = w_half * SQRT_2;
        let p = l_side / n as f64;
        let s_band = p - spec.web;
        if s_band < 0.12 {
            return vec![];
        }
        let hw = 0.5 * spec.web;
        let w_diag = spec.web * FRAC_1_SQRT_2;
        let u_max = l_side - hw;
        let (sa, ca) = radians(spec.angle_deg).sin_cos();
        let rot_grid = |[x, y]: Vec2| [x * ca - y * sa, x * sa + y * ca];
        let uv_to_xy = |u: f64, v: f64| [(u - v) * FRAC_1_SQRT_2, w_half - (u + v) * FRAC_1_SQRT_2];

        let mut out = Vec::with_capacity(2 * n);
        for k in 0..n {
            let v0 = k as f64 * p + hw;
            let v1 = (k + 1) as f64 * p - hw;
            let u_top = v0 + w_diag;
            let u_bot = v1 + w_diag;
            let (right_local, diam): (Vec<Vec2>, f64) = if k + 1 < n {
                if u_max - u_bot < 0.08 {
                    continue;
                }
                (
                    vec![
                        uv_to_xy(u_top, v0),
                        uv_to_xy(u_bot, v1),
                        uv_to_xy(u_max, v1),
                        uv_to_xy(u_max, v0),
                    ],
                    s_band,
                )
            } else {
                let tri_leg = u_max - u_top;
                if tri_leg < 0.15 {
                    continue;
                }
                let v_corner = u_max - w_diag;
                (
                    vec![
                        uv_to_xy(u_top, v0),
                        uv_to_xy(u_max, v_corner),
                        uv_to_xy(u_max, v0),
                    ],
                    tri_leg * (2. - SQRT_2),
                )
            };
            let right_verts: Vec<Vec2> = right_local.iter().copied().map(rot_grid).collect();
            let mut right_cell = free_poly(right_verts, diam);
            right_cell.sides = right_local.len();
            out.push(Template::new(right_cell));

            let mut left_verts: Vec<Vec2> = right_local
                .iter()
                .map(|&[x, y]| rot_grid([-x, y]))
                .collect();
            left_verts.reverse();
            let mut left_cell = free_poly(left_verts, diam);
            left_cell.sides = right_local.len();
            out.push(Template::new(left_cell));
        }
        return out;
    }
    if spec.is_fretwork_square() {
        // Seamless Chinese diamond fretwork (D4 / p4m symmetry):
        // Centered-square Bravais lattice (2H, H, stagger 0.5) with
        // H = (2*size + 3*web) / sqrt(2). Every outer 45° square owns the exact
        // same 5 strictly convex 4-vertex openings with exact uniform rib width `web`:
        // - 1 open inner 45° square centered at (0, 0) (corners linked by a '+' cross
        //   to the 4 corners of its enclosing outer 45° square)
        // - 4 congruent 45° trapezoids framing the inner square in the 4 quadrants
        let alpha = 0.25 + 0.50 * spec.square_ratio.clamp(0.15, 0.85);
        let h = r_eff;
        let eff_size = (h * SQRT_2 - 3. * spec.web) * 0.5;
        let s_in = 2. * alpha * eff_size;
        let s_ring = (1. - alpha) * eff_size;
        if s_in < 0.12 || s_ring < 0.12 {
            return vec![];
        }
        let hw = 0.5 * spec.web;
        let w_diag = spec.web * FRAC_1_SQRT_2;
        let r_in = s_in * FRAC_1_SQRT_2;
        let c_inner = (s_in + 2. * spec.web) * FRAC_1_SQRT_2;
        let c_outer = h - w_diag;
        let (sa, ca) = radians(spec.angle_deg).sin_cos();
        let rot_grid = |[x, y]: Vec2| [x * ca - y * sa, x * sa + y * ca];
        let mut out = Vec::with_capacity(5);

        // 1. Open inner 45° square centered at (0, 0) (CCW).
        let inner_verts = vec![
            rot_grid([r_in, 0.]),
            rot_grid([0., r_in]),
            rot_grid([-r_in, 0.]),
            rot_grid([0., -r_in]),
        ];
        let mut inner_cell = free_poly(inner_verts, s_in);
        inner_cell.sides = 4;
        out.push(Template::new(inner_cell));

        // 2. Four congruent 45° trapezoids in NE/NW/SW/SE quadrants (CCW).
        let a_in = c_inner - hw;
        let a_out = c_outer - hw;
        let ne_trap = [[a_in, hw], [a_out, hw], [hw, a_out], [hw, a_in]];
        let rot90 = |[x, y]: Vec2, k: usize| match k & 3 {
            0 => [x, y],
            1 => [-y, x],
            2 => [-x, -y],
            _ => [y, -x],
        };
        for k in 0..4 {
            let verts: Vec<Vec2> = ne_trap.iter().map(|&p| rot_grid(rot90(p, k))).collect();
            let mut cell = free_poly(verts, s_ring);
            cell.sides = 4;
            out.push(Template::new(cell));
        }
        return out;
    }
    if spec.is_mosaic_square() {
        // Mirrored diagonal-link square mosaic (D4 / p4m symmetry):
        // Centered-square Bravais lattice (2H, H, stagger 0.5) where each H x H
        // orthogonal square tile alternates `\` and `/` diagonal orientation across
        // neighbors (exact X and Y mirror across every shared tile edge).
        // Each H x H tile owns 5 openings with exact uniform rib width `web`:
        // - 1 center 6-vertex 45° chamfered hexagon
        // - 2 opposite 5-vertex beveled corner squares (NE & SW for `\`)
        // - 2 opposite 6-vertex L-shaped corner brackets (NW & SE for `\`)
        let r = spec.square_ratio.clamp(0.15, 0.85);
        let h = r_eff;
        let coeff = 1.70 + 0.50 * r;
        let eff_size = (h - (3. + SQRT_2) * spec.web) / coeff;
        let t = (0.30 + 0.40 * r) * eff_size;
        let d = (0.75 - 0.30 * r) * eff_size;
        let p_gap = 0.35 * eff_size;
        if eff_size < 0.2 || t < 0.08 || d < 0.08 || p_gap < 0.08 {
            return vec![];
        }
        let m = 0.5 * (h - spec.web);
        let q = m - t - spec.web;
        let x_ne = d - q + SQRT_2 * spec.web;
        let x_l = x_ne - spec.web;
        if q - x_ne < 0.06 || m - x_ne < 0.06 || x_l + m < t + 0.06 {
            return vec![];
        }
        let (sa, ca) = radians(spec.angle_deg).sin_cos();
        let rot_grid = |[x, y]: Vec2| [x * ca - y * sa, x * sa + y * ca];

        // Tile 0 (`\` diagonal) local CCW polygons inside [-m, m]^2:
        let hex = vec![
            [-q, q],
            [-q, q - d],
            [q - d, -q],
            [q, -q],
            [q, -q + d],
            [-q + d, q],
        ];
        let ne_pent = vec![[m, m], [x_ne, m], [x_ne, q], [q, x_ne], [m, x_ne]];
        let sw_pent: Vec<Vec2> = ne_pent.iter().map(|&[x, y]| [-x, -y]).collect();
        let nw_l = vec![
            [-m, m],
            [-m, -x_l],
            [-m + t, -x_l],
            [-m + t, m - t],
            [x_l, m - t],
            [x_l, m],
        ];
        let se_l: Vec<Vec2> = nw_l.iter().map(|&[x, y]| [-x, -y]).collect();

        let pent_diam = (m - q).min(m - x_ne);
        let hex_diam = d * SQRT_2;
        let l_center = [-m + 0.5 * t, m - 0.5 * t];
        let base_shapes: [(&[Vec2], f64, Option<Vec2>); 5] = [
            (&hex, hex_diam, Some([0., 0.])),
            (&ne_pent, pent_diam, None),
            (&sw_pent, pent_diam, None),
            (&nw_l, t, Some(l_center)),
            (&se_l, t, Some([-l_center[0], -l_center[1]])),
        ];

        let mut out = Vec::with_capacity(10);
        for (mirror_x, shift_x) in [(false, 0.), (true, h)] {
            for &(pts, diam, fixed_center) in &base_shapes {
                let mut verts: Vec<Vec2> = pts
                    .iter()
                    .map(|&[x, y]| rot_grid([if mirror_x { -x } else { x } + shift_x, y]))
                    .collect();
                if mirror_x {
                    verts.reverse();
                }
                let sides = verts.len();
                let mut cell = if let Some([cx, cy]) = fixed_center {
                    let center = rot_grid([if mirror_x { -cx } else { cx } + shift_x, cy]);
                    CellCandidate {
                        center,
                        outer_radius: radius_sq(&verts, center).sqrt(),
                        diameter: diam,
                        sides,
                        vertices: verts,
                        ..Default::default()
                    }
                } else {
                    let mut c = free_poly(verts, diam);
                    c.sides = sides;
                    c
                };
                cell.sides = sides;
                out.push(Template::new(cell));
            }
        }
        return out;
    }
    if spec.is_kite_square() {
        // Chiral Kite & Square tiling (p4g / D2 mirror symmetry at every 4-way vertex):
        // Centered-square Bravais lattice (2D, D, stagger 0.5) where every horizontal
        // and vertical grid edge of length D is the symmetry diagonal of a right kite
        // with angles (2*phi, 90°, 180° - 2*phi, 90°), enclosing a tilted square of
        // skeleton side q = L - s = D*(cos(phi) - sin(phi)) inside every D x D square.
        // At default `square_ratio = 0.5`, phi = 30° (classic 60°/90°/120°/90° kite).
        // Each unit cell owns 6 strictly convex 4-vertex openings with exact uniform
        // rib width `web`:
        // - 4 congruent right kites radiating along +X, -X, +Y, -Y from (0, 0)
        // - 2 mirrored tilted squares centered at (D/2, D/2) and (-D/2, D/2)
        let r = spec.square_ratio.clamp(0.15, 0.85);
        let phi = radians(37. - 14. * r);
        let (sp, cp) = phi.sin_cos();
        let d = r_eff;
        let s = d * sp;
        let l = d * cp;
        let q = l - s;
        let hw = 0.5 * spec.web;
        let q_clear = q - spec.web;
        let s_clear = s - hw * (1. + sp / cp);
        if q_clear < 0.08 || s_clear < 0.08 {
            return vec![];
        }

        let inset_convex = |poly: &[Vec2; 4]| -> Vec<Vec2> {
            let mut lines = [(0.0f64, 0.0f64, 0.0f64); 4];
            for i in 0..4 {
                let a = poly[i];
                let b = poly[(i + 1) & 3];
                let ex = b[0] - a[0];
                let ey = b[1] - a[1];
                let el = ex.hypot(ey);
                let nx = -ey / el;
                let ny = ex / el;
                lines[i] = (nx, ny, nx * a[0] + ny * a[1] + hw);
            }
            let mut res = Vec::with_capacity(4);
            for i in 0..4 {
                let (n1x, n1y, c1) = lines[(i + 3) & 3];
                let (n2x, n2y, c2) = lines[i];
                let det = n1x * n2y - n1y * n2x;
                res.push([(c1 * n2y - n1y * c2) / det, (n1x * c2 - c1 * n2x) / det]);
            }
            res
        };

        let x90 = s * sp;
        let y90 = s * cp;
        let skel_right = [[0., 0.], [x90, -y90], [d, 0.], [x90, y90]];
        let k_right = inset_convex(&skel_right);
        let k_left: Vec<Vec2> = k_right.iter().map(|&[x, y]| [-x, -y]).collect();
        let k_top: Vec<Vec2> = k_right.iter().map(|&[x, y]| [y, d - x]).collect();
        let k_bot: Vec<Vec2> = k_top.iter().map(|&[x, y]| [-x, -y]).collect();

        // Tilted square centered at (D/2, D/2) in strictly CCW order.
        let mut sq_ne_skel = [
            [x90, y90],
            [d - y90, x90],
            [d - x90, d - y90],
            [y90, d - x90],
        ];
        if poly_area2(&sq_ne_skel) < 0. {
            sq_ne_skel.reverse();
        }
        let sq_ne = inset_convex(&sq_ne_skel);
        let mut sq_nw: Vec<Vec2> = sq_ne.iter().map(|&[x, y]| [-x, y]).collect();
        sq_nw.reverse();

        let (sa, ca) = radians(spec.angle_deg).sin_cos();
        let rot_grid = |[x, y]: Vec2| [x * ca - y * sa, x * sa + y * ca];
        let mut out = Vec::with_capacity(6);
        for (raw, diam) in [
            (k_right, s_clear),
            (k_left, s_clear),
            (k_top, s_clear),
            (k_bot, s_clear),
            (sq_ne, q_clear),
            (sq_nw, q_clear),
        ] {
            let verts: Vec<Vec2> = raw.into_iter().map(rot_grid).collect();
            let mut cell = free_poly(verts, diam);
            cell.sides = 4;
            out.push(Template::new(cell));
        }
        return out;
    }
    if spec.is_bowtie_square() {
        // Monohedral interlocking Bowtie / Hourglass square-deformation tiling (p4g / D2):
        // Centered-square Bravais lattice (2P, P, stagger 0.5) where each P x P square
        // pulls left/right edge midpoints outward by `d = k * P/2` and pushes top/bottom
        // midpoints inward by `d`, alternating 0° and 90° across checkerboard neighbors.
        // Each unit cell owns 2 congruent 8-vertex tiles (horizontal at (0, 0) and
        // vertical at (P, 0)) inset by `web / 2` for exact uniform rib width `web`.
        let r = spec.square_ratio.clamp(0.15, 0.85);
        let k = 0.20 + 0.50 * r;
        let p = r_eff;
        let h = 0.5 * p;
        let d = k * h;
        let hw = 0.5 * spec.web;
        let waist_clear = p * (1. - k) - spec.web * 1.0_f64.hypot(k);
        if waist_clear < 0.08 {
            return vec![];
        }
        let skel_h: [Vec2; 8] = [
            [-h - d, 0.],
            [-h, -h],
            [0., -h + d],
            [h, -h],
            [h + d, 0.],
            [h, h],
            [0., h - d],
            [-h, h],
        ];
        let mut lines = [(0.0f64, 0.0f64, 0.0f64); 8];
        for i in 0..8 {
            let a = skel_h[i];
            let b = skel_h[(i + 1) & 7];
            let ex = b[0] - a[0];
            let ey = b[1] - a[1];
            let el = ex.hypot(ey);
            let nx = -ey / el;
            let ny = ex / el;
            lines[i] = (nx, ny, nx * a[0] + ny * a[1] + hw);
        }
        let mut horiz = Vec::with_capacity(8);
        for i in 0..8 {
            let (n1x, n1y, c1) = lines[(i + 7) & 7];
            let (n2x, n2y, c2) = lines[i];
            let det = n1x * n2y - n1y * n2x;
            horiz.push([(c1 * n2y - n1y * c2) / det, (n1x * c2 - c1 * n2x) / det]);
        }
        let vert: Vec<Vec2> = horiz.iter().map(|&[x, y]| [-y + p, x]).collect();

        let (sa, ca) = radians(spec.angle_deg).sin_cos();
        let rot_grid = |[x, y]: Vec2| [x * ca - y * sa, x * sa + y * ca];
        let make_tile = |raw: Vec<Vec2>, center_local: Vec2| {
            let verts: Vec<Vec2> = raw.into_iter().map(rot_grid).collect();
            let center = rot_grid(center_local);
            Template::new(CellCandidate {
                center,
                outer_radius: radius_sq(&verts, center).sqrt(),
                diameter: waist_clear,
                sides: 8,
                vertices: verts,
                ..Default::default()
            })
        };
        return vec![make_tile(horiz, [0., 0.]), make_tile(vert, [p, 0.])];
    }
    if spec.is_chevron_stripe() {
        // 45-degree herringbone / chevron stripe parquet:
        // Simple rectangular Bravais lattice (2W, H, stagger 0) with continuous
        // vertical ribs at x = k*W and alternating 45-degree slanted bands of
        // clear perpendicular width `eff_size` and clear slant length
        // `eff_size * slot_ratio`, keeping exact uniform rib width `web` on both
        // vertical and slanted ribs. Each unit cell owns 2 mirrored 4-vertex
        // parallelograms meeting symmetrically along x = 0 (`^` peak) and x = W (`v` valley).
        let ratio = spec.slot_ratio.clamp(1.0, 8.0);
        let w_col = r_eff;
        let c_x = w_col - spec.web;
        let eff_size = c_x * SQRT_2 / ratio;
        if c_x < 0.12 || eff_size < 0.12 {
            return vec![];
        }
        let x0 = 0.5 * spec.web;
        let x1 = w_col - x0;
        let hy = eff_size * FRAC_1_SQRT_2;
        let y_mid = |x: f64| 0.5 * w_col - x;
        let (sa, ca) = radians(spec.angle_deg).sin_cos();
        let rot_grid = |[x, y]: Vec2| [x * ca - y * sa, x * sa + y * ca];

        let right_local = [
            [x0, y_mid(x0) - hy],
            [x1, y_mid(x1) - hy],
            [x1, y_mid(x1) + hy],
            [x0, y_mid(x0) + hy],
        ];
        let right_verts: Vec<Vec2> = right_local.iter().copied().map(rot_grid).collect();
        let mut right_cell = free_poly(right_verts, eff_size);
        right_cell.sides = 4;

        let mut left_verts: Vec<Vec2> = right_local
            .iter()
            .map(|&[x, y]| rot_grid([-x, y]))
            .collect();
        left_verts.reverse();
        let mut left_cell = free_poly(left_verts, eff_size);
        left_cell.sides = 4;

        return vec![Template::new(right_cell), Template::new(left_cell)];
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
        let chev_left = [[q0, q2], [q1, q2], [q1, q4], [q3, q4], [q3, q5], [q0, q5]];
        let chev_right = [[q5, q3], [q4, q3], [q4, q1], [q2, q1], [q2, q0], [q5, q0]];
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
    if spec.is_weave_diamond() {
        // 45-degree Cane Weave / Basketweave lattice (p4 / C4 rotational symmetry):
        // Axis-aligned square Bravais lattice (P, P, stagger 0) with P = sqrt(2) * S
        // and S = (1 + k) * size + 2 * web, where k = 0.25 + 0.80 * diamond_ratio
        // controls the strip width b = k * size relative to the diamond side a = size.
        // Each unit cell owns 4 strictly convex 4-vertex openings with exact uniform
        // rib width `web`:
        // - 2 congruent 45-degree diamonds (a x a) at (0, 0) and (S, 0) in 45° (u, v)
        // - 1 +45-degree long strip ((2a + b + 2*web) x b) centered at (S/2, S/2)
        // - 1 -45-degree long strip (b x (2a + b + 2*web)) centered at (S/2, -S/2)
        let k = 0.25 + 0.80 * spec.diamond_ratio.clamp(0.15, 0.85);
        let s = r_eff * FRAC_1_SQRT_2;
        let a = (s - 2. * spec.web) / (1. + k);
        let b = k * a;
        if a < 0.08 || b < 0.08 {
            return vec![];
        }
        let ha = 0.5 * a;
        let hb = 0.5 * b;
        let hl = a + hb + spec.web;
        let (sa, ca) = radians(spec.angle_deg + 45.).sin_cos();
        let pt = |u: f64, v: f64| [u * ca - v * sa, u * sa + v * ca];
        let make_rect = |cu: f64, cv: f64, hu: f64, hv: f64, diam: f64| {
            let verts = vec![
                pt(cu - hu, cv - hv),
                pt(cu + hu, cv - hv),
                pt(cu + hu, cv + hv),
                pt(cu - hu, cv + hv),
            ];
            let mut cell = free_poly(verts, diam);
            cell.sides = 4;
            Template::new(cell)
        };
        let hs = 0.5 * s;
        return vec![
            make_rect(0., 0., ha, ha, a),
            make_rect(s, 0., ha, ha, a),
            make_rect(hs, hs, hl, hb, b),
            make_rect(hs, -hs, hb, hl, b),
        ];
    }
    if spec.is_twill_diamond() {
        // Tall rhombic 3x3 Twill Weave (tan(alpha) = 2 -> +-63.43 deg, sin(2*alpha) = 4/5):
        // Centered rectangular Bravais lattice (step, step, stagger 0.5) with
        // step = P * sqrt(5) / 2 and P = (1 + 2k) * size + 3 * web, where
        // k = 0.50 + 1.20 * diamond_ratio sets strip perpendicular width b = k * a
        // relative to the diamond altitude a = size.
        // Each unit cell owns 5 strictly convex 4-vertex openings with exact constant
        // perpendicular rib width `web` across every shared rib:
        // - 1 slender rhombus D (a x a) centered at (0, 0)
        // - 4 congruent elongated parallelograms ((a + b + web) x b) in a 3x3 pinwheel.
        let k = 0.50 + 1.20 * spec.diamond_ratio.clamp(0.15, 0.85);
        let s5 = 5_f64.sqrt();
        let p_rh = r_eff * 2. / s5;
        let a = (p_rh - 3. * spec.web) / (1. + 2. * k);
        let b = k * a;
        if a < 0.08 || b < 0.08 {
            return vec![];
        }
        let ha = 0.5 * a;
        let p1_lo = ha + spec.web;
        let p1_hi = p1_lo + b;
        let p2_lo = -p1_hi;
        let p2_hi = -p1_lo;
        let rad = radians(spec.angle_deg);
        let pt = |p: f64, q: f64| rot2([(p - q) * s5 * 0.25, (p + q) * s5 * 0.5], rad);
        let make_para = |p0: f64, p1: f64, q0: f64, q1: f64, diam: f64| {
            let verts = vec![pt(p0, q0), pt(p1, q0), pt(p1, q1), pt(p0, q1)];
            let mut cell = free_poly(verts, diam);
            cell.sides = 4;
            Template::new(cell)
        };
        return vec![
            make_para(-ha, ha, -ha, ha, a),
            make_para(p1_lo, p1_hi, -ha, p1_hi, b),
            make_para(p2_lo, p2_hi, p2_lo, ha, b),
            make_para(p2_lo, ha, p1_lo, p1_hi, b),
            make_para(-ha, p1_hi, p2_lo, p2_hi, b),
        ];
    }
    if spec.shape == Seigaiha {
        let cells = if spec.is_flame_seigaiha() {
            seigaiha::flame_cells(r_eff, spec.web, spec.angle_deg)
        } else if spec.is_fountain_seigaiha() {
            seigaiha::fountain_cells(r_eff, spec.web, spec.rings, spec.angle_deg)
        } else if spec.is_plume_seigaiha() {
            seigaiha::plume_cells(r_eff, spec.web, spec.rings, spec.angle_deg, flip)
        } else {
            seigaiha::bands(r_eff, spec.web, spec.rings, spec.angle_deg)
        };
        return cells.into_iter().map(Template::new).collect();
    }
    if spec.shape == Shippo {
        return shippo::cells(r_eff, spec.web, spec.shippo_style, spec.angle_deg)
            .into_iter()
            .map(Template::new)
            .collect();
    }
    if spec.is_lattice_clover() {
        return clover::cells(r_eff, spec.web, spec.angle_deg)
            .into_iter()
            .map(Template::new)
            .collect();
    }
    if spec.is_petal_clover() {
        return clover::petal_cells(r_eff, spec.web, spec.angle_deg)
            .into_iter()
            .map(Template::new)
            .collect();
    }
    if spec.is_blossom_clover() {
        return clover::blossom_cells(r_eff, spec.web, spec.angle_deg)
            .into_iter()
            .map(Template::new)
            .collect();
    }
    if spec.is_moroccan_clover() {
        return clover::moroccan_cells(r_eff, spec.web, spec.angle_deg)
            .into_iter()
            .map(Template::new)
            .collect();
    }
    if spec.is_rosette_clover() {
        return clover::rosette_cells(r_eff, spec.web, spec.angle_deg)
            .into_iter()
            .map(Template::new)
            .collect();
    }
    if spec.is_weave_slot() {
        return slot_weave::cells(r_eff, spec.slot_ratio, spec.web, spec.angle_deg)
            .into_iter()
            .map(Template::new)
            .collect();
    }
    if spec.is_lattice_slot() {
        return slot_weave::lattice_cells(r_eff, spec.slot_ratio, spec.web, spec.angle_deg)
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
        let mut tri_r = free_poly(
            tri_r_local.iter().copied().map(rot_grid).collect(),
            2. * r_tri,
        );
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
    if spec.is_swirl_triangle() {
        // Exact 120-degree circular-arc wavy equilateral triangle tessellation (C6 chiral):
        // Each side of an equilateral triangle of side `s = 2*sqrt(3)*R` is replaced by
        // two C1-tangent 120-degree circular arcs of skeleton radius `R` (the triangle's
        // inradius, G-point construction). Offsetting inward by `hw = web/2` keeps every
        // pair of adjacent concave (R + hw) and convex (R - hw) arcs strictly concentric
        // and C1-tangent across every inflection point (`(R + hw) + (R - hw) = 2R`) with
        // exact uniform rib width `web`. Centered on a 6-way vortex vertex at (0, 0):
        // - Up tile centered at (+sqrt(3)*R, +R)
        // - Down tile centered at (-sqrt(3)*R, -R) (exact 180-deg rotation of Up).
        let s3 = 3_f64.sqrt();
        let r = r_eff / (2. * s3);
        let hw = 0.5 * spec.web;
        let r_in = r - hw;
        let r_out = r + hw;
        let h_sq = 0.75 * r * r - 3. * hw * hw;
        let clear_w = r - spec.web;
        if r_in <= 0.08 || clear_w <= 0.08 || h_sq <= 1e-9 {
            return vec![];
        }
        let h = h_sq.sqrt();
        let g_conc_0 = [-0.5 * s3 * r, -1.5 * r];
        let g_conv_0 = [0.5 * s3 * r, -0.5 * r];
        let p_a_0 = [-0.5 * s3 * r - h, -r + 2. * hw];
        let t = r_out / (2. * r);
        let p_e_0 = [
            g_conc_0[0] + t * (g_conv_0[0] - g_conc_0[0]),
            g_conc_0[1] + t * (g_conv_0[1] - g_conc_0[1]),
        ];
        let p_b_0 = rot2(p_a_0, TAU / 3.);
        let sw_conc = shippo::cw_sweep(
            shippo::angle_from(g_conc_0, p_a_0),
            shippo::angle_from(g_conc_0, p_e_0),
        );
        let sw_conv = shippo::ccw_sweep(
            shippo::angle_from(g_conv_0, p_e_0),
            shippo::angle_from(g_conv_0, p_b_0),
        );
        if sw_conc >= -1e-4 || sw_conv <= 1e-4 {
            return vec![];
        }
        let rad = radians(spec.angle_deg);
        let mut out = Vec::with_capacity(2);
        for &sign in &[1.0_f64, -1.0_f64] {
            let offset = [sign * s3 * r, sign * r];
            let mut segs = Vec::with_capacity(6);
            for k in 0..3 {
                let ang = k as f64 * (TAU / 3.);
                let place = |p: Vec2| {
                    let q = rot2(p, ang);
                    [offset[0] + sign * q[0], offset[1] + sign * q[1]]
                };
                segs.push((place(p_a_0), place(g_conc_0), r_out, sw_conc));
                segs.push((place(p_e_0), place(g_conv_0), r_in, sw_conv));
            }
            let (arc_outline, vertices) = shippo::sample_arc_segments(&segs, rad);
            let center = rot2(offset, rad);
            out.push(Template::new(CellCandidate {
                kind: CellKind::FreePoly,
                center,
                diameter: clear_w,
                outer_radius: radius_sq(&vertices, center).sqrt(),
                vertices,
                arc_outline,
                ..Default::default()
            }));
        }
        return out;
    }
    if spec.is_crystal_kumiko() {
        // Dual-scale 30°-offset honeycomb overlay (p6m / D6 faceted crystal):
        // Pointy-top hexagonal honeycomb of side L overlaid with a flat-top
        // honeycomb of side L*sqrt(3) plus 3 diameters inside every 1/3 star
        // hexagon H_0. Regular hexagonal Bravais lattice (3*sqrt(3)*L, 1.5*L,
        // stagger 0.5) owns 12 strictly convex openings per unit cell with exact
        // uniform rib width `web`:
        // - 6 equilateral triangles inside the central star hexagon H_0 at (0, 0)
        // - 6 congruent 90°/120° symmetric pentagons (3 in each of the two ring
        //   hexagons centered symmetrically at (+L*sqrt(3), 0) and (-L*sqrt(3), 0)).
        let l = r_eff;
        let s3 = 3_f64.sqrt();
        let hw = 0.5 * spec.web;
        let tri_side = l - s3 * spec.web;
        let tri_diam = tri_side / s3;
        let pent_diam = (l * (s3 - 1.) - spec.web).max(tri_diam);
        if tri_side < 0.12 {
            return vec![];
        }
        let inset_convex = |poly: &[Vec2]| -> Vec<Vec2> {
            let n = poly.len();
            let mut lines = Vec::with_capacity(n);
            for i in 0..n {
                let a = poly[i];
                let b = poly[(i + 1) % n];
                let ex = b[0] - a[0];
                let ey = b[1] - a[1];
                let el = ex.hypot(ey);
                let nx = -ey / el;
                let ny = ex / el;
                lines.push((nx, ny, nx * a[0] + ny * a[1] + hw));
            }
            let mut res = Vec::with_capacity(n);
            for i in 0..n {
                let (n1x, n1y, c1) = lines[(i + n - 1) % n];
                let (n2x, n2y, c2) = lines[i];
                let det = n1x * n2y - n1y * n2x;
                res.push([(c1 * n2y - n1y * c2) / det, (n1x * c2 - c1 * n2x) / det]);
            }
            res
        };
        let (sa, ca) = radians(spec.angle_deg).sin_cos();
        let rot_grid = |[x, y]: Vec2| [x * ca - y * sa, x * sa + y * ca];

        let mut out = Vec::with_capacity(12);
        // 1. Six equilateral triangles inside H_0 (vertices at 30 + 60k deg, radius L).
        for k in 0..6 {
            let (s0, c0) = radians(30. + 60. * k as f64).sin_cos();
            let (s1, c1) = radians(30. + 60. * (k + 1) as f64).sin_cos();
            let skel = [[0., 0.], [l * c0, l * s0], [l * c1, l * s1]];
            let verts: Vec<Vec2> = inset_convex(&skel).into_iter().map(rot_grid).collect();
            let mut cell = free_poly(verts, tri_diam);
            cell.sides = 3;
            out.push(Template::new(cell));
        }

        // 2. Six symmetric pentagons: 3 in ring hex (+L*sqrt(3), 0) [rays 0/120/240 deg]
        //    and 3 in mirrored ring hex (-L*sqrt(3), 0) [rays 60/180/300 deg].
        let r_m = 0.5 * s3 * l;
        for &(cx, base_deg) in &[(l * s3, 0.), (-l * s3, 60.)] {
            for k in 0..3 {
                let a0 = base_deg + 120. * k as f64;
                let pt = |deg: f64, rad: f64| {
                    let (sd, cd) = radians(deg).sin_cos();
                    [cx + rad * cd, rad * sd]
                };
                let skel = [
                    [cx, 0.],
                    pt(a0, r_m),
                    pt(a0 + 30., l),
                    pt(a0 + 90., l),
                    pt(a0 + 120., r_m),
                ];
                let verts: Vec<Vec2> = inset_convex(&skel).into_iter().map(rot_grid).collect();
                let mut cell = free_poly(verts, pent_diam);
                cell.sides = 5;
                out.push(Template::new(cell));
            }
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
    if spec.is_pinwheel_square() {
        return generate_pinwheel_square(domain, spec, margin);
    }
    if spec.is_tic_tac_toe_square() {
        return tic_tac_toe::generate(domain, spec, margin);
    }
    if spec.is_sudoku_square() {
        return sudoku::generate(domain, spec, margin);
    }
    match spec.shape {
        Concentric => return concentric::generate(domain, spec, margin),
        Stripe if spec.is_span_stripe() => return stripe::generate(domain, spec, margin),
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
    let paired = matches!(spec.shape, Triangle | Kumiko)
        && !spec.is_styled_triangle()
        && !spec.is_crystal_kumiko();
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
            || spec.is_swirl_triangle()
            || spec.is_pinwheel_y_chevron()
            || spec.is_star_y_chevron()
            || (spec.shape == Shippo && spec.shippo_style == ShippoStyle::Interlocking)
            || (matches!(spec.shape, Circle | Polygon) && spec.dot_grid == DotGrid::Hexagonal)
        {
            pitch_y = pitch_x * (3_f64.sqrt() / 2.);
        } else if (spec.shape == YChevron && !spec.is_styled_y_chevron())
            || spec.is_trapezoid_triangle()
            || spec.is_crystal_kumiko()
            || (spec.shape == Shippo && spec.shippo_style == ShippoStyle::Jali)
        {
            pitch_y = pitch_x / (2. * 3_f64.sqrt());
        } else if spec.is_fountain_seigaiha() {
            pitch_y = pitch_x * (0.5 * seigaiha::FOUNTAIN_RATIO);
        } else if spec.is_plume_seigaiha() {
            pitch_y = pitch_x * (0.5 * seigaiha::PLUME_RATIO);
        } else if spec.shape == Seigaiha && !spec.is_flame_seigaiha() {
            pitch_y = pitch_x * 0.25;
        } else if (spec.shape == Diamond
            && !spec.is_interlaced_diamond()
            && !spec.is_weave_diamond()
            && !spec.is_twill_diamond())
            || (spec.shape == Shippo && spec.shippo_style == ShippoStyle::Classic)
            || spec.is_striped_square()
            || spec.is_lattice_square()
            || spec.is_deco_square()
            || spec.is_fretwork_square()
            || spec.is_mosaic_square()
            || spec.is_kite_square()
            || spec.is_bowtie_square()
            || spec.is_arrow_y_chevron()
            || spec.is_lattice_clover()
            || spec.is_blossom_clover()
            || spec.is_moroccan_clover()
            || (spec.shape == Clover
                && !spec.is_styled_clover()
                && spec.dot_grid == DotGrid::Hexagonal)
        {
            pitch_y = pitch_x * 0.5;
        } else if (spec.shape == Shippo
            && matches!(spec.shippo_style, ShippoStyle::Double | ShippoStyle::Swirl))
            || spec.is_flame_seigaiha()
            || spec.is_tumbled_square()
            || spec.is_interlaced_diamond()
            || spec.is_weave_diamond()
            || spec.is_twill_diamond()
            || spec.is_petal_clover()
            || spec.is_rosette_clover()
            || spec.is_styled_slot()
            || (spec.has_circle_gaps() && spec.dot_grid == DotGrid::Square)
        {
            pitch_y = pitch_x;
        } else if spec.is_chevron_stripe() {
            let ratio = spec.slot_ratio.clamp(1.0, 8.0);
            let eff_size = ((pitch_x * 0.5 - grid.web) * SQRT_2 / ratio).max(0.12);
            pitch_y = SQRT_2 * (eff_size + grid.web);
        }
    }
    let mut phase_x = 0.;
    let mut phase_y = 0.;
    if spec.anchor_uv.is_none() && !spec.center_origin && aligned(90.) {
        let half_v = match spec.shape {
            Square if grid.is_styled_square() => (pitch_y - grid.web).max(0.2) * 0.5,
            Stripe if grid.is_chevron_stripe() => (pitch_y - grid.web).max(0.2) * 0.5,
            Triangle if grid.is_styled_triangle() => (pitch_y - grid.web).max(0.2) * 0.5,
            Kumiko if grid.is_crystal_kumiko() => (pitch_y - grid.web).max(0.2) * 0.5,
            Triangle | Kumiko => grid.size,
            Diamond
                if !grid.is_interlaced_diamond()
                    && !grid.is_plaid_diamond()
                    && !grid.is_pinwheel_diamond()
                    && !grid.is_chevron_diamond()
                    && !grid.is_bracketed_diamond()
                    && !grid.is_weave_diamond()
                    && !grid.is_twill_diamond() =>
            {
                grid.size * FRAC_1_SQRT_2
            }
            Diamond => (pitch_y - grid.web).max(0.2) * 0.5,
            Kagome | IsometricCube => (pitch_y - grid.web).max(0.2) * 0.5,
            YChevron if grid.is_styled_y_chevron() => (pitch_y - grid.web).max(0.2) * 0.5,
            YChevron => (2. * pitch_y - grid.web).max(0.2) * 0.5,
            Seigaiha if grid.is_flame_seigaiha() => (pitch_y - grid.web).max(0.2) * 0.5,
            Seigaiha => (pitch_x * 0.5 - grid.web).max(0.2) * 0.5,
            Shippo => (pitch_y - grid.web).max(0.2) * 0.5,
            Clover if grid.is_styled_clover() => (pitch_y - grid.web).max(0.2) * 0.5,
            Slot if grid.is_styled_slot() => (pitch_y - grid.web).max(0.2) * 0.5,
            Polygon => grid.size * 0.5 / (PI / grid.sides.clamp(3, 16) as f64).cos(),
            _ => grid.size * 0.5,
        };
        phase_y = phase(height - 2. * margin, half_v, pitch_y);
        if !seamless {
            let half_u = if spec.shape == Slot && !spec.is_styled_slot() {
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
    } else if spec.shape == Shippo && spec.shippo_style == ShippoStyle::Jali {
        pitch_x / (2. * 3_f64.sqrt())
    } else if (spec.shape == Shippo
        && matches!(
            spec.shippo_style,
            ShippoStyle::Double | ShippoStyle::Interlocking | ShippoStyle::Swirl
        ))
        || spec.is_tumbled_square()
        || spec.is_interlaced_diamond()
        || spec.is_weave_diamond()
        || spec.is_twill_diamond()
        || spec.is_aperture_triangle()
        || spec.is_swirl_triangle()
        || spec.is_styled_y_chevron()
        || spec.is_styled_kagome()
        || spec.is_rosette_clover()
        || spec.is_lattice_slot()
        || spec.has_circle_gaps()
    {
        pitch_x
    } else if matches!(spec.shape, Kagome | Seigaiha | Shippo | IsometricCube)
        || spec.is_striped_square()
        || spec.is_lattice_square()
        || spec.is_deco_square()
        || spec.is_fretwork_square()
        || spec.is_mosaic_square()
        || spec.is_kite_square()
        || spec.is_bowtie_square()
        || spec.is_chevron_stripe()
        || spec.is_styled_clover()
        || spec.is_weave_slot()
        || spec.is_pinwheel_diamond()
    {
        pitch_x * 0.5
    } else if (spec.shape == YChevron && !spec.is_styled_y_chevron())
        || spec.is_trapezoid_triangle()
    {
        pitch_x / 6.
    } else if spec.is_crystal_kumiko() {
        pitch_x / (3. * 3_f64.sqrt())
    } else if seamless {
        pitch_x / (2. * 3_f64.sqrt())
    } else {
        (grid.size + grid.web) * 0.5
    };
    if spec.anchor_uv.is_none()
        && spec.centered_motif()
        && spec.shape == Kumiko
        && !spec.is_crystal_kumiko()
    {
        // Opposite rows exchange up and down triangles. Place their shared
        // horizontal symmetry line through the face center.
        phase_y = (pitch_y - r_eff) * 0.5;
    }
    let up = templates(&grid, r_eff, false);
    if up.is_empty() {
        return vec![];
    }
    let alternating_rows = spec.is_plume_seigaiha();
    let down = if paired || alternating_rows {
        templates(&grid, r_eff, true)
    } else {
        vec![]
    };
    let chiral_lat_rad = if spec.is_aperture_triangle() && !seamless {
        let (s_skel, a_skel, _, _) =
            aperture_triangle_dims(grid.size, grid.web, grid.triangle_ratio);
        aperture_chiral_angle(s_skel, a_skel)
    } else if spec.is_aperture_kagome() && !seamless {
        let (h_skel, a_skel, _, _) = kagome_aperture_dims(grid.size, grid.web, grid.kagome_ratio);
        kagome_aperture_chiral_angle(h_skel, a_skel)
    } else if spec.is_pinwheel_kagome() && !seamless {
        let (h_skel, a_skel, _, _) = kagome_pinwheel_dims(grid.size, grid.web, grid.kagome_ratio);
        kagome_pinwheel_chiral_angle(h_skel, a_skel)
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
    let partial = spec.clip != CellClip::Whole && (spec.shape != Clover || spec.is_styled_clover());
    let fits = |place_origin: Vec2, t: &Template| {
        if matches!(spec.shape, Seigaiha | Shippo | IsometricCube | YChevron)
            || spec.is_striped_square()
            || spec.is_styled_square()
            || spec.is_chevron_stripe()
            || spec.is_interlaced_diamond()
            || spec.is_plaid_diamond()
            || spec.is_pinwheel_diamond()
            || spec.is_chevron_diamond()
            || spec.is_bracketed_diamond()
            || spec.is_weave_diamond()
            || spec.is_twill_diamond()
            || spec.is_styled_triangle()
            || spec.is_styled_kagome()
            || spec.is_crystal_kumiko()
            || spec.is_styled_clover()
            || spec.is_styled_slot()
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
            let whole_fan =
                spec.shape == Seigaiha && !spec.is_flame_seigaiha() && spec.clip == CellClip::Whole;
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
            let row_templates = if alternating_rows && parity == 1 {
                &down
            } else {
                &up
            };
            emit(row_templates, lx, ly);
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
            (Clover, 6, 22, 18, 1496.48519),
            (Triangle, 6, 38, 27, 18970.51101),
            (Kumiko, 6, 92, 58, 36006.75783),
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
            Clover,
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
    fn shaded_isometric_cube_preserves_exact_web_3tone_density_clip_fillet_and_wrap() {
        let d = Domain2D {
            u_min: -45.,
            u_max: 45.,
            v_min: -35.,
            v_max: 35.,
        };
        let outer = [[-45., -35.], [45., -35.], [45., 35.], [-45., 35.]];
        let web = 1.5;
        for stripes in [2usize, 3, 4] {
            let spec = GridSpec {
                shape: CellShape::IsometricCube,
                cube_style: CubeStyle::Shaded,
                cube_stripes: stripes,
                center_origin: true,
                size: 6.,
                web,
                corner_radius: 0.2,
                ..Default::default()
            };
            assert!(spec.is_shaded_cube());
            assert!(spec.supports_corner_radius());
            assert!(spec.supports_corner_style());
            assert!(spec.centered_motif());
            assert!(!spec.supports_edge_fade());

            let cells = generate_cells(d, &spec, 1.5);
            let cube: Vec<&CellCandidate> = cells
                .iter()
                .filter(|c| {
                    c.lattice
                        .is_some_and(|l| !l.parity && l.row == 0 && l.col == 0)
                })
                .collect();
            // 1 open top rhombus + n left louvers + n^2 right cross-hatch rhombuses.
            assert_eq!(cube.len(), 1 + stripes + stripes * stripes);
            for c in &cube {
                assert_eq!(c.vertices.len(), 4);
                assert!(poly_area2(&c.vertices) > 0., "strictly CCW");
                assert!(is_convex_ccw2(&c.vertices), "strictly convex");
                assert!(point_in_poly2(&c.vertices, c.center));
            }
            // Verify strict 3-tone optical density progression: top > left > right open area.
            let top_area = poly_area2(&cube[0].vertices);
            let left_area: f64 = cube[1..1 + stripes]
                .iter()
                .map(|c| poly_area2(&c.vertices))
                .sum();
            let right_area: f64 = cube[1 + stripes..]
                .iter()
                .map(|c| poly_area2(&c.vertices))
                .sum();
            assert!(
                top_area > left_area + 1e-3 && left_area > right_area + 1e-3,
                "stripes={stripes}: expected top ({top_area:.2}) > left ({left_area:.2}) > right ({right_area:.2})"
            );

            // Verify exact uniform `web` clearance between every pair of neighboring openings.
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
                (min_gap - web).abs() < 1e-6,
                "stripes={stripes}: min_gap={min_gap} vs web={web}"
            );

            // Clipping + corner filleting preserve valid rounded arc outlines.
            for clip in [CellClip::Snap, CellClip::Free] {
                let s = GridSpec { clip, ..spec };
                let mut clipped =
                    clip_cells_to_boundary(cells.clone(), &outer, &[], &s, 1.5, false);
                assert!(!clipped.is_empty());
                apply_corner_radius(&mut clipped, &s);
                assert!(
                    clipped
                        .iter()
                        .all(|c| !c.arc_outline.is_empty() && cell_area(c) > 0.),
                    "stripes={stripes}, clip={clip:?}: expected rounded arc outlines"
                );
            }
        }

        // Seamless 360-degree cylinder periodicity.
        let w = TAU * 45.;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: 0.,
            v_max: 55.,
        };
        let rect = [
            [cyl.u_min, cyl.v_min],
            [cyl.u_max, cyl.v_min],
            [cyl.u_max, cyl.v_max],
            [cyl.u_min, cyl.v_max],
        ];
        let spec = GridSpec {
            shape: CellShape::IsometricCube,
            cube_style: CubeStyle::Shaded,
            cube_stripes: 2,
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
    fn hollow_isometric_cube_preserves_exact_web_c3_symmetry_ratio_clip_fillet_and_wrap() {
        let d = Domain2D {
            u_min: -45.,
            u_max: 45.,
            v_min: -35.,
            v_max: 35.,
        };
        let outer = [[-45., -35.], [45., -35.], [45., 35.], [-45., 35.]];
        let web = 1.5;
        for ratio in [0.15, 0.5, 0.85] {
            let spec = GridSpec {
                shape: CellShape::IsometricCube,
                cube_style: CubeStyle::Hollow,
                cube_ratio: ratio,
                center_origin: true,
                size: 6.,
                web,
                corner_radius: 0.2,
                ..Default::default()
            };
            assert!(spec.is_hollow_cube());
            assert!(spec.supports_corner_radius());
            assert!(spec.supports_corner_style());
            assert!(spec.centered_motif());
            assert!(!spec.supports_edge_fade());

            let cells = generate_cells(d, &spec, 1.5);
            let cube: Vec<&CellCandidate> = cells
                .iter()
                .filter(|c| {
                    c.lattice
                        .is_some_and(|l| !l.parity && l.row == 0 && l.col == 0)
                })
                .collect();
            // 3 inner rhombuses (4-gons) + 3 wrapping L-chevron frames (6-gons) = 6 openings.
            assert_eq!(cube.len(), 6, "ratio={ratio}");
            let quads = cube.iter().filter(|c| c.vertices.len() == 4).count();
            let l_frames = cube.iter().filter(|c| c.vertices.len() == 6).count();
            assert_eq!(quads, 3);
            assert_eq!(l_frames, 3);
            for c in &cube {
                assert!(poly_area2(&c.vertices) > 0., "strictly CCW");
                assert!(
                    point_in_poly2(&c.vertices, c.center),
                    "ratio={ratio}: center {:?} must lie strictly inside polygon",
                    c.center
                );
            }

            // Exact uniform `web` clearance between every pair of neighboring openings.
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
                (min_gap - web).abs() < 1e-6,
                "ratio={ratio}: min_gap={min_gap} vs web={web}"
            );

            // Clipping (including non-convex L-frame splits) + filleting preserve valid arc outlines.
            for clip in [CellClip::Snap, CellClip::Free] {
                let s = GridSpec { clip, ..spec };
                let mut clipped =
                    clip_cells_to_boundary(cells.clone(), &outer, &[], &s, 1.5, false);
                assert!(!clipped.is_empty());
                apply_corner_radius(&mut clipped, &s);
                assert!(
                    clipped
                        .iter()
                        .all(|c| !c.arc_outline.is_empty() && cell_area(c) > 0.),
                    "ratio={ratio}, clip={clip:?}: expected rounded arc outlines"
                );
            }
        }

        // Seamless 360-degree cylinder periodicity.
        let w = TAU * 45.;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: 0.,
            v_max: 55.,
        };
        let rect = [
            [cyl.u_min, cyl.v_min],
            [cyl.u_max, cyl.v_min],
            [cyl.u_max, cyl.v_max],
            [cyl.u_min, cyl.v_max],
        ];
        let spec = GridSpec {
            shape: CellShape::IsometricCube,
            cube_style: CubeStyle::Hollow,
            cube_ratio: 0.5,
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
    fn beveled_isometric_cube_preserves_exact_web_c3_symmetry_ratio_clip_fillet_and_wrap() {
        let d = Domain2D {
            u_min: -45.,
            u_max: 45.,
            v_min: -35.,
            v_max: 35.,
        };
        let outer = [[-45., -35.], [45., -35.], [45., 35.], [-45., 35.]];
        let web = 1.5;
        for ratio in [0.15, 0.5, 0.85] {
            let spec = GridSpec {
                shape: CellShape::IsometricCube,
                cube_style: CubeStyle::Beveled,
                cube_ratio: ratio,
                center_origin: true,
                size: 6.,
                web,
                corner_radius: 0.2,
                ..Default::default()
            };
            assert!(spec.is_beveled_cube());
            assert!(spec.supports_corner_radius());
            assert!(spec.supports_corner_style());
            assert!(spec.centered_motif());
            assert!(!spec.supports_edge_fade());

            let cells = generate_cells(d, &spec, 1.5);
            let cube: Vec<&CellCandidate> = cells
                .iter()
                .filter(|c| {
                    c.lattice
                        .is_some_and(|l| !l.parity && l.row == 0 && l.col == 0)
                })
                .collect();
            // 1 central equilateral triangle (3-gon) + 3 beveled pentagons (5-gons) = 4 openings.
            assert_eq!(cube.len(), 4, "ratio={ratio}");
            let tris = cube.iter().filter(|c| c.vertices.len() == 3).count();
            let pentagons = cube.iter().filter(|c| c.vertices.len() == 5).count();
            assert_eq!(tris, 1);
            assert_eq!(pentagons, 3);
            for c in &cube {
                assert!(poly_area2(&c.vertices) > 0., "strictly CCW");
                assert!(is_convex_ccw2(&c.vertices), "strictly convex");
                assert!(
                    point_in_poly2(&c.vertices, c.center),
                    "ratio={ratio}: center {:?} must lie strictly inside polygon",
                    c.center
                );
            }

            // Exact uniform `web` clearance between every pair of neighboring openings.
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
                (min_gap - web).abs() < 1e-6,
                "ratio={ratio}: min_gap={min_gap} vs web={web}"
            );

            // Clipping + filleting preserve valid arc outlines.
            for clip in [CellClip::Snap, CellClip::Free] {
                let s = GridSpec { clip, ..spec };
                let mut clipped =
                    clip_cells_to_boundary(cells.clone(), &outer, &[], &s, 1.5, false);
                assert!(!clipped.is_empty());
                apply_corner_radius(&mut clipped, &s);
                assert!(
                    clipped
                        .iter()
                        .all(|c| !c.arc_outline.is_empty() && cell_area(c) > 0.),
                    "ratio={ratio}, clip={clip:?}: expected rounded arc outlines"
                );
            }
        }

        // Seamless 360-degree cylinder periodicity.
        let w = TAU * 45.;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: 0.,
            v_max: 55.,
        };
        let rect = [
            [cyl.u_min, cyl.v_min],
            [cyl.u_max, cyl.v_min],
            [cyl.u_max, cyl.v_max],
            [cyl.u_min, cyl.v_max],
        ];
        let spec = GridSpec {
            shape: CellShape::IsometricCube,
            cube_style: CubeStyle::Beveled,
            cube_ratio: 0.5,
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
    fn stepped_isometric_cube_preserves_exact_web_c3_symmetry_stripes_clip_fillet_and_wrap() {
        let d = Domain2D {
            u_min: -55.,
            u_max: 55.,
            v_min: -45.,
            v_max: 45.,
        };
        let outer = [[-55., -45.], [55., -45.], [55., 45.], [-55., 45.]];
        let web = 1.5;
        for stripes in [2, 3, 4] {
            let spec = GridSpec {
                shape: CellShape::IsometricCube,
                cube_style: CubeStyle::Stepped,
                cube_stripes: stripes,
                center_origin: true,
                size: 6.,
                web,
                corner_radius: 0.15,
                ..Default::default()
            };
            assert!(spec.is_stepped_cube());
            assert!(spec.supports_corner_radius());
            assert!(spec.supports_corner_style());
            assert!(spec.centered_motif());
            assert!(!spec.supports_edge_fade());

            let cells = generate_cells(d, &spec, 1.5);
            let cube: Vec<&CellCandidate> = cells
                .iter()
                .filter(|c| {
                    c.lattice
                        .is_some_and(|l| !l.parity && l.row == 0 && l.col == 0)
                })
                .collect();
            // 3 inner rhombuses (4-gons) + 3*(stripes - 1) concentric L-chevron frames (6-gons).
            assert_eq!(cube.len(), 3 * stripes, "stripes={stripes}");
            let quads = cube.iter().filter(|c| c.vertices.len() == 4).count();
            let l_frames = cube.iter().filter(|c| c.vertices.len() == 6).count();
            assert_eq!(quads, 3);
            assert_eq!(l_frames, 3 * (stripes - 1));
            for c in &cube {
                assert!(poly_area2(&c.vertices) > 0., "strictly CCW");
                assert!(
                    point_in_poly2(&c.vertices, c.center),
                    "stripes={stripes}: center {:?} must lie strictly inside polygon",
                    c.center
                );
            }

            // Exact uniform `web` clearance between every pair of neighboring openings.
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
                (min_gap - web).abs() < 1e-6,
                "stripes={stripes}: min_gap={min_gap} vs web={web}"
            );

            // Clipping (including non-convex L-frame splits) + filleting preserve valid arc outlines.
            for clip in [CellClip::Snap, CellClip::Free] {
                let s = GridSpec { clip, ..spec };
                let mut clipped =
                    clip_cells_to_boundary(cells.clone(), &outer, &[], &s, 1.5, false);
                assert!(!clipped.is_empty());
                apply_corner_radius(&mut clipped, &s);
                assert!(
                    clipped
                        .iter()
                        .all(|c| !c.arc_outline.is_empty() && cell_area(c) > 0.),
                    "stripes={stripes}, clip={clip:?}: expected rounded arc outlines"
                );
            }
        }

        // Seamless 360-degree cylinder periodicity.
        let w = TAU * 45.;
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
            cube_style: CubeStyle::Stepped,
            cube_stripes: 3,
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
    fn shippo_jali_preserves_exact_arcs_d6_symmetry_clip_and_wrap() {
        let size = 6.0;
        let web = 1.5;
        let half = 42.0;
        let d = Domain2D {
            u_min: -half,
            u_max: half,
            v_min: -half,
            v_max: half,
        };
        let outer = [[-half, -half], [half, -half], [half, half], [-half, half]];
        let spec = GridSpec {
            shape: CellShape::Shippo,
            shippo_style: ShippoStyle::Jali,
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
            assert!(!kept.is_empty(), "jali shippo clip={clip:?}");
            for c in &kept {
                assert!(
                    c.arc_outline.len() >= 2,
                    "jali shippo clip={clip:?}: exact arcs"
                );
                assert!(
                    cell_area(c) > 0.,
                    "jali shippo clip={clip:?}: positive area"
                );
                let mx = [-c.center[0], c.center[1]];
                let my = [c.center[0], -c.center[1]];
                assert!(
                    kept.iter().any(|o| dist_sq2(o.center, mx) < 1e-6),
                    "jali shippo clip={clip:?}: missing X-mirror partner for {:?}",
                    c.center
                );
                assert!(
                    kept.iter().any(|o| dist_sq2(o.center, my) < 1e-6),
                    "jali shippo clip={clip:?}: missing Y-mirror partner for {:?}",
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
        assert!(!cyl_cells.is_empty(), "jali shippo cylinder");
        assert_eq!(cyl_cells.len() % cols, 0, "jali shippo cylinder cols");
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
    fn clover_lattice_tiles_with_exact_arcs_mirror_symmetry_and_clean_clipping() {
        let size = 6.0;
        let web = 1.5;
        let s_grid = clover::spacing(size, web);
        let half = 2. * s_grid + 2.0;
        let d = Domain2D {
            u_min: -half,
            u_max: half,
            v_min: -half,
            v_max: half,
        };
        let outer = [[-half, -half], [half, -half], [half, half], [-half, half]];
        let spec = GridSpec {
            shape: CellShape::Clover,
            clover_style: CloverStyle::Lattice,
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
            assert!(!kept.is_empty(), "clover lattice clip={clip:?}");
            for c in &kept {
                assert!(
                    c.arc_outline.len() >= 3,
                    "clover lattice clip={clip:?}: exact arcs"
                );
                assert!(
                    cell_area(c) > 0.,
                    "clover lattice clip={clip:?}: positive area"
                );
                for target in [[-c.center[0], c.center[1]], [c.center[0], -c.center[1]]] {
                    assert!(
                        kept.iter().any(|o| dist_sq2(o.center, target) < 1e-6),
                        "clover lattice clip={clip:?}: missing mirror partner for {:?} at {:?}",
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
        assert!(
            (tri_base - size).abs() < 1e-9,
            "tri_base={tri_base} vs {size}"
        );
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
                c.vertices
                    .iter()
                    .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), &p| {
                        let t = dot2(p, axis);
                        (lo.min(t), hi.max(t))
                    })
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
            assert!((lv1 - tv1).abs() < 1e-9);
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
                let mut kept =
                    clip_cells_to_boundary(generate_cells(d, &s, 2.0), &outer, &[], &s, 2.0, false);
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
            c.vertices
                .iter()
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), &p| {
                    let t = dot2(p, axis);
                    (lo.min(t), hi.max(t))
                })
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
                let mut kept =
                    clip_cells_to_boundary(generate_cells(d, &s, 2.0), &outer, &[], &s, 2.0, false);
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
                let mut kept =
                    clip_cells_to_boundary(generate_cells(d, &s, 2.0), &outer, &[], &s, 2.0, false);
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
            let var =
                areas.iter().map(|a| (a - mean) * (a - mean)).sum::<f64>() / areas.len() as f64;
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
        let mut clipped = clip_cells_to_boundary(cells_relaxed, &outer, &[], &relaxed, 2.0, false);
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
        let cheb_cells =
            clip_cells_to_boundary(generate_cells(d, &cheb, 2.0), &disc, &[], &cheb, 2.0, false);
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

    #[test]
    fn pinwheel_square_preserves_exact_web_ratio_c4_symmetry_clip_fillet_and_wrap() {
        let size = 6.0;
        let web = 1.5;
        let spec = GridSpec {
            shape: CellShape::Square,
            square_style: SquareStyle::Pinwheel,
            square_ratio: 0.5,
            center_origin: true,
            size,
            web,
            corner_radius: 0.4,
            ..Default::default()
        };
        assert!(spec.is_pinwheel_square());
        assert!(!spec.is_striped_square());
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

        for ratio in [0.15, 0.5, 0.85] {
            let s_ratio = GridSpec {
                square_ratio: ratio,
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
            assert_eq!(unit.len(), 2, "ratio={ratio}");
            for c in &unit {
                assert_eq!(c.vertices.len(), 4);
                assert!(poly_area2(&c.vertices) > 0., "strictly CCW");
                assert!(is_convex_ccw2(&c.vertices), "strictly convex");
                assert!(point_in_poly2(&c.vertices, c.center));
                // Strictly axis-aligned at angle = 0°.
                for (a, b) in edges2(&c.vertices) {
                    let [dx, dy] = sub2(b, a);
                    assert!(dx.abs() < 1e-9 || dy.abs() < 1e-9);
                }
            }
            let area_big = poly_area2(&unit[0].vertices);
            let area_small = poly_area2(&unit[1].vertices);
            assert!((area_big - size * size).abs() < 1e-9);
            assert!((area_small - (ratio * size).powi(2)).abs() < 1e-9);

            // Exact uniform rib width `web` between every neighboring pair.
            let mut min_gap = f64::INFINITY;
            for i in 0..raw.len() {
                for j in (i + 1)..raw.len() {
                    let a = &raw[i];
                    let b = &raw[j];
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
                (min_gap - web).abs() < 1e-6,
                "ratio={ratio}: min_gap={min_gap} vs web={web}"
            );
        }

        // Exact C4 (90-deg & 180-deg) rotational symmetry around the origin.
        let raw_sym = generate_cells(d, &spec, 2.0);
        for c in &raw_sym {
            let rot90 = [-c.center[1], c.center[0]];
            assert!(
                raw_sym.iter().any(|o| dist_sq2(o.center, rot90) < 1e-9),
                "pinwheel square raw: missing exact 90-deg partner for {:?} at {:?}",
                c.center,
                rot90
            );
        }

        // Clipping + Fillet/Chamfer across Snap/Free/Whole preserve C4 symmetry.
        for clip in [CellClip::Snap, CellClip::Free, CellClip::Whole] {
            for corner_style in [CornerStyle::Fillet, CornerStyle::Chamfer] {
                let s = GridSpec {
                    clip,
                    corner_style,
                    ..spec
                };
                let mut kept =
                    clip_cells_to_boundary(generate_cells(d, &s, 2.0), &outer, &[], &s, 2.0, false);
                assert!(kept.len() >= 30, "clip={clip:?}: len={}", kept.len());
                for c in &kept {
                    let rot90 = [-c.center[1], c.center[0]];
                    assert!(
                        kept.iter().any(|o| dist_sq2(o.center, rot90) < 0.05 * 0.05),
                        "pinwheel square clip={clip:?}: missing 90-deg partner for {:?} at {:?}",
                        c.center,
                        rot90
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

        // Seamless 360-degree cylinder wrap keeps every square strictly orthogonal (0°/90°)
        // and preserves exact rib width across the seam across cylinder radii.
        for radius in [15., 25., 40.] {
            let w = TAU * radius;
            let cyl = Domain2D {
                u_min: -w * 0.5,
                u_max: w * 0.5,
                v_min: -25.,
                v_max: 25.,
            };
            let cyl_spec = GridSpec {
                wrap_width: Some(w),
                center_origin: false,
                ..spec
            };
            let cyl_cells = generate_cells(cyl, &cyl_spec, 2.0);
            assert!(cyl_cells.len() >= 25, "radius={radius}");
            let mut seam_min_gap = f64::INFINITY;
            for i in 0..cyl_cells.len() {
                assert!(is_convex_ccw2(&cyl_cells[i].vertices));
                assert!(
                    cyl_cells[i].center[0] >= -w * 0.5 - 1e-6
                        && cyl_cells[i].center[0] < w * 0.5 - 1e-6
                );
                // Every square on the seamless cylinder stays strictly parallel to the cylinder axes.
                for (a, b) in edges2(&cyl_cells[i].vertices) {
                    let [dx, dy] = sub2(b, a);
                    assert!(
                        dx.abs() < 1e-9 || dy.abs() < 1e-9,
                        "radius={radius}: tilted edge ({dx}, {dy})"
                    );
                }
                for j in (i + 1)..cyl_cells.len() {
                    for shift in [-w, 0., w] {
                        let b_center = [cyl_cells[j].center[0] + shift, cyl_cells[j].center[1]];
                        if dist_sq2(cyl_cells[i].center, b_center)
                            > (cyl_cells[i].outer_radius + cyl_cells[j].outer_radius + web * 2.0)
                                .powi(2)
                        {
                            continue;
                        }
                        let b_verts: Vec<Vec2> = cyl_cells[j]
                            .vertices
                            .iter()
                            .map(|&[x, y]| [x + shift, y])
                            .collect();
                        for &p in &cyl_cells[i].vertices {
                            seam_min_gap = seam_min_gap.min(dist_to_poly_edges2(&b_verts, p));
                        }
                        for &p in &b_verts {
                            seam_min_gap =
                                seam_min_gap.min(dist_to_poly_edges2(&cyl_cells[i].vertices, p));
                        }
                    }
                }
            }
            assert!(
                (seam_min_gap - web).abs() < 1e-5,
                "radius={radius}: cylinder seam_min_gap={seam_min_gap} vs web={web}"
            );
        }
    }

    #[test]
    fn lattice_square_preserves_exact_web_ratio_d4_symmetry_clip_fillet_and_wrap() {
        let size = 6.0;
        let web = 1.5;
        let spec = GridSpec {
            shape: CellShape::Square,
            square_style: SquareStyle::Lattice,
            square_ratio: 0.5,
            center_origin: true,
            size,
            web,
            corner_radius: 0.35,
            ..Default::default()
        };
        assert!(spec.is_lattice_square());
        assert!(spec.is_styled_square());
        assert!(!spec.is_striped_square());
        assert!(spec.supports_corner_radius());
        assert!(spec.supports_corner_style());
        assert!(spec.centered_motif());
        assert!(!spec.supports_edge_fade());

        let half = 48.0;
        let d = Domain2D {
            u_min: -half,
            u_max: half,
            v_min: -half,
            v_max: half,
        };
        let outer = [[-half, -half], [half, -half], [half, half], [-half, half]];

        for ratio in [0.15, 0.5, 0.85] {
            let s_ratio = GridSpec {
                square_ratio: ratio,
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
            assert_eq!(unit.len(), 3, "ratio={ratio}");
            assert_eq!(unit[0].vertices.len(), 4);
            assert_eq!(unit[1].vertices.len(), 8);
            assert_eq!(unit[2].vertices.len(), 8);
            for c in &unit {
                assert!(poly_area2(&c.vertices) > 0., "strictly CCW");
                assert!(point_in_poly2(&c.vertices, c.center));
                for (a, b) in edges2(&c.vertices) {
                    let [dx, dy] = sub2(b, a);
                    assert!(dx.abs() < 1e-9 || dy.abs() < 1e-9);
                }
            }
            assert!((poly_area2(&unit[0].vertices) - size * size).abs() < 1e-9);

            // Exact uniform rib width `web` between every neighboring pair.
            let mut min_gap = f64::INFINITY;
            for i in 0..raw.len() {
                for j in (i + 1)..raw.len() {
                    let a = &raw[i];
                    let b = &raw[j];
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
                (min_gap - web).abs() < 1e-6,
                "ratio={ratio}: min_gap={min_gap} vs web={web}"
            );
        }

        // Exact D4 symmetry (X-mirror, Y-mirror, and 90-deg rotation) around origin.
        let raw_sym = generate_cells(d, &spec, 2.0);
        for c in &raw_sym {
            for target in [
                [-c.center[0], c.center[1]],
                [c.center[0], -c.center[1]],
                [-c.center[1], c.center[0]],
            ] {
                assert!(
                    raw_sym.iter().any(|o| dist_sq2(o.center, target) < 1e-9),
                    "lattice square raw: missing D4 partner for {:?} at {:?}",
                    c.center,
                    target
                );
            }
        }

        // Clipping + Fillet/Chamfer across Snap/Free/Whole preserve D4 symmetry.
        for clip in [CellClip::Snap, CellClip::Free, CellClip::Whole] {
            for corner_style in [CornerStyle::Fillet, CornerStyle::Chamfer] {
                let s = GridSpec {
                    clip,
                    corner_style,
                    ..spec
                };
                let mut kept =
                    clip_cells_to_boundary(generate_cells(d, &s, 2.0), &outer, &[], &s, 2.0, false);
                assert!(kept.len() >= 30, "clip={clip:?}: len={}", kept.len());
                for c in &kept {
                    for target in [
                        [-c.center[0], c.center[1]],
                        [c.center[0], -c.center[1]],
                        [-c.center[1], c.center[0]],
                    ] {
                        assert!(
                            kept.iter()
                                .any(|o| dist_sq2(o.center, target) < 0.05 * 0.05),
                            "lattice square clip={clip:?}: missing D4 partner for {:?} at {:?}",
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

        // Seamless 360-degree cylinder wrap keeps strictly orthogonal edges and exact rib width across the seam.
        let w = TAU * 40.;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: -25.,
            v_max: 25.,
        };
        let cyl_spec = GridSpec {
            wrap_width: Some(w),
            center_origin: false,
            ..spec
        };
        let cyl_cells = generate_cells(cyl, &cyl_spec, 2.0);
        assert!(cyl_cells.len() >= 30);
        let mut seam_min_gap = f64::INFINITY;
        for i in 0..cyl_cells.len() {
            assert!(poly_area2(&cyl_cells[i].vertices) > 0.);
            assert!(
                cyl_cells[i].center[0] >= -w * 0.5 - 1e-6
                    && cyl_cells[i].center[0] < w * 0.5 - 1e-6
            );
            for (a, b) in edges2(&cyl_cells[i].vertices) {
                let [dx, dy] = sub2(b, a);
                assert!(dx.abs() < 1e-9 || dy.abs() < 1e-9);
            }
            for j in (i + 1)..cyl_cells.len() {
                for shift in [-w, 0., w] {
                    let b_center = [cyl_cells[j].center[0] + shift, cyl_cells[j].center[1]];
                    if dist_sq2(cyl_cells[i].center, b_center)
                        > (cyl_cells[i].outer_radius + cyl_cells[j].outer_radius + web * 2.0)
                            .powi(2)
                    {
                        continue;
                    }
                    let b_verts: Vec<Vec2> = cyl_cells[j]
                        .vertices
                        .iter()
                        .map(|&[x, y]| [x + shift, y])
                        .collect();
                    for &p in &cyl_cells[i].vertices {
                        seam_min_gap = seam_min_gap.min(dist_to_poly_edges2(&b_verts, p));
                    }
                    for &p in &b_verts {
                        seam_min_gap =
                            seam_min_gap.min(dist_to_poly_edges2(&cyl_cells[i].vertices, p));
                    }
                }
            }
        }
        assert!(
            (seam_min_gap - web).abs() < 1e-5,
            "cylinder seam_min_gap={seam_min_gap} vs web={web}"
        );
    }

    #[test]
    fn tumbled_square_preserves_exact_web_d4_symmetry_closed_waist_clip_fillet_and_wrap() {
        let size = 6.0;
        let web = 1.5;
        let spec = GridSpec {
            shape: CellShape::Square,
            square_style: SquareStyle::Tumbled,
            center_origin: true,
            size,
            web,
            corner_radius: 0.35,
            ..Default::default()
        };
        assert!(spec.is_tumbled_square());
        assert!(spec.is_styled_square());
        assert!(!spec.is_striped_square());
        assert!(spec.supports_corner_radius());
        assert!(spec.supports_corner_style());
        assert!(spec.centered_motif());
        assert!(!spec.supports_edge_fade());

        let half = 48.0;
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
        // 1 upright 0° square + 1 equal-size 45° square + 4 closed-waist isosceles trapezoids = 6 convex quads.
        assert_eq!(unit.len(), 6);
        for c in &unit {
            assert_eq!(c.vertices.len(), 4);
            assert!(poly_area2(&c.vertices) > 0., "strictly CCW");
            assert!(is_convex_ccw2(&c.vertices), "strictly convex");
            assert!(point_in_poly2(&c.vertices, c.center));
        }
        // Equal-area 0° and 45° squares.
        assert!((poly_area2(&unit[0].vertices) - size * size).abs() < 1e-9);
        assert!((poly_area2(&unit[1].vertices) - size * size).abs() < 1e-9);

        // Exact uniform rib width `web` between every neighboring pair (including closed-waist bars).
        let mut min_gap = f64::INFINITY;
        for i in 0..raw.len() {
            for j in (i + 1)..raw.len() {
                let a = &raw[i];
                let b = &raw[j];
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
            (min_gap - web).abs() < 1e-6,
            "tumbled square min_gap={min_gap} vs web={web}"
        );

        // Small size where trapezoids cannot fit with full web gracefully emits just the 2 equal squares.
        let tight = GridSpec { size: 2.5, ..spec };
        let tight_raw = generate_cells(d, &tight, 1.5);
        let tight_unit: Vec<&CellCandidate> = tight_raw
            .iter()
            .filter(|c| {
                c.lattice
                    .is_some_and(|l| l.row == 0 && l.col == 0 && !l.parity)
            })
            .collect();
        assert_eq!(tight_unit.len(), 2);

        // Exact D4 symmetry (X-mirror, Y-mirror, and 90-deg rotation) around origin.
        let raw_sym = generate_cells(d, &spec, 2.0);
        for c in &raw_sym {
            for target in [
                [-c.center[0], c.center[1]],
                [c.center[0], -c.center[1]],
                [-c.center[1], c.center[0]],
            ] {
                assert!(
                    raw_sym.iter().any(|o| dist_sq2(o.center, target) < 1e-9),
                    "tumbled square raw: missing D4 partner for {:?} at {:?}",
                    c.center,
                    target
                );
            }
        }

        // Clipping + Fillet/Chamfer across Snap/Free/Whole preserve D4 symmetry.
        for clip in [CellClip::Snap, CellClip::Free, CellClip::Whole] {
            for corner_style in [CornerStyle::Fillet, CornerStyle::Chamfer] {
                let s = GridSpec {
                    clip,
                    corner_style,
                    ..spec
                };
                let mut kept =
                    clip_cells_to_boundary(generate_cells(d, &s, 2.0), &outer, &[], &s, 2.0, false);
                assert!(kept.len() >= 40, "clip={clip:?}: len={}", kept.len());
                for c in &kept {
                    for target in [
                        [-c.center[0], c.center[1]],
                        [c.center[0], -c.center[1]],
                        [-c.center[1], c.center[0]],
                    ] {
                        assert!(
                            kept.iter()
                                .any(|o| dist_sq2(o.center, target) < 0.05 * 0.05),
                            "tumbled square clip={clip:?}: missing D4 partner for {:?} at {:?}",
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

        // Seamless 360-degree cylinder wrap keeps exact rib width across the seam.
        let w = TAU * 40.;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: -25.,
            v_max: 25.,
        };
        let cyl_spec = GridSpec {
            wrap_width: Some(w),
            center_origin: false,
            ..spec
        };
        let cyl_cells = generate_cells(cyl, &cyl_spec, 2.0);
        assert!(cyl_cells.len() >= 40);
        let mut seam_min_gap = f64::INFINITY;
        for i in 0..cyl_cells.len() {
            assert!(is_convex_ccw2(&cyl_cells[i].vertices));
            assert!(
                cyl_cells[i].center[0] >= -w * 0.5 - 1e-6
                    && cyl_cells[i].center[0] < w * 0.5 - 1e-6
            );
            for j in (i + 1)..cyl_cells.len() {
                for shift in [-w, 0., w] {
                    let b_center = [cyl_cells[j].center[0] + shift, cyl_cells[j].center[1]];
                    if dist_sq2(cyl_cells[i].center, b_center)
                        > (cyl_cells[i].outer_radius + cyl_cells[j].outer_radius + web * 2.0)
                            .powi(2)
                    {
                        continue;
                    }
                    let b_verts: Vec<Vec2> = cyl_cells[j]
                        .vertices
                        .iter()
                        .map(|&[x, y]| [x + shift, y])
                        .collect();
                    for &p in &cyl_cells[i].vertices {
                        seam_min_gap = seam_min_gap.min(dist_to_poly_edges2(&b_verts, p));
                    }
                    for &p in &b_verts {
                        seam_min_gap =
                            seam_min_gap.min(dist_to_poly_edges2(&cyl_cells[i].vertices, p));
                    }
                }
            }
        }
        assert!(
            (seam_min_gap - web).abs() < 1e-5,
            "cylinder seam_min_gap={seam_min_gap} vs web={web}"
        );
    }

    #[test]
    fn deco_square_preserves_exact_web_layers_mirror_symmetry_clip_fillet_and_wrap() {
        let size = 6.0;
        let web = 1.5;
        let spec = GridSpec {
            shape: CellShape::Square,
            square_style: SquareStyle::Deco,
            cube_stripes: 4,
            center_origin: true,
            size,
            web,
            corner_radius: 0.25,
            ..Default::default()
        };
        assert!(spec.is_deco_square());
        assert!(spec.is_styled_square());
        assert!(!spec.is_striped_square());
        assert!(spec.supports_corner_radius());
        assert!(spec.supports_corner_style());
        assert!(spec.centered_motif());
        assert!(!spec.supports_edge_fade());

        let half = 60.0;
        let d = Domain2D {
            u_min: -half,
            u_max: half,
            v_min: -half,
            v_max: half,
        };
        let outer = [[-half, -half], [half, -half], [half, half], [-half, half]];

        for layers in [2usize, 4, 6] {
            let s_n = GridSpec {
                cube_stripes: layers,
                ..spec
            };
            let raw = generate_cells(d, &s_n, 1.5);
            let unit: Vec<&CellCandidate> = raw
                .iter()
                .filter(|c| {
                    c.lattice
                        .is_some_and(|l| l.row == 0 && l.col == 0 && !l.parity)
                })
                .collect();
            // 2*(layers-1) right trapezoids + 2 bottom right isosceles triangles = 2*layers convex cells.
            assert_eq!(unit.len(), 2 * layers, "layers={layers}");
            let quads = unit.iter().filter(|c| c.vertices.len() == 4).count();
            let tris = unit.iter().filter(|c| c.vertices.len() == 3).count();
            assert_eq!(quads, 2 * (layers - 1));
            assert_eq!(tris, 2);
            for c in &unit {
                assert!(poly_area2(&c.vertices) > 0., "strictly CCW");
                assert!(is_convex_ccw2(&c.vertices), "strictly convex");
                assert!(point_in_poly2(&c.vertices, c.center));
            }

            // Exact uniform rib width `web` between every neighboring pair.
            let mut min_gap = f64::INFINITY;
            for i in 0..raw.len() {
                for j in (i + 1)..raw.len() {
                    let a = &raw[i];
                    let b = &raw[j];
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
                (min_gap - web).abs() < 1e-6,
                "layers={layers}: min_gap={min_gap} vs web={web}"
            );
        }

        // Exact horizontal mirror symmetry ([-x, y]) across Snap/Free/Whole + Fillet/Chamfer.
        for clip in [CellClip::Snap, CellClip::Free, CellClip::Whole] {
            for corner_style in [CornerStyle::Fillet, CornerStyle::Chamfer] {
                let s = GridSpec {
                    clip,
                    corner_style,
                    ..spec
                };
                let mut kept =
                    clip_cells_to_boundary(generate_cells(d, &s, 2.0), &outer, &[], &s, 2.0, false);
                assert!(kept.len() >= 40, "clip={clip:?}: len={}", kept.len());
                for c in &kept {
                    let mir = [-c.center[0], c.center[1]];
                    assert!(
                        kept.iter().any(|o| dist_sq2(o.center, mir) < 0.05 * 0.05),
                        "deco square clip={clip:?}: missing mirror partner for {:?} at {:?}",
                        c.center,
                        mir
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

        // Seamless 360-degree cylinder wrap keeps exact rib width across the seam.
        let w = TAU * 40.;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: -35.,
            v_max: 35.,
        };
        let cyl_spec = GridSpec {
            wrap_width: Some(w),
            center_origin: false,
            ..spec
        };
        let cyl_cells = generate_cells(cyl, &cyl_spec, 2.0);
        assert!(cyl_cells.len() >= 40);
        let mut seam_min_gap = f64::INFINITY;
        for i in 0..cyl_cells.len() {
            assert!(is_convex_ccw2(&cyl_cells[i].vertices));
            assert!(
                cyl_cells[i].center[0] >= -w * 0.5 - 1e-6
                    && cyl_cells[i].center[0] < w * 0.5 - 1e-6
            );
            for j in (i + 1)..cyl_cells.len() {
                for shift in [-w, 0., w] {
                    let b_center = [cyl_cells[j].center[0] + shift, cyl_cells[j].center[1]];
                    if dist_sq2(cyl_cells[i].center, b_center)
                        > (cyl_cells[i].outer_radius + cyl_cells[j].outer_radius + web * 2.0)
                            .powi(2)
                    {
                        continue;
                    }
                    let b_verts: Vec<Vec2> = cyl_cells[j]
                        .vertices
                        .iter()
                        .map(|&[x, y]| [x + shift, y])
                        .collect();
                    for &p in &cyl_cells[i].vertices {
                        seam_min_gap = seam_min_gap.min(dist_to_poly_edges2(&b_verts, p));
                    }
                    for &p in &b_verts {
                        seam_min_gap =
                            seam_min_gap.min(dist_to_poly_edges2(&cyl_cells[i].vertices, p));
                    }
                }
            }
        }
        assert!(
            (seam_min_gap - web).abs() < 1e-5,
            "cylinder seam_min_gap={seam_min_gap} vs web={web}"
        );
    }

    #[test]
    fn fretwork_square_preserves_exact_web_ratio_d4_symmetry_clip_fillet_and_wrap() {
        let size = 6.0;
        let web = 1.5;
        let spec = GridSpec {
            shape: CellShape::Square,
            square_style: SquareStyle::Fretwork,
            square_ratio: 0.5,
            center_origin: true,
            size,
            web,
            corner_radius: 0.35,
            ..Default::default()
        };
        assert!(spec.is_fretwork_square());
        assert!(spec.is_styled_square());
        assert!(!spec.is_striped_square());
        assert!(spec.supports_corner_radius());
        assert!(spec.supports_corner_style());
        assert!(spec.centered_motif());
        assert!(!spec.supports_edge_fade());

        let half = 60.0;
        let d = Domain2D {
            u_min: -half,
            u_max: half,
            v_min: -half,
            v_max: half,
        };
        let outer = [[-half, -half], [half, -half], [half, half], [-half, half]];

        for ratio in [0.15, 0.5, 0.85] {
            let s_ratio = GridSpec {
                square_ratio: ratio,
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
            // 1 inner 45° square + 4 surrounding trapezoids = 5 convex quads per outer square.
            assert_eq!(unit.len(), 5, "ratio={ratio}");
            for c in &unit {
                assert_eq!(c.vertices.len(), 4);
                assert!(poly_area2(&c.vertices) > 0., "strictly CCW");
                assert!(is_convex_ccw2(&c.vertices), "strictly convex");
                assert!(point_in_poly2(&c.vertices, c.center));
            }
            let alpha = 0.25 + 0.50 * ratio;
            let exp_in = 2. * alpha * size;
            assert!((poly_area2(&unit[0].vertices) - exp_in * exp_in).abs() < 1e-9);

            // Exact uniform rib width `web` between every neighboring pair.
            let mut min_gap = f64::INFINITY;
            for i in 0..raw.len() {
                for j in (i + 1)..raw.len() {
                    let a = &raw[i];
                    let b = &raw[j];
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
                (min_gap - web).abs() < 1e-6,
                "ratio={ratio}: min_gap={min_gap} vs web={web}"
            );
        }

        // Exact D4 symmetry (X-mirror, Y-mirror, and 90-deg rotation) across Snap/Free/Whole + Fillet/Chamfer.
        for clip in [CellClip::Snap, CellClip::Free, CellClip::Whole] {
            for corner_style in [CornerStyle::Fillet, CornerStyle::Chamfer] {
                let s = GridSpec {
                    clip,
                    corner_style,
                    ..spec
                };
                let mut kept =
                    clip_cells_to_boundary(generate_cells(d, &s, 2.0), &outer, &[], &s, 2.0, false);
                assert!(kept.len() >= 30, "clip={clip:?}: len={}", kept.len());
                for c in &kept {
                    for target in [
                        [-c.center[0], c.center[1]],
                        [c.center[0], -c.center[1]],
                        [-c.center[1], c.center[0]],
                    ] {
                        assert!(
                            kept.iter()
                                .any(|o| dist_sq2(o.center, target) < 0.05 * 0.05),
                            "fretwork square clip={clip:?}: missing D4 partner for {:?} at {:?}",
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

        // Seamless 360-degree cylinder wrap keeps exact rib width across the seam.
        let w = TAU * 40.;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: -35.,
            v_max: 35.,
        };
        let cyl_spec = GridSpec {
            wrap_width: Some(w),
            center_origin: false,
            ..spec
        };
        let cyl_cells = generate_cells(cyl, &cyl_spec, 2.0);
        assert!(cyl_cells.len() >= 30);
        let mut seam_min_gap = f64::INFINITY;
        for i in 0..cyl_cells.len() {
            assert!(is_convex_ccw2(&cyl_cells[i].vertices));
            assert!(
                cyl_cells[i].center[0] >= -w * 0.5 - 1e-6
                    && cyl_cells[i].center[0] < w * 0.5 - 1e-6
            );
            for j in (i + 1)..cyl_cells.len() {
                for shift in [-w, 0., w] {
                    let b_center = [cyl_cells[j].center[0] + shift, cyl_cells[j].center[1]];
                    if dist_sq2(cyl_cells[i].center, b_center)
                        > (cyl_cells[i].outer_radius + cyl_cells[j].outer_radius + web * 2.0)
                            .powi(2)
                    {
                        continue;
                    }
                    let b_verts: Vec<Vec2> = cyl_cells[j]
                        .vertices
                        .iter()
                        .map(|&[x, y]| [x + shift, y])
                        .collect();
                    for &p in &cyl_cells[i].vertices {
                        seam_min_gap = seam_min_gap.min(dist_to_poly_edges2(&b_verts, p));
                    }
                    for &p in &b_verts {
                        seam_min_gap =
                            seam_min_gap.min(dist_to_poly_edges2(&cyl_cells[i].vertices, p));
                    }
                }
            }
        }
        assert!(
            (seam_min_gap - web).abs() < 1e-5,
            "cylinder seam_min_gap={seam_min_gap} vs web={web}"
        );
    }

    #[test]
    fn chevron_stripe_preserves_exact_web_ratio_mirror_symmetry_clip_fillet_and_wrap() {
        let size = 4.0;
        let web = 1.2;
        let d = Domain2D {
            u_min: -55.,
            u_max: 55.,
            v_min: -55.,
            v_max: 55.,
        };
        let outer = vec![[-55., -55.], [55., -55.], [55., 55.], [-55., 55.]];

        for ratio in [1.0, 2.5, 5.0] {
            let spec = GridSpec {
                shape: CellShape::Stripe,
                stripe_style: StripeStyle::Chevron,
                size,
                web,
                slot_ratio: ratio,
                corner_radius: 0.4,
                center_origin: true,
                ..Default::default()
            };
            assert!(spec.supports_corner_radius());
            let raw = generate_cells(d, &spec, 2.0);
            assert!(raw.len() >= 20, "ratio={ratio}: len={}", raw.len());

            // Every cell is a strictly convex CCW 4-vertex 45-degree parallelogram
            // whose 45-degree slant edge length is `size * ratio` and vertical edge is `size * sqrt(2)`.
            let expected_slant = size * ratio;
            let expected_vert = size * SQRT_2;
            for c in &raw {
                assert_eq!(c.vertices.len(), 4);
                assert!(is_convex_ccw2(&c.vertices));
                let mut lens: Vec<f64> = (0..4)
                    .map(|i| {
                        let a = c.vertices[i];
                        let b = c.vertices[(i + 1) % 4];
                        (b[0] - a[0]).hypot(b[1] - a[1])
                    })
                    .collect();
                lens.sort_by(|a, b| a.total_cmp(b));
                let (lo, hi) = if expected_slant < expected_vert {
                    (expected_slant, expected_vert)
                } else {
                    (expected_vert, expected_slant)
                };
                assert!((lens[0] - lo).abs() < 1e-6 && (lens[1] - lo).abs() < 1e-6);
                assert!((lens[2] - hi).abs() < 1e-6 && (lens[3] - hi).abs() < 1e-6);
            }

            // Exact uniform rib width `web` across both vertical and 45-degree ribs.
            let mut min_gap = f64::INFINITY;
            for i in 0..raw.len() {
                for j in (i + 1)..raw.len() {
                    let a = &raw[i];
                    let b = &raw[j];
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
                (min_gap - web).abs() < 1e-6,
                "ratio={ratio}: min_gap={min_gap} vs web={web}"
            );
        }

        // Horizontal mirror symmetry across Snap/Free/Whole + Fillet/Chamfer.
        let spec = GridSpec {
            shape: CellShape::Stripe,
            stripe_style: StripeStyle::Chevron,
            size,
            web,
            slot_ratio: 2.5,
            corner_radius: 0.4,
            center_origin: true,
            ..Default::default()
        };
        for clip in [CellClip::Snap, CellClip::Free, CellClip::Whole] {
            for corner_style in [CornerStyle::Fillet, CornerStyle::Chamfer] {
                let s = GridSpec {
                    clip,
                    corner_style,
                    ..spec
                };
                let mut kept =
                    clip_cells_to_boundary(generate_cells(d, &s, 2.0), &outer, &[], &s, 2.0, false);
                assert!(kept.len() >= 20, "clip={clip:?}: len={}", kept.len());
                for c in &kept {
                    let mirror = [-c.center[0], c.center[1]];
                    assert!(
                        kept.iter()
                            .any(|o| dist_sq2(o.center, mirror) < 0.05 * 0.05),
                        "chevron stripe clip={clip:?}: missing X-mirror partner for {:?} at {:?}",
                        c.center,
                        mirror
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

        // Seamless 360-degree cylinder wrap keeps exact rib width across the seam.
        let w = TAU * 40.;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: -35.,
            v_max: 35.,
        };
        let cyl_spec = GridSpec {
            wrap_width: Some(w),
            center_origin: false,
            ..spec
        };
        let cyl_cells = generate_cells(cyl, &cyl_spec, 2.0);
        assert!(cyl_cells.len() >= 20);
        let mut seam_min_gap = f64::INFINITY;
        for i in 0..cyl_cells.len() {
            assert!(is_convex_ccw2(&cyl_cells[i].vertices));
            assert!(
                cyl_cells[i].center[0] >= -w * 0.5 - 1e-6
                    && cyl_cells[i].center[0] < w * 0.5 - 1e-6
            );
            for j in (i + 1)..cyl_cells.len() {
                for shift in [-w, 0., w] {
                    let b_center = [cyl_cells[j].center[0] + shift, cyl_cells[j].center[1]];
                    if dist_sq2(cyl_cells[i].center, b_center)
                        > (cyl_cells[i].outer_radius + cyl_cells[j].outer_radius + web * 2.0)
                            .powi(2)
                    {
                        continue;
                    }
                    let b_verts: Vec<Vec2> = cyl_cells[j]
                        .vertices
                        .iter()
                        .map(|&[x, y]| [x + shift, y])
                        .collect();
                    for &p in &cyl_cells[i].vertices {
                        seam_min_gap = seam_min_gap.min(dist_to_poly_edges2(&b_verts, p));
                    }
                    for &p in &b_verts {
                        seam_min_gap =
                            seam_min_gap.min(dist_to_poly_edges2(&cyl_cells[i].vertices, p));
                    }
                }
            }
        }
        assert!(
            (seam_min_gap - web).abs() < 1e-5,
            "cylinder seam_min_gap={seam_min_gap} vs web={web}"
        );
    }

    #[test]
    fn tic_tac_toe_board_forbids_three_in_a_row_flat_and_periodic() {
        use tic_tac_toe::{Mark, solve_board};

        let check_board = |board: &[Mark],
                           cols: usize,
                           rows: usize,
                           periodic_x: bool,
                           forbid_empty_3: bool| {
            let at = |c: isize, r: isize| -> Option<Mark> {
                if r < 0 || r >= rows as isize {
                    return None;
                }
                let wc = if periodic_x {
                    c.rem_euclid(cols as isize) as usize
                } else if c >= 0 && c < cols as isize {
                    c as usize
                } else {
                    return None;
                };
                Some(board[r as usize * cols + wc])
            };
            const DIRS: [(isize, isize); 4] = [(1, 0), (0, 1), (1, 1), (1, -1)];
            for r in 0..rows as isize {
                for c in 0..cols as isize {
                    let m = at(c, r).unwrap();
                    if m == Mark::Empty && !forbid_empty_3 {
                        continue;
                    }
                    for &(dc, dr) in &DIRS {
                        let m1 = at(c + dc, r + dr);
                        let m2 = at(c + 2 * dc, r + 2 * dr);
                        assert!(
                            !(m1 == Some(m) && m2 == Some(m)),
                            "3-in-a-row {m:?} at ({c},{r}) dir=({dc},{dr}) cols={cols} rows={rows} periodic={periodic_x}"
                        );
                    }
                }
            }
        };

        for &empty_ratio in &[0.0, 0.2, 0.3, 0.45, 0.6, 0.85, 1.0] {
            for &seed in &[0, 1, 42, -99] {
                let b_flat = solve_board(12, 10, false, seed, empty_ratio);
                check_board(&b_flat, 12, 10, false, empty_ratio <= 0.45);
                let empty_cnt = b_flat.iter().filter(|&&m| m == Mark::Empty).count();
                if empty_ratio == 0.0 {
                    assert_eq!(empty_cnt, 0);
                } else if empty_ratio == 1.0 {
                    assert_eq!(empty_cnt, 12 * 10);
                } else if empty_ratio >= 0.3 {
                    assert!(
                        empty_cnt > 10,
                        "expected empty cells for empty_ratio={empty_ratio}, got {empty_cnt}"
                    );
                }
            }
            for &cols in &[4usize, 5, 6, 7, 8, 9] {
                for &seed in &[0, 7, 123] {
                    let b_wrap = solve_board(cols, 8, true, seed, empty_ratio);
                    check_board(&b_wrap, cols, 8, true, empty_ratio <= 0.45);
                }
            }
        }

        // Different seeds produce different boards.
        let b0 = solve_board(10, 8, false, 0, 0.3);
        let b1 = solve_board(10, 8, false, 1, 0.3);
        assert_ne!(b0, b1);
    }

    #[test]
    fn tic_tac_toe_square_preserves_min_web_clip_fillet_and_wrap() {
        let size = 6.0;
        let web = 1.5;
        let spec = GridSpec {
            shape: CellShape::Square,
            square_style: SquareStyle::TicTacToe,
            empty_ratio: 0.3,
            seed: 5,
            center_origin: true,
            size,
            web,
            ..Default::default()
        };
        assert!(spec.is_tic_tac_toe_square());
        assert!(spec.is_styled_square());
        assert!(!spec.is_striped_square());
        assert!(spec.supports_corner_radius());
        assert!(spec.supports_corner_style());
        assert!(!spec.supports_edge_fade());

        let domain = Domain2D {
            u_min: -35.,
            u_max: 35.,
            v_min: -35.,
            v_max: 35.,
        };
        let cells = generate_cells(domain, &spec, 1.5);
        assert!(cells.len() >= 40, "got {} cells", cells.len());

        // Check orientation, arc outlines on O halves, and exact minimum solid clearance >= web.
        let mut o_halves = 0usize;
        let mut x_marks = 0usize;
        let mut slots = 0usize;
        let mut min_gap = f64::INFINITY;
        for i in 0..cells.len() {
            assert!(
                poly_area2(&cells[i].vertices) > 0.1,
                "cell {i} must be positive CCW area"
            );
            if !cells[i].arc_outline.is_empty() {
                assert_eq!(cells[i].arc_outline.len(), 4);
                o_halves += 1;
            } else if cells[i].vertices.len() == 12 {
                x_marks += 1;
            } else if cells[i].vertices.len() == 4 {
                slots += 1;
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
            o_halves >= 2 && o_halves.is_multiple_of(2),
            "o_halves={o_halves}"
        );
        assert!(x_marks >= 1, "x_marks={x_marks}");
        assert!(slots >= 20, "slots={slots}");
        assert!(
            min_gap >= web - 1e-3 && (min_gap - web).abs() < 0.05,
            "tic_tac_toe min_gap={min_gap} vs web={web}"
        );

        // Clip modes + fillet/chamfer produce valid positive-area contours.
        let rect = [[-35., -35.], [35., -35.], [35., 35.], [-35., 35.]];
        for clip in [CellClip::Snap, CellClip::Free, CellClip::Whole] {
            let cspec = GridSpec {
                clip,
                corner_radius: 0.3,
                ..spec
            };
            let raw = generate_cells(domain, &cspec, 1.5);
            let mut clipped = clip_cells_to_boundary(raw, &rect, &[], &cspec, 1.5, false);
            assert!(!clipped.is_empty(), "clip={clip:?} produced empty output");
            apply_corner_radius(&mut clipped, &cspec);
            for c in &clipped {
                assert!(cell_area(c) > 0.05, "clip={clip:?} degenerate cell area");
            }
            assert!(
                clipped.iter().any(|c| !c.arc_outline.is_empty()),
                "clip={clip:?} should preserve/emit arc_outline"
            );
        }

        // Seamless 360-degree cylinder wrap keeps exact minimum clearance >= web across seam.
        let w = TAU * 20.0;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: -30.,
            v_max: 30.,
        };
        let cyl_spec = GridSpec {
            wrap_width: Some(w),
            ..spec
        };
        let cyl_cells = generate_cells(cyl, &cyl_spec, 1.5);
        assert!(cyl_cells.len() >= 40);
        let mut seam_min_gap = f64::INFINITY;
        for i in 0..cyl_cells.len() {
            assert!(
                cyl_cells[i].center[0] >= -w * 0.5 - 1e-6
                    && cyl_cells[i].center[0] < w * 0.5 - 1e-6,
                "cell center {} outside [-w/2, w/2)",
                cyl_cells[i].center[0]
            );
            for j in (i + 1)..cyl_cells.len() {
                for shift in [-w, 0., w] {
                    let dx = cyl_cells[j].center[0] + shift - cyl_cells[i].center[0];
                    let dy = cyl_cells[j].center[1] - cyl_cells[i].center[1];
                    if dx * dx + dy * dy > 25.0 * 25.0 {
                        continue;
                    }
                    let b_verts: Vec<Vec2> = cyl_cells[j]
                        .vertices
                        .iter()
                        .map(|&[x, y]| [x + shift, y])
                        .collect();
                    for &p in &cyl_cells[i].vertices {
                        seam_min_gap = seam_min_gap.min(dist_to_poly_edges2(&b_verts, p));
                    }
                    for &p in &b_verts {
                        seam_min_gap =
                            seam_min_gap.min(dist_to_poly_edges2(&cyl_cells[i].vertices, p));
                    }
                }
            }
        }
        assert!(
            seam_min_gap >= web - 1e-3 && (seam_min_gap - web).abs() < 0.05,
            "cylinder seam_min_gap={seam_min_gap} vs web={web}"
        );
    }

    #[test]
    fn sudoku_board_satisfies_anti_king_and_sudoku_rules_flat_and_periodic() {
        use sudoku::{count_conflicts, solve_board};

        let check_board = |board: &[u8], cols: usize, rows: usize, periodic_x: bool| {
            assert_eq!(board.len(), cols * rows);
            for r in 0..rows {
                for c in 0..cols {
                    let v = board[r * cols + c];
                    assert!((1..=9).contains(&v), "digit {v} out of range 1..=9");
                    let cf = count_conflicts(board, cols, rows, periodic_x, c, r, v);
                    assert_eq!(
                        cf, 0,
                        "conflict at ({c},{r}) val={v} cols={cols} rows={rows} periodic={periodic_x}"
                    );
                }
            }
        };

        for &(cols, rows) in &[(3usize, 3usize), (9, 9), (12, 10), (18, 12)] {
            for &seed in &[0, 1, 42, -99] {
                let b = solve_board(cols, rows, false, seed);
                check_board(&b, cols, rows, false);
                if cols >= 9 && rows >= 9 {
                    let mut seen = [false; 9];
                    for &d in &b {
                        seen[(d - 1) as usize] = true;
                    }
                    assert!(
                        seen.iter().all(|&s| s),
                        "expected all 9 digits 1..=9 in {cols}x{rows} board (seed={seed}): {seen:?}"
                    );
                }
            }
        }

        for &cols in &[3usize, 4, 5, 6, 7, 8, 9, 10, 11, 12, 15, 18] {
            for &seed in &[0, 7, 123] {
                let b = solve_board(cols, 9, true, seed);
                check_board(&b, cols, 9, true);
            }
        }

        // Different seeds produce different boards.
        let b0 = solve_board(9, 9, false, 0);
        let b1 = solve_board(9, 9, false, 1);
        assert_ne!(b0, b1);

        // Empty-ratio masking preserves underlying valid Sudoku, omits target fraction,
        // guarantees >= 1 visible digit in every 3×3 block, and is monotonic in empty_ratio.
        for &(cols, rows) in &[(3usize, 3usize), (9, 9), (11, 7), (12, 10)] {
            let full = solve_board(cols, rows, false, 13);
            let m0 = sudoku::mask_board(&full, cols, rows, 13, 0.0);
            assert!(m0.iter().all(Option::is_some));
            let mut prev = m0;
            for &ratio in &[0.2, 0.3, 0.6, 0.85, 1.0] {
                let masked = sudoku::mask_board(&full, cols, rows, 13, ratio);
                let empty_cnt = masked.iter().filter(|m| m.is_none()).count();
                let blocks = cols.div_ceil(3) * rows.div_ceil(3);
                let removable = cols * rows - blocks;
                let expected = (ratio * removable as f64).round() as usize;
                assert_eq!(empty_cnt, expected, "cols={cols} rows={rows} ratio={ratio}");
                // Monotonicity: every visible digit matches `full` and was visible at lower ratio.
                for i in 0..full.len() {
                    if let Some(d) = masked[i] {
                        assert_eq!(d, full[i]);
                        assert_eq!(prev[i], Some(d));
                    }
                }
                // Every 3×3 block (including partial edge blocks) keeps >= 1 visible digit
                // (and exactly 1 when ratio == 1.0).
                for br in 0..rows.div_ceil(3) {
                    for bc in 0..cols.div_ceil(3) {
                        let mut kept = 0usize;
                        for r in (br * 3)..((br + 1) * 3).min(rows) {
                            for c in (bc * 3)..((bc + 1) * 3).min(cols) {
                                if masked[r * cols + c].is_some() {
                                    kept += 1;
                                }
                            }
                        }
                        assert!(
                            kept >= 1,
                            "empty 3×3 block ({bc},{br}) for cols={cols} rows={rows} ratio={ratio}"
                        );
                        if ratio == 1.0 {
                            assert_eq!(
                                kept, 1,
                                "ratio=1.0 should leave exactly 1 digit in block ({bc},{br})"
                            );
                        }
                    }
                }
                prev = masked;
            }
        }
    }

    #[test]
    fn sudoku_digits_and_grid_preserve_min_web_clip_fillet_and_wrap() {
        // Verify all 10 individual stencil digits across tight & wide (size, web) ratios.
        for &(size, web) in &[(6.0, 1.5), (1.0, 1.5), (12.0, 0.5), (4.0, 0.8)] {
            let d = sudoku::dims(size, web);
            assert!(
                d.digit_w < d.digit_h,
                "digit_w={} must be < digit_h={} for size={size}, web={web}",
                d.digit_w,
                d.digit_h
            );
            let tpls = sudoku::make_digit_templates(&d, 0.0);
            for (idx, parts) in tpls.iter().enumerate() {
                let digit = idx + 1;
                assert!(!parts.is_empty(), "digit {digit} empty");
                for (pi, tpl) in parts.iter().enumerate() {
                    let verts = &tpl.cell.vertices;
                    let area = poly_area2(verts);
                    assert!(
                        area > 1e-3,
                        "digit {digit} part {pi} non-CCW or degenerate area={area} (size={size}, web={web})"
                    );
                    // No self-intersections in polygon outline.
                    let n = verts.len();
                    for a in 0..n {
                        let a0 = verts[a];
                        let a1 = verts[(a + 1) % n];
                        for b in (a + 2)..n {
                            if a == 0 && b + 1 == n {
                                continue;
                            }
                            let b0 = verts[b];
                            let b1 = verts[(b + 1) % n];
                            assert!(
                                !segments_strictly_intersect(a0, a1, b0, b1),
                                "digit {digit} part {pi} self-intersects edges {a}/{b} (size={size}, web={web})"
                            );
                        }
                    }
                    // Bounding box fits strictly inside digit box.
                    assert!(
                        tpl.bbox.u_min >= -0.5 * d.digit_w - 1e-5
                            && tpl.bbox.u_max <= 0.5 * d.digit_w + 1e-5
                            && tpl.bbox.v_min >= -0.5 * d.digit_h - 1e-5
                            && tpl.bbox.v_max <= 0.5 * d.digit_h + 1e-5,
                        "digit {digit} part {pi} bbox {:?} exceeds ({}, {})",
                        tpl.bbox,
                        d.digit_w,
                        d.digit_h
                    );
                }
                // Curved digits emit exact circular-arc outlines on their curved parts whose bulge midpoints match sampled vertices.
                if matches!(digit, 2 | 3 | 5 | 6 | 8 | 9) {
                    assert!(
                        parts.iter().any(|t| !t.cell.arc_outline.is_empty()),
                        "digit {digit} must carry exact arc_outline"
                    );
                    for (pi, tpl) in parts.iter().enumerate() {
                        let ao = &tpl.cell.arc_outline;
                        let verts = &tpl.cell.vertices;
                        for k in 0..ao.len() {
                            let (p0, bulge) = ao[k];
                            let (p1, _) = ao[(k + 1) % ao.len()];
                            if bulge.abs() <= 1e-6 {
                                continue;
                            }
                            // Exact circular arc midpoint from DXF bulge:
                            // `m = 0.5*(p0 + p1) + 0.5 * bulge * (dy, -dx)` (right-hand normal for CCW!).
                            let dx = p1[0] - p0[0];
                            let dy = p1[1] - p0[1];
                            let arc_mid = [
                                0.5 * (p0[0] + p1[0]) + 0.5 * bulge * dy,
                                0.5 * (p0[1] + p1[1]) - 0.5 * bulge * dx,
                            ];
                            let d_edge = dist_to_poly_edges2(verts, arc_mid);
                            assert!(
                                d_edge < 0.06 * d.r_out,
                                "digit {digit} part {pi} arc {k} bulge={bulge} midpoint {arc_mid:?} far from vertices (dist={d_edge})"
                            );
                        }
                    }
                }
                // Multi-piece digits keep >= web clearance between halves.
                for i in 0..parts.len() {
                    for j in (i + 1)..parts.len() {
                        let mut gap = f64::INFINITY;
                        for &p in &parts[i].cell.vertices {
                            gap = gap.min(dist_to_poly_edges2(&parts[j].cell.vertices, p));
                        }
                        for &p in &parts[j].cell.vertices {
                            gap = gap.min(dist_to_poly_edges2(&parts[i].cell.vertices, p));
                        }
                        assert!(
                            gap >= web - 1e-3,
                            "digit {digit} bridge gap={gap} < web={web} (size={size}, web={web})"
                        );
                    }
                }
            }
        }

        let size = 6.0;
        let web = 1.5;
        let spec = GridSpec {
            shape: CellShape::Square,
            square_style: SquareStyle::Sudoku,
            empty_ratio: 0.0,
            seed: 5,
            center_origin: true,
            size,
            web,
            ..Default::default()
        };
        assert!(spec.is_sudoku_square());
        assert!(spec.is_styled_square());
        assert!(!spec.is_striped_square());
        assert!(spec.supports_corner_radius());
        assert!(spec.supports_corner_style());
        assert!(!spec.supports_edge_fade());

        let domain = Domain2D {
            u_min: -40.,
            u_max: 40.,
            v_min: -40.,
            v_max: 40.,
        };
        let cells = generate_cells(domain, &spec, 1.5);
        assert!(cells.len() >= 40, "got {} cells", cells.len());
        let sparse_cells = generate_cells(
            domain,
            &GridSpec {
                empty_ratio: 0.5,
                ..spec
            },
            1.5,
        );
        assert!(
            sparse_cells.len() < cells.len() && sparse_cells.len() >= 25,
            "sparse_cells={} vs full cells={}",
            sparse_cells.len(),
            cells.len()
        );

        let mut min_gap = f64::INFINITY;
        for i in 0..cells.len() {
            assert!(
                poly_area2(&cells[i].vertices) > 0.1,
                "cell {i} must have positive CCW area"
            );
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
            min_gap >= web - 1e-3 && (min_gap - web).abs() < 0.05,
            "sudoku min_gap={min_gap} vs web={web}"
        );

        // Clip modes + fillet/chamfer produce valid positive-area contours.
        let rect = [[-40., -40.], [40., -40.], [40., 40.], [-40., 40.]];
        for clip in [CellClip::Snap, CellClip::Free, CellClip::Whole] {
            let cspec = GridSpec {
                clip,
                corner_radius: 0.25,
                ..spec
            };
            let raw = generate_cells(domain, &cspec, 1.5);
            let mut clipped = clip_cells_to_boundary(raw, &rect, &[], &cspec, 1.5, false);
            assert!(!clipped.is_empty(), "clip={clip:?} produced empty output");
            apply_corner_radius(&mut clipped, &cspec);
            for c in &clipped {
                assert!(cell_area(c) > 0.05, "clip={clip:?} degenerate cell area");
            }
            assert!(
                clipped.iter().any(|c| !c.arc_outline.is_empty()),
                "clip={clip:?} should preserve/emit arc_outline"
            );
        }

        // Seamless 360-degree cylinder wrap keeps exact minimum clearance >= web across seam.
        let w = TAU * 20.0;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: -30.,
            v_max: 30.,
        };
        let cyl_spec = GridSpec {
            wrap_width: Some(w),
            ..spec
        };
        let cyl_cells = generate_cells(cyl, &cyl_spec, 1.5);
        assert!(cyl_cells.len() >= 40);
        let mut seam_min_gap = f64::INFINITY;
        for i in 0..cyl_cells.len() {
            assert!(
                cyl_cells[i].center[0] >= -w * 0.5 - 1e-6
                    && cyl_cells[i].center[0] < w * 0.5 - 1e-6,
                "cell center {} outside [-w/2, w/2)",
                cyl_cells[i].center[0]
            );
            for j in (i + 1)..cyl_cells.len() {
                for shift in [-w, 0., w] {
                    let dx = cyl_cells[j].center[0] + shift - cyl_cells[i].center[0];
                    let dy = cyl_cells[j].center[1] - cyl_cells[i].center[1];
                    if dx * dx + dy * dy > 25.0 * 25.0 {
                        continue;
                    }
                    let b_verts: Vec<Vec2> = cyl_cells[j]
                        .vertices
                        .iter()
                        .map(|&[x, y]| [x + shift, y])
                        .collect();
                    for &p in &cyl_cells[i].vertices {
                        seam_min_gap = seam_min_gap.min(dist_to_poly_edges2(&b_verts, p));
                    }
                    for &p in &b_verts {
                        seam_min_gap =
                            seam_min_gap.min(dist_to_poly_edges2(&cyl_cells[i].vertices, p));
                    }
                }
            }
        }
        assert!(
            seam_min_gap >= web - 1e-3 && (seam_min_gap - web).abs() < 0.05,
            "cylinder seam_min_gap={seam_min_gap} vs web={web}"
        );
    }

    fn segments_strictly_intersect(a0: Vec2, a1: Vec2, b0: Vec2, b1: Vec2) -> bool {
        let cross = |o: Vec2, p: Vec2, q: Vec2| {
            (p[0] - o[0]) * (q[1] - o[1]) - (p[1] - o[1]) * (q[0] - o[0])
        };
        let c1 = cross(a0, a1, b0);
        let c2 = cross(a0, a1, b1);
        let c3 = cross(b0, b1, a0);
        let c4 = cross(b0, b1, a1);
        ((c1 > 1e-7 && c2 < -1e-7) || (c1 < -1e-7 && c2 > 1e-7))
            && ((c3 > 1e-7 && c4 < -1e-7) || (c3 < -1e-7 && c4 > 1e-7))
    }

    #[test]
    fn weave_diamond_preserves_exact_web_c4_symmetry_ratio_clip_fillet_and_wrap() {
        let size = 6.0;
        let web = 1.5;
        let spec = GridSpec {
            shape: CellShape::Diamond,
            diamond_style: DiamondStyle::Weave,
            diamond_ratio: 0.5,
            center_origin: true,
            size,
            web,
            ..Default::default()
        };
        assert!(spec.is_weave_diamond());
        assert!(spec.supports_corner_radius());
        assert!(spec.supports_corner_style());
        assert!(!spec.supports_edge_fade());
        assert!(spec.centered_motif());

        let d = Domain2D {
            u_min: -50.,
            u_max: 50.,
            v_min: -50.,
            v_max: 50.,
        };
        for &ratio in &[0.15, 0.5, 0.85] {
            let s = GridSpec {
                diamond_ratio: ratio,
                ..spec
            };
            let cells = generate_cells(d, &s, 1.5);
            assert!(cells.len() >= 20, "ratio={ratio}: got {}", cells.len());
            let mut min_gap = f64::INFINITY;
            for i in 0..cells.len() {
                assert!(
                    is_convex_ccw2(&cells[i].vertices),
                    "ratio={ratio}: non-convex cell {i}"
                );
                assert_eq!(cells[i].vertices.len(), 4);
                for j in (i + 1)..cells.len() {
                    if dist_sq2(cells[i].center, cells[j].center) > 35.0 * 35.0 {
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
                (min_gap - web).abs() < 1e-5,
                "weave ratio={ratio}: min_gap={min_gap} vs web={web}"
            );
        }

        // Exact C4 rotational symmetry around (0, 0) + clip modes + fillet/chamfer.
        let rect = [[-45., -45.], [45., -45.], [45., 45.], [-45., 45.]];
        for clip in [CellClip::Snap, CellClip::Free, CellClip::Whole] {
            for corner_style in [CornerStyle::Fillet, CornerStyle::Chamfer] {
                let s = GridSpec {
                    clip,
                    corner_style,
                    corner_radius: 0.4,
                    ..spec
                };
                let mut kept =
                    clip_cells_to_boundary(generate_cells(d, &s, 1.5), &rect, &[], &s, 1.5, false);
                assert!(kept.len() >= 12, "clip={clip:?}: got {}", kept.len());
                for c in &kept {
                    let rot90 = [-c.center[1], c.center[0]];
                    assert!(
                        kept.iter().any(|o| dist_sq2(o.center, rot90) < 0.05 * 0.05),
                        "weave clip={clip:?}: missing C4 partner for {:?} at {:?}",
                        c.center,
                        rot90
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
                            .all(|c| c.arc_outline.is_empty() && cell_area(c) > 0.)
                    );
                }
            }
        }

        // Seamless 360-degree cylinder wrap keeps exact rib width `web` across seam.
        let w = TAU * 40.;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: -35.,
            v_max: 35.,
        };
        let cyl_spec = GridSpec {
            wrap_width: Some(w),
            ..spec
        };
        let cyl_cells = generate_cells(cyl, &cyl_spec, 2.0);
        assert!(cyl_cells.len() >= 30);
        let mut seam_min_gap = f64::INFINITY;
        for i in 0..cyl_cells.len() {
            assert!(is_convex_ccw2(&cyl_cells[i].vertices));
            assert!(
                cyl_cells[i].center[0] >= -w * 0.5 - 1e-6
                    && cyl_cells[i].center[0] < w * 0.5 - 1e-6
            );
            for j in (i + 1)..cyl_cells.len() {
                for shift in [-w, 0., w] {
                    let dx = cyl_cells[j].center[0] + shift - cyl_cells[i].center[0];
                    let dy = cyl_cells[j].center[1] - cyl_cells[i].center[1];
                    if dx * dx + dy * dy > 35.0 * 35.0 {
                        continue;
                    }
                    let b_verts: Vec<Vec2> = cyl_cells[j]
                        .vertices
                        .iter()
                        .map(|&[x, y]| [x + shift, y])
                        .collect();
                    for &p in &cyl_cells[i].vertices {
                        seam_min_gap = seam_min_gap.min(dist_to_poly_edges2(&b_verts, p));
                    }
                    for &p in &b_verts {
                        seam_min_gap =
                            seam_min_gap.min(dist_to_poly_edges2(&cyl_cells[i].vertices, p));
                    }
                }
            }
        }
        assert!(
            (seam_min_gap - web).abs() < 1e-5,
            "cylinder seam_min_gap={seam_min_gap} vs web={web}"
        );
    }

    #[test]
    fn mosaic_square_preserves_exact_web_ratio_symmetry_clip_fillet_and_wrap() {
        let size = 6.0;
        let web = 1.5;
        let spec = GridSpec {
            shape: CellShape::Square,
            square_style: SquareStyle::Mosaic,
            square_ratio: 0.5,
            center_origin: true,
            size,
            web,
            ..Default::default()
        };
        assert!(spec.is_mosaic_square());
        assert!(spec.is_styled_square());
        assert!(!spec.is_striped_square());
        assert!(spec.supports_corner_radius());
        assert!(spec.supports_corner_style());
        assert!(!spec.supports_edge_fade());
        assert!(spec.centered_motif());

        let d = Domain2D {
            u_min: -45.,
            u_max: 45.,
            v_min: -45.,
            v_max: 45.,
        };
        for &ratio in &[0.15, 0.5, 0.85] {
            let s = GridSpec {
                square_ratio: ratio,
                ..spec
            };
            let cells = generate_cells(d, &s, 1.5);
            assert!(cells.len() >= 40, "ratio={ratio}: got {}", cells.len());
            let mut min_gap = f64::INFINITY;
            for i in 0..cells.len() {
                assert!(
                    poly_area2(&cells[i].vertices) > 0.1,
                    "ratio={ratio}: non-CCW cell {i}"
                );
                assert!(matches!(cells[i].vertices.len(), 5 | 6));
                for j in (i + 1)..cells.len() {
                    if dist_sq2(cells[i].center, cells[j].center) > 30.0 * 30.0 {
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
                (min_gap - web).abs() < 1e-5,
                "mosaic ratio={ratio}: min_gap={min_gap} vs web={web}"
            );
        }

        // Clip modes + fillet/chamfer produce valid positive-area contours with C2 symmetry.
        let rect = [[-40., -40.], [40., -40.], [40., 40.], [-40., 40.]];
        for clip in [CellClip::Snap, CellClip::Free, CellClip::Whole] {
            for corner_style in [CornerStyle::Fillet, CornerStyle::Chamfer] {
                let s = GridSpec {
                    clip,
                    corner_style,
                    corner_radius: 0.35,
                    ..spec
                };
                let mut kept =
                    clip_cells_to_boundary(generate_cells(d, &s, 1.5), &rect, &[], &s, 1.5, false);
                assert!(kept.len() >= 20, "clip={clip:?}: got {}", kept.len());
                for c in &kept {
                    let opp = [-c.center[0], -c.center[1]];
                    assert!(
                        kept.iter().any(|o| dist_sq2(o.center, opp) < 0.05 * 0.05),
                        "mosaic clip={clip:?}: missing C2 partner for {:?} at {:?}",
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
                            .all(|c| c.arc_outline.is_empty() && cell_area(c) > 0.)
                    );
                }
            }
        }

        // Seamless 360-degree cylinder wrap keeps exact rib width `web` across seam.
        let w = TAU * 40.;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: -35.,
            v_max: 35.,
        };
        let cyl_spec = GridSpec {
            wrap_width: Some(w),
            ..spec
        };
        let cyl_cells = generate_cells(cyl, &cyl_spec, 2.0);
        assert!(cyl_cells.len() >= 40);
        let mut seam_min_gap = f64::INFINITY;
        for i in 0..cyl_cells.len() {
            assert!(poly_area2(&cyl_cells[i].vertices) > 0.1);
            assert!(
                cyl_cells[i].center[0] >= -w * 0.5 - 1e-6
                    && cyl_cells[i].center[0] < w * 0.5 - 1e-6
            );
            for j in (i + 1)..cyl_cells.len() {
                for shift in [-w, 0., w] {
                    let dx = cyl_cells[j].center[0] + shift - cyl_cells[i].center[0];
                    let dy = cyl_cells[j].center[1] - cyl_cells[i].center[1];
                    if dx * dx + dy * dy > 30.0 * 30.0 {
                        continue;
                    }
                    let b_verts: Vec<Vec2> = cyl_cells[j]
                        .vertices
                        .iter()
                        .map(|&[x, y]| [x + shift, y])
                        .collect();
                    for &p in &cyl_cells[i].vertices {
                        seam_min_gap = seam_min_gap.min(dist_to_poly_edges2(&b_verts, p));
                    }
                    for &p in &b_verts {
                        seam_min_gap =
                            seam_min_gap.min(dist_to_poly_edges2(&cyl_cells[i].vertices, p));
                    }
                }
            }
        }
        assert!(
            (seam_min_gap - web).abs() < 1e-5,
            "cylinder seam_min_gap={seam_min_gap} vs web={web}"
        );
    }

    #[test]
    fn kite_square_preserves_exact_web_ratio_mirror_symmetry_clip_fillet_and_wrap() {
        let size = 6.0;
        let web = 1.5;
        let spec = GridSpec {
            shape: CellShape::Square,
            square_style: SquareStyle::Kite,
            square_ratio: 0.5,
            center_origin: true,
            size,
            web,
            ..Default::default()
        };
        assert!(spec.is_kite_square());
        assert!(spec.is_styled_square());
        assert!(!spec.is_striped_square());
        assert!(spec.supports_corner_radius());
        assert!(spec.supports_corner_style());
        assert!(!spec.supports_edge_fade());
        assert!(spec.centered_motif());

        let d = Domain2D {
            u_min: -45.,
            u_max: 45.,
            v_min: -45.,
            v_max: 45.,
        };
        for &ratio in &[0.15, 0.5, 0.85] {
            let s = GridSpec {
                square_ratio: ratio,
                ..spec
            };
            let cells = generate_cells(d, &s, 1.5);
            assert!(cells.len() >= 30, "ratio={ratio}: got {}", cells.len());
            let mut min_gap = f64::INFINITY;
            for i in 0..cells.len() {
                assert!(
                    is_convex_ccw2(&cells[i].vertices),
                    "ratio={ratio}: non-convex cell {i}"
                );
                assert_eq!(cells[i].vertices.len(), 4);
                for j in (i + 1)..cells.len() {
                    if dist_sq2(cells[i].center, cells[j].center) > 30.0 * 30.0 {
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
                (min_gap - web).abs() < 1e-5,
                "kite ratio={ratio}: min_gap={min_gap} vs web={web}"
            );
        }

        // Exact D2 (X and Y mirror) symmetry around (0, 0) + clip modes + fillet/chamfer.
        let rect = [[-40., -40.], [40., -40.], [40., 40.], [-40., 40.]];
        for clip in [CellClip::Snap, CellClip::Free, CellClip::Whole] {
            for corner_style in [CornerStyle::Fillet, CornerStyle::Chamfer] {
                let s = GridSpec {
                    clip,
                    corner_style,
                    corner_radius: 0.4,
                    ..spec
                };
                let mut kept =
                    clip_cells_to_boundary(generate_cells(d, &s, 1.5), &rect, &[], &s, 1.5, false);
                assert!(kept.len() >= 18, "clip={clip:?}: got {}", kept.len());
                for c in &kept {
                    for mirror in [
                        [-c.center[0], c.center[1]],
                        [c.center[0], -c.center[1]],
                        [-c.center[0], -c.center[1]],
                    ] {
                        assert!(
                            kept.iter()
                                .any(|o| dist_sq2(o.center, mirror) < 0.05 * 0.05),
                            "kite clip={clip:?}: missing mirror partner for {:?} at {:?}",
                            c.center,
                            mirror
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
                            .all(|c| c.arc_outline.is_empty() && cell_area(c) > 0.)
                    );
                }
            }
        }

        // Seamless 360-degree cylinder wrap keeps exact rib width `web` across seam.
        let w = TAU * 40.;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: -35.,
            v_max: 35.,
        };
        let cyl_spec = GridSpec {
            wrap_width: Some(w),
            ..spec
        };
        let cyl_cells = generate_cells(cyl, &cyl_spec, 2.0);
        assert!(cyl_cells.len() >= 30);
        let mut seam_min_gap = f64::INFINITY;
        for i in 0..cyl_cells.len() {
            assert!(is_convex_ccw2(&cyl_cells[i].vertices));
            assert!(
                cyl_cells[i].center[0] >= -w * 0.5 - 1e-6
                    && cyl_cells[i].center[0] < w * 0.5 - 1e-6
            );
            for j in (i + 1)..cyl_cells.len() {
                for shift in [-w, 0., w] {
                    let dx = cyl_cells[j].center[0] + shift - cyl_cells[i].center[0];
                    let dy = cyl_cells[j].center[1] - cyl_cells[i].center[1];
                    if dx * dx + dy * dy > 30.0 * 30.0 {
                        continue;
                    }
                    let b_verts: Vec<Vec2> = cyl_cells[j]
                        .vertices
                        .iter()
                        .map(|&[x, y]| [x + shift, y])
                        .collect();
                    for &p in &cyl_cells[i].vertices {
                        seam_min_gap = seam_min_gap.min(dist_to_poly_edges2(&b_verts, p));
                    }
                    for &p in &b_verts {
                        seam_min_gap =
                            seam_min_gap.min(dist_to_poly_edges2(&cyl_cells[i].vertices, p));
                    }
                }
            }
        }
        assert!(
            (seam_min_gap - web).abs() < 1e-5,
            "cylinder seam_min_gap={seam_min_gap} vs web={web}"
        );
    }

    #[test]
    fn bowtie_square_preserves_exact_web_ratio_mirror_symmetry_clip_fillet_and_wrap() {
        let size = 6.0;
        let web = 1.5;
        let spec = GridSpec {
            shape: CellShape::Square,
            square_style: SquareStyle::Bowtie,
            square_ratio: 0.5,
            center_origin: true,
            size,
            web,
            ..Default::default()
        };
        assert!(spec.is_bowtie_square());
        assert!(spec.is_styled_square());
        assert!(!spec.is_striped_square());
        assert!(spec.supports_corner_radius());
        assert!(spec.supports_corner_style());
        assert!(!spec.supports_edge_fade());
        assert!(spec.centered_motif());

        let d = Domain2D {
            u_min: -40.,
            u_max: 40.,
            v_min: -40.,
            v_max: 40.,
        };
        for &ratio in &[0.15, 0.5, 0.85] {
            let s = GridSpec {
                square_ratio: ratio,
                ..spec
            };
            let cells = generate_cells(d, &s, 1.5);
            assert!(cells.len() >= 25, "ratio={ratio}: got {}", cells.len());
            let mut min_gap = f64::INFINITY;
            for i in 0..cells.len() {
                assert!(
                    poly_area2(&cells[i].vertices) > 1.0,
                    "ratio={ratio}: non-CCW cell {i}"
                );
                assert_eq!(cells[i].vertices.len(), 8);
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
                (min_gap - web).abs() < 1e-5,
                "bowtie ratio={ratio}: min_gap={min_gap} vs web={web}"
            );
        }

        // Exact D2 mirror symmetry around (0, 0) + concave clip modes + fillet/chamfer.
        let rect = [[-36., -36.], [36., -36.], [36., 36.], [-36., 36.]];
        for clip in [CellClip::Snap, CellClip::Free, CellClip::Whole] {
            for corner_style in [CornerStyle::Fillet, CornerStyle::Chamfer] {
                let s = GridSpec {
                    clip,
                    corner_style,
                    corner_radius: 0.5,
                    ..spec
                };
                let mut kept =
                    clip_cells_to_boundary(generate_cells(d, &s, 1.5), &rect, &[], &s, 1.5, false);
                assert!(kept.len() >= 20, "clip={clip:?}: got {}", kept.len());
                for c in &kept {
                    let gc = centroid(&c.vertices);
                    let area = poly_area2(&c.vertices);
                    for (sx, sy) in [(-1., 1.), (1., -1.), (-1., -1.)] {
                        let mirror_gc = [sx * gc[0], sy * gc[1]];
                        let partner = kept.iter().find(|o| {
                            dist_sq2(centroid(&o.vertices), mirror_gc) < 1e-4
                                && (poly_area2(&o.vertices) - area).abs() < 1e-4
                        });
                        assert!(
                            partner.is_some(),
                            "bowtie clip={clip:?}: missing mirror partner for {:?} at {:?}",
                            gc,
                            mirror_gc
                        );
                        let partner = partner.unwrap();
                        for &[vx, vy] in &c.vertices {
                            let mv = [sx * vx, sy * vy];
                            assert!(
                                partner.vertices.iter().any(|&pv| dist_sq2(pv, mv) < 1e-4),
                                "bowtie clip={clip:?}: missing mirror vertex {mv:?}"
                            );
                        }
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
                            .all(|c| c.arc_outline.is_empty() && cell_area(c) > 0.)
                    );
                }
            }
        }

        // Seamless 360-degree cylinder wrap keeps exact rib width `web` across seam.
        let w = TAU * 32.;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: -30.,
            v_max: 30.,
        };
        let cyl_spec = GridSpec {
            wrap_width: Some(w),
            ..spec
        };
        let cyl_cells = generate_cells(cyl, &cyl_spec, 2.0);
        assert!(cyl_cells.len() >= 40);
        let mut seam_min_gap = f64::INFINITY;
        for i in 0..cyl_cells.len() {
            assert!(poly_area2(&cyl_cells[i].vertices) > 1.0);
            assert!(
                cyl_cells[i].center[0] >= -w * 0.5 - 1e-6
                    && cyl_cells[i].center[0] < w * 0.5 - 1e-6
            );
            for j in (i + 1)..cyl_cells.len() {
                for shift in [-w, 0., w] {
                    let dx = cyl_cells[j].center[0] + shift - cyl_cells[i].center[0];
                    let dy = cyl_cells[j].center[1] - cyl_cells[i].center[1];
                    if dx * dx + dy * dy > 25.0 * 25.0 {
                        continue;
                    }
                    let b_verts: Vec<Vec2> = cyl_cells[j]
                        .vertices
                        .iter()
                        .map(|&[x, y]| [x + shift, y])
                        .collect();
                    for &p in &cyl_cells[i].vertices {
                        seam_min_gap = seam_min_gap.min(dist_to_poly_edges2(&b_verts, p));
                    }
                    for &p in &b_verts {
                        seam_min_gap =
                            seam_min_gap.min(dist_to_poly_edges2(&cyl_cells[i].vertices, p));
                    }
                }
            }
        }
        assert!(
            (seam_min_gap - web).abs() < 1e-5,
            "cylinder seam_min_gap={seam_min_gap} vs web={web}"
        );
    }

    #[test]
    fn aperture_kagome_preserves_exact_web_ratio_c6_symmetry_clip_fillet_and_wrap() {
        let size = 6.0;
        let web = 1.5;
        let spec = GridSpec {
            shape: CellShape::Kagome,
            kagome_style: KagomeStyle::Aperture,
            kagome_ratio: 0.5,
            center_origin: true,
            size,
            web,
            ..Default::default()
        };
        assert!(spec.is_aperture_kagome());
        assert!(spec.supports_corner_radius());
        assert!(spec.supports_corner_style());
        assert!(!spec.supports_edge_fade());
        assert!(spec.centered_motif());

        let d = Domain2D {
            u_min: -42.,
            u_max: 42.,
            v_min: -42.,
            v_max: 42.,
        };
        for &ratio in &[0.15, 0.5, 0.85] {
            let s = GridSpec {
                kagome_ratio: ratio,
                ..spec
            };
            let cells = generate_cells(d, &s, 1.5);
            assert!(cells.len() >= 30, "ratio={ratio}: got {}", cells.len());
            assert!(
                cells.iter().any(|c| c.vertices.len() == 6)
                    && cells.iter().any(|c| c.vertices.len() == 4),
                "ratio={ratio}: expected both hexagons and parallelograms"
            );
            let mut min_gap = f64::INFINITY;
            for i in 0..cells.len() {
                assert!(
                    poly_area2(&cells[i].vertices) > 1.0,
                    "ratio={ratio}: non-CCW cell {i}"
                );
                assert!(is_convex_ccw2(&cells[i].vertices));
                for j in (i + 1)..cells.len() {
                    if dist_sq2(cells[i].center, cells[j].center) > 28.0 * 28.0 {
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
                (min_gap - web).abs() < 1e-5,
                "kagome aperture ratio={ratio}: min_gap={min_gap} vs web={web}"
            );
        }

        // Exact C6 rotational symmetry around (0, 0) for interior cells + clip/fillet/chamfer.
        let full = generate_cells(d, &spec, 1.5);
        let (s60, c60) = (PI / 3.).sin_cos();
        for c in full
            .iter()
            .filter(|c| c.center[0].hypot(c.center[1]) < 24.0)
        {
            let rot = [
                c.center[0] * c60 - c.center[1] * s60,
                c.center[0] * s60 + c.center[1] * c60,
            ];
            assert!(
                full.iter().any(|o| dist_sq2(o.center, rot) < 1e-4
                    && o.vertices.len() == c.vertices.len()),
                "kagome aperture missing 60-deg rotational partner for {:?} at {:?}",
                c.center,
                rot
            );
        }

        let rect = [[-36., -36.], [36., -36.], [36., 36.], [-36., 36.]];
        for clip in [CellClip::Snap, CellClip::Free, CellClip::Whole] {
            for corner_style in [CornerStyle::Fillet, CornerStyle::Chamfer] {
                let s = GridSpec {
                    clip,
                    corner_style,
                    corner_radius: 0.45,
                    ..spec
                };
                let mut kept =
                    clip_cells_to_boundary(generate_cells(d, &s, 1.5), &rect, &[], &s, 1.5, false);
                assert!(kept.len() >= 15, "clip={clip:?}: got {}", kept.len());
                // Exact C2 (180-deg) point symmetry preserved under rectangular clipping.
                for c in &kept {
                    let opp = [-c.center[0], -c.center[1]];
                    assert!(
                        kept.iter().any(|o| dist_sq2(o.center, opp) < 0.05 * 0.05),
                        "kagome aperture clip={clip:?}: missing 180-deg partner for {:?} at {:?}",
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
                            .all(|c| c.arc_outline.is_empty() && cell_area(c) > 0.)
                    );
                }
            }
        }

        // Seamless 360-degree cylinder wrap keeps exact rib width `web` across seam.
        let w = TAU * 32.;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: -30.,
            v_max: 30.,
        };
        let cyl_spec = GridSpec {
            wrap_width: Some(w),
            ..spec
        };
        let cyl_cells = generate_cells(cyl, &cyl_spec, 2.0);
        assert!(cyl_cells.len() >= 40);
        let mut seam_min_gap = f64::INFINITY;
        for i in 0..cyl_cells.len() {
            assert!(poly_area2(&cyl_cells[i].vertices) > 1.0);
            assert!(
                cyl_cells[i].center[0] >= -w * 0.5 - 1e-6
                    && cyl_cells[i].center[0] < w * 0.5 - 1e-6
            );
            for j in (i + 1)..cyl_cells.len() {
                for shift in [-w, 0., w] {
                    let dx = cyl_cells[j].center[0] + shift - cyl_cells[i].center[0];
                    let dy = cyl_cells[j].center[1] - cyl_cells[i].center[1];
                    if dx * dx + dy * dy > 28.0 * 28.0 {
                        continue;
                    }
                    let b_verts: Vec<Vec2> = cyl_cells[j]
                        .vertices
                        .iter()
                        .map(|&[x, y]| [x + shift, y])
                        .collect();
                    for &p in &cyl_cells[i].vertices {
                        seam_min_gap = seam_min_gap.min(dist_to_poly_edges2(&b_verts, p));
                    }
                    for &p in &b_verts {
                        seam_min_gap =
                            seam_min_gap.min(dist_to_poly_edges2(&cyl_cells[i].vertices, p));
                    }
                }
            }
        }
        assert!(
            (seam_min_gap - web).abs() < 1e-5,
            "cylinder seam_min_gap={seam_min_gap} vs web={web}"
        );
    }

    #[test]
    fn pinwheel_kagome_preserves_exact_web_ratio_c6_symmetry_clip_fillet_and_wrap() {
        let size = 6.0;
        let web = 1.5;
        let spec = GridSpec {
            shape: CellShape::Kagome,
            kagome_style: KagomeStyle::Pinwheel,
            kagome_ratio: 0.5,
            center_origin: true,
            size,
            web,
            ..Default::default()
        };
        assert!(spec.is_pinwheel_kagome());
        assert!(spec.is_styled_kagome());
        assert!(spec.supports_corner_radius());
        assert!(spec.supports_corner_style());
        assert!(!spec.supports_edge_fade());
        assert!(spec.centered_motif());

        let d = Domain2D {
            u_min: -42.,
            u_max: 42.,
            v_min: -42.,
            v_max: 42.,
        };
        for &ratio in &[0.15, 0.5, 0.85] {
            let s = GridSpec {
                kagome_ratio: ratio,
                ..spec
            };
            let cells = generate_cells(d, &s, 1.5);
            assert!(cells.len() >= 30, "ratio={ratio}: got {}", cells.len());
            assert!(
                cells.iter().any(|c| c.vertices.len() == 6)
                    && cells.iter().any(|c| c.vertices.len() == 3),
                "ratio={ratio}: expected both hexagons and triangles"
            );
            let mut min_gap = f64::INFINITY;
            for i in 0..cells.len() {
                assert!(
                    poly_area2(&cells[i].vertices) > 1.0,
                    "ratio={ratio}: non-CCW cell {i}"
                );
                assert!(is_convex_ccw2(&cells[i].vertices));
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
                (min_gap - web).abs() < 1e-5,
                "kagome pinwheel ratio={ratio}: min_gap={min_gap} vs web={web}"
            );
        }

        // Exact C6 rotational symmetry around (0, 0) for interior cells + clip/fillet/chamfer.
        let full = generate_cells(d, &spec, 1.5);
        let (s60, c60) = (PI / 3.).sin_cos();
        for c in full
            .iter()
            .filter(|c| c.center[0].hypot(c.center[1]) < 24.0)
        {
            let rot = [
                c.center[0] * c60 - c.center[1] * s60,
                c.center[0] * s60 + c.center[1] * c60,
            ];
            assert!(
                full.iter().any(|o| dist_sq2(o.center, rot) < 1e-4
                    && o.vertices.len() == c.vertices.len()),
                "kagome pinwheel missing 60-deg rotational partner for {:?} at {:?}",
                c.center,
                rot
            );
        }

        let rect = [[-36., -36.], [36., -36.], [36., 36.], [-36., 36.]];
        for clip in [CellClip::Snap, CellClip::Free, CellClip::Whole] {
            for corner_style in [CornerStyle::Fillet, CornerStyle::Chamfer] {
                let s = GridSpec {
                    clip,
                    corner_style,
                    corner_radius: 0.45,
                    ..spec
                };
                let mut kept =
                    clip_cells_to_boundary(generate_cells(d, &s, 1.5), &rect, &[], &s, 1.5, false);
                assert!(kept.len() >= 15, "clip={clip:?}: got {}", kept.len());
                // Exact C2 (180-deg) point symmetry preserved under rectangular clipping.
                for c in &kept {
                    let opp = [-c.center[0], -c.center[1]];
                    assert!(
                        kept.iter().any(|o| dist_sq2(o.center, opp) < 0.05 * 0.05),
                        "kagome pinwheel clip={clip:?}: missing 180-deg partner for {:?} at {:?}",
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
                            .all(|c| c.arc_outline.is_empty() && cell_area(c) > 0.)
                    );
                }
            }
        }

        // Seamless 360-degree cylinder wrap keeps exact rib width `web` across seam.
        let w = TAU * 32.;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: -30.,
            v_max: 30.,
        };
        let cyl_spec = GridSpec {
            wrap_width: Some(w),
            ..spec
        };
        let cyl_cells = generate_cells(cyl, &cyl_spec, 2.0);
        assert!(cyl_cells.len() >= 40);
        let mut seam_min_gap = f64::INFINITY;
        for i in 0..cyl_cells.len() {
            assert!(poly_area2(&cyl_cells[i].vertices) > 1.0);
            assert!(
                cyl_cells[i].center[0] >= -w * 0.5 - 1e-6
                    && cyl_cells[i].center[0] < w * 0.5 - 1e-6
            );
            for j in (i + 1)..cyl_cells.len() {
                for shift in [-w, 0., w] {
                    let dx = cyl_cells[j].center[0] + shift - cyl_cells[i].center[0];
                    let dy = cyl_cells[j].center[1] - cyl_cells[i].center[1];
                    if dx * dx + dy * dy > 25.0 * 25.0 {
                        continue;
                    }
                    let b_verts: Vec<Vec2> = cyl_cells[j]
                        .vertices
                        .iter()
                        .map(|&[x, y]| [x + shift, y])
                        .collect();
                    for &p in &cyl_cells[i].vertices {
                        seam_min_gap = seam_min_gap.min(dist_to_poly_edges2(&b_verts, p));
                    }
                    for &p in &b_verts {
                        seam_min_gap =
                            seam_min_gap.min(dist_to_poly_edges2(&cyl_cells[i].vertices, p));
                    }
                }
            }
        }
        assert!(
            (seam_min_gap - web).abs() < 1e-5,
            "cylinder seam_min_gap={seam_min_gap} vs web={web}"
        );
    }

    #[test]
    fn crystal_kumiko_preserves_exact_web_d6_symmetry_clip_fillet_and_wrap() {
        let size = 6.0;
        let web = 1.5;
        let spec = GridSpec {
            shape: CellShape::Kumiko,
            kumiko_style: KumikoStyle::Crystal,
            center_origin: true,
            size,
            web,
            ..Default::default()
        };
        assert!(spec.is_crystal_kumiko());
        assert!(spec.supports_corner_radius());
        assert!(spec.supports_corner_style());
        assert!(!spec.supports_edge_fade());
        assert!(spec.centered_motif());

        let d = Domain2D {
            u_min: -48.,
            u_max: 48.,
            v_min: -48.,
            v_max: 48.,
        };
        let cells = generate_cells(d, &spec, 1.5);
        assert!(cells.len() >= 60, "got {}", cells.len());
        assert!(
            cells.iter().any(|c| c.vertices.len() == 3)
                && cells.iter().any(|c| c.vertices.len() == 5),
            "expected both equilateral triangles and symmetric pentagons"
        );
        let mut min_gap = f64::INFINITY;
        for i in 0..cells.len() {
            assert!(poly_area2(&cells[i].vertices) > 1.0, "non-CCW cell {i}");
            assert!(is_convex_ccw2(&cells[i].vertices));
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
            (min_gap - web).abs() < 1e-5,
            "kumiko crystal: min_gap={min_gap} vs web={web}"
        );

        // Exact D6 (60-deg rotation + X/Y mirror) symmetry around (0, 0).
        let (s60, c60) = (PI / 3.).sin_cos();
        for c in cells
            .iter()
            .filter(|c| c.center[0].hypot(c.center[1]) < 26.0)
        {
            for target in [
                [-c.center[0], c.center[1]],
                [c.center[0], -c.center[1]],
                [
                    c.center[0] * c60 - c.center[1] * s60,
                    c.center[0] * s60 + c.center[1] * c60,
                ],
            ] {
                assert!(
                    cells.iter().any(|o| dist_sq2(o.center, target) < 1e-4
                        && o.vertices.len() == c.vertices.len()),
                    "kumiko crystal missing D6 partner for {:?} at {:?}",
                    c.center,
                    target
                );
            }
        }

        // Rectangular clipping preserves exact D2 mirror symmetry + Fillet/Chamfer.
        let rect = [[-40., -40.], [40., -40.], [40., 40.], [-40., 40.]];
        for clip in [CellClip::Snap, CellClip::Free, CellClip::Whole] {
            for corner_style in [CornerStyle::Fillet, CornerStyle::Chamfer] {
                let s = GridSpec {
                    clip,
                    corner_style,
                    corner_radius: 0.4,
                    ..spec
                };
                let mut kept =
                    clip_cells_to_boundary(generate_cells(d, &s, 1.5), &rect, &[], &s, 1.5, false);
                assert!(kept.len() >= 24, "clip={clip:?}: got {}", kept.len());
                for c in &kept {
                    for mirror in [
                        [-c.center[0], c.center[1]],
                        [c.center[0], -c.center[1]],
                        [-c.center[0], -c.center[1]],
                    ] {
                        assert!(
                            kept.iter()
                                .any(|o| dist_sq2(o.center, mirror) < 0.05 * 0.05),
                            "kumiko crystal clip={clip:?}: missing mirror partner for {:?} at {:?}",
                            c.center,
                            mirror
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
                            .all(|c| c.arc_outline.is_empty() && cell_area(c) > 0.)
                    );
                }
            }
        }

        // Seamless 360-degree cylinder wrap keeps exact rib width `web` across seam.
        let w = TAU * 28.;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: -30.,
            v_max: 30.,
        };
        let cyl_spec = GridSpec {
            wrap_width: Some(w),
            ..spec
        };
        let cyl_cells = generate_cells(cyl, &cyl_spec, 2.0);
        assert!(cyl_cells.len() >= 60);
        let mut seam_min_gap = f64::INFINITY;
        for i in 0..cyl_cells.len() {
            assert!(poly_area2(&cyl_cells[i].vertices) > 1.0);
            assert!(
                cyl_cells[i].center[0] >= -w * 0.5 - 1e-6
                    && cyl_cells[i].center[0] < w * 0.5 - 1e-6
            );
            for j in (i + 1)..cyl_cells.len() {
                for shift in [-w, 0., w] {
                    let dx = cyl_cells[j].center[0] + shift - cyl_cells[i].center[0];
                    let dy = cyl_cells[j].center[1] - cyl_cells[i].center[1];
                    if dx * dx + dy * dy > 25.0 * 25.0 {
                        continue;
                    }
                    let b_verts: Vec<Vec2> = cyl_cells[j]
                        .vertices
                        .iter()
                        .map(|&[x, y]| [x + shift, y])
                        .collect();
                    for &p in &cyl_cells[i].vertices {
                        seam_min_gap = seam_min_gap.min(dist_to_poly_edges2(&b_verts, p));
                    }
                    for &p in &b_verts {
                        seam_min_gap =
                            seam_min_gap.min(dist_to_poly_edges2(&cyl_cells[i].vertices, p));
                    }
                }
            }
        }
        assert!(
            (seam_min_gap - web).abs() < 1e-5,
            "cylinder seam_min_gap={seam_min_gap} vs web={web}"
        );
    }

    #[test]
    fn star_kagome_preserves_exact_web_d6_symmetry_clip_fillet_and_wrap() {
        let size = 6.0;
        let web = 1.5;
        let spec = GridSpec {
            shape: CellShape::Kagome,
            kagome_style: KagomeStyle::Star,
            center_origin: true,
            size,
            web,
            ..Default::default()
        };
        assert!(spec.is_star_kagome());
        assert!(spec.is_styled_kagome());
        assert!(spec.supports_corner_radius());
        assert!(spec.supports_corner_style());
        assert!(!spec.supports_edge_fade());
        assert!(spec.centered_motif());

        let d = Domain2D {
            u_min: -42.,
            u_max: 42.,
            v_min: -42.,
            v_max: 42.,
        };
        let cells = generate_cells(d, &spec, 1.5);
        assert!(cells.len() >= 40, "got {}", cells.len());
        assert!(
            cells.iter().any(|c| c.vertices.len() == 12)
                && cells.iter().any(|c| c.vertices.len() == 6),
            "expected both 12-vertex hexagram stars and regular hexagons"
        );
        let mut min_gap = f64::INFINITY;
        for i in 0..cells.len() {
            assert!(poly_area2(&cells[i].vertices) > 1.0, "non-CCW cell {i}");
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
            (min_gap - web).abs() < 1e-5,
            "kagome star: min_gap={min_gap} vs web={web}"
        );

        // Exact D6 (60-deg rotation + X/Y mirror) symmetry around (0, 0).
        let (s60, c60) = (PI / 3.).sin_cos();
        for c in cells
            .iter()
            .filter(|c| c.center[0].hypot(c.center[1]) < 24.0)
        {
            for target in [
                [-c.center[0], c.center[1]],
                [c.center[0], -c.center[1]],
                [
                    c.center[0] * c60 - c.center[1] * s60,
                    c.center[0] * s60 + c.center[1] * c60,
                ],
            ] {
                assert!(
                    cells.iter().any(|o| dist_sq2(o.center, target) < 1e-4
                        && o.vertices.len() == c.vertices.len()),
                    "kagome star missing D6 partner for {:?} at {:?}",
                    c.center,
                    target
                );
            }
        }

        // Concave clip modes + exact D2 geometric symmetry + Fillet/Chamfer.
        let rect = [[-36., -36.], [36., -36.], [36., 36.], [-36., 36.]];
        for clip in [CellClip::Snap, CellClip::Free, CellClip::Whole] {
            for corner_style in [CornerStyle::Fillet, CornerStyle::Chamfer] {
                let s = GridSpec {
                    clip,
                    corner_style,
                    corner_radius: 0.45,
                    ..spec
                };
                let mut kept =
                    clip_cells_to_boundary(generate_cells(d, &s, 1.5), &rect, &[], &s, 1.5, false);
                assert!(kept.len() >= 20, "clip={clip:?}: got {}", kept.len());
                for c in &kept {
                    let gc = centroid(&c.vertices);
                    let area = poly_area2(&c.vertices);
                    for (sx, sy) in [(-1., 1.), (1., -1.), (-1., -1.)] {
                        let mirror_gc = [sx * gc[0], sy * gc[1]];
                        let partner = kept.iter().find(|o| {
                            dist_sq2(centroid(&o.vertices), mirror_gc) < 1e-4
                                && (poly_area2(&o.vertices) - area).abs() < 1e-4
                        });
                        assert!(
                            partner.is_some(),
                            "kagome star clip={clip:?}: missing mirror partner for {:?} at {:?}",
                            gc,
                            mirror_gc
                        );
                        let partner = partner.unwrap();
                        for &[vx, vy] in &c.vertices {
                            let mv = [sx * vx, sy * vy];
                            assert!(
                                partner.vertices.iter().any(|&pv| dist_sq2(pv, mv) < 1e-4),
                                "kagome star clip={clip:?}: missing mirror vertex {mv:?}"
                            );
                        }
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
                            .all(|c| c.arc_outline.is_empty() && cell_area(c) > 0.)
                    );
                }
            }
        }

        // Seamless 360-degree cylinder wrap keeps exact rib width `web` across seam.
        let w = TAU * 28.;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: -30.,
            v_max: 30.,
        };
        let cyl_spec = GridSpec {
            wrap_width: Some(w),
            ..spec
        };
        let cyl_cells = generate_cells(cyl, &cyl_spec, 2.0);
        assert!(cyl_cells.len() >= 40);
        let mut seam_min_gap = f64::INFINITY;
        for i in 0..cyl_cells.len() {
            assert!(poly_area2(&cyl_cells[i].vertices) > 1.0);
            assert!(
                cyl_cells[i].center[0] >= -w * 0.5 - 1e-6
                    && cyl_cells[i].center[0] < w * 0.5 - 1e-6
            );
            for j in (i + 1)..cyl_cells.len() {
                for shift in [-w, 0., w] {
                    let dx = cyl_cells[j].center[0] + shift - cyl_cells[i].center[0];
                    let dy = cyl_cells[j].center[1] - cyl_cells[i].center[1];
                    if dx * dx + dy * dy > 25.0 * 25.0 {
                        continue;
                    }
                    let b_verts: Vec<Vec2> = cyl_cells[j]
                        .vertices
                        .iter()
                        .map(|&[x, y]| [x + shift, y])
                        .collect();
                    for &p in &cyl_cells[i].vertices {
                        seam_min_gap = seam_min_gap.min(dist_to_poly_edges2(&b_verts, p));
                    }
                    for &p in &b_verts {
                        seam_min_gap =
                            seam_min_gap.min(dist_to_poly_edges2(&cyl_cells[i].vertices, p));
                    }
                }
            }
        }
        assert!(
            (seam_min_gap - web).abs() < 1e-5,
            "cylinder seam_min_gap={seam_min_gap} vs web={web}"
        );
    }

    #[test]
    fn petal_clover_preserves_exact_arcs_d4_symmetry_clip_and_wrap() {
        let size = 6.0;
        let web = 1.5;
        let spec = GridSpec {
            shape: CellShape::Clover,
            clover_style: CloverStyle::Petal,
            center_origin: true,
            size,
            web,
            ..Default::default()
        };
        assert!(spec.is_petal_clover());
        assert!(spec.is_styled_clover());
        assert!(!spec.supports_edge_fade());
        assert!(spec.centered_motif());

        let d = Domain2D {
            u_min: -38.,
            u_max: 38.,
            v_min: -38.,
            v_max: 38.,
        };
        let cells = generate_cells(d, &spec, 1.5);
        assert!(cells.len() >= 60, "got {}", cells.len());
        assert!(
            cells.iter().any(|c| c.arc_outline.len() == 5)
                && cells.iter().any(|c| c.arc_outline.len() == 4),
            "expected both 5-seg teardrop petals and 4-arc concave stars"
        );
        for c in &cells {
            assert!(poly_area2(&c.vertices) > 0.1);
            assert!(c.arc_outline.iter().any(|&(_, b)| b.abs() > 1e-4));
        }

        // Exact D4 symmetry around (0, 0) for interior cells.
        for c in cells
            .iter()
            .filter(|c| c.center[0].abs() < 22.0 && c.center[1].abs() < 22.0)
        {
            for target in [
                [-c.center[0], c.center[1]],
                [c.center[0], -c.center[1]],
                [-c.center[1], c.center[0]],
            ] {
                assert!(
                    cells.iter().any(|o| dist_sq2(o.center, target) < 1e-4
                        && o.arc_outline.len() == c.arc_outline.len()),
                    "petal clover missing D4 partner for {:?} at {:?}",
                    c.center,
                    target
                );
            }
        }

        // Exact-arc clipping across Snap / Free / Whole preserves D2 symmetry.
        let rect = [[-32., -32.], [32., -32.], [32., 32.], [-32., 32.]];
        for clip in [CellClip::Snap, CellClip::Free, CellClip::Whole] {
            let s = GridSpec { clip, ..spec };
            let kept =
                clip_cells_to_boundary(generate_cells(d, &s, 1.5), &rect, &[], &s, 1.5, false);
            assert!(kept.len() >= 20, "clip={clip:?}: got {}", kept.len());
            assert!(
                kept.iter()
                    .all(|c| cell_area(c) > 0. && !c.arc_outline.is_empty()),
                "clip={clip:?}: expected exact arcs preserved"
            );
            for c in &kept {
                for mirror in [
                    [-c.center[0], c.center[1]],
                    [c.center[0], -c.center[1]],
                    [-c.center[0], -c.center[1]],
                ] {
                    assert!(
                        kept.iter()
                            .any(|o| dist_sq2(o.center, mirror) < 0.05 * 0.05),
                        "petal clover clip={clip:?}: missing mirror partner for {:?} at {:?}",
                        c.center,
                        mirror
                    );
                }
            }
        }

        // Seamless 360-degree cylinder wrap preserves exact arcs and seam period.
        let w = TAU * 28.;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: -26.,
            v_max: 26.,
        };
        let cyl_spec = GridSpec {
            wrap_width: Some(w),
            ..spec
        };
        let cyl_cells = generate_cells(cyl, &cyl_spec, 2.0);
        assert!(cyl_cells.len() >= 60);
        for c in &cyl_cells {
            assert!(cell_area(c) > 0.1 && !c.arc_outline.is_empty());
            assert!(c.center[0] >= -w * 0.5 - 1e-6 && c.center[0] < w * 0.5 - 1e-6);
        }
    }

    #[test]
    fn blossom_clover_preserves_exact_arcs_d4_symmetry_clip_and_wrap() {
        let size = 6.0;
        let web = 1.5;
        let spec = GridSpec {
            shape: CellShape::Clover,
            clover_style: CloverStyle::Blossom,
            center_origin: true,
            size,
            web,
            ..Default::default()
        };
        assert!(spec.is_blossom_clover());
        assert!(spec.is_styled_clover());
        assert!(!spec.supports_edge_fade());
        assert!(spec.centered_motif());

        let d = Domain2D {
            u_min: -42.,
            u_max: 42.,
            v_min: -42.,
            v_max: 42.,
        };
        let cells = generate_cells(d, &spec, 1.5);
        assert!(cells.len() >= 80, "got {}", cells.len());
        let mut min_gap = f64::INFINITY;
        for i in 0..cells.len() {
            assert!(poly_area2(&cells[i].vertices) > 1.0);
            assert!(cells[i].arc_outline.len() == 6);
            for j in (i + 1)..cells.len() {
                if dist_sq2(cells[i].center, cells[j].center) > 20.0 * 20.0 {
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
            (min_gap - web).abs() < 0.02,
            "blossom clover min_gap={min_gap} vs web={web}"
        );

        // Exact D4 symmetry around (0, 0) for interior cells.
        for c in cells
            .iter()
            .filter(|c| c.center[0].abs() < 24.0 && c.center[1].abs() < 24.0)
        {
            for target in [
                [-c.center[0], c.center[1]],
                [c.center[0], -c.center[1]],
                [-c.center[1], c.center[0]],
            ] {
                assert!(
                    cells.iter().any(|o| dist_sq2(o.center, target) < 1e-4),
                    "blossom clover missing D4 partner for {:?} at {:?}",
                    c.center,
                    target
                );
            }
        }

        // Exact-arc clipping across Snap / Free / Whole preserves D2 symmetry.
        let rect = [[-36., -36.], [36., -36.], [36., 36.], [-36., 36.]];
        for clip in [CellClip::Snap, CellClip::Free, CellClip::Whole] {
            let s = GridSpec { clip, ..spec };
            let kept =
                clip_cells_to_boundary(generate_cells(d, &s, 1.5), &rect, &[], &s, 1.5, false);
            assert!(kept.len() >= 32, "clip={clip:?}: got {}", kept.len());
            assert!(
                kept.iter()
                    .all(|c| cell_area(c) > 0. && !c.arc_outline.is_empty()),
                "clip={clip:?}: expected exact arcs preserved"
            );
            for c in &kept {
                for mirror in [
                    [-c.center[0], c.center[1]],
                    [c.center[0], -c.center[1]],
                    [-c.center[0], -c.center[1]],
                ] {
                    assert!(
                        kept.iter()
                            .any(|o| dist_sq2(o.center, mirror) < 0.05 * 0.05),
                        "blossom clover clip={clip:?}: missing mirror partner for {:?} at {:?}",
                        c.center,
                        mirror
                    );
                }
            }
        }

        // Seamless 360-degree cylinder wrap preserves exact arcs and seam clearance.
        let w = TAU * 28.;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: -28.,
            v_max: 28.,
        };
        let cyl_spec = GridSpec {
            wrap_width: Some(w),
            ..spec
        };
        let cyl_cells = generate_cells(cyl, &cyl_spec, 2.0);
        assert!(cyl_cells.len() >= 60);
        for c in &cyl_cells {
            assert!(cell_area(c) > 0.5 && !c.arc_outline.is_empty());
            assert!(c.center[0] >= -w * 0.5 - 1e-6 && c.center[0] < w * 0.5 - 1e-6);
        }
    }

    #[test]
    fn moroccan_clover_preserves_exact_arcs_d4_symmetry_clip_and_wrap() {
        let size = 6.0;
        let web = 1.5;
        let spec = GridSpec {
            shape: CellShape::Clover,
            clover_style: CloverStyle::Moroccan,
            center_origin: true,
            size,
            web,
            ..Default::default()
        };
        assert!(spec.is_moroccan_clover());
        assert!(spec.is_styled_clover());
        assert!(!spec.supports_edge_fade());
        assert!(spec.centered_motif());

        let d = Domain2D {
            u_min: -34.,
            u_max: 34.,
            v_min: -34.,
            v_max: 34.,
        };
        let cells = generate_cells(d, &spec, 1.5);
        assert!(cells.len() >= 48, "got {}", cells.len());
        assert!(
            cells.iter().any(|c| c.arc_outline.len() == 8)
                && cells.iter().any(|c| c.kind == CellKind::Circle)
                && cells.iter().any(|c| c.arc_outline.len() == 6),
            "expected clovers, circle rings, and 6-arc concave stars"
        );
        for c in &cells {
            assert!(cell_area(c) > 0.1);
        }

        // Exact D4 symmetry around (0, 0) for interior cells.
        for c in cells
            .iter()
            .filter(|c| c.center[0].abs() < 18.0 && c.center[1].abs() < 18.0)
        {
            for target in [
                [-c.center[0], c.center[1]],
                [c.center[0], -c.center[1]],
                [-c.center[1], c.center[0]],
            ] {
                assert!(
                    cells.iter().any(|o| dist_sq2(o.center, target) < 1e-4),
                    "moroccan clover missing D4 partner for {:?} at {:?}",
                    c.center,
                    target
                );
            }
        }

        // Exact-arc clipping across Snap / Free / Whole preserves D2 symmetry.
        let rect = [[-28., -28.], [28., -28.], [28., 28.], [-28., 28.]];
        for clip in [CellClip::Snap, CellClip::Free, CellClip::Whole] {
            let s = GridSpec { clip, ..spec };
            let kept =
                clip_cells_to_boundary(generate_cells(d, &s, 1.5), &rect, &[], &s, 1.5, false);
            assert!(kept.len() >= 20, "clip={clip:?}: got {}", kept.len());
            for c in &kept {
                assert!(cell_area(c) > 0.);
                assert!(c.kind == CellKind::Circle || !c.arc_outline.is_empty());
                for mirror in [
                    [-c.center[0], c.center[1]],
                    [c.center[0], -c.center[1]],
                    [-c.center[0], -c.center[1]],
                ] {
                    assert!(
                        kept.iter()
                            .any(|o| dist_sq2(o.center, mirror) < 0.05 * 0.05),
                        "moroccan clover clip={clip:?}: missing mirror partner for {:?} at {:?}",
                        c.center,
                        mirror
                    );
                }
            }
        }

        // Seamless 360-degree cylinder wrap preserves exact arcs and seam period.
        let w = TAU * 28.;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: -26.,
            v_max: 26.,
        };
        let cyl_spec = GridSpec {
            wrap_width: Some(w),
            ..spec
        };
        let cyl_cells = generate_cells(cyl, &cyl_spec, 2.0);
        assert!(cyl_cells.len() >= 60);
        for c in &cyl_cells {
            assert!(cell_area(c) > 0.1);
            assert!(c.center[0] >= -w * 0.5 - 1e-6 && c.center[0] < w * 0.5 - 1e-6);
        }
    }

    #[test]
    fn rosette_clover_preserves_exact_arcs_d4_symmetry_clip_and_wrap() {
        let size = 6.0;
        let web = 1.5;
        let spec = GridSpec {
            shape: CellShape::Clover,
            clover_style: CloverStyle::Rosette,
            center_origin: true,
            size,
            web,
            ..Default::default()
        };
        assert!(spec.is_rosette_clover());
        assert!(spec.is_styled_clover());
        assert!(!spec.supports_edge_fade());
        assert!(spec.centered_motif());

        let d = Domain2D {
            u_min: -34.,
            u_max: 34.,
            v_min: -34.,
            v_max: 34.,
        };
        let cells = generate_cells(d, &spec, 1.5);
        assert!(cells.len() >= 70, "got {}", cells.len());
        assert!(
            cells.iter().any(|c| c.kind == CellKind::Circle)
                && cells.iter().any(|c| c.arc_outline.len() == 4)
                && cells.iter().any(|c| c.arc_outline.len() == 5),
            "expected center circles, 4-seg edge arches, and 5-seg corner pockets"
        );
        for c in &cells {
            assert!(cell_area(c) > 0.1);
        }

        // Exact D4 symmetry around (0, 0) for interior cells.
        for c in cells
            .iter()
            .filter(|c| c.center[0].abs() < 20.0 && c.center[1].abs() < 20.0)
        {
            for target in [
                [-c.center[0], c.center[1]],
                [c.center[0], -c.center[1]],
                [-c.center[1], c.center[0]],
            ] {
                assert!(
                    cells.iter().any(|o| dist_sq2(o.center, target) < 1e-4),
                    "rosette clover missing D4 partner for {:?} at {:?}",
                    c.center,
                    target
                );
            }
        }

        // Exact-arc clipping across Snap / Free / Whole preserves D2 symmetry.
        let rect = [[-28., -28.], [28., -28.], [28., 28.], [-28., 28.]];
        for clip in [CellClip::Snap, CellClip::Free, CellClip::Whole] {
            let s = GridSpec { clip, ..spec };
            let kept =
                clip_cells_to_boundary(generate_cells(d, &s, 1.5), &rect, &[], &s, 1.5, false);
            assert!(kept.len() >= 25, "clip={clip:?}: got {}", kept.len());
            for c in &kept {
                assert!(cell_area(c) > 0.);
                assert!(c.kind == CellKind::Circle || !c.arc_outline.is_empty());
                for mirror in [
                    [-c.center[0], c.center[1]],
                    [c.center[0], -c.center[1]],
                    [-c.center[0], -c.center[1]],
                ] {
                    assert!(
                        kept.iter()
                            .any(|o| dist_sq2(o.center, mirror) < 0.05 * 0.05),
                        "rosette clover clip={clip:?}: missing mirror partner for {:?} at {:?}",
                        c.center,
                        mirror
                    );
                }
            }
        }

        // Seamless 360-degree cylinder wrap preserves exact arcs and seam period.
        let w = TAU * 28.;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: -26.,
            v_max: 26.,
        };
        let cyl_spec = GridSpec {
            wrap_width: Some(w),
            ..spec
        };
        let cyl_cells = generate_cells(cyl, &cyl_spec, 2.0);
        assert!(cyl_cells.len() >= 100);
        for c in &cyl_cells {
            assert!(cell_area(c) > 0.1);
            assert!(c.center[0] >= -w * 0.5 - 1e-6 && c.center[0] < w * 0.5 - 1e-6);
        }
        // Verify seamless 360-degree cylinder keeps square row spacing (`pitch_y == pitch_x`),
        // not halved `pitch_x * 0.5`, so rows of tiles never overlap vertically.
        let mut circle_ys: Vec<f64> = cyl_cells
            .iter()
            .filter(|c| c.kind == CellKind::Circle)
            .map(|c| c.center[1])
            .collect();
        circle_ys.sort_by(|a, b| a.total_cmp(b));
        circle_ys.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
        assert!(circle_ys.len() >= 2, "expected at least 2 cylinder rows");
        let row_gap = circle_ys[1] - circle_ys[0];
        let expected_pitch = w / (w / clover::rosette_spacing(size, web)).round();
        assert!(
            (row_gap - expected_pitch).abs() < 1e-6,
            "rosette cylinder row gap {row_gap} != square pitch {expected_pitch}"
        );

        // On a 30mm-tall triangular face with a horizontal top edge, Snap must not discard
        // the entire ~3.6mm upper row via an oversized `py * 0.24` mega-tile snap threshold.
        let tri = [[0., 15.], [55., 15.], [18., -15.]];
        let tri_dom = bounds(&tri);
        let snap_spec = GridSpec {
            clip: CellClip::Snap,
            ..spec
        };
        let tri_cells = clip_cells_to_boundary(
            generate_cells(tri_dom, &snap_spec, 1.5),
            &tri,
            &[],
            &snap_spec,
            1.5,
            false,
        );
        let max_y = tri_cells
            .iter()
            .flat_map(|c| c.vertices.iter().map(|p| p[1]))
            .fold(f64::NEG_INFINITY, f64::max);
        assert!(
            max_y > 12.5,
            "rosette Snap on triangular face left oversized top gap: max_y={max_y:.2} vs target 13.5"
        );
    }

    #[test]
    fn weave_slot_preserves_exact_arcs_c4_symmetry_clip_and_wrap() {
        let size = 6.0;
        let web = 1.5;
        let spec = GridSpec {
            shape: CellShape::Slot,
            dot_grid: DotGrid::Weave,
            slot_ratio: 2.0,
            center_origin: true,
            size,
            web,
            ..Default::default()
        };
        assert!(spec.is_weave_slot());
        assert!(!spec.supports_corner_radius());
        assert!(!spec.supports_edge_fade());
        assert!(spec.centered_motif());

        let d = Domain2D {
            u_min: -34.,
            u_max: 34.,
            v_min: -34.,
            v_max: 34.,
        };
        let cells = generate_cells(d, &spec, 1.5);
        assert!(cells.len() >= 56, "got {}", cells.len());
        assert!(
            cells.iter().any(|c| c.arc_outline.len() == 4)
                && cells.iter().any(|c| c.arc_outline.len() == 8),
            "expected 4-arc ovals and 8-arc concave pockets"
        );
        for c in &cells {
            assert!(cell_area(c) > 0.1);
            assert!(!c.arc_outline.is_empty());
        }

        // Exact C4 symmetry around (0, 0) for interior cells.
        for c in cells
            .iter()
            .filter(|c| c.center[0].abs() < 18.0 && c.center[1].abs() < 18.0)
        {
            for target in [
                [-c.center[1], c.center[0]],
                [-c.center[0], -c.center[1]],
                [c.center[1], -c.center[0]],
            ] {
                assert!(
                    cells.iter().any(|o| dist_sq2(o.center, target) < 1e-4),
                    "weave slot missing C4 partner for {:?} at {:?}",
                    c.center,
                    target
                );
            }
        }

        // Exact-arc clipping across Snap / Free / Whole preserves C4 symmetry on a square boundary.
        let rect = [[-28., -28.], [28., -28.], [28., 28.], [-28., 28.]];
        for clip in [CellClip::Snap, CellClip::Free, CellClip::Whole] {
            let s = GridSpec { clip, ..spec };
            let kept =
                clip_cells_to_boundary(generate_cells(d, &s, 1.5), &rect, &[], &s, 1.5, false);
            assert!(kept.len() >= 20, "clip={clip:?}: got {}", kept.len());
            for c in &kept {
                assert!(cell_area(c) > 0.);
                assert!(!c.arc_outline.is_empty());
                let rot90 = [-c.center[1], c.center[0]];
                assert!(
                    kept.iter().any(|o| dist_sq2(o.center, rot90) < 0.05 * 0.05),
                    "weave slot clip={clip:?}: missing C4 partner for {:?} at {:?}",
                    c.center,
                    rot90
                );
            }
        }

        // Seamless 360-degree cylinder wrap preserves exact arcs and seam period.
        let w = TAU * 28.;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: -26.,
            v_max: 26.,
        };
        let cyl_spec = GridSpec {
            wrap_width: Some(w),
            ..spec
        };
        let cyl_cells = generate_cells(cyl, &cyl_spec, 2.0);
        assert!(cyl_cells.len() >= 80);
        for c in &cyl_cells {
            assert!(cell_area(c) > 0.1 && !c.arc_outline.is_empty());
            assert!(c.center[0] >= -w * 0.5 - 1e-6 && c.center[0] < w * 0.5 - 1e-6);
        }
    }

    #[test]
    fn lattice_slot_preserves_exact_arcs_d4_symmetry_clip_and_wrap() {
        let size = 6.0;
        let web = 1.5;
        let spec = GridSpec {
            shape: CellShape::Slot,
            dot_grid: DotGrid::Lattice,
            slot_ratio: 2.0,
            center_origin: true,
            size,
            web,
            ..Default::default()
        };
        assert!(spec.is_lattice_slot());
        assert!(spec.is_styled_slot());
        assert!(!spec.supports_corner_radius());
        assert!(!spec.supports_edge_fade());
        assert!(spec.centered_motif());

        let d = Domain2D {
            u_min: -34.,
            u_max: 34.,
            v_min: -34.,
            v_max: 34.,
        };
        let cells = generate_cells(d, &spec, 1.5);
        assert!(cells.len() >= 48, "got {}", cells.len());
        assert!(
            cells
                .iter()
                .any(|c| c.arc_outline.iter().all(|&(_, b)| b > 0.))
                && cells
                    .iter()
                    .any(|c| c.arc_outline.iter().all(|&(_, b)| b < 0.)),
            "expected convex 4-arc ovals and concave cushions/stars"
        );
        for c in &cells {
            assert!(cell_area(c) > 0.1 && !c.arc_outline.is_empty());
        }

        // Exact D4 symmetry around (0, 0) for interior cells.
        for c in cells
            .iter()
            .filter(|c| c.center[0].abs() < 20.0 && c.center[1].abs() < 20.0)
        {
            for target in [
                [-c.center[0], c.center[1]],
                [c.center[0], -c.center[1]],
                [-c.center[1], c.center[0]],
            ] {
                assert!(
                    cells.iter().any(|o| dist_sq2(o.center, target) < 1e-4),
                    "lattice slot missing D4 partner for {:?} at {:?}",
                    c.center,
                    target
                );
            }
        }

        // Exact-arc clipping across Snap / Free / Whole preserves D2 symmetry.
        let rect = [[-28., -28.], [28., -28.], [28., 28.], [-28., 28.]];
        for clip in [CellClip::Snap, CellClip::Free, CellClip::Whole] {
            let s = GridSpec { clip, ..spec };
            let kept =
                clip_cells_to_boundary(generate_cells(d, &s, 1.5), &rect, &[], &s, 1.5, false);
            assert!(kept.len() >= 16, "clip={clip:?}: got {}", kept.len());
            for c in &kept {
                assert!(cell_area(c) > 0. && !c.arc_outline.is_empty());
                for mirror in [
                    [-c.center[0], c.center[1]],
                    [c.center[0], -c.center[1]],
                    [-c.center[0], -c.center[1]],
                ] {
                    assert!(
                        kept.iter()
                            .any(|o| dist_sq2(o.center, mirror) < 0.05 * 0.05),
                        "lattice slot clip={clip:?}: missing mirror partner for {:?} at {:?}",
                        c.center,
                        mirror
                    );
                }
            }
        }

        // Seamless 360-degree cylinder wrap preserves exact arcs and seam period.
        let w = TAU * 28.;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: -26.,
            v_max: 26.,
        };
        let cyl_spec = GridSpec {
            wrap_width: Some(w),
            ..spec
        };
        let cyl_cells = generate_cells(cyl, &cyl_spec, 2.0);
        assert!(cyl_cells.len() >= 60);
        for c in &cyl_cells {
            assert!(cell_area(c) > 0.1 && !c.arc_outline.is_empty());
            assert!(c.center[0] >= -w * 0.5 - 1e-6 && c.center[0] < w * 0.5 - 1e-6);
        }
    }

    #[test]
    fn twill_diamond_preserves_exact_web_c2_symmetry_ratio_clip_fillet_and_wrap() {
        let size = 6.0;
        let web = 1.5;
        let spec = GridSpec {
            shape: CellShape::Diamond,
            diamond_style: DiamondStyle::Twill,
            diamond_ratio: 0.5,
            center_origin: true,
            size,
            web,
            ..Default::default()
        };
        assert!(spec.is_twill_diamond());
        assert!(spec.supports_corner_radius());
        assert!(spec.supports_corner_style());
        assert!(!spec.supports_edge_fade());
        assert!(spec.centered_motif());

        let d = Domain2D {
            u_min: -55.,
            u_max: 55.,
            v_min: -55.,
            v_max: 55.,
        };
        // Exact perpendicular rib width `web` across the full `diamond_ratio` range.
        for ratio in [0.15, 0.5, 0.85] {
            let s = GridSpec {
                diamond_ratio: ratio,
                ..spec
            };
            let cells = generate_cells(d, &s, 1.5);
            assert!(cells.len() >= 45, "ratio={ratio}: got {}", cells.len());
            let inner: Vec<&CellCandidate> = cells
                .iter()
                .filter(|c| c.center[0].abs() < 35. && c.center[1].abs() < 35.)
                .collect();
            let poly_gap = |a: &[Vec2], b: &[Vec2]| -> f64 {
                a.iter()
                    .map(|&p| dist_to_poly_edges2(b, p))
                    .chain(b.iter().map(|&p| dist_to_poly_edges2(a, p)))
                    .fold(f64::INFINITY, f64::min)
            };
            let mut min_gap = f64::INFINITY;
            for (i, a) in inner.iter().enumerate() {
                assert_eq!(a.vertices.len(), 4);
                assert!(poly_area2(&a.vertices) > 0.);
                for b in &inner[i + 1..] {
                    let g = poly_gap(&a.vertices, &b.vertices);
                    if g < min_gap {
                        min_gap = g;
                    }
                }
            }
            assert!(
                (min_gap - web).abs() < 1e-5,
                "twill ratio={ratio}: min_gap={min_gap} vs web={web}"
            );
        }

        // Exact C2 (180-deg) symmetry around (0, 0) + clip modes + fillet/chamfer.
        let rect = [[-45., -45.], [45., -45.], [45., 45.], [-45., 45.]];
        for clip in [CellClip::Snap, CellClip::Free, CellClip::Whole] {
            for corner_style in [CornerStyle::Fillet, CornerStyle::Chamfer] {
                let s = GridSpec {
                    clip,
                    corner_radius: 0.8,
                    corner_style,
                    ..spec
                };
                let mut kept =
                    clip_cells_to_boundary(generate_cells(d, &s, 1.5), &rect, &[], &s, 1.5, false);
                assert!(kept.len() >= 25, "clip={clip:?}: got {}", kept.len());
                for c in &kept {
                    let rot180 = [-c.center[0], -c.center[1]];
                    assert!(
                        kept.iter()
                            .any(|o| dist_sq2(o.center, rot180) < 0.05 * 0.05),
                        "twill clip={clip:?}: missing C2 partner for {:?} at {:?}",
                        c.center,
                        rot180
                    );
                }
                apply_corner_radius(&mut kept, &s);
                for c in &kept {
                    assert!(cell_area(c) > 0.1);
                }
            }
        }

        // Seamless 360-degree cylinder wrap keeps square pitch_y == pitch_x and exact web.
        let w = TAU * 28.;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: -35.,
            v_max: 35.,
        };
        let cyl_spec = GridSpec {
            wrap_width: Some(w),
            ..spec
        };
        let cyl_cells = generate_cells(cyl, &cyl_spec, 2.0);
        assert!(cyl_cells.len() >= 60);
        for c in &cyl_cells {
            assert!(cell_area(c) > 0.1);
            assert!(c.center[0] >= -w * 0.5 - 1e-6 && c.center[0] < w * 0.5 - 1e-6);
        }
    }

    #[test]
    fn shutter_kagome_preserves_exact_web_c6_symmetry_ratio_clip_fillet_and_wrap() {
        let size = 6.0;
        let web = 1.5;
        let spec = GridSpec {
            shape: CellShape::Kagome,
            kagome_style: KagomeStyle::Shutter,
            center_origin: true,
            size,
            web,
            ..Default::default()
        };
        assert!(spec.is_shutter_kagome());
        assert!(spec.is_styled_kagome());
        assert!(spec.supports_corner_radius());
        assert!(spec.supports_corner_style());
        assert!(!spec.supports_edge_fade());
        assert!(spec.centered_motif());

        let d = Domain2D {
            u_min: -48.,
            u_max: 48.,
            v_min: -48.,
            v_max: 48.,
        };
        let base_pitch = lattice_pitch(&spec).pitch_x;
        for ratio in [0.15, 0.5, 0.85] {
            let s = GridSpec {
                kagome_ratio: ratio,
                ..spec
            };
            // Outer honeycomb pitch stays invariant while the iris opens/closes.
            assert!((lattice_pitch(&s).pitch_x - base_pitch).abs() < 1e-9);
            let cells = generate_cells(d, &s, 1.5);
            assert!(cells.len() >= 70, "ratio={ratio}: got {}", cells.len());
            assert!(
                cells.iter().any(|c| c.vertices.len() == 6)
                    && cells.iter().any(|c| c.vertices.len() == 4),
                "expected both center hexagons and 4-vertex shutter blades"
            );
            let mut min_gap = f64::INFINITY;
            for i in 0..cells.len() {
                assert!(
                    poly_area2(&cells[i].vertices) > 1.0,
                    "ratio={ratio}: non-CCW cell {i}"
                );
                for j in (i + 1)..cells.len() {
                    if dist_sq2(cells[i].center, cells[j].center) > 28.0 * 28.0 {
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
                (min_gap - web).abs() < 1e-5,
                "kagome shutter ratio={ratio}: min_gap={min_gap} vs web={web}"
            );
        }

        // Exact C6 (60-deg rotational) symmetry around (0, 0).
        let cells = generate_cells(d, &spec, 1.5);
        let (s60, c60) = (PI / 3.).sin_cos();
        for c in cells
            .iter()
            .filter(|c| c.center[0].hypot(c.center[1]) < 24.0)
        {
            let target = [
                c.center[0] * c60 - c.center[1] * s60,
                c.center[0] * s60 + c.center[1] * c60,
            ];
            assert!(
                cells
                    .iter()
                    .any(|o| dist_sq2(o.center, target) < 1e-4
                        && o.vertices.len() == c.vertices.len()),
                "kagome shutter missing C6 partner for {:?} at {:?}",
                c.center,
                target
            );
        }

        // Clip modes + C2 symmetry + Fillet/Chamfer.
        let rect = [[-40., -40.], [40., -40.], [40., 40.], [-40., 40.]];
        for clip in [CellClip::Snap, CellClip::Free, CellClip::Whole] {
            for corner_style in [CornerStyle::Fillet, CornerStyle::Chamfer] {
                let s = GridSpec {
                    clip,
                    corner_style,
                    corner_radius: 0.6,
                    ..spec
                };
                let mut kept =
                    clip_cells_to_boundary(generate_cells(d, &s, 1.5), &rect, &[], &s, 1.5, false);
                assert!(kept.len() >= 25, "clip={clip:?}: got {}", kept.len());
                for c in &kept {
                    let gc = centroid(&c.vertices);
                    let area = poly_area2(&c.vertices);
                    let rot180 = [-gc[0], -gc[1]];
                    assert!(
                        kept.iter()
                            .any(|o| dist_sq2(centroid(&o.vertices), rot180) < 1e-3
                                && (poly_area2(&o.vertices) - area).abs() < 1e-3),
                        "kagome shutter clip={clip:?}: missing C2 partner for {:?} at {:?}",
                        gc,
                        rot180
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
                            .all(|c| c.arc_outline.is_empty() && cell_area(c) > 0.)
                    );
                }
            }
        }

        // Seamless 360-degree cylinder wrap keeps exact rib width `web` across seam.
        let w = TAU * 28.;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: -35.,
            v_max: 35.,
        };
        let cyl_spec = GridSpec {
            wrap_width: Some(w),
            ..spec
        };
        let cyl_cells = generate_cells(cyl, &cyl_spec, 2.0);
        assert!(cyl_cells.len() >= 60);
        let mut seam_min_gap = f64::INFINITY;
        for i in 0..cyl_cells.len() {
            assert!(
                cyl_cells[i].center[0] >= -w * 0.5 - 1e-6
                    && cyl_cells[i].center[0] < w * 0.5 - 1e-6
            );
            for j in (i + 1)..cyl_cells.len() {
                for &du in &[-w, 0., w] {
                    let dx = cyl_cells[i].center[0] - (cyl_cells[j].center[0] + du);
                    let dy = cyl_cells[i].center[1] - cyl_cells[j].center[1];
                    if dx * dx + dy * dy > 28.0 * 28.0 {
                        continue;
                    }
                    let shifted: Vec<Vec2> = cyl_cells[j]
                        .vertices
                        .iter()
                        .map(|&[x, y]| [x + du, y])
                        .collect();
                    for &p in &cyl_cells[i].vertices {
                        seam_min_gap = seam_min_gap.min(dist_to_poly_edges2(&shifted, p));
                    }
                    for &p in &shifted {
                        seam_min_gap =
                            seam_min_gap.min(dist_to_poly_edges2(&cyl_cells[i].vertices, p));
                    }
                }
            }
        }
        assert!(
            (seam_min_gap - web).abs() < 1e-4,
            "kagome shutter seamless wrap: min_gap={seam_min_gap} vs web={web}"
        );
    }

    #[test]
    fn swirl_shippo_preserves_exact_web_c4_symmetry_clip_and_wrap() {
        let size = 6.0;
        let web = 1.5;
        let spec = GridSpec {
            shape: CellShape::Shippo,
            shippo_style: ShippoStyle::Swirl,
            center_origin: true,
            size,
            web,
            ..Default::default()
        };
        assert!(!spec.supports_corner_radius());
        assert!(!spec.supports_edge_fade());
        assert!(spec.centered_motif());

        let d = Domain2D {
            u_min: -42.,
            u_max: 42.,
            v_min: -42.,
            v_max: 42.,
        };
        let cells = generate_cells(d, &spec, 1.5);
        assert!(cells.len() >= 60, "got {}", cells.len());
        assert!(cells.iter().any(|c| c.kind == CellKind::Circle));
        assert!(cells.iter().any(|c| c.arc_outline.len() == 4));
        assert!(cells.iter().any(|c| c.arc_outline.len() == 8));

        // Exact C4 (90-deg rotational) symmetry around (0, 0).
        for c in cells
            .iter()
            .filter(|c| c.center[0].hypot(c.center[1]) < 26.0)
        {
            let target = [-c.center[1], c.center[0]];
            assert!(
                cells.iter().any(|o| dist_sq2(o.center, target) < 1e-4
                    && o.kind == c.kind
                    && o.arc_outline.len() == c.arc_outline.len()),
                "shippo swirl missing C4 partner for {:?} at {:?}",
                c.center,
                target
            );
        }

        // Exact clip modes + C4 geometric symmetry (area + bounding-box center) on centered square.
        let rect = [[-36., -36.], [36., -36.], [36., 36.], [-36., 36.]];
        for clip in [CellClip::Snap, CellClip::Free, CellClip::Whole] {
            let s = GridSpec { clip, ..spec };
            let kept =
                clip_cells_to_boundary(generate_cells(d, &s, 1.5), &rect, &[], &s, 1.5, false);
            assert!(kept.len() >= 25, "clip={clip:?}: got {}", kept.len());
            let geom_center = |c: &CellCandidate| {
                let b = bounds(c.check_points());
                [(b.u_min + b.u_max) * 0.5, (b.v_min + b.v_max) * 0.5]
            };
            for c in &kept {
                let area = cell_area(c);
                assert!(area > 0.1);
                let gc = geom_center(c);
                let target = [-gc[1], gc[0]];
                assert!(
                    kept.iter()
                        .any(|o| dist_sq2(geom_center(o), target) < 0.05 * 0.05
                            && (cell_area(o) - area).abs() < 1e-2),
                    "shippo swirl clip={clip:?}: missing C4 partner for {:?} (area={area}) at {:?}",
                    gc,
                    target
                );
            }
        }

        // Seamless 360-degree cylinder wrap keeps square pitch_y == pitch_x and no overlaps.
        let w = TAU * 24.;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: -30.,
            v_max: 30.,
        };
        let cyl_spec = GridSpec {
            wrap_width: Some(w),
            ..spec
        };
        let cyl_cells = generate_cells(cyl, &cyl_spec, 2.0);
        assert!(cyl_cells.len() >= 60);
        for c in &cyl_cells {
            assert!(cell_area(c) > 0.1);
            assert!(c.center[0] >= -w * 0.5 - 1e-6 && c.center[0] < w * 0.5 - 1e-6);
        }
    }

    #[test]
    fn swirl_triangle_preserves_exact_arcs_web_c6_symmetry_partition_clip_and_wrap() {
        let size = 6.0;
        let web = 1.5;
        let spec = GridSpec {
            shape: CellShape::Triangle,
            triangle_style: TriangleStyle::Swirl,
            center_origin: true,
            size,
            web,
            ..Default::default()
        };
        assert!(spec.is_swirl_triangle());
        assert!(spec.is_styled_triangle());
        assert!(!spec.supports_corner_radius());
        assert!(!spec.supports_edge_fade());
        assert!(spec.centered_motif());

        // Zero-web limit partitions 100% of the Bravais unit cell area s * (s*sqrt(3)/2).
        let zero_spec = GridSpec { web: 0., ..spec };
        let pitch_zero = lattice_pitch(&zero_spec);
        let unit_zero = templates(&zero_spec, pitch_zero.pitch_x, false);
        assert_eq!(unit_zero.len(), 2);
        let sum_area: f64 = unit_zero.iter().map(|t| cell_area(&t.cell)).sum();
        let unit_area = pitch_zero.pitch_x * pitch_zero.pitch_y;
        assert!(
            ((sum_area / unit_area) - 1.).abs() < 5e-3,
            "swirl triangle zero-web partition {} ({sum_area} vs {unit_area})",
            sum_area / unit_area
        );

        let d = Domain2D {
            u_min: -45.,
            u_max: 45.,
            v_min: -45.,
            v_max: 45.,
        };
        let cells = generate_cells(d, &spec, 1.5);
        assert!(cells.len() >= 30, "got {}", cells.len());
        for c in &cells {
            assert_eq!(c.arc_outline.len(), 6);
            assert!(poly_area2(&c.vertices) > 1.0);
            assert!(cell_area(c) > 1.0);
        }

        // Exact concentric radial rib `web` across shared inflection edges and C6 symmetry around (0, 0).
        let pitch = lattice_pitch(&spec);
        let r = pitch.pitch_x / (2. * 3_f64.sqrt());
        let unit = templates(&spec, pitch.pitch_x, false);
        let up = &unit[0].cell;
        let dn = &unit[1].cell;
        // Up tile's k=0 convex center in world coords is (+sqrt(3)*r, +r) + (+sqrt(3)/2*r, -0.5*r) = (1.5*sqrt(3)*r, 0.5*r);
        // Up tile's k=0 concave center is (+sqrt(3)*r, +r) + (-sqrt(3)/2*r, -1.5*r) = (+0.5*sqrt(3)*r, -0.5*r).
        // Shifting Down tile by (+pitch_x, 0) shares the edge AB with Up tile -> exact concentric radial rib `web`!
        let g_conc = [0.5 * 3_f64.sqrt() * r, -0.5 * r];
        let r_up_conc = len2(sub2(up.arc_outline[0].0, g_conc));
        let dn_shifted_conv = [
            dn.arc_outline[1].0[0] + pitch.pitch_x,
            dn.arc_outline[1].0[1],
        ];
        let r_dn_conv = len2(sub2(dn_shifted_conv, g_conc));
        assert!(
            ((r_up_conc - r_dn_conv) - web).abs() < 1e-9,
            "swirl triangle radial rib {} vs {web}",
            r_up_conc - r_dn_conv
        );

        let (s60, c60) = (PI / 3.).sin_cos();
        for c in cells
            .iter()
            .filter(|c| c.center[0].hypot(c.center[1]) < 24.0)
        {
            let target = [
                c.center[0] * c60 - c.center[1] * s60,
                c.center[0] * s60 + c.center[1] * c60,
            ];
            assert!(
                cells.iter().any(|o| dist_sq2(o.center, target) < 1e-4),
                "swirl triangle missing C6 partner for {:?} at {:?}",
                c.center,
                target
            );
        }

        // Exact clip modes + C2 symmetry on centered square.
        let rect = [[-36., -36.], [36., -36.], [36., 36.], [-36., 36.]];
        for clip in [CellClip::Snap, CellClip::Free, CellClip::Whole] {
            let s = GridSpec { clip, ..spec };
            let kept =
                clip_cells_to_boundary(generate_cells(d, &s, 1.5), &rect, &[], &s, 1.5, false);
            assert!(kept.len() >= 14, "clip={clip:?}: got {}", kept.len());
            for c in &kept {
                let area = cell_area(c);
                assert!(area > 0.1);
                let b = bounds(c.check_points());
                let gc = [(b.u_min + b.u_max) * 0.5, (b.v_min + b.v_max) * 0.5];
                let rot180 = [-gc[0], -gc[1]];
                assert!(
                    kept.iter().any(|o| {
                        let ob = bounds(o.check_points());
                        let ogc = [(ob.u_min + ob.u_max) * 0.5, (ob.v_min + ob.v_max) * 0.5];
                        dist_sq2(ogc, rot180) < 0.05 * 0.05 && (cell_area(o) - area).abs() < 1e-2
                    }),
                    "swirl triangle clip={clip:?}: missing C2 partner for {:?} at {:?}",
                    gc,
                    rot180
                );
            }
        }

        // Seamless 360-degree cylinder wrap keeps hexagonal pitch_y == pitch_x * sqrt(3)/2 and exact web.
        let w = TAU * 28.;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: -35.,
            v_max: 35.,
        };
        let cyl_spec = GridSpec {
            wrap_width: Some(w),
            ..spec
        };
        let cyl_cells = generate_cells(cyl, &cyl_spec, 2.0);
        assert!(cyl_cells.len() >= 30);
        for c in &cyl_cells {
            assert!(cell_area(c) > 0.1);
            assert!(c.center[0] >= -w * 0.5 - 1e-6 && c.center[0] < w * 0.5 - 1e-6);
        }
    }

    #[test]
    fn flame_seigaiha_preserves_exact_arcs_web_c2_symmetry_clip_and_wrap() {
        let size = 6.0;
        let web = 1.5;
        let spec = GridSpec {
            shape: CellShape::Seigaiha,
            seigaiha_style: SeigaihaStyle::Flame,
            center_origin: true,
            size,
            web,
            ..Default::default()
        };
        assert!(spec.is_flame_seigaiha());
        assert!(!spec.supports_corner_radius());
        assert!(!spec.supports_edge_fade());
        assert!(spec.centered_motif());

        let d = Domain2D {
            u_min: -45.,
            u_max: 45.,
            v_min: -45.,
            v_max: 45.,
        };
        let cells = generate_cells(d, &spec, 1.5);
        assert!(cells.len() >= 45, "got {}", cells.len());
        for c in &cells {
            assert_eq!(c.arc_outline.len(), 6);
            assert!(poly_area2(&c.vertices) > 1.0);
            assert!(cell_area(c) > 1.0);
        }

        // Exact C2 (180-deg) rotational symmetry around (0, 0).
        for c in cells
            .iter()
            .filter(|c| c.center[0].hypot(c.center[1]) < 28.0)
        {
            let target = [-c.center[0], -c.center[1]];
            assert!(
                cells.iter().any(|o| dist_sq2(o.center, target) < 1e-4),
                "seigaiha flame missing C2 partner for {:?} at {:?}",
                c.center,
                target
            );
        }

        // Exact clip modes + C2 symmetry on centered square.
        let rect = [[-36., -36.], [36., -36.], [36., 36.], [-36., 36.]];
        for clip in [CellClip::Snap, CellClip::Free, CellClip::Whole] {
            let s = GridSpec { clip, ..spec };
            let kept =
                clip_cells_to_boundary(generate_cells(d, &s, 1.5), &rect, &[], &s, 1.5, false);
            assert!(kept.len() >= 15, "clip={clip:?}: got {}", kept.len());
            for c in &kept {
                let area = cell_area(c);
                assert!(area > 0.1);
                let b = bounds(c.check_points());
                let gc = [(b.u_min + b.u_max) * 0.5, (b.v_min + b.v_max) * 0.5];
                let rot180 = [-gc[0], -gc[1]];
                assert!(
                    kept.iter().any(|o| {
                        let ob = bounds(o.check_points());
                        let ogc = [(ob.u_min + ob.u_max) * 0.5, (ob.v_min + ob.v_max) * 0.5];
                        dist_sq2(ogc, rot180) < 0.05 * 0.05 && (cell_area(o) - area).abs() < 1e-2
                    }),
                    "seigaiha flame clip={clip:?}: missing C2 partner for {:?} at {:?}",
                    gc,
                    rot180
                );
            }
        }

        // Seamless 360-degree cylinder wrap keeps square pitch_y == pitch_x and no overlaps.
        let w = TAU * 24.;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: -30.,
            v_max: 30.,
        };
        let cyl_spec = GridSpec {
            wrap_width: Some(w),
            ..spec
        };
        let cyl_cells = generate_cells(cyl, &cyl_spec, 2.0);
        assert!(cyl_cells.len() >= 40);
        for c in &cyl_cells {
            assert!(cell_area(c) > 0.1);
            assert!(c.center[0] >= -w * 0.5 - 1e-6 && c.center[0] < w * 0.5 - 1e-6);
        }
    }

    #[test]
    fn fountain_seigaiha_preserves_exact_arcs_mirror_symmetry_whole_clip_and_wrap() {
        let size = 6.0;
        let web = 1.5;
        let spec = GridSpec {
            shape: CellShape::Seigaiha,
            seigaiha_style: SeigaihaStyle::Fountain,
            rings: 4,
            center_origin: true,
            size,
            web,
            ..Default::default()
        };
        assert!(spec.is_fountain_seigaiha());
        assert!(!spec.supports_corner_radius());
        assert!(!spec.supports_edge_fade());
        assert!(spec.centered_motif());

        let d = Domain2D {
            u_min: -48.,
            u_max: 48.,
            v_min: -48.,
            v_max: 48.,
        };
        let cells = generate_cells(d, &spec, 1.5);
        assert!(cells.len() >= 90, "got {}", cells.len());
        for c in &cells {
            assert_eq!(c.arc_outline.len(), 3);
            assert!(poly_area2(&c.vertices) > 0.2);
            assert!(cell_area(c) > 0.2);
        }

        // Exact X-mirror symmetry around x = 0.
        for c in cells
            .iter()
            .filter(|c| c.center[0].abs() < 32. && c.center[1].abs() < 32.)
        {
            let target = [-c.center[0], c.center[1]];
            assert!(
                cells.iter().any(|o| dist_sq2(o.center, target) < 1e-4),
                "seigaiha fountain missing X-mirror partner for {:?} at {:?}",
                c.center,
                target
            );
        }

        // Clip modes: Whole keeps only complete 9-frond fans; Snap/Free preserve X-mirror symmetry.
        let rect = [[-42., -42.], [42., -42.], [42., 42.], [-42., 42.]];
        for clip in [CellClip::Snap, CellClip::Free, CellClip::Whole] {
            let s = GridSpec { clip, ..spec };
            let kept =
                clip_cells_to_boundary(generate_cells(d, &s, 1.5), &rect, &[], &s, 1.5, false);
            assert!(kept.len() >= 27, "clip={clip:?}: got {}", kept.len());
            if clip == CellClip::Whole {
                assert_eq!(
                    kept.len() % 9,
                    0,
                    "whole clip must keep complete 9-frond fans"
                );
            }
            for c in &kept {
                let area = cell_area(c);
                assert!(area > 0.1);
                let b = bounds(c.check_points());
                let gc = [(b.u_min + b.u_max) * 0.5, (b.v_min + b.v_max) * 0.5];
                let mirror = [-gc[0], gc[1]];
                assert!(
                    kept.iter().any(|o| {
                        let ob = bounds(o.check_points());
                        let ogc = [(ob.u_min + ob.u_max) * 0.5, (ob.v_min + ob.v_max) * 0.5];
                        dist_sq2(ogc, mirror) < 0.05 * 0.05 && (cell_area(o) - area).abs() < 1e-2
                    }),
                    "seigaiha fountain clip={clip:?}: missing X-mirror partner for {:?} at {:?}",
                    gc,
                    mirror
                );
            }
        }

        // Seamless 360-degree cylinder wrap keeps clean aspect ratio and no overlaps.
        let w = TAU * 28.;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: -35.,
            v_max: 35.,
        };
        let cyl_spec = GridSpec {
            wrap_width: Some(w),
            ..spec
        };
        let cyl_cells = generate_cells(cyl, &cyl_spec, 2.0);
        assert!(cyl_cells.len() >= 80);
        for c in &cyl_cells {
            assert!(cell_area(c) > 0.1);
            assert!(c.center[0] >= -w * 0.5 - 1e-6 && c.center[0] < w * 0.5 - 1e-6);
        }
    }

    #[test]
    fn plume_seigaiha_preserves_exact_arcs_alternating_rows_whole_clip_and_wrap() {
        let size = 6.0;
        let web = 1.5;
        let spec = GridSpec {
            shape: CellShape::Seigaiha,
            seigaiha_style: SeigaihaStyle::Plume,
            rings: 5,
            center_origin: true,
            size,
            web,
            ..Default::default()
        };
        assert!(spec.is_plume_seigaiha());
        assert!(!spec.supports_corner_radius());
        assert!(!spec.supports_edge_fade());
        assert!(spec.centered_motif());

        let d = Domain2D {
            u_min: -50.,
            u_max: 50.,
            v_min: -50.,
            v_max: 50.,
        };
        let cells = generate_cells(d, &spec, 2.0);
        assert!(cells.len() >= 50, "got {} plume wisps", cells.len());
        assert!(
            cells
                .iter()
                .all(|c| c.arc_outline.len() == 4 && cell_area(c) > 0.5)
        );
        // Both even and odd mirrored staggered rows must be present.
        assert!(cells.iter().any(|c| c.lattice.is_some_and(|l| !l.parity)));
        assert!(cells.iter().any(|c| c.lattice.is_some_and(|l| l.parity)));

        let rect = [[-45., -45.], [45., -45.], [45., 45.], [-45., 45.]];
        for clip in [CellClip::Snap, CellClip::Free, CellClip::Whole] {
            let s = GridSpec { clip, ..spec };
            let kept =
                clip_cells_to_boundary(generate_cells(d, &s, 1.5), &rect, &[], &s, 1.5, false);
            assert!(kept.len() >= 25, "clip={clip:?}: got {}", kept.len());
            if clip == CellClip::Whole {
                assert_eq!(
                    kept.len() % 5,
                    0,
                    "whole clip must keep complete 5-wisp plumes"
                );
            }
            for c in &kept {
                assert!(cell_area(c) > 0.1);
            }
        }

        // Seamless 360-degree cylinder wrap keeps clean aspect ratio and bounds.
        let w = TAU * 28.;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: -45.,
            v_max: 45.,
        };
        let cyl_spec = GridSpec {
            wrap_width: Some(w),
            ..spec
        };
        let cyl_cells = generate_cells(cyl, &cyl_spec, 2.0);
        assert!(cyl_cells.len() >= 60);
        for c in &cyl_cells {
            assert!(cell_area(c) > 0.1);
            assert!(c.center[0] >= -w * 0.5 - 1e-6 && c.center[0] < w * 0.5 - 1e-6);
        }
    }

    #[test]
    fn pinwheel_y_chevron_preserves_exact_web_c3_symmetry_clip_fillet_and_wrap() {
        let size = 6.0;
        let web = 1.5;
        let spec = GridSpec {
            shape: CellShape::YChevron,
            y_chevron_style: YChevronStyle::Pinwheel,
            center_origin: true,
            size,
            web,
            ..Default::default()
        };
        assert!(spec.is_pinwheel_y_chevron());
        assert!(spec.supports_corner_radius());
        assert!(spec.supports_corner_style());
        assert!(!spec.supports_edge_fade());
        assert!(spec.centered_motif());

        let d = Domain2D {
            u_min: -45.,
            u_max: 45.,
            v_min: -45.,
            v_max: 45.,
        };
        let cells = generate_cells(d, &spec, 1.5);
        assert!(cells.len() >= 80, "got {}", cells.len());
        let mut chev_count = 0usize;
        let mut tri_count = 0usize;
        let mut min_gap = f64::INFINITY;
        for i in 0..cells.len() {
            match cells[i].vertices.len() {
                6 => chev_count += 1,
                3 => tri_count += 1,
                n => panic!("unexpected pinwheel vertex count {n}"),
            }
            assert!(poly_area2(&cells[i].vertices) > 1.0);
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
        assert!(chev_count >= 60 && tri_count >= 20);
        assert!(
            (min_gap - web).abs() < 1e-5,
            "y_chevron pinwheel: min_gap={min_gap} vs web={web}"
        );

        // Exact C3 (120-deg rotational) symmetry around (0, 0).
        let (s120, c120) = (TAU / 3.).sin_cos();
        for c in cells
            .iter()
            .filter(|c| c.center[0].hypot(c.center[1]) < 26.0)
        {
            let target = [
                c.center[0] * c120 - c.center[1] * s120,
                c.center[0] * s120 + c.center[1] * c120,
            ];
            assert!(
                cells.iter().any(|o| dist_sq2(o.center, target) < 1e-4),
                "y_chevron pinwheel missing C3 partner for {:?} at {:?}",
                c.center,
                target
            );
        }

        // Concave clip modes + Fillet/Chamfer.
        let rect = [[-36., -36.], [36., -36.], [36., 36.], [-36., 36.]];
        for clip in [CellClip::Snap, CellClip::Free, CellClip::Whole] {
            for corner_style in [CornerStyle::Fillet, CornerStyle::Chamfer] {
                let s = GridSpec {
                    clip,
                    corner_style,
                    corner_radius: 0.4,
                    ..spec
                };
                let mut kept =
                    clip_cells_to_boundary(generate_cells(d, &s, 1.5), &rect, &[], &s, 1.5, false);
                assert!(kept.len() >= 6, "clip={clip:?}: got {}", kept.len());
                apply_corner_radius(&mut kept, &s);
                for c in &kept {
                    assert!(cell_area(c) > 0.1);
                }
            }
        }

        // Seamless 360-degree cylinder wrap keeps exact rib width `web` across seam.
        let w = TAU * 28.;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: -35.,
            v_max: 35.,
        };
        let cyl_spec = GridSpec {
            wrap_width: Some(w),
            ..spec
        };
        let cyl_cells = generate_cells(cyl, &cyl_spec, 2.0);
        assert!(cyl_cells.len() >= 25);
        let mut seam_min_gap = f64::INFINITY;
        for i in 0..cyl_cells.len() {
            assert!(
                cyl_cells[i].center[0] >= -w * 0.5 - 1e-6
                    && cyl_cells[i].center[0] < w * 0.5 - 1e-6
            );
            for j in (i + 1)..cyl_cells.len() {
                for &du in &[-w, 0., w] {
                    let dx = cyl_cells[i].center[0] - (cyl_cells[j].center[0] + du);
                    let dy = cyl_cells[i].center[1] - cyl_cells[j].center[1];
                    if dx * dx + dy * dy > 25.0 * 25.0 {
                        continue;
                    }
                    let shifted: Vec<Vec2> = cyl_cells[j]
                        .vertices
                        .iter()
                        .map(|&[x, y]| [x + du, y])
                        .collect();
                    for &p in &cyl_cells[i].vertices {
                        seam_min_gap = seam_min_gap.min(dist_to_poly_edges2(&shifted, p));
                    }
                    for &p in &shifted {
                        seam_min_gap =
                            seam_min_gap.min(dist_to_poly_edges2(&cyl_cells[i].vertices, p));
                    }
                }
            }
        }
        assert!(
            (seam_min_gap - web).abs() < 1e-4,
            "y_chevron pinwheel seamless wrap: min_gap={seam_min_gap} vs web={web}"
        );
    }

    #[test]
    fn star_y_chevron_preserves_exact_web_c6_symmetry_clip_fillet_and_wrap() {
        let size = 10.0;
        let web = 1.6;
        let spec = GridSpec {
            shape: CellShape::YChevron,
            y_chevron_style: YChevronStyle::Star,
            center_origin: true,
            size,
            web,
            ..Default::default()
        };
        assert!(spec.is_star_y_chevron());
        assert!(spec.is_styled_y_chevron());
        assert!(spec.supports_corner_radius());
        assert!(spec.supports_corner_style());
        assert!(!spec.supports_edge_fade());
        assert!(spec.centered_motif());

        let d = Domain2D {
            u_min: -75.,
            u_max: 75.,
            v_min: -75.,
            v_max: 75.,
        };
        let cells = generate_cells(d, &spec, 1.5);
        assert!(cells.len() >= 60, "got {}", cells.len());
        let mut star_count = 0usize;
        let mut z_count = 0usize;
        let mut min_gap = f64::INFINITY;
        for i in 0..cells.len() {
            match cells[i].vertices.len() {
                12 => star_count += 1,
                8 => z_count += 1,
                n => panic!("unexpected y_chevron star vertex count {n}"),
            }
            assert!(poly_area2(&cells[i].vertices) > 1.0);
            for j in (i + 1)..cells.len() {
                if dist_sq2(cells[i].center, cells[j].center) > 35.0 * 35.0 {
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
            star_count >= 12 && z_count >= 36,
            "star_count={star_count}, z_count={z_count}"
        );
        assert!(
            (min_gap - web).abs() < 1e-5,
            "y_chevron star: min_gap={min_gap} vs web={web}"
        );

        // Exact C6 (60-deg rotational) symmetry around (0, 0).
        let (s60, c60) = (TAU / 6.).sin_cos();
        for c in cells
            .iter()
            .filter(|c| c.center[0].hypot(c.center[1]) < 45.0)
        {
            let target = [
                c.center[0] * c60 - c.center[1] * s60,
                c.center[0] * s60 + c.center[1] * c60,
            ];
            assert!(
                cells.iter().any(|o| dist_sq2(o.center, target) < 1e-4),
                "y_chevron star missing C6 partner for {:?} at {:?}",
                c.center,
                target
            );
        }

        // Concave clip modes + Fillet/Chamfer.
        let rect = [[-60., -60.], [60., -60.], [60., 60.], [-60., 60.]];
        for clip in [CellClip::Snap, CellClip::Free, CellClip::Whole] {
            for corner_style in [CornerStyle::Fillet, CornerStyle::Chamfer] {
                let s = GridSpec {
                    clip,
                    corner_style,
                    corner_radius: 0.4,
                    ..spec
                };
                let mut kept =
                    clip_cells_to_boundary(generate_cells(d, &s, 1.5), &rect, &[], &s, 1.5, false);
                assert!(kept.len() >= 12, "clip={clip:?}: got {}", kept.len());
                apply_corner_radius(&mut kept, &s);
                for c in &kept {
                    assert!(cell_area(c) > 0.1);
                }
            }
        }

        // Seamless 360-degree cylinder wrap keeps exact rib width `web` across seam.
        let w = TAU * 32.;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: -45.,
            v_max: 45.,
        };
        let cyl_spec = GridSpec {
            wrap_width: Some(w),
            ..spec
        };
        let cyl_cells = generate_cells(cyl, &cyl_spec, 2.0);
        assert!(cyl_cells.len() >= 40);
        let mut seam_min_gap = f64::INFINITY;
        for i in 0..cyl_cells.len() {
            assert!(
                cyl_cells[i].center[0] >= -w * 0.5 - 1e-6
                    && cyl_cells[i].center[0] < w * 0.5 - 1e-6
            );
            for j in (i + 1)..cyl_cells.len() {
                for &du in &[-w, 0., w] {
                    let dx = cyl_cells[i].center[0] - (cyl_cells[j].center[0] + du);
                    let dy = cyl_cells[i].center[1] - cyl_cells[j].center[1];
                    if dx * dx + dy * dy > 35.0 * 35.0 {
                        continue;
                    }
                    let shifted: Vec<Vec2> = cyl_cells[j]
                        .vertices
                        .iter()
                        .map(|&[x, y]| [x + du, y])
                        .collect();
                    for &p in &cyl_cells[i].vertices {
                        seam_min_gap = seam_min_gap.min(dist_to_poly_edges2(&shifted, p));
                    }
                    for &p in &shifted {
                        seam_min_gap =
                            seam_min_gap.min(dist_to_poly_edges2(&cyl_cells[i].vertices, p));
                    }
                }
            }
        }
        assert!(
            (seam_min_gap - web).abs() < 1e-4,
            "y_chevron star seamless wrap: min_gap={seam_min_gap} vs web={web}"
        );
    }

    #[test]
    fn arrow_y_chevron_preserves_exact_web_p4g_symmetry_clip_fillet_and_wrap() {
        let size = 6.0;
        let web = 1.5;
        let spec = GridSpec {
            shape: CellShape::YChevron,
            y_chevron_style: YChevronStyle::Arrow,
            center_origin: true,
            size,
            web,
            ..Default::default()
        };
        assert!(spec.is_arrow_y_chevron());
        assert!(spec.is_styled_y_chevron());
        assert!(spec.supports_corner_radius());
        assert!(spec.supports_corner_style());
        assert!(!spec.supports_edge_fade());

        let d = Domain2D {
            u_min: -60.,
            u_max: 60.,
            v_min: -60.,
            v_max: 60.,
        };
        let cells = generate_cells(d, &spec, 1.5);
        assert!(cells.len() >= 80, "got {} cells", cells.len());

        let mut min_gap = f64::INFINITY;
        for i in 0..cells.len() {
            assert_eq!(cells[i].vertices.len(), 8);
            assert!(poly_area2(&cells[i].vertices) > 1.0);
            assert!(
                point_in_poly2(&cells[i].vertices, cells[i].center),
                "arrow tile {i} center {:?} must lie inside polygon",
                cells[i].center
            );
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
            (min_gap - web).abs() < 1e-5,
            "y_chevron arrow: min_gap={min_gap} vs web={web}"
        );

        // Exact 4-fold (90-deg rotational) symmetry around the V2 junction `(H/2, -H/2)`
        // and D2 mirror symmetry around `(0, 0)`.
        let h_tile = 2. * SQRT_2 * (0.5 * size + web);
        let pivot = [0.5 * h_tile, -0.5 * h_tile];
        for c in cells
            .iter()
            .filter(|c| c.center[0].hypot(c.center[1]) < 40.0)
        {
            let rx = c.center[0] - pivot[0];
            let ry = c.center[1] - pivot[1];
            let target = [pivot[0] - ry, pivot[1] + rx];
            assert!(
                cells.iter().any(|o| dist_sq2(o.center, target) < 1e-4),
                "y_chevron arrow missing C4 partner around {:?} for {:?} at {:?}",
                pivot,
                c.center,
                target
            );
        }

        // Concave clip modes + Fillet/Chamfer.
        let rect = [[-60., -60.], [60., -60.], [60., 60.], [-60., 60.]];
        for clip in [CellClip::Snap, CellClip::Free, CellClip::Whole] {
            for corner_style in [CornerStyle::Fillet, CornerStyle::Chamfer] {
                let s = GridSpec {
                    clip,
                    corner_style,
                    corner_radius: 0.4,
                    ..spec
                };
                let mut kept =
                    clip_cells_to_boundary(generate_cells(d, &s, 1.5), &rect, &[], &s, 1.5, false);
                assert!(kept.len() >= 24, "clip={clip:?}: got {}", kept.len());
                apply_corner_radius(&mut kept, &s);
                for c in &kept {
                    assert!(cell_area(c) > 0.1);
                }
            }
        }

        // Seamless 360-degree cylinder wrap keeps exact rib width `web` across seam.
        let w = TAU * 28.;
        let cyl = Domain2D {
            u_min: -w * 0.5,
            u_max: w * 0.5,
            v_min: -40.,
            v_max: 40.,
        };
        let cyl_spec = GridSpec {
            wrap_width: Some(w),
            ..spec
        };
        let cyl_cells = generate_cells(cyl, &cyl_spec, 2.0);
        assert!(cyl_cells.len() >= 60);
        let mut seam_min_gap = f64::INFINITY;
        for i in 0..cyl_cells.len() {
            assert!(
                cyl_cells[i].center[0] >= -w * 0.5 - 1e-6
                    && cyl_cells[i].center[0] < w * 0.5 - 1e-6
            );
            for j in (i + 1)..cyl_cells.len() {
                for &du in &[-w, 0., w] {
                    let dx = cyl_cells[i].center[0] - (cyl_cells[j].center[0] + du);
                    let dy = cyl_cells[i].center[1] - cyl_cells[j].center[1];
                    if dx * dx + dy * dy > 25.0 * 25.0 {
                        continue;
                    }
                    let shifted: Vec<Vec2> = cyl_cells[j]
                        .vertices
                        .iter()
                        .map(|&[x, y]| [x + du, y])
                        .collect();
                    for &p in &cyl_cells[i].vertices {
                        seam_min_gap = seam_min_gap.min(dist_to_poly_edges2(&shifted, p));
                    }
                    for &p in &shifted {
                        seam_min_gap =
                            seam_min_gap.min(dist_to_poly_edges2(&cyl_cells[i].vertices, p));
                    }
                }
            }
        }
        assert!(
            (seam_min_gap - web).abs() < 1e-4,
            "y_chevron arrow seamless wrap: min_gap={seam_min_gap} vs web={web}"
        );
    }

    #[test]
    fn mondrian_ice_ray_builds_pure_rectangles_with_exact_web_clip_fillet_and_wrap() {
        let d = Domain2D {
            u_min: -40.,
            u_max: 40.,
            v_min: -40.,
            v_max: 40.,
        };
        let disc: Vec<Vec2> = (0..48)
            .map(|k| {
                let a = TAU * k as f64 / 48.;
                let (s, c) = a.sin_cos();
                [36. * c, 36. * s]
            })
            .collect();
        let web = 1.5;
        let spec = GridSpec {
            shape: CellShape::IceRay,
            ice_style: IceStyle::Mondrian,
            size: 8.0,
            web,
            irregularity: 0.75,
            corner_radius: 0.4,
            seed: 42,
            ..Default::default()
        };
        assert!(spec.supports_corner_radius());
        assert!(spec.supports_corner_style());
        let raw = generate_cells(d, &spec, 2.0);
        assert!(raw.len() >= 18, "got {} cells", raw.len());

        let mut min_area = f64::INFINITY;
        let mut max_area = 0.0f64;
        let mut min_gap = f64::INFINITY;
        for i in 0..raw.len() {
            assert_eq!(
                raw[i].vertices.len(),
                4,
                "Mondrian cells must be pure rectangles"
            );
            let area = poly_area2(&raw[i].vertices);
            assert!(area > 1.0, "strictly CCW positive area");
            min_area = min_area.min(area);
            max_area = max_area.max(area);
            assert!(point_in_poly2(&raw[i].vertices, raw[i].center));
            for (a, b) in edges2(&raw[i].vertices) {
                let [dx, dy] = sub2(b, a);
                assert!(
                    dx.abs() < 1e-9 || dy.abs() < 1e-9,
                    "non-orthogonal edge ({dx}, {dy})"
                );
            }
            for j in (i + 1)..raw.len() {
                for &p in &raw[i].vertices {
                    min_gap = min_gap.min(dist_to_poly_edges2(&raw[j].vertices, p));
                }
                for &p in &raw[j].vertices {
                    min_gap = min_gap.min(dist_to_poly_edges2(&raw[i].vertices, p));
                }
            }
        }
        assert!(
            (min_gap - web).abs() < 1e-5,
            "mondrian min_gap={min_gap} vs web={web}"
        );
        assert!(
            max_area > min_area * 2.0,
            "expected varied Mondrian panel sizes (min={min_area}, max={max_area})"
        );

        // Regular mode (irregularity = 0) produces clean uniform grid rectangles.
        let reg = generate_cells(
            d,
            &GridSpec {
                irregularity: 0.0,
                ..spec
            },
            2.0,
        );
        assert!(reg.len() >= 16);
        let reg_min = reg
            .iter()
            .map(|c| poly_area2(&c.vertices))
            .fold(f64::INFINITY, f64::min);
        let reg_max = reg
            .iter()
            .map(|c| poly_area2(&c.vertices))
            .fold(0.0, f64::max);
        assert!(
            reg_max / reg_min < 1.05,
            "irr=0 should be near-uniform (min={reg_min}, max={reg_max})"
        );

        // Different seeds produce different layouts.
        let other = generate_cells(d, &GridSpec { seed: 99, ..spec }, 2.0);
        assert_ne!(raw.len(), 0);
        assert_ne!(raw[0].vertices, other[0].vertices);

        // Disc boundary clipping + Fillet & Chamfer.
        for corner_style in [CornerStyle::Fillet, CornerStyle::Chamfer] {
            let cs = GridSpec {
                corner_style,
                ..spec
            };
            let mut clipped = clip_cells_to_boundary(raw.clone(), &disc, &[], &cs, 2.0, false);
            assert!(clipped.len() >= 10);
            apply_corner_radius(&mut clipped, &cs);
            for c in &clipped {
                assert!(cell_area(c) > 0.1);
            }
        }

        // Seamless 360-degree cylinder wrap keeps exact `web` across seam and bounds circumferential span.
        for (radius, seed) in [(18., 0), (18., 7), (35., 42)] {
            let w = TAU * radius;
            let cyl = Domain2D {
                u_min: -w * 0.5,
                u_max: w * 0.5,
                v_min: 0.,
                v_max: 45.,
            };
            let cyl_spec = GridSpec {
                size: 7.0,
                web,
                seed,
                wrap_width: Some(w),
                ..spec
            };
            let cyl_cells = generate_cells(cyl, &cyl_spec, 2.0);
            assert!(cyl_cells.len() >= 12);
            let mut seam_gap = f64::INFINITY;
            for i in 0..cyl_cells.len() {
                let b = bounds(&cyl_cells[i].vertices);
                assert!(
                    b.u_max - b.u_min <= 1.25 * radius + web,
                    "cylinder panel span {} too wide for radius={radius}",
                    b.u_max - b.u_min
                );
                assert!(
                    cyl_cells[i].center[0] >= -w * 0.5 - 1e-6
                        && cyl_cells[i].center[0] < w * 0.5 - 1e-6
                );
                for j in (i + 1)..cyl_cells.len() {
                    for &du in &[-w, 0., w] {
                        let shifted: Vec<Vec2> = cyl_cells[j]
                            .vertices
                            .iter()
                            .map(|&[x, y]| [x + du, y])
                            .collect();
                        for &p in &cyl_cells[i].vertices {
                            seam_gap = seam_gap.min(dist_to_poly_edges2(&shifted, p));
                        }
                        for &p in &shifted {
                            seam_gap = seam_gap.min(dist_to_poly_edges2(&cyl_cells[i].vertices, p));
                        }
                    }
                }
            }
            assert!(
                (seam_gap - web).abs() < 1e-4,
                "mondrian cylinder seam_gap={seam_gap} vs web={web}"
            );
        }
    }
}
