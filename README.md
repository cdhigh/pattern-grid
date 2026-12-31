# Pattern Grid for SolidCraft

![Pattern Grid for SolidCraft — Parametric Cut & Raised Patterns](docs/images/cover.png)

**Pattern Grid** is a [SolidCraft](https://solidcraft.io) plugin for applying geometric cut (deboss/perforation) or raised (emboss/texture) cell patterns across both flat and curved 3D faces — including cylinders, cones, spheres, torus, revolved bodies, lofted tubes, and freeform walls.

---

## Key Features

- **18 Pattern Shapes**
  - **Polygon** (3–16 sides, default hexagon / honeycomb; supports Hexagonal, Square, Fibonacci, Gradient & Packed layouts)
  - **Square** (classic solid grid, or basketweave hatched squares with `2–8` alternating orthogonal **Stripes** and rounded or square ends)
  - **Diamond** (Classic 0° knurling / grid, **Interlaced** double-bar lattice with diagonal crosses & adjustable **Small ratio**, **Plaid** multi-bar diamond grid with `1–8` narrow band **Stripes**, **Pinwheel** mirrored diagonal lattice in orthogonal frames, **Chevron** alternating L-framed diamond lattice with adjustable **Small ratio**, or **Bracketed** diamonds framed by four corner chevrons with adjustable **Small ratio**)
  - **Triangle** (Classic isogrid triangulation, **Pinwheel** 6-fold rotational chiral trapezoid pinwheel, **Hex Split** mirrored split-hexagon 60°/120° trapezoids, or **Aperture** three-blade shutter swirl around a central triangle with adjustable **Center ratio**)
  - **Circle** (Hexagonal, Square, Fibonacci, Gradient, or organic **Packed** circumcircle layout; Square & Hexagonal layouts also support interstitial **Gap holes** — curved **Star** or secondary **Circle**)
  - **Concentric** (circular fan grille — **Classic** outward circular rings, **Spider Web** inward-curving scalloped arcs, or **Wormhole** 3D perspective gravity-well funnel with uniform **Web** ribs and 4-arc smooth openings — with configurable radial spokes, ring spacing, and center hub)
  - **Slot** (rounded stadium slots or square-ended brick/rectangle tiles with adjustable length-to-width ratio `1.0–8.0` and optional corner radius; pair Square ends with Hexagonal layout for brick-bond patterns)
  - **Stripe** (rounded or square ends, ideal for bottle-cap ribs and louver vents)
  - **Quatrefoil** (Classic standalone quatrefoils or **Lattice** cross-grid fretwork passing through checkerboard quatrefoils with exact circular arcs)
  - **Seigaiha** (Japanese wave fans with 2–6 concentric arcs)
  - **Shippo** (traditional overlapping-circle arc lattice — **Classic** four-pointed concave stars & petals, **Double** full-grid diamonds, shields & spindles, or **Interlocking** woven triangular-lattice circles with 3-arm concave stars & Reuleaux triangles)
  - **Kumiko** & **Kagome** (traditional star & woven trihexagonal lattice patterns)
  - **Isometric Cube** (Rhombille tumbling-block tiling with `1–8` parallel **Stripes** per face)
  - **Y-Chevron** (nested tri-axial Y-weave chevrons)
  - **Ice Ray** & **Voronoi** (organic procedural patterns with **Seed** and **Irregularity** controls; **Ice Ray** supports **Classic** oblique T-junction lattice with optional `2–8` parallel **Stripes** and bolder primary divider ribs, or **Orthogonal** interlocking L-shaped fretwork; **Voronoi** supports **Classic** jittered Voronoi, **CVT (Relaxed)** Lloyd-relaxed equal-area organic foam, **Manhattan (L1)** 0°/45°/90° stepped walls with **Grid angle** rotation, or **Weighted (Power)** multi-scale Laguerre Voronoi)
  - **Leaf Vein** grows from one off-center root along the longer axis. The main vein tapers into a network of finer branches and closed loops. **Angle** rotates growth on flat faces. **Seed** changes the layout, **Irregularity** changes spacing and curvature, and **Web** scales the vein widths. Fine connections can be narrower than the Web value.

![18 Parametric Pattern Shapes](docs/images/patterns-catalog.png)

- **Flexible Layouts & Variant Styles**: Hexagonal, Square, Fibonacci spiral, **Gradient** (Polygon, Circle, Slot, Quatrefoil), and organic **Packed** circumcircle packing (Circle & Polygon) — supporting **Radial (center → edge)**, **Radial (edge → center)**, **Linear (along angle)**, **Edge fade (boundary → interior)**, and **Random (organic)** size transitions with configurable **Min size** and **Seed** (for Circle in non-Whole clip, large residual curved-triangle pockets along the outer boundary are automatically cut out while keeping the interior strictly circular).

![Variant Styles, Hatches & Organic Packing](docs/images/styles-layouts.png)
- **Flat, Curved & Multi-Face Seamless Stitching**:
  - **Conformal wrap** follows cylinders (with seamless 360° wrap), cones, spheres (with constant radial depth), torus, revolved surfaces, and freeform walls.
  - **Straight cut** projects along a single direction across planar or curved faces.
  - **Coplanar & Coaxial Stitching**: Selecting multiple coplanar flat faces or coaxial cylindrical bands automatically aligns their coordinate frame, grid phase, and procedural/gradient continuity across face boundaries.
  - **Seamless Across Bends (Optional)**: Enable **Seamless across bends** to unwrap adjacent flat, chamfered, and filleted faces sharing parallel edges into one continuous pattern with no solid border between them.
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
3. Under **Pattern**, choose **Cell shape**, optional **Style** / **Stripes** / **Gap holes** / **End style** / **Layout** / **Gradient direction** / **Min size**, **Cell size**, **Web**, and optional **Corner style** & **Corner radius**.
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

