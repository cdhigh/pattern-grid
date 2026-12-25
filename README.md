# Pattern Grid for SolidCraft

![Pattern Grid for SolidCraft — Parametric Cut & Raised Patterns](docs/images/cover.png)

**Pattern Grid** is a [SolidCraft](https://solidcraft.io) plugin for applying geometric cut (deboss/perforation) or raised (emboss/texture) cell patterns across both flat and curved 3D faces — including cylinders, cones, spheres, torus, revolved bodies, lofted tubes, and freeform walls.

---

## Key Features

- **15 Pattern Shapes**
  - **Polygon** (3–16 sides, default hexagon / honeycomb)
  - **Square**, **Diamond** (0° knurling / diamond grip), **Triangle**, **Circle**
  - **Concentric** (circular fan grille with configurable radial spokes, ring spacing, and center hub)
  - **Slot** (stadium slots with adjustable length-to-width ratio)
  - **Stripe** (rounded or square ends, ideal for bottle-cap ribs and louver vents)
  - **Quatrefoil**
  - **Seigaiha** (Japanese wave fans with 2–6 concentric arcs)
  - **Kumiko** & **Kagome** (traditional lattice patterns)
  - **Ice Ray** & **Voronoi** (organic procedural patterns with seed and irregularity controls)
  - **Leaf Vein** grows from one off-center root along the longer axis. The main vein tapers into a network of finer branches and closed loops. **Angle** rotates growth on flat faces. **Seed** changes the layout, **Irregularity** changes spacing and curvature, and **Web** scales the vein widths. Fine connections can be narrower than the Web value.

![15 Parametric Pattern Shapes](docs/images/patterns-catalog.png)

- **Flexible Layouts**: Hexagonal, Square, and Fibonacci spiral layouts (for Polygon, Circle, Slot, and Quatrefoil), plus concentric radial **Gradient** layout for Circle (largest at center, tapering outward to a configurable minimum diameter).
- **Flat & Curved Surface Support**:
  - **Conformal wrap** follows cylinders (with seamless 360° wrap), cones, spheres (with constant radial depth), torus, revolved surfaces, and freeform walls.
  - **Straight cut** projects along a single direction across planar or curved faces.
- **Cut or Raised Mode**: Cut vent grilles, weight-reduction pockets, or through-holes, or raise textured grip surfaces.
- **Edge Clipping & Margins**: Choose **Snap** (cut along grid lines), **Free** (trim to boundary), or **Whole cells only**, plus a configurable border **Margin**.
- **Editable Saved Patterns**: Patterns are grouped as **PG** on the timeline and saved inside `.sc` designs so you can edit parameters, rebuild after upstream changes, or delete them cleanly in one Undo step.

![Curved Surfaces, Cut & Raised Showcase](docs/images/curved-surfaces.png)

---

## Installation

> Requires **SolidCraft 0.71.0** or newer.

1. Download `pattern-grid.zip` from the latest release (or install directly from the GitHub repository URL in SolidCraft).
2. In SolidCraft, open **File › Preferences › Plugins** (or **File › Settings › Plugins…**).
3. Click **Install plugin…** and select `pattern-grid.zip` (or **Install from URL…** and paste the repository URL).
4. Review the manifest and click **Install**. No restart is required.

After installation, a single **Pattern Grid** button appears on the **Model** and **Surface** ribbon tabs.

---

## How to Use

### Creating a Pattern

1. Click **Pattern Grid** on the **Model** or **Surface** tab (or **Plugins › Pattern Grid › Pattern Grid**).
2. Select one or more **Target faces** in the 3D viewport.
3. Choose **Mode** (**Cut** or **Raised**) and **Cell shape**, then adjust parameters such as **Cell size**, **Web** (wall width between cells), **Depth**, **Edge clip**, and **Margin**.
4. *(Optional)* Toggle **Advanced** to configure **Grid angle**, **Seamless 360°**, **Projection** (**Conformal wrap** vs. **Straight cut**), **Max cells**, and **Group as PG**.
5. Inspect the live 3D preview and click **Run**.

All sketches and modeling operations generated for the pattern are grouped into a **PG** folder on the timeline, and the pattern settings are automatically stored inside your `.sc` design.

### Editing, Rebuilding, or Deleting an Existing Pattern

To avoid cluttering your workspace, the management panel stays hidden until you need it.

1. Open **Plugins › Pattern Grid › Pattern Grid Panel** from the menu bar to show the docked **Pattern Grid** panel.
2. Click a saved pattern row to highlight its target face(s) in the 3D viewport, or double-click to edit:
   - **Edit** *(or double-click a row)*: Opens the **Edit Pattern Grid** dialog pre-filled with the saved parameters and target faces. SolidCraft starts populated edit forms with **Preview** turned off by default — tick **Preview** if you want live 3D preview while adjusting parameters, then click **Update Pattern**. The plugin automatically rolls back to just before the old **PG** group, rebuilds it in place, and restores downstream features as a single Undo step.
   - **Rebuild**: Re-generates the selected pattern in place against updated upstream geometry (for example, after resizing the base body).
   - **Delete**: Removes the pattern's **PG** timeline group/features and clears its stored entry.
   - **Refresh**: Manually syncs the status column (`OK`, `Partial`, `Missing`, `Suppressed`, `Error`, `Rolled back`) with the current timeline.

---

## Notes & Limitations

- **Save as `.sc` to keep edit history**: Saved pattern definitions use SolidCraft's per-design plugin storage, which is supported by `.sc` design files (plain `.json` design files cannot carry plugin storage).
- **Downstream references on hole walls**: Editing or rebuilding regenerates the pattern geometry in place. Features attached to untouched faces of the body remain intact, while downstream features attached directly to regenerated hole walls (such as fillets on cut cell edges) may need re-selection.
- **Upstream dimension changes**: Resizing the base body does not automatically re-run plugin code; open the **Pattern Grid Panel** and click **Rebuild** to refit the pattern to the updated face.
- **Dense patterns & host budgets**: Very dense grids on large or multi-face selections may approach SolidCraft's default command budget or cell cap (`Max cells`, up to 2000). Increase **Cell size** or **Web**, or lower **Max cells** if a warning appears.
- **Concentric mode tips**: **Ring spacing** must exceed **Web** by at least `0.2 mm`. On convex spheres, cut depth is automatically kept below the sphere radius.

