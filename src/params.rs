use crate::{cells::*, host::*, math::js_round, surface::Plane};
use serde_json::{Map, Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PatternMode {
    #[default]
    Cut,
    Raised,
    NewBody,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum DepthExtent {
    #[default]
    Distance,
    ToNext,
    ThroughAll,
}

pub struct Params {
    pub faces: Vec<SelectionFace>,
    pub region_profiles: Vec<Value>,
    pub keepout_profiles: Vec<Value>,
    pub anchor: Option<Value>,
    pub align_edge: Option<Value>,
    pub grid: GridSpec,
    pub shape_name: String,
    pub margin: f64,
    pub extent: DepthExtent,
    pub depth: f64,
    pub taper_deg: f64,
    pub max_cells: usize,
    pub max_bands: usize,
    pub mode: PatternMode,
    pub raised: bool,
    pub invert: bool,
    pub unwrap_bends: bool,
    pub straight: bool,
    pub group: bool,
}
impl Params {
    pub fn parse(raw: &str) -> Result<Self> {
        let v: Value = serde_json::from_str(if raw.is_empty() { "{}" } else { raw })
            .map_err(|_| invalid("params", "invalid JSON parameters"))?;
        Self::parse_value(v)
    }
    pub fn parse_value(mut v: Value) -> Result<Self> {
        if v["faces"].as_array().is_none_or(Vec::is_empty) {
            return Err(invalid("faces", "select at least one target face"));
        }
        let faces: Vec<SelectionFace> = serde_json::from_value(v["faces"].take())
            .map_err(|_| invalid("faces", "Each selected face must belong to a valid body."))?;
        let choice = |k: &str, default: &'static str| {
            if v[k].is_null() {
                default
            } else {
                v[k].as_str().unwrap_or("")
            }
        };
        let mode = match choice("mode", "cut") {
            "cut" => PatternMode::Cut,
            "raised" => PatternMode::Raised,
            "new_body" => PatternMode::NewBody,
            _ => {
                return Err(invalid(
                    "mode",
                    "must be \"cut\", \"raised\", or \"new_body\"",
                ));
            }
        };
        let raised = mode != PatternMode::Cut;
        let invert = match v.get("invert") {
            Some(Value::Bool(b)) => *b,
            None | Some(Value::Null) => mode == PatternMode::NewBody,
            _ => false,
        };
        let unwrap_bends = v
            .get("unwrap_bends")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        let shape_name = choice("shape", "polygon");
        let shape = serde_json::from_value(Value::from(shape_name))
            .map_err(|_| invalid("shape", format!("unsupported shape \"{shape_name}\"")))?;
        let clover_style = match choice("clover_style", "classic") {
            "classic" => CloverStyle::Classic,
            "lattice" => CloverStyle::Lattice,
            "petal" => CloverStyle::Petal,
            "blossom" => CloverStyle::Blossom,
            "moroccan" => CloverStyle::Moroccan,
            "rosette" => CloverStyle::Rosette,
            _ => {
                return Err(invalid(
                    "clover_style",
                    "must be \"classic\", \"lattice\", \"petal\", \"blossom\", \"moroccan\", or \"rosette\"",
                ));
            }
        };
        let is_lattice_clover = shape == CellShape::Clover && clover_style == CloverStyle::Lattice;
        let is_styled_clover = shape == CellShape::Clover && clover_style != CloverStyle::Classic;
        let (layout_field, layout_value) = if shape == CellShape::Slot {
            ("slot_layout", choice("slot_layout", "hexagonal"))
        } else {
            ("dot_grid", choice("dot_grid", "hexagonal"))
        };
        let dot_grid = match layout_value {
            "square" => DotGrid::Square,
            "hexagonal" => DotGrid::Hexagonal,
            "fibonacci" => DotGrid::Fibonacci,
            "gradient" => DotGrid::Gradient,
            "packed" => DotGrid::Packed,
            "weave" => DotGrid::Weave,
            "lattice" => DotGrid::Lattice,
            _ => {
                return Err(invalid(
                    layout_field,
                    "must be \"hexagonal\", \"square\", \"fibonacci\", \"gradient\", \"packed\", \"weave\", or \"lattice\"",
                ));
            }
        };
        if matches!(dot_grid, DotGrid::Weave | DotGrid::Lattice) && shape != CellShape::Slot {
            return Err(invalid(
                "dot_grid",
                "\"weave\" and \"lattice\" layouts are only supported for slot shape",
            ));
        }
        if dot_grid == DotGrid::Gradient
            && !matches!(
                shape,
                CellShape::Circle | CellShape::Polygon | CellShape::Slot | CellShape::Clover
            )
        {
            return Err(invalid(
                "dot_grid",
                "\"gradient\" layout is only supported for polygon, circle, slot, or clover shapes",
            ));
        }
        if dot_grid == DotGrid::Packed
            && !is_styled_clover
            && !matches!(shape, CellShape::Circle | CellShape::Polygon)
        {
            return Err(invalid(
                "dot_grid",
                "\"packed\" layout is only supported for circle or polygon shapes",
            ));
        }
        let gradient_dir = match choice("gradient_dir", "radial") {
            "radial" => GradientDir::Radial,
            "radial_in" => GradientDir::RadialIn,
            "linear" => GradientDir::Linear,
            "edge_fade" => GradientDir::EdgeFade,
            "random" => GradientDir::Random,
            _ => {
                return Err(invalid(
                    "gradient_dir",
                    "must be \"radial\", \"radial_in\", \"linear\", \"edge_fade\", or \"random\"",
                ));
            }
        };
        if dot_grid == DotGrid::Gradient && !is_styled_clover && gradient_dir == GradientDir::Random
        {
            return Err(invalid(
                "gradient_dir",
                "\"random\" direction is only supported with Packed layout",
            ));
        }
        let gap_holes = match choice("gap_holes", "none") {
            "none" => GapHoles::None,
            "star" => GapHoles::Star,
            "circle" => GapHoles::Circle,
            _ => {
                return Err(invalid(
                    "gap_holes",
                    "must be \"none\", \"star\", or \"circle\"",
                ));
            }
        };
        let clip = match choice("clip", "snap") {
            "snap" => CellClip::Snap,
            "whole" => CellClip::Whole,
            "free" => CellClip::Free,
            _ => return Err(invalid("clip", "must be \"whole\", \"snap\", or \"free\"")),
        };
        let num = |field: &str, default: f64, min: f64, max: f64| {
            let n = match &v[field] {
                Value::Null => default,
                Value::String(s) => {
                    if s.trim().is_empty() {
                        0.
                    } else {
                        s.trim().parse().unwrap_or(f64::NAN)
                    }
                }
                Value::Bool(b) => u8::from(*b) as f64,
                n => n.as_f64().unwrap_or(f64::NAN),
            };
            if (min..=max).contains(&n) {
                Ok(n)
            } else {
                Err(invalid(
                    field,
                    format!("must be a finite number between {min} and {max}"),
                ))
            }
        };
        let sides = js_round(num("sides", 6., 3., 16.)?) as usize;
        let default_slot_ratio =
            if shape == CellShape::Slot && matches!(dot_grid, DotGrid::Weave | DotGrid::Lattice) {
                2.0
            } else {
                2.5
            };
        let slot_ratio = num("slot_ratio", default_slot_ratio, 1.0, 8.)?;
        let stripe_end = match choice("end_style", "rounded") {
            "rounded" => StripeEnd::Rounded,
            "square" => StripeEnd::Square,
            _ => {
                return Err(invalid("end_style", "must be \"rounded\" or \"square\""));
            }
        };
        let stripe_style = match choice("stripe_style", "classic") {
            "classic" => StripeStyle::Classic,
            "chevron" => StripeStyle::Chevron,
            "wave" => StripeStyle::Wave,
            "wave_alt" => StripeStyle::WaveAlt,
            _ => {
                return Err(invalid(
                    "stripe_style",
                    "must be \"classic\", \"chevron\", \"wave\", or \"wave_alt\"",
                ));
            }
        };
        let wave_amplitude = num("wave_amplitude", 0.5, 0.1, 1.0)?;
        let seigaiha_style = match choice("seigaiha_style", "classic") {
            "classic" => SeigaihaStyle::Classic,
            "flame" => SeigaihaStyle::Flame,
            "fountain" => SeigaihaStyle::Fountain,
            "plume" => SeigaihaStyle::Plume,
            _ => {
                return Err(invalid(
                    "seigaiha_style",
                    "must be \"classic\", \"flame\", \"fountain\", or \"plume\"",
                ));
            }
        };
        let default_rings = if shape == CellShape::Seigaiha {
            match seigaiha_style {
                SeigaihaStyle::Fountain => 4.,
                SeigaihaStyle::Plume => 5.,
                _ => 3.,
            }
        } else {
            3.
        };
        let rings = js_round(num("rings", default_rings, 2., 6.)?) as usize;
        let shippo_style = match choice("shippo_style", "classic") {
            "classic" => ShippoStyle::Classic,
            "double" => ShippoStyle::Double,
            "interlocking" => ShippoStyle::Interlocking,
            "jali" => ShippoStyle::Jali,
            "swirl" => ShippoStyle::Swirl,
            _ => {
                return Err(invalid(
                    "shippo_style",
                    "must be \"classic\", \"double\", \"interlocking\", \"jali\", or \"swirl\"",
                ));
            }
        };
        let ice_style = match choice("ice_style", "classic") {
            "classic" => IceStyle::Classic,
            "orthogonal" => IceStyle::Orthogonal,
            "mondrian" => IceStyle::Mondrian,
            _ => {
                return Err(invalid(
                    "ice_style",
                    "must be \"classic\", \"orthogonal\", or \"mondrian\"",
                ));
            }
        };
        let square_style = match choice("square_style", "classic") {
            "classic" => SquareStyle::Classic,
            "pinwheel" => SquareStyle::Pinwheel,
            "lattice" => SquareStyle::Lattice,
            "tumbled" => SquareStyle::Tumbled,
            "deco" => SquareStyle::Deco,
            "fretwork" => SquareStyle::Fretwork,
            "tic_tac_toe" => SquareStyle::TicTacToe,
            "sudoku" => SquareStyle::Sudoku,
            "mosaic" => SquareStyle::Mosaic,
            "kite" => SquareStyle::Kite,
            "bowtie" => SquareStyle::Bowtie,
            _ => {
                return Err(invalid(
                    "square_style",
                    "must be \"classic\", \"pinwheel\", \"lattice\", \"tumbled\", \"deco\", \"fretwork\", \"tic_tac_toe\", \"sudoku\", \"mosaic\", \"kite\", or \"bowtie\"",
                ));
            }
        };
        let square_ratio = num("square_ratio", 0.5, 0.15, 0.85)?;
        let empty_ratio = num("empty_ratio", 0.3, 0.0, 1.0)?;
        let diamond_style = match choice("diamond_style", "classic") {
            "classic" => DiamondStyle::Classic,
            "interlaced" => DiamondStyle::Interlaced,
            "plaid" => DiamondStyle::Plaid,
            "pinwheel" => DiamondStyle::Pinwheel,
            "chevron" => DiamondStyle::Chevron,
            "bracketed" => DiamondStyle::Bracketed,
            "weave" => DiamondStyle::Weave,
            "twill" => DiamondStyle::Twill,
            _ => {
                return Err(invalid(
                    "diamond_style",
                    "must be \"classic\", \"interlaced\", \"plaid\", \"pinwheel\", \"chevron\", \"bracketed\", \"weave\", or \"twill\"",
                ));
            }
        };
        let diamond_ratio = num("diamond_ratio", 0.5, 0.15, 0.85)?;
        let triangle_style = match choice("triangle_style", "classic") {
            "classic" => TriangleStyle::Classic,
            "pinwheel" => TriangleStyle::Pinwheel,
            "hex_split" => TriangleStyle::HexSplit,
            "aperture" => TriangleStyle::Aperture,
            "swirl" => TriangleStyle::Swirl,
            _ => {
                return Err(invalid(
                    "triangle_style",
                    "must be \"classic\", \"pinwheel\", \"hex_split\", \"aperture\", or \"swirl\"",
                ));
            }
        };
        let triangle_ratio = num("triangle_ratio", 0.5, 0.15, 0.85)?;
        let kagome_style = match choice("kagome_style", "classic") {
            "classic" => KagomeStyle::Classic,
            "aperture" => KagomeStyle::Aperture,
            "pinwheel" => KagomeStyle::Pinwheel,
            "star" => KagomeStyle::Star,
            "shutter" => KagomeStyle::Shutter,
            _ => {
                return Err(invalid(
                    "kagome_style",
                    "must be \"classic\", \"aperture\", \"pinwheel\", \"star\", or \"shutter\"",
                ));
            }
        };
        let kagome_ratio = num("kagome_ratio", 0.5, 0.15, 0.85)?;
        let kumiko_style = match choice("kumiko_style", "classic") {
            "classic" => KumikoStyle::Classic,
            "crystal" => KumikoStyle::Crystal,
            _ => {
                return Err(invalid(
                    "kumiko_style",
                    "must be \"classic\" or \"crystal\"",
                ));
            }
        };
        let cube_style = match choice("cube_style", "classic") {
            "classic" => CubeStyle::Classic,
            "shaded" => CubeStyle::Shaded,
            "hollow" => CubeStyle::Hollow,
            "beveled" => CubeStyle::Beveled,
            "stepped" => CubeStyle::Stepped,
            _ => {
                return Err(invalid(
                    "cube_style",
                    "must be \"classic\", \"shaded\", \"hollow\", \"beveled\", or \"stepped\"",
                ));
            }
        };
        let cube_ratio = num("cube_ratio", 0.5, 0.15, 0.85)?;
        let y_chevron_style = match choice("y_chevron_style", "classic") {
            "classic" => YChevronStyle::Classic,
            "pinwheel" => YChevronStyle::Pinwheel,
            "star" => YChevronStyle::Star,
            "arrow" => YChevronStyle::Arrow,
            _ => {
                return Err(invalid(
                    "y_chevron_style",
                    "must be \"classic\", \"pinwheel\", \"star\", or \"arrow\"",
                ));
            }
        };
        let voronoi_style = match choice("voronoi_style", "classic") {
            "classic" => VoronoiStyle::Classic,
            "cvt" => VoronoiStyle::Cvt,
            "manhattan" => VoronoiStyle::Manhattan,
            "weighted" => VoronoiStyle::Weighted,
            _ => {
                return Err(invalid(
                    "voronoi_style",
                    "must be \"classic\", \"cvt\", \"manhattan\", or \"weighted\"",
                ));
            }
        };
        let concentric_style = match choice("concentric_style", "classic") {
            "classic" => ConcentricStyle::Classic,
            "spider_web" => ConcentricStyle::SpiderWeb,
            "wormhole" => ConcentricStyle::Wormhole,
            "twisted" => ConcentricStyle::Twisted,
            _ => {
                return Err(invalid(
                    "concentric_style",
                    "must be \"classic\", \"spider_web\", \"wormhole\", or \"twisted\"",
                ));
            }
        };
        let leaf_vein_style = match choice("leaf_vein_style", "classic") {
            "classic" => LeafVeinStyle::Classic,
            "foliage" => LeafVeinStyle::Foliage,
            "palm" => LeafVeinStyle::Palm,
            _ => {
                return Err(invalid(
                    "leaf_vein_style",
                    "must be one of \"classic\", \"foliage\", \"palm\"",
                ));
            }
        };
        let default_stripes = if shape == CellShape::Diamond && diamond_style == DiamondStyle::Plaid
        {
            3.
        } else if shape == CellShape::Square && square_style == SquareStyle::Deco {
            4.
        } else if shape == CellShape::IsometricCube && cube_style == CubeStyle::Shaded {
            2.
        } else if shape == CellShape::IsometricCube && cube_style == CubeStyle::Stepped {
            3.
        } else {
            1.
        };
        let cube_stripes = js_round(num("stripes", default_stripes, 1., 8.)?) as usize;
        let default_size = if shape == CellShape::Stripe { 1.5 } else { 6. };
        let size = num("size", default_size, 0.4, 500.)?;
        let web = num("web", 1.5, 0.2, 200.)?;
        let corner_style = match choice("corner_style", "fillet") {
            "fillet" => CornerStyle::Fillet,
            "chamfer" => CornerStyle::Chamfer,
            _ => {
                return Err(invalid("corner_style", "must be \"fillet\" or \"chamfer\""));
            }
        };
        let corner_radius = num("corner_radius", 0., 0., 100.)?;
        let edge_fade = num("edge_fade", 0., 0., 200.)?;
        let region_profiles = v
            .get("region_profiles")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let keepout_profiles = v
            .get("keepout_profiles")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let anchor = v
            .get("anchor")
            .and_then(Value::as_array)
            .and_then(|a| a.first().cloned());
        let align_edge = v
            .get("align_edge")
            .and_then(Value::as_array)
            .and_then(|a| a.first().cloned());
        let mut grid = GridSpec::default();
        if (dot_grid == DotGrid::Gradient
            && !is_styled_clover
            && matches!(
                shape,
                CellShape::Circle | CellShape::Polygon | CellShape::Slot | CellShape::Clover
            ))
            || (dot_grid == DotGrid::Packed
                && matches!(shape, CellShape::Circle | CellShape::Polygon))
        {
            grid.min_size = num("min_size", 1.5_f64.min(size), 0.4, 500.)?;
            if grid.min_size > size + 1e-9 {
                return Err(invalid("min_size", "Min size must not exceed Cell size."));
            }
        }
        if shape == CellShape::Diamond && diamond_style == DiamondStyle::Plaid && size < 0.7 - 1e-9
        {
            return Err(invalid(
                "size",
                "Cell size must be at least 0.7 mm for Plaid diamond.",
            ));
        }
        if shape == CellShape::Diamond
            && diamond_style == DiamondStyle::Pinwheel
            && size < 0.7 - 1e-9
        {
            return Err(invalid(
                "size",
                "Cell size must be at least 0.7 mm for Pinwheel diamond.",
            ));
        }
        if shape == CellShape::Diamond
            && diamond_style == DiamondStyle::Chevron
            && size < 0.7 - 1e-9
        {
            return Err(invalid(
                "size",
                "Cell size must be at least 0.7 mm for Chevron diamond.",
            ));
        }
        if shape == CellShape::Diamond
            && diamond_style == DiamondStyle::Bracketed
            && size < 0.7 - 1e-9
        {
            return Err(invalid(
                "size",
                "Cell size must be at least 0.7 mm for Bracketed diamond.",
            ));
        }
        if shape == CellShape::Diamond
            && matches!(diamond_style, DiamondStyle::Weave | DiamondStyle::Twill)
            && size < 0.7 - 1e-9
        {
            return Err(invalid(
                "size",
                "Cell size must be at least 0.7 mm for Weave or Twill diamond.",
            ));
        }
        if shape == CellShape::Triangle
            && triangle_style == TriangleStyle::Aperture
            && size < 1.0 - 1e-9
        {
            return Err(invalid(
                "size",
                "Cell size must be at least 1.0 mm for Aperture triangle.",
            ));
        }
        if shape == CellShape::Kagome
            && matches!(
                kagome_style,
                KagomeStyle::Aperture | KagomeStyle::Pinwheel | KagomeStyle::Shutter
            )
            && size < 1.0 - 1e-9
        {
            return Err(invalid(
                "size",
                "Cell size must be at least 1.0 mm for Aperture, Pinwheel, or Shutter Kagome.",
            ));
        }
        if shape == CellShape::Kumiko && kumiko_style == KumikoStyle::Crystal && size < 1.0 - 1e-9 {
            return Err(invalid(
                "size",
                "Cell size must be at least 1.0 mm for Crystal Kumiko.",
            ));
        }
        if is_lattice_clover {
            let min_size = 2. * web + 0.8;
            if size < min_size - 1e-9 {
                return Err(invalid(
                    "size",
                    format!(
                        "Cell size must be at least {min_size:.1} mm for Lattice clover with {web} mm web."
                    ),
                ));
            }
        }
        if shape == CellShape::Square
            && matches!(
                square_style,
                SquareStyle::Pinwheel
                    | SquareStyle::Lattice
                    | SquareStyle::Deco
                    | SquareStyle::Fretwork
                    | SquareStyle::TicTacToe
                    | SquareStyle::Sudoku
                    | SquareStyle::Mosaic
                    | SquareStyle::Kite
                    | SquareStyle::Bowtie
            )
            && size < 1.0 - 1e-9
        {
            let label = match square_style {
                SquareStyle::Pinwheel => "Pinwheel",
                SquareStyle::Lattice => "Lattice",
                SquareStyle::Deco => "Deco",
                SquareStyle::Fretwork => "Fretwork",
                SquareStyle::TicTacToe => "Tic-Tac-Toe",
                SquareStyle::Sudoku => "Sudoku",
                SquareStyle::Mosaic => "Mosaic",
                SquareStyle::Kite => "Kite",
                SquareStyle::Bowtie => "Bowtie",
                _ => "Square",
            };
            return Err(invalid(
                "size",
                format!("Cell size must be at least 1.0 mm for {label} square."),
            ));
        }
        if shape == CellShape::Square && square_style == SquareStyle::Deco && cube_stripes < 2 {
            return Err(invalid(
                "stripes",
                "Deco square requires at least 2 stripes.",
            ));
        }
        if shape == CellShape::IsometricCube
            && matches!(cube_style, CubeStyle::Shaded | CubeStyle::Stepped)
            && cube_stripes < 2
        {
            let label = if cube_style == CubeStyle::Shaded {
                "Shaded"
            } else {
                "Stepped"
            };
            return Err(invalid(
                "stripes",
                format!("{label} isometric cube requires at least 2 stripes."),
            ));
        }
        if shape == CellShape::IsometricCube
            && matches!(cube_style, CubeStyle::Hollow | CubeStyle::Beveled)
            && size < 1.0 - 1e-9
        {
            let label = if cube_style == CubeStyle::Hollow {
                "Hollow"
            } else {
                "Beveled"
            };
            return Err(invalid(
                "size",
                format!("Cell size must be at least 1.0 mm for {label} isometric cube."),
            ));
        }
        if ((shape == CellShape::Square && square_style == SquareStyle::Classic)
            || (shape == CellShape::IceRay && ice_style == IceStyle::Classic))
            && cube_stripes > 1
        {
            let n = cube_stripes as f64;
            let slot_w = (size - (n - 1.) * web) / n;
            if slot_w < 0.2 - 1e-9 {
                let min_size = (n - 1.) * web + n * 0.2;
                return Err(invalid(
                    "size",
                    format!(
                        "Cell size must be at least {min_size:.1} mm for {cube_stripes} stripes with {web} mm web."
                    ),
                ));
            }
        }
        if shape == CellShape::Concentric {
            let default_spokes = match concentric_style {
                ConcentricStyle::Wormhole => 20.,
                ConcentricStyle::Twisted => 4.,
                _ => grid.spokes as f64,
            };
            let spokes = num("spokes", default_spokes, 1., 32.)?;
            if spokes.fract() != 0. {
                return Err(invalid("spokes", "Radial supports must be a whole number."));
            }
            grid.spokes = spokes as usize;
            if concentric_style == ConcentricStyle::SpiderWeb && grid.spokes < 3 {
                return Err(invalid(
                    "spokes",
                    "Spider Web concentric pattern requires at least 3 spokes.",
                ));
            }
            if concentric_style == ConcentricStyle::Twisted && grid.spokes < 3 {
                return Err(invalid(
                    "spokes",
                    "Twisted concentric pattern requires at least 3 spokes.",
                ));
            }
            if concentric_style == ConcentricStyle::Wormhole && grid.spokes < 6 {
                return Err(invalid(
                    "spokes",
                    "Wormhole concentric pattern requires at least 6 spokes.",
                ));
            }
            grid.ring_spacing = num("ring_spacing", grid.ring_spacing, 0.4, 500.)?;
            grid.hub_diameter = num("hub_diameter", grid.hub_diameter, 0., 500.)?;
            if grid.ring_spacing - web < 0.2 - 1e-9 {
                return Err(invalid(
                    "ring_spacing",
                    "Ring spacing must exceed Web by at least 0.2 mm.",
                ));
            }
        }
        let extent = match choice("extent", "distance") {
            "distance" => DepthExtent::Distance,
            "to_next" => DepthExtent::ToNext,
            "through_all" => DepthExtent::ThroughAll,
            _ => {
                return Err(invalid(
                    "extent",
                    "must be \"distance\", \"to_next\", or \"through_all\"",
                ));
            }
        };
        if raised && extent != DepthExtent::Distance {
            return Err(invalid(
                "extent",
                "To Next and Through All are only available in Cut mode.",
            ));
        }
        let depth = num("depth", 2.5, 0.05, 500.)?;
        let taper_deg = num("taper", 0., -45., 45.)?;
        if !raised && extent == DepthExtent::ToNext && taper_deg.abs() > 1e-9 {
            return Err(invalid(
                "taper",
                "Taper angle is not supported with To Next.",
            ));
        }
        let margin = num("margin", 1.5, 0., 200.)?;
        let angle_deg = num("angle", 0., -360., 360.)?;
        let straight = match choice("projection", "conformal") {
            "straight" => true,
            "conformal" => false,
            _ => {
                return Err(invalid(
                    "projection",
                    "must be \"conformal\" or \"straight\"",
                ));
            }
        };
        let seed = js_round(num("seed", 0., -1e6, 1e6)?) as i32;
        let irregularity = num("irregularity", 0.7, 0., 1.)?;
        let max_cells = js_round(num("max_cells", 1000., 1., 2000.)?) as usize;
        let max_bands = if faces.len() == 1 {
            14
        } else {
            (13 / faces.len()).clamp(4, 6)
        };
        let grid = GridSpec {
            shape,
            clip,
            size: if shape == CellShape::Concentric {
                grid.ring_spacing - web
            } else {
                size
            },
            web,
            corner_style,
            corner_radius,
            edge_fade,
            angle_deg,
            dot_grid,
            gradient_dir,
            gap_holes,
            sides,
            slot_ratio,
            stripe_end,
            stripe_style,
            wave_amplitude,
            rings,
            seigaiha_style,
            clover_style,
            shippo_style,
            ice_style,
            square_style,
            square_ratio,
            empty_ratio,
            diamond_style,
            diamond_ratio,
            triangle_style,
            triangle_ratio,
            kagome_style,
            kagome_ratio,
            kumiko_style,
            cube_style,
            cube_ratio,
            y_chevron_style,
            voronoi_style,
            concentric_style,
            leaf_vein_style,
            cube_stripes,
            seed,
            irregularity,
            seamless_wrap: v["seamless_wrap"] != false,
            ..grid
        };
        Ok(Self {
            faces,
            region_profiles,
            keepout_profiles,
            anchor,
            align_edge,
            grid,
            shape_name: shape_name.into(),
            margin,
            extent,
            depth,
            taper_deg,
            max_cells,
            max_bands,
            mode,
            raised,
            invert,
            unwrap_bends,
            straight,
            group: v["group_timeline"] != false,
        })
    }
    pub fn multi_cap(&self) -> usize {
        self.max_cells
    }
    pub fn spec(&self, plane: &Plane, wrap_width: Option<f64>, center_origin: bool) -> GridSpec {
        // Match JS Math.imul and zero-fill shift for stable Preview/Apply layouts.
        let mut h = (self.grid.seed as u32).wrapping_mul(2654435761) ^ 0x9e3779b9;
        for (v, factor) in [(plane.origin, 10.), (plane.x_dir, 100.)] {
            for x in v {
                h = (h ^ js_round(x * factor) as i64 as u32).wrapping_mul(0x85ebca6b);
                h ^= h >> 13;
            }
        }
        GridSpec {
            seed: h as i32,
            wrap_width,
            center_origin,
            ..self.grid
        }
    }
    /// Canonical editable parameter map matching the visible fields of the manifest schema.
    pub fn to_form_map(&self) -> Map<String, Value> {
        let mut m = Map::new();
        m.insert(
            "mode".into(),
            json!(match self.mode {
                PatternMode::Cut => "cut",
                PatternMode::Raised => "raised",
                PatternMode::NewBody => "new_body",
            }),
        );
        m.insert("invert".into(), json!(self.invert));
        m.insert("shape".into(), json!(self.shape_name));
        let dot_grid = match self.grid.dot_grid {
            DotGrid::Hexagonal => "hexagonal",
            DotGrid::Square => "square",
            DotGrid::Fibonacci => "fibonacci",
            DotGrid::Gradient => "gradient",
            DotGrid::Packed => "packed",
            DotGrid::Weave => "weave",
            DotGrid::Lattice => "lattice",
        };
        let gradient_dir = match self.grid.gradient_dir {
            GradientDir::Radial => "radial",
            GradientDir::RadialIn => "radial_in",
            GradientDir::Linear => "linear",
            GradientDir::EdgeFade => "edge_fade",
            GradientDir::Random => "random",
        };
        let corner_style = match self.grid.corner_style {
            CornerStyle::Fillet => "fillet",
            CornerStyle::Chamfer => "chamfer",
        };
        let clip = match self.grid.clip {
            CellClip::Snap => "snap",
            CellClip::Free => "free",
            CellClip::Whole => "whole",
        };
        let end_style = match self.grid.stripe_end {
            StripeEnd::Rounded => "rounded",
            StripeEnd::Square => "square",
        };
        let stripe_style = match self.grid.stripe_style {
            StripeStyle::Classic => "classic",
            StripeStyle::Chevron => "chevron",
            StripeStyle::Wave => "wave",
            StripeStyle::WaveAlt => "wave_alt",
        };
        let seigaiha_style = match self.grid.seigaiha_style {
            SeigaihaStyle::Classic => "classic",
            SeigaihaStyle::Flame => "flame",
            SeigaihaStyle::Fountain => "fountain",
            SeigaihaStyle::Plume => "plume",
        };
        let clover_style = match self.grid.clover_style {
            CloverStyle::Classic => "classic",
            CloverStyle::Lattice => "lattice",
            CloverStyle::Petal => "petal",
            CloverStyle::Blossom => "blossom",
            CloverStyle::Moroccan => "moroccan",
            CloverStyle::Rosette => "rosette",
        };
        let shippo_style = match self.grid.shippo_style {
            ShippoStyle::Classic => "classic",
            ShippoStyle::Double => "double",
            ShippoStyle::Interlocking => "interlocking",
            ShippoStyle::Jali => "jali",
            ShippoStyle::Swirl => "swirl",
        };
        let gap_holes = match self.grid.gap_holes {
            GapHoles::None => "none",
            GapHoles::Star => "star",
            GapHoles::Circle => "circle",
        };
        let ice_style = match self.grid.ice_style {
            IceStyle::Classic => "classic",
            IceStyle::Orthogonal => "orthogonal",
            IceStyle::Mondrian => "mondrian",
        };
        let square_style = match self.grid.square_style {
            SquareStyle::Classic => "classic",
            SquareStyle::Pinwheel => "pinwheel",
            SquareStyle::Lattice => "lattice",
            SquareStyle::Tumbled => "tumbled",
            SquareStyle::Deco => "deco",
            SquareStyle::Fretwork => "fretwork",
            SquareStyle::TicTacToe => "tic_tac_toe",
            SquareStyle::Sudoku => "sudoku",
            SquareStyle::Mosaic => "mosaic",
            SquareStyle::Kite => "kite",
            SquareStyle::Bowtie => "bowtie",
        };
        let diamond_style = match self.grid.diamond_style {
            DiamondStyle::Classic => "classic",
            DiamondStyle::Interlaced => "interlaced",
            DiamondStyle::Plaid => "plaid",
            DiamondStyle::Pinwheel => "pinwheel",
            DiamondStyle::Chevron => "chevron",
            DiamondStyle::Bracketed => "bracketed",
            DiamondStyle::Weave => "weave",
            DiamondStyle::Twill => "twill",
        };
        let triangle_style = match self.grid.triangle_style {
            TriangleStyle::Classic => "classic",
            TriangleStyle::Pinwheel => "pinwheel",
            TriangleStyle::HexSplit => "hex_split",
            TriangleStyle::Aperture => "aperture",
            TriangleStyle::Swirl => "swirl",
        };
        let kagome_style = match self.grid.kagome_style {
            KagomeStyle::Classic => "classic",
            KagomeStyle::Aperture => "aperture",
            KagomeStyle::Pinwheel => "pinwheel",
            KagomeStyle::Star => "star",
            KagomeStyle::Shutter => "shutter",
        };
        let kumiko_style = match self.grid.kumiko_style {
            KumikoStyle::Classic => "classic",
            KumikoStyle::Crystal => "crystal",
        };
        let cube_style = match self.grid.cube_style {
            CubeStyle::Classic => "classic",
            CubeStyle::Shaded => "shaded",
            CubeStyle::Hollow => "hollow",
            CubeStyle::Beveled => "beveled",
            CubeStyle::Stepped => "stepped",
        };
        let y_chevron_style = match self.grid.y_chevron_style {
            YChevronStyle::Classic => "classic",
            YChevronStyle::Pinwheel => "pinwheel",
            YChevronStyle::Star => "star",
            YChevronStyle::Arrow => "arrow",
        };
        let voronoi_style = match self.grid.voronoi_style {
            VoronoiStyle::Classic => "classic",
            VoronoiStyle::Cvt => "cvt",
            VoronoiStyle::Manhattan => "manhattan",
            VoronoiStyle::Weighted => "weighted",
        };
        let concentric_style = match self.grid.concentric_style {
            ConcentricStyle::Classic => "classic",
            ConcentricStyle::SpiderWeb => "spider_web",
            ConcentricStyle::Wormhole => "wormhole",
            ConcentricStyle::Twisted => "twisted",
        };
        let leaf_vein_style = match self.grid.leaf_vein_style {
            LeafVeinStyle::Classic => "classic",
            LeafVeinStyle::Foliage => "foliage",
            LeafVeinStyle::Palm => "palm",
        };
        match self.grid.shape {
            CellShape::Polygon => {
                m.insert("dot_grid".into(), json!(dot_grid));
                m.insert("sides".into(), json!(self.grid.sides));
                m.insert("size".into(), json!(self.grid.size));
            }
            CellShape::Circle => {
                m.insert("dot_grid".into(), json!(dot_grid));
                if matches!(self.grid.dot_grid, DotGrid::Square | DotGrid::Hexagonal) {
                    m.insert("gap_holes".into(), json!(gap_holes));
                }
                m.insert("size".into(), json!(self.grid.size));
            }
            CellShape::Clover => {
                m.insert("clover_style".into(), json!(clover_style));
                if self.grid.clover_style == CloverStyle::Classic {
                    m.insert("dot_grid".into(), json!(dot_grid));
                }
                m.insert("size".into(), json!(self.grid.size));
            }
            CellShape::Slot => {
                m.insert("slot_layout".into(), json!(dot_grid));
                if !matches!(self.grid.dot_grid, DotGrid::Weave | DotGrid::Lattice) {
                    m.insert("end_style".into(), json!(end_style));
                }
                m.insert("slot_ratio".into(), json!(self.grid.slot_ratio));
                m.insert("size".into(), json!(self.grid.size));
            }
            CellShape::Stripe => {
                m.insert("stripe_style".into(), json!(stripe_style));
                match self.grid.stripe_style {
                    StripeStyle::Classic => {
                        m.insert("end_style".into(), json!(end_style));
                    }
                    StripeStyle::Chevron => {
                        m.insert("slot_ratio".into(), json!(self.grid.slot_ratio));
                    }
                    StripeStyle::Wave | StripeStyle::WaveAlt => {
                        m.insert("slot_ratio".into(), json!(self.grid.slot_ratio));
                        m.insert("wave_amplitude".into(), json!(self.grid.wave_amplitude));
                        m.insert("end_style".into(), json!(end_style));
                    }
                }
                m.insert("size".into(), json!(self.grid.size));
            }
            CellShape::Seigaiha => {
                m.insert("seigaiha_style".into(), json!(seigaiha_style));
                if matches!(
                    self.grid.seigaiha_style,
                    SeigaihaStyle::Classic | SeigaihaStyle::Fountain | SeigaihaStyle::Plume
                ) {
                    m.insert("rings".into(), json!(self.grid.rings));
                }
                m.insert("size".into(), json!(self.grid.size));
            }
            CellShape::IsometricCube => {
                m.insert("cube_style".into(), json!(cube_style));
                if matches!(self.grid.cube_style, CubeStyle::Hollow | CubeStyle::Beveled) {
                    m.insert("cube_ratio".into(), json!(self.grid.cube_ratio));
                } else {
                    m.insert("stripes".into(), json!(self.grid.cube_stripes));
                }
                m.insert("size".into(), json!(self.grid.size));
            }
            CellShape::IceRay => {
                m.insert("ice_style".into(), json!(ice_style));
                if self.grid.ice_style == IceStyle::Classic {
                    m.insert("stripes".into(), json!(self.grid.cube_stripes));
                }
                m.insert("seed".into(), json!(self.grid.seed));
                m.insert("irregularity".into(), json!(self.grid.irregularity));
                m.insert("size".into(), json!(self.grid.size));
            }
            CellShape::Voronoi => {
                m.insert("voronoi_style".into(), json!(voronoi_style));
                m.insert("seed".into(), json!(self.grid.seed));
                m.insert("irregularity".into(), json!(self.grid.irregularity));
                m.insert("size".into(), json!(self.grid.size));
            }
            CellShape::LeafVein => {
                m.insert("leaf_vein_style".into(), json!(leaf_vein_style));
                if self.grid.leaf_vein_style != LeafVeinStyle::Palm {
                    m.insert("seed".into(), json!(self.grid.seed));
                    m.insert("irregularity".into(), json!(self.grid.irregularity));
                }
                m.insert("size".into(), json!(self.grid.size));
            }
            CellShape::Concentric => {
                m.insert("concentric_style".into(), json!(concentric_style));
                m.insert("spokes".into(), json!(self.grid.spokes));
                m.insert("ring_spacing".into(), json!(self.grid.ring_spacing));
                m.insert("hub_diameter".into(), json!(self.grid.hub_diameter));
            }
            CellShape::Square => {
                m.insert("square_style".into(), json!(square_style));
                if matches!(
                    self.grid.square_style,
                    SquareStyle::Pinwheel
                        | SquareStyle::Lattice
                        | SquareStyle::Fretwork
                        | SquareStyle::Mosaic
                        | SquareStyle::Kite
                        | SquareStyle::Bowtie
                ) {
                    m.insert("square_ratio".into(), json!(self.grid.square_ratio));
                } else if matches!(
                    self.grid.square_style,
                    SquareStyle::TicTacToe | SquareStyle::Sudoku
                ) {
                    m.insert("empty_ratio".into(), json!(self.grid.empty_ratio));
                    m.insert("seed".into(), json!(self.grid.seed));
                } else if self.grid.square_style == SquareStyle::Deco {
                    m.insert("stripes".into(), json!(self.grid.cube_stripes));
                } else if self.grid.square_style == SquareStyle::Classic {
                    m.insert("stripes".into(), json!(self.grid.cube_stripes));
                    if self.grid.cube_stripes > 1 {
                        m.insert("end_style".into(), json!(end_style));
                    }
                }
                m.insert("size".into(), json!(self.grid.size));
            }
            CellShape::Shippo => {
                m.insert("shippo_style".into(), json!(shippo_style));
                m.insert("size".into(), json!(self.grid.size));
            }
            CellShape::Diamond => {
                m.insert("diamond_style".into(), json!(diamond_style));
                if matches!(
                    self.grid.diamond_style,
                    DiamondStyle::Interlaced
                        | DiamondStyle::Chevron
                        | DiamondStyle::Bracketed
                        | DiamondStyle::Weave
                        | DiamondStyle::Twill
                ) {
                    m.insert("diamond_ratio".into(), json!(self.grid.diamond_ratio));
                } else if self.grid.diamond_style == DiamondStyle::Plaid {
                    m.insert("stripes".into(), json!(self.grid.cube_stripes));
                }
                m.insert("size".into(), json!(self.grid.size));
            }
            CellShape::Triangle => {
                m.insert("triangle_style".into(), json!(triangle_style));
                if self.grid.triangle_style == TriangleStyle::Aperture {
                    m.insert("triangle_ratio".into(), json!(self.grid.triangle_ratio));
                }
                m.insert("size".into(), json!(self.grid.size));
            }
            CellShape::Kagome => {
                m.insert("kagome_style".into(), json!(kagome_style));
                if matches!(
                    self.grid.kagome_style,
                    KagomeStyle::Aperture | KagomeStyle::Pinwheel | KagomeStyle::Shutter
                ) {
                    m.insert("kagome_ratio".into(), json!(self.grid.kagome_ratio));
                }
                m.insert("size".into(), json!(self.grid.size));
            }
            CellShape::Kumiko => {
                m.insert("kumiko_style".into(), json!(kumiko_style));
                m.insert("size".into(), json!(self.grid.size));
            }
            CellShape::YChevron => {
                m.insert("y_chevron_style".into(), json!(y_chevron_style));
                m.insert("size".into(), json!(self.grid.size));
            }
        }
        if self.grid.is_gradient() || self.grid.is_packed() {
            m.insert("gradient_dir".into(), json!(gradient_dir));
            m.insert("min_size".into(), json!(self.grid.min_size));
        }
        if self.grid.is_packed() {
            m.insert("seed".into(), json!(self.grid.seed));
        }
        m.insert("web".into(), json!(self.grid.web));
        if self.grid.supports_corner_style() {
            m.insert("corner_style".into(), json!(corner_style));
        }
        if self.grid.supports_corner_radius() {
            m.insert("corner_radius".into(), json!(self.grid.corner_radius));
        }
        if !self.raised {
            let extent = match self.extent {
                DepthExtent::Distance => "distance",
                DepthExtent::ToNext => "to_next",
                DepthExtent::ThroughAll => "through_all",
            };
            m.insert("extent".into(), json!(extent));
        }
        if self.raised || self.extent == DepthExtent::Distance {
            m.insert("depth".into(), json!(self.depth));
        }
        if self.raised || self.extent != DepthExtent::ToNext {
            m.insert("taper".into(), json!(self.taper_deg));
        }
        m.insert("clip".into(), json!(clip));
        m.insert("margin".into(), json!(self.margin));
        if self.grid.supports_edge_fade()
            || ((self.grid.is_gradient() || self.grid.is_packed())
                && self.grid.gradient_dir == GradientDir::EdgeFade)
        {
            m.insert("edge_fade".into(), json!(self.grid.edge_fade));
        }
        m.insert("unwrap_bends".into(), json!(self.unwrap_bends));
        m.insert(
            "projection".into(),
            json!(if self.straight {
                "straight"
            } else {
                "conformal"
            }),
        );
        if self.grid.shape != CellShape::Voronoi || self.grid.is_manhattan_voronoi() {
            m.insert("angle".into(), json!(self.grid.angle_deg));
        }
        m.insert("seamless_wrap".into(), json!(self.grid.seamless_wrap));
        m.insert("max_cells".into(), json!(self.max_cells));
        m.insert("group_timeline".into(), json!(self.group));
        m
    }
}
