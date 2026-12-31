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
        let unwrap_bends = v["unwrap_bends"] == true;
        let shape_name = choice("shape", "polygon");
        let shape = serde_json::from_value(Value::from(shape_name))
            .map_err(|_| invalid("shape", format!("unsupported shape \"{shape_name}\"")))?;
        let quatrefoil_style = match choice("quatrefoil_style", "classic") {
            "classic" => QuatrefoilStyle::Classic,
            "lattice" => QuatrefoilStyle::Lattice,
            _ => {
                return Err(invalid(
                    "quatrefoil_style",
                    "must be \"classic\" or \"lattice\"",
                ));
            }
        };
        let is_lattice_quatrefoil =
            shape == CellShape::Quatrefoil && quatrefoil_style == QuatrefoilStyle::Lattice;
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
            _ => {
                return Err(invalid(
                    layout_field,
                    "must be \"hexagonal\", \"square\", \"fibonacci\", \"gradient\", or \"packed\"",
                ));
            }
        };
        if dot_grid == DotGrid::Gradient
            && !matches!(
                shape,
                CellShape::Circle | CellShape::Polygon | CellShape::Slot | CellShape::Quatrefoil
            )
        {
            return Err(invalid(
                "dot_grid",
                "\"gradient\" layout is only supported for polygon, circle, slot, or quatrefoil shapes",
            ));
        }
        if dot_grid == DotGrid::Packed
            && !is_lattice_quatrefoil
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
        if dot_grid == DotGrid::Gradient
            && !is_lattice_quatrefoil
            && gradient_dir == GradientDir::Random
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
        let slot_ratio = num("slot_ratio", 2.5, 1.0, 8.)?;
        let stripe_end = match choice("end_style", "rounded") {
            "rounded" => StripeEnd::Rounded,
            "square" => StripeEnd::Square,
            _ => {
                return Err(invalid("end_style", "must be \"rounded\" or \"square\""));
            }
        };
        let rings = js_round(num("rings", 3., 2., 6.)?) as usize;
        let shippo_style = match choice("shippo_style", "classic") {
            "classic" => ShippoStyle::Classic,
            "double" => ShippoStyle::Double,
            "interlocking" => ShippoStyle::Interlocking,
            _ => {
                return Err(invalid(
                    "shippo_style",
                    "must be \"classic\", \"double\", or \"interlocking\"",
                ));
            }
        };
        let ice_style = match choice("ice_style", "classic") {
            "classic" => IceStyle::Classic,
            "orthogonal" => IceStyle::Orthogonal,
            _ => {
                return Err(invalid(
                    "ice_style",
                    "must be \"classic\" or \"orthogonal\"",
                ));
            }
        };
        let diamond_style = match choice("diamond_style", "classic") {
            "classic" => DiamondStyle::Classic,
            "interlaced" => DiamondStyle::Interlaced,
            "plaid" => DiamondStyle::Plaid,
            "pinwheel" => DiamondStyle::Pinwheel,
            "chevron" => DiamondStyle::Chevron,
            "bracketed" => DiamondStyle::Bracketed,
            _ => {
                return Err(invalid(
                    "diamond_style",
                    "must be \"classic\", \"interlaced\", \"plaid\", \"pinwheel\", \"chevron\", or \"bracketed\"",
                ));
            }
        };
        let diamond_ratio = num("diamond_ratio", 0.5, 0.15, 0.85)?;
        let triangle_style = match choice("triangle_style", "classic") {
            "classic" => TriangleStyle::Classic,
            "pinwheel" => TriangleStyle::Pinwheel,
            "hex_split" => TriangleStyle::HexSplit,
            "aperture" => TriangleStyle::Aperture,
            _ => {
                return Err(invalid(
                    "triangle_style",
                    "must be \"classic\", \"pinwheel\", \"hex_split\", or \"aperture\"",
                ));
            }
        };
        let triangle_ratio = num("triangle_ratio", 0.5, 0.15, 0.85)?;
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
            _ => {
                return Err(invalid(
                    "concentric_style",
                    "must be \"classic\", \"spider_web\", or \"wormhole\"",
                ));
            }
        };
        let default_stripes = if shape == CellShape::Diamond && diamond_style == DiamondStyle::Plaid
        {
            3.
        } else {
            1.
        };
        let cube_stripes = js_round(num("stripes", default_stripes, 1., 8.)?) as usize;
        let size = num("size", 6., 0.4, 500.)?;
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
            && !is_lattice_quatrefoil
            && matches!(
                shape,
                CellShape::Circle | CellShape::Polygon | CellShape::Slot | CellShape::Quatrefoil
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
        if shape == CellShape::Triangle
            && triangle_style == TriangleStyle::Aperture
            && size < 1.0 - 1e-9
        {
            return Err(invalid(
                "size",
                "Cell size must be at least 1.0 mm for Aperture triangle.",
            ));
        }
        if is_lattice_quatrefoil {
            let min_size = 2. * web + 0.8;
            if size < min_size - 1e-9 {
                return Err(invalid(
                    "size",
                    format!(
                        "Cell size must be at least {min_size:.1} mm for Lattice quatrefoil with {web} mm web."
                    ),
                ));
            }
        }
        if (shape == CellShape::Square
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
            let default_spokes = if concentric_style == ConcentricStyle::Wormhole {
                20.
            } else {
                grid.spokes as f64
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
            rings,
            quatrefoil_style,
            shippo_style,
            ice_style,
            diamond_style,
            diamond_ratio,
            triangle_style,
            triangle_ratio,
            voronoi_style,
            concentric_style,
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
        let quatrefoil_style = match self.grid.quatrefoil_style {
            QuatrefoilStyle::Classic => "classic",
            QuatrefoilStyle::Lattice => "lattice",
        };
        let shippo_style = match self.grid.shippo_style {
            ShippoStyle::Classic => "classic",
            ShippoStyle::Double => "double",
            ShippoStyle::Interlocking => "interlocking",
        };
        let gap_holes = match self.grid.gap_holes {
            GapHoles::None => "none",
            GapHoles::Star => "star",
            GapHoles::Circle => "circle",
        };
        let ice_style = match self.grid.ice_style {
            IceStyle::Classic => "classic",
            IceStyle::Orthogonal => "orthogonal",
        };
        let diamond_style = match self.grid.diamond_style {
            DiamondStyle::Classic => "classic",
            DiamondStyle::Interlaced => "interlaced",
            DiamondStyle::Plaid => "plaid",
            DiamondStyle::Pinwheel => "pinwheel",
            DiamondStyle::Chevron => "chevron",
            DiamondStyle::Bracketed => "bracketed",
        };
        let triangle_style = match self.grid.triangle_style {
            TriangleStyle::Classic => "classic",
            TriangleStyle::Pinwheel => "pinwheel",
            TriangleStyle::HexSplit => "hex_split",
            TriangleStyle::Aperture => "aperture",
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
            CellShape::Quatrefoil => {
                m.insert("quatrefoil_style".into(), json!(quatrefoil_style));
                if self.grid.quatrefoil_style == QuatrefoilStyle::Classic {
                    m.insert("dot_grid".into(), json!(dot_grid));
                }
                m.insert("size".into(), json!(self.grid.size));
            }
            CellShape::Slot => {
                m.insert("slot_layout".into(), json!(dot_grid));
                m.insert("end_style".into(), json!(end_style));
                m.insert("slot_ratio".into(), json!(self.grid.slot_ratio));
                m.insert("size".into(), json!(self.grid.size));
            }
            CellShape::Stripe => {
                m.insert("end_style".into(), json!(end_style));
                m.insert("size".into(), json!(self.grid.size));
            }
            CellShape::Seigaiha => {
                m.insert("rings".into(), json!(self.grid.rings));
                m.insert("size".into(), json!(self.grid.size));
            }
            CellShape::IsometricCube => {
                m.insert("stripes".into(), json!(self.grid.cube_stripes));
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
                m.insert("seed".into(), json!(self.grid.seed));
                m.insert("irregularity".into(), json!(self.grid.irregularity));
                m.insert("size".into(), json!(self.grid.size));
            }
            CellShape::Concentric => {
                m.insert("concentric_style".into(), json!(concentric_style));
                m.insert("spokes".into(), json!(self.grid.spokes));
                m.insert("ring_spacing".into(), json!(self.grid.ring_spacing));
                m.insert("hub_diameter".into(), json!(self.grid.hub_diameter));
            }
            CellShape::Square => {
                m.insert("stripes".into(), json!(self.grid.cube_stripes));
                if self.grid.cube_stripes > 1 {
                    m.insert("end_style".into(), json!(end_style));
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
                    DiamondStyle::Interlaced | DiamondStyle::Chevron | DiamondStyle::Bracketed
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
            CellShape::Kumiko | CellShape::Kagome | CellShape::YChevron => {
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
