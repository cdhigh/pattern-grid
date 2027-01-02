# Pattern Grid for SolidCraft

![Pattern Grid for SolidCraft — Parametric Cut & Raised Patterns](docs/images/cover.png)

**Pattern Grid** is a [SolidCraft](https://solidcraft.io) plugin for applying geometric cut (deboss/perforation) or raised (emboss/texture) cell patterns across both flat and curved 3D faces — including cylinders, cones, spheres, torus, revolved bodies, lofted tubes, and freeform walls.

---

## Key Features

- **18 Pattern Shapes (75+ Built-in Styles & Layouts)**
  - **Polygon** (3–16 sides, default hexagon / honeycomb; supports Hexagonal, Square, Fibonacci, Gradient & Packed layouts)
  - **Square** (Classic solid grid or basketweave hatched squares with `2–8` alternating orthogonal **Stripes** and rounded or square ends, **Pinwheel** Pythagorean two-square pinwheel tiling with adjustable **Small ratio**, **Lattice** cross-linked checkerboard squares with adjustable **Small ratio**, **Tumbled** equal-size alternating 0°/45° squares with closed-waist trapezoid pockets, **Deco** Art Deco overlapping nested 45° square scales with `2–8` **Stripes**, **Fretwork** cross-spoked nested 45° squares with adjustable **Small ratio**, **Tic-Tac-Toe** continuous dashed-slot stencil grid with seeded no-three-in-a-row X/O marks and adjustable **Empty ratio**, **Sudoku** continuous dashed-slot stencil grid with rounded-arc `1–9` paint-stencil digits (8-neighbor and 3×3/9-cell Sudoku unique), **Seed**, and adjustable **Empty ratio** (keeping at least one digit per 3×3 block), **Mosaic** 2×2 mirrored diagonal-link square tiles with L-brackets, beveled corners, and adjustable **Small ratio**, **Kite** chiral 60°/90°/120°/90° right-kite pinwheels framing tilted squares with adjustable **Small ratio**, or **Bowtie** interlocking 0°/90° pinched hourglass tiles with adjustable **Small ratio**)
  - **Diamond** (Classic 0° knurling / grid, **Interlaced** double-bar lattice with diagonal crosses & adjustable **Small ratio**, **Plaid** multi-bar diamond grid with `1–8` narrow band **Stripes**, **Pinwheel** mirrored diagonal lattice in orthogonal frames, **Chevron** alternating L-framed diamond lattice with adjustable **Small ratio**, **Bracketed** diamonds framed by four corner chevrons with adjustable **Small ratio**, **Weave** 45° interlaced basketweave strips framing diamond openings with adjustable **Small ratio**, or **Twill** tall ±63° 3×3 rhombic twill weave pairing slender diamonds with four elongated parallelogram strips and adjustable **Small ratio**)
  - **Triangle** (Classic isogrid triangulation, **Pinwheel** 6-fold rotational chiral trapezoid pinwheel, **Hex Split** mirrored split-hexagon 60°/120° trapezoids, **Aperture** three-blade shutter swirl around a central triangle with adjustable **Center ratio**, or **Swirl** chiral 120°-arc wavy equilateral triangles meeting in 6-way vortices)
  - **Circle** (Hexagonal, Square, Fibonacci, Gradient, or organic **Packed** circumcircle layout; Square & Hexagonal layouts also support interstitial **Gap holes** — curved **Star** or secondary **Circle**)
  - **Concentric** (circular fan grille — **Classic** outward circular rings, **Spider Web** inward-curving scalloped arcs, **Wormhole** 3D perspective gravity-well funnel with uniform **Web** ribs and 4-arc smooth openings, or **Twisted** concentric pursuit polygons spiraling inward — default `4` **Spokes** for twisted concentric squares, with optional **Corner radius** — with configurable radial spokes, ring spacing, and center hub)
  - **Slot** (rounded stadium slots, square-ended brick/rectangle tiles, **Weave** ±45° herringbone 4-arc ovals with exact concave-arc interstitial diamond pockets, or **Lattice** orthogonal 0°/90° 4-arc oval trellis framing large concave cushion squares and 4-pointed node stars — with adjustable length-to-width ratio `1.0–8.0` and optional corner radius; pair Square ends with Hexagonal layout for brick-bond patterns)
  - **Stripe** (**Classic** parallel louvers with rounded or square ends, ideal for bottle-cap ribs and louver vents; **Chevron** 45° herringbone stripes divided by continuous vertical ribs with configurable **Length ratio** `1.0–8.0` and optional corner radius; or **Wave** / **Wave (Opposed)** exact circular-arc wavy stripes — in-phase parallel or 180° mirrored — with configurable **Length ratio**, **Wave amplitude** `0.1–1.0`, and rounded or square ends)
  - **Clover** (Classic standalone four-leaf clovers, **Lattice** cross-grid fretwork passing through checkerboard clovers, **Petal** 2×2 four-petal teardrop clovers with interstitial 4-pointed concave stars, **Blossom** checkerboard alternating 0°/45° four-leaf clovers, **Moroccan** pointed ogee clovers with circular ring hubs and concave diamond pockets, or **Rosette** square-framed breeze-block rosettes with a central oculus, four pointed edge arches, and concave corner pockets — all with exact circular arcs)
  - **Seigaiha** (**Classic** Japanese wave fans with 2–6 concentric arcs, **Flame** alternating mirrored S-arc flame scales, **Fountain** Art Deco staggered fans of radiating teardrop fronds with 2–6 symmetric side pairs, or **Plume** staggered alternating mirrored S-curved flame plumes with 2–6 parallel pointed wisps)
  - **Shippo** (traditional overlapping-circle arc lattice — **Classic** four-pointed concave stars & petals, **Double** full-grid diamonds, shields & spindles, **Interlocking** woven triangular-lattice circles with 3-arm concave stars & Reuleaux triangles, **Jali** Kagome overlapping-circle screen with concave hexagons, pinched curved diamonds & three-lobe trefoils, or **Swirl** chiral 4-fold circles, tilted 4-pointed concave stars & S-shaped tangent-arc ribbons)
  - **Kumiko** & **Kagome** (traditional star & trihexagonal lattice patterns; **Kumiko** supports **Classic** Asanoha star-in-triangle weave or **Crystal** dual-scale honeycomb overlay of 6-triangle star rosettes framed by symmetric pentagon facets; **Kagome** supports **Classic** 3.6.3.6 hexagon-and-triangle weave, **Aperture** six-blade chiral parallelogram shutter swirl around regular hexagons, **Pinwheel** chiral shifted Kagome with enlarged interlocking triangles forming T-junctions around regular hexagons, **Star** six-pointed hexagram-and-hexagon lattice, or **Shutter** hex-framed six-blade camera iris around a central hexagon — with adjustable **Center ratio** on Aperture, Pinwheel, and Shutter)
  - **Isometric Cube** (**Classic** Rhombille tumbling-block tiling with `1–8` parallel **Stripes** per face, **Shaded** 3-tone optical-depth cubes with open top, louvered left & cross-hatched right faces and `2–8` **Stripes**, **Hollow** recessed cube-in-cube frames with adjustable **Inner ratio**, **Beveled** chamfered 3D blocks with front corner triangles and adjustable **Inner ratio**, or **Stepped** concentric 3D terrace staircase cubes with `2–8` **Stripes**)
  - **Y-Chevron** (**Classic** nested tri-axial Y-weave chevrons, **Pinwheel** Arabian 3-blade hooked-chevron pinwheel truss around central equilateral triangles, **Star** Arabian 6-pointed star & Z-meander lattice, or **Arrow** 4-way interlocking 15° T-arrow tessellation)
  - **Ice Ray** & **Voronoi** (organic procedural patterns with **Seed** and **Irregularity** controls; **Ice Ray** supports **Classic** oblique T-junction lattice with optional `2–8` parallel **Stripes** and bolder primary divider ribs, **Orthogonal** interlocking L-shaped fretwork, or **Mondrian** recursive axis-aligned rectangular panel grid; **Voronoi** supports **Classic** jittered Voronoi, **CVT (Relaxed)** Lloyd-relaxed equal-area organic foam, **Manhattan (L1)** 0°/45°/90° stepped walls with **Grid angle** rotation, or **Weighted (Power)** multi-scale Laguerre Voronoi)
  - **Leaf Vein** supports **Classic** rooted botanical venation growing from one off-center root along the longer axis, **Foliage** overlapping veined leaves with bolder outer rims/midribs and arched lateral veins, or **Palm** 3-way 120°-rotated radiating fan-palm fronds with crescent eye hubs. **Angle** rotates growth on flat faces. **Seed** and **Irregularity** tune Classic & Foliage layouts, and **Web** scales the rib widths.

![18 Parametric Pattern Shapes](docs/images/patterns-catalog.png)

- **Flexible Layouts & Variant Styles**: 60+ named style variants across 16 shapes plus Hexagonal, Square, Fibonacci spiral, **Gradient** (Polygon, Circle, Slot, Clover), and organic **Packed** circumcircle packing (Circle & Polygon) — supporting **Radial (center → edge)**, **Radial (edge → center)**, **Linear (along angle)**, **Edge fade (boundary → interior)**, and **Random (organic)** size transitions with configurable **Min size** and **Seed** (for Circle in non-Whole clip, large residual curved-triangle pockets along the outer boundary are automatically cut out while keeping the interior strictly circular).

![Variant Styles, Lattices & Organic Packing](docs/images/styles-layouts.png)
- **Flat, Curved & Multi-Face Seamless Stitching**:
  - **Conformal wrap** follows cylinders (with seamless 360° wrap and exact analytical full-circumference horizontal stripe rings), cones, spheres (with constant radial depth), torus, revolved surfaces, and freeform / twisted walls (tilting local patches to surface normals).
  - **Straight cut** projects along a single direction across planar or curved faces.
  - **Coplanar & Coaxial Stitching**: Selecting multiple coplanar flat faces or coaxial cylindrical bands automatically aligns their coordinate frame, grid phase, and procedural/gradient continuity across face boundaries.
  - **Seamless Across Bends**: Enabled by default — unwraps adjacent flat, chamfered, and filleted faces sharing parallel edges into one continuous pattern with no solid border between them (can be unchecked in **Advanced**).
- **Cut, Raised, New Body & Invert Modes**: Cut blind recesses, **To Next** first-wall openings (flat faces), or **Through All** perforations (flat faces or straight cut); raise textured grip surfaces; or extrude a standalone **New body** (defaults **Invert (keep frame)** on to produce a single perforated grille body; if **Invert** is unchecked and multiple cell bodies are created, they are automatically grouped into one **PG** browser folder). Toggle **Invert (keep frame)** on flat faces to cut or extrude the surrounding web/frame instead of the cells, with optional **Taper angle** (±45° draft) and **Corner radius** (**Fillet** exact DXF arcs or **Chamfer** bevels, plus junction smoothing on **Leaf Vein**).
- **Region Masks, Keep-outs & Alignment**: Restrict patterns to closed sketch **Region profiles** (including arcs, splines/NURBS, and multi-region unions), exclude **Keep-out profiles** (logos, bosses, mounting holes, including hollow/annular keep-outs), pin the layout to an **Origin anchor** (vertex or sketch point), and align the 0° lattice axis to an **Align edge**.
- **Exact-Arc Edge Clipping, Margins & Edge Fade**: Choose **Snap** (cut along grid lines), **Free** (trim to boundary — preserving exact DXF circular arcs on clipped circles, slots, concentric rings, and Seigaiha arcs), or **Whole cells only**, plus configurable border **Margin** and soft **Edge fade** boundary shrinking.
- **Editable Saved Patterns, Open Area % & Outdated Detection**: Patterns are collected into a single **PG** timeline folder and saved inside `.sc` designs with live **Open %** reporting, automatic **Outdated** detection after upstream resizes, **Suppress**, and single-Undo **Edit** / **Rebuild** / **Delete**.

![Curved Surfaces, Cut & Raised Showcase](docs/images/curved-surfaces.png)

---

## Installation

> Requires **SolidCraft 0.71.0** or newer.

1. Download `pattern-grid.zip` from the latest release (or install directly from the GitHub repository URL in SolidCraft).
2. In SolidCraft, open **File › Preferences › Plugins** (or **File › Settings › Plugins…**).
3. Click **Install plugin…** and select `pattern-grid.zip` (or **Install from URL…** and paste the repository URL).
4. Review the manifest and click **Install**. No restart is required.

After installation, a single **Pattern Grid** button appears on the **Model** ribbon tab.

---

## How to Use

### Creating a Pattern

1. Click **Pattern Grid** on the **Model** tab (or **Plugins › Pattern Grid › Create Pattern**).
2. Select one or more **Target faces** in the 3D viewport.
3. Under **Pattern**, choose **Cell shape**, optional **Style** / **Stripes** / **Gap holes** / **End style** / **Layout** / **Gradient direction** / **Min size** / style-specific proportions (**Small ratio**, **Center ratio**, **Inner ratio**, **Empty ratio**, **Wave amplitude**), **Cell size**, **Web**, and optional **Corner style** & **Corner radius**.
4. Under **Depth & Edge**, choose **Mode** (**Cut**, **Raised**, or **New body**), optional **Invert (keep frame)**, **Depth mode** (**Distance**, **To Next**, or **Through All** for Cut), **Depth**, optional **Taper angle**, **Edge clip**, **Margin**, and optional **Edge fade**.
5. *(Optional)* Expand **Region & Alignment (Optional)** to select sketch **Region profiles**, **Keep-out profiles**, an **Origin anchor**, or an **Align edge**.
6. *(Optional)* Expand **Advanced** to configure **Projection**, **Grid angle**, **Seamless 360°**, **Seamless across bends**, **Max cells**, and **Group as PG**.
7. Inspect the live 3D preview and click **Run**.

All sketches and modeling operations generated for the pattern are grouped into one **PG** folder on the timeline, and the pattern settings (including open area % and face fingerprints) are automatically stored inside your `.sc` design.

### Editing, Rebuilding, Suppressing, or Deleting an Existing Pattern

To avoid cluttering your workspace, the management panel stays hidden until you need it.

1. Open **Plugins › Pattern Grid › Manage Patterns** (or click the **Pattern Grid** ribbon group) to show the docked **Pattern Grid** panel, showing each pattern's shape, size, depth, **Open %**, and live **Status** (`OK`, `Outdated`, `Suppressed`, `Partial`, `Missing`, `Error`, `Rolled back`).
2. Click a saved pattern row to highlight its target face(s) in the 3D viewport, or double-click to edit:
   - **Edit** *(or double-click a row)*: Opens the **Edit Pattern Grid** dialog pre-filled with the saved parameters, target faces, and region/alignment picks. SolidCraft starts populated edit forms with **Preview** turned off by default — tick **Preview** if you want live 3D preview while adjusting parameters, then click **Update Pattern**. The plugin automatically rolls back to just before the old **PG** folder, rebuilds it in place, and restores downstream features as a single Undo step.
   - **Rebuild**: Re-generates the selected pattern in place against updated upstream geometry (for example, after resizing the base body).
   - **Suppress**: Toggles suppression of all timeline features belonging to the selected pattern in one Undo step, letting you pause dense patterns while working on other features.
   - **Delete**: Removes the pattern's timeline folder/features and clears its stored entry.

---

## Notes & Limitations

- **Save as `.sc` to keep edit history**: Saved pattern definitions use SolidCraft's per-design plugin storage, which is supported by `.sc` design files (plain `.json` design files cannot carry plugin storage).
- **Downstream references on hole walls**: Editing or rebuilding regenerates the pattern geometry in place. Features attached to untouched faces of the body remain intact, while downstream features attached directly to regenerated hole walls (such as fillets on cut cell edges) may need re-selection.
- **Upstream dimension changes**: Resizing the base body does not automatically re-run plugin code; open the **Pattern Grid Panel** and click **Rebuild** to refit the pattern to the updated face.
- **Dense patterns & host budgets**: Very dense grids on large or multi-face selections may approach SolidCraft's default command budget or cell cap (`Max cells`, up to 2000). Increase **Cell size** or **Web**, or lower **Max cells** if a warning appears.
- **Concentric mode tips**: **Ring spacing** must exceed **Web** by at least `0.2 mm`. On convex spheres, cut depth is automatically kept below the sphere radius.

