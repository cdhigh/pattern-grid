import {
  type Vec2,
  add2,
  clipPolyHalfPlane,
  clamp,
  isConvexCCW2,
  len2,
  mulberry32,
  pointInPoly2,
  polyArea2,
  polyEdgeWithinDist2,
  rot2,
} from './math.ts';
import { buildIceRayNetwork } from './ice_ray.ts';

export type CellShape =
  | 'hexagon'
  | 'square'
  | 'triangle'
  | 'circle'
  | 'polygon'
  | 'slot'
  | 'quatrefoil'
  | 'kumiko'
  | 'ice_ray'
  | 'voronoi';

export type DotGrid = 'hexagonal' | 'square';
export type CellClip = 'whole' | 'snap' | 'free';

export interface GridSpec {
  shape: CellShape;
  clip: CellClip;
  size: number;
  web: number;
  angleDeg: number;
  dotGrid: DotGrid;
  sides: number;
  slotRatio: number;
  seed: number;
  irregularity: number;
  /** Periodic wrap period along sketch X (u) for full 360-deg cylinders; null if open/partial. */
  wrapWidth: number | null;
  seamlessWrap: boolean;
  /** Keep a cell centered at the domain center (used for circular faces to preserve radial symmetry). */
  centerOrigin?: boolean;
}

export interface CellCandidate {
  kind: 'circumscribed_poly' | 'circle' | 'slot' | 'quatrefoil' | 'free_poly';
  center: Vec2;
  /** Inscribed diameter (flat-to-flat for polygons, diameter for circles, width for slots). */
  diameter: number;
  sides?: number;
  /** Rotation angle in degrees for sketch command. */
  angleDeg: number;
  /** Half center-to-center distance for slots. */
  slotHalfLen?: number;
  /** Explicit closed polygon vertices (for voronoi / arbitrary polygons). */
  vertices?: Vec2[];
  /** Sample points on cell boundary (for face-trim & margin verification). */
  checkPoints: Vec2[];
  /** Effective outer bounding radius around center. */
  outerRadius: number;
  /** Lattice grouping metadata for rectangular pattern compression. */
  lattice?: {
    groupKey: string;
    row: number;
    col: number;
    stepCol: Vec2;
    stepRow: Vec2;
  };
}

export interface Domain2D {
  uMin: number;
  uMax: number;
  vMin: number;
  vMax: number;
}

export function regularPolyVertices(
  center: Vec2,
  inscribedDiameter: number,
  sides: number,
  angleDeg: number,
): Vec2[] {
  const rIn = inscribedDiameter / 2;
  const rOut = rIn / Math.cos(Math.PI / sides);
  const baseRad = (angleDeg * Math.PI) / 180;
  const pts: Vec2[] = [];
  for (let i = 0; i < sides; i++) {
    const a = baseRad + (i * Math.PI * 2) / sides;
    pts.push([center[0] + rOut * Math.cos(a), center[1] + rOut * Math.sin(a)]);
  }
  return pts;
}

export function circleCheckPoints(center: Vec2, radius: number, count = 8): Vec2[] {
  const pts: Vec2[] = [];
  for (let i = 0; i < count; i++) {
    const a = (i * Math.PI * 2) / count;
    pts.push([center[0] + radius * Math.cos(a), center[1] + radius * Math.sin(a)]);
  }
  return pts;
}

export function slotCheckPoints(center: Vec2, width: number, halfLen: number, angleDeg: number): Vec2[] {
  const r = width / 2;
  const rad = (angleDeg * Math.PI) / 180;
  const local: Vec2[] = [
    [halfLen + r, 0],
    [-halfLen - r, 0],
    [halfLen, r],
    [halfLen, -r],
    [-halfLen, r],
    [-halfLen, -r],
    [0, r],
    [0, -r],
  ];
  return local.map((p) => add2(center, rot2(p, rad)));
}

/** Sample 16 boundary points on a classic 4-arc quatrefoil (4 semicircular lobes of radius size/4). */
export function quatrefoilCheckPoints(center: Vec2, size: number, angleDeg: number): Vec2[] {
  const r = size / 4;
  const s = r * Math.SQRT1_2;
  const rad = (angleDeg * Math.PI) / 180;
  const local: Vec2[] = [
    // Right lobe (+r, 0)
    [r, -r],
    [r + s, -s],
    [2 * r, 0],
    [r + s, s],
    // Top lobe (0, +r)
    [r, r],
    [s, r + s],
    [0, 2 * r],
    [-s, r + s],
    // Left lobe (-r, 0)
    [-r, r],
    [-r - s, s],
    [-2 * r, 0],
    [-r - s, -s],
    // Bottom lobe (0, -r)
    [-r, -r],
    [-s, -r - s],
    [0, -2 * r],
    [s, -r - s],
  ];
  return local.map((p) => add2(center, rot2(p, rad)));
}

/** Smooth closed polygon approximation of a classic 4-arc quatrefoil (used for live preview). */
export function quatrefoilPolyVertices(
  center: Vec2,
  size: number,
  angleDeg: number,
  stepsPerLobe = 6,
): Vec2[] {
  const r = size / 4;
  const rad = (angleDeg * Math.PI) / 180;
  const lobes: Array<{ c: Vec2; a0: number }> = [
    { c: [r, 0], a0: -Math.PI / 2 },
    { c: [0, r], a0: 0 },
    { c: [-r, 0], a0: Math.PI / 2 },
    { c: [0, -r], a0: Math.PI },
  ];
  const pts: Vec2[] = [];
  for (const lobe of lobes) {
    for (let i = 0; i < stepsPerLobe; i++) {
      const a = lobe.a0 + (i * Math.PI) / stepsPerLobe;
      const local: Vec2 = [lobe.c[0] + r * Math.cos(a), lobe.c[1] + r * Math.sin(a)];
      pts.push(add2(center, rot2(local, rad)));
    }
  }
  return pts;
}

/** Build one cell centered at `center` (used by cone wedges and sphere latitude rings). */
export function buildSingleCell(
  center: Vec2,
  spec: Pick<GridSpec, 'shape' | 'size' | 'angleDeg' | 'sides' | 'slotRatio'>,
  flipTriangle = false,
): CellCandidate {
  const { shape, size, angleDeg, sides, slotRatio } = spec;
  if (shape === 'circle') {
    const r = size / 2;
    return {
      kind: 'circle',
      center,
      diameter: size,
      angleDeg: 0,
      checkPoints: circleCheckPoints(center, r, 8),
      outerRadius: r,
    };
  }
  if (shape === 'slot') {
    const slotLen = size * Math.max(1.2, slotRatio);
    const halfSpan = Math.max(0.1, (slotLen - size) / 2);
    return {
      kind: 'slot',
      center,
      diameter: size,
      angleDeg,
      slotHalfLen: halfSpan,
      checkPoints: slotCheckPoints(center, size, halfSpan, angleDeg),
      outerRadius: slotLen / 2,
    };
  }
  if (shape === 'quatrefoil') {
    return {
      kind: 'quatrefoil',
      center,
      diameter: size,
      angleDeg,
      checkPoints: quatrefoilCheckPoints(center, size, angleDeg),
      outerRadius: size / 2,
    };
  }
  if (shape === 'triangle' || shape === 'kumiko') {
    const triAngle = angleDeg + (flipTriangle ? -90 : 90);
    const verts = regularPolyVertices(center, size, 3, triAngle);
    return {
      kind: 'free_poly',
      center,
      diameter: size,
      sides: 3,
      angleDeg: triAngle,
      vertices: verts,
      checkPoints: verts,
      outerRadius: size,
    };
  }
  const nSides =
    shape === 'hexagon' ? 6 : shape === 'square' ? 4 : Math.max(3, Math.min(16, Math.round(sides)));
  const rotDeg =
    shape === 'hexagon'
      ? angleDeg + 30
      : shape === 'square'
        ? angleDeg + 45
        : angleDeg + 180 / nSides;
  const rOut = (size / 2) / Math.cos(Math.PI / nSides);
  const verts = regularPolyVertices(center, size, nSides, rotDeg);
  return {
    kind: 'free_poly',
    center,
    diameter: size,
    sides: nSides,
    angleDeg: rotDeg,
    vertices: verts,
    checkPoints: verts,
    outerRadius: rOut,
  };
}

/** Exact 2D horizontal/vertical half-extents of a single cell rotated by `spec.angleDeg`. */
export function cellExtents(
  spec: Pick<GridSpec, 'shape' | 'size' | 'angleDeg' | 'sides' | 'slotRatio'>,
  flipTriangle = false,
): { halfU: number; halfV: number; extUp: number; extDown: number; outerRadius: number } {
  const cell = buildSingleCell([0, 0], spec, flipTriangle);
  let maxU = 0;
  let maxV = 0;
  let minV = 0;
  for (const p of cell.checkPoints) {
    if (Math.abs(p[0]) > maxU) maxU = Math.abs(p[0]);
    if (p[1] > maxV) maxV = p[1];
    if (p[1] < minV) minV = p[1];
  }
  return {
    halfU: Math.max(0.1, maxU),
    halfV: Math.max(0.1, maxV, -minV),
    extUp: Math.max(0.1, maxV),
    extDown: Math.max(0.1, -minV),
    outerRadius: cell.outerRadius,
  };
}

/** Return nominal lattice pitch (pitchX, pitchY, staggered) for any shape. */
export function latticePitch(spec: Pick<GridSpec, 'shape' | 'size' | 'web' | 'dotGrid' | 'slotRatio'>): {
  pitchX: number;
  pitchY: number;
  stagger: number;
  outerRadius: number;
} {
  const { shape, size, web, dotGrid, slotRatio } = spec;
  if (shape === 'hexagon') {
    const px = size + web;
    return {
      pitchX: px,
      pitchY: px * (Math.sqrt(3) / 2),
      stagger: 0.5,
      outerRadius: (size / 2) / Math.cos(Math.PI / 6),
    };
  }
  if (shape === 'square') {
    const p = size + web;
    return { pitchX: p, pitchY: p, stagger: 0, outerRadius: (size / 2) * Math.SQRT2 };
  }
  if (shape === 'triangle' || shape === 'kumiko') {
    const rEff = (size + web) / 2;
    return {
      pitchX: 2 * Math.sqrt(3) * rEff,
      pitchY: 3 * rEff,
      stagger: 0.5,
      outerRadius: size,
    };
  }
  if (shape === 'slot') {
    const slotLen = size * Math.max(1.2, slotRatio);
    return {
      pitchX: slotLen + web,
      pitchY: size + web,
      stagger: dotGrid === 'hexagonal' ? 0.5 : 0,
      outerRadius: slotLen / 2,
    };
  }
  if (shape === 'quatrefoil') {
    if (dotGrid === 'hexagonal') {
      const r = size / 4;
      const step = r + (2 * r + web) / Math.SQRT2;
      return { pitchX: step * 2, pitchY: step, stagger: 0.5, outerRadius: size / 2 };
    }
    const p = size + web;
    return { pitchX: p, pitchY: p, stagger: 0, outerRadius: size / 2 };
  }
  const px = size + web;
  const py = dotGrid === 'hexagonal' ? px * (Math.sqrt(3) / 2) : px;
  return {
    pitchX: px,
    pitchY: py,
    stagger: dotGrid === 'hexagonal' ? 0.5 : 0,
    outerRadius: size / 2,
  };
}

/**
 * Generates candidate cells covering `domain` (which is already inset or raw;
 * boundary filtering is applied afterward using `margin` + exact face classification).
 */
export function generateCells(domain: Domain2D, spec: GridSpec, margin: number): CellCandidate[] {
  const uCenter = 0.5 * (domain.uMin + domain.uMax);
  const vCenter = 0.5 * (domain.vMin + domain.vMax);
  const halfU = 0.5 * (domain.uMax - domain.uMin);
  const halfV = 0.5 * (domain.vMax - domain.vMin);
  const angleRad = (spec.angleDeg * Math.PI) / 180;
  const isWrapped = spec.wrapWidth !== null && spec.wrapWidth > 1e-3;

  // For Voronoi and Ice Ray, use dedicated procedural generators
  if (spec.shape === 'voronoi') {
    return generateVoronoiCells(domain, spec, margin);
  }
  if (spec.shape === 'ice_ray') {
    return generateIceRayCells(domain, spec, margin);
  }

  // Determine lattice pitch in local (unrotated) grid coordinates
  let pitchX = spec.size + spec.web;
  let pitchY = spec.size + spec.web;
  let stagger = 0; // fraction of pitchX for odd rows
  let subShapeAngleDeg = spec.angleDeg;
  let sides = 6;

  if (spec.shape === 'hexagon') {
    // Pointy-top at angle=0: flat walls on left/right, 60-deg overhangs for 3D printing,
    // and clean horizontal pitchX = size + web for exact 360-deg wrap!
    sides = 6;
    pitchX = spec.size + spec.web;
    pitchY = pitchX * (Math.sqrt(3) / 2);
    stagger = 0.5;
    // sketch.polygon.circumscribed with angle=0 puts a vertex at 0 deg (flat-top) or
    // vertex at 90 deg (pointy-top). Let's check: vertex at angleDeg + 30 deg -> pointy top!
    subShapeAngleDeg = spec.angleDeg + 30;
  } else if (spec.shape === 'square') {
    sides = 4;
    pitchX = spec.size + spec.web;
    pitchY = spec.size + spec.web;
    stagger = 0;
    subShapeAngleDeg = spec.angleDeg + 45;
  } else if (spec.shape === 'triangle' || spec.shape === 'kumiko') {
    // Equilateral triangles: up & down alternating with uniform wall thickness = web
    const rEff = (spec.size + spec.web) / 2;
    pitchX = 2 * Math.sqrt(3) * rEff; // sqrt(3) * (size + web)
    pitchY = 3 * rEff; // 1.5 * (size + web)
    stagger = 0.5;
  } else if (spec.shape === 'circle') {
    pitchX = spec.size + spec.web;
    if (spec.dotGrid === 'hexagonal') {
      pitchY = pitchX * (Math.sqrt(3) / 2);
      stagger = 0.5;
    } else {
      pitchY = pitchX;
      stagger = 0;
    }
  } else if (spec.shape === 'polygon') {
    sides = Math.max(3, Math.min(16, Math.round(spec.sides)));
    pitchX = spec.size + spec.web;
    if (spec.dotGrid === 'hexagonal') {
      pitchY = pitchX * (Math.sqrt(3) / 2);
      stagger = 0.5;
    } else {
      pitchY = pitchX;
      stagger = 0;
    }
    subShapeAngleDeg = spec.angleDeg + 180 / sides;
  } else if (spec.shape === 'slot') {
    const slotLen = spec.size * Math.max(1.2, spec.slotRatio);
    pitchX = slotLen + spec.web;
    pitchY = spec.size + spec.web;
    stagger = spec.dotGrid === 'hexagonal' ? 0.5 : 0;
  } else if (spec.shape === 'quatrefoil') {
    if (spec.dotGrid === 'hexagonal') {
      const r = spec.size / 4;
      const step = r + (2 * r + spec.web) / Math.SQRT2;
      pitchX = step * 2;
      pitchY = step;
      stagger = 0.5;
    } else {
      pitchX = spec.size + spec.web;
      pitchY = spec.size + spec.web;
      stagger = 0;
    }
  }

  // Seamless 360-degree wrap adjustment on full cylinders when grid is axis-aligned (angle 鈮?0)
  const useSeamlessWrap =
    isWrapped && spec.seamlessWrap && Math.abs(((spec.angleDeg % 180) + 180) % 180) < 0.5;

  let effectiveSize = spec.size;
  let wrapCols = 0;
  if (useSeamlessWrap && spec.wrapWidth !== null) {
    wrapCols = Math.max(3, Math.round(spec.wrapWidth / pitchX));
    const adjustedPitchX = spec.wrapWidth / wrapCols;
    const scaleRatio = adjustedPitchX / pitchX;
    pitchX = adjustedPitchX;
    // Keep wall thickness >= web while adjusting cell size gently (or spacing only if stretched)
    if (scaleRatio < 1) {
      effectiveSize = Math.max(0.4, spec.size * scaleRatio);
    }
    if (spec.shape === 'hexagon' || (spec.shape === 'circle' && spec.dotGrid === 'hexagonal')) {
      pitchY = pitchX * (Math.sqrt(3) / 2);
    } else if (spec.shape === 'triangle' || spec.shape === 'kumiko') {
      pitchY = (pitchX * Math.sqrt(3)) / 2;
    } else if (spec.shape === 'quatrefoil' && spec.dotGrid === 'hexagonal') {
      pitchY = pitchX * 0.5;
    }
  }

  // Compute optimal vertical & horizontal phase (0 vs +0.5*pitch) so even-row / even-col counts
  // pack symmetrically instead of forcing odd counts and losing an entire row on short cylinders!
  const axisAligned = Math.abs(((spec.angleDeg % 90) + 90) % 90) < 0.5;
  const cellHalfV =
    spec.shape === 'hexagon'
      ? (effectiveSize / 2) / Math.cos(Math.PI / 6)
      : spec.shape === 'triangle' || spec.shape === 'kumiko'
        ? effectiveSize
        : spec.shape === 'square' || spec.shape === 'circle' || spec.shape === 'slot' || spec.shape === 'quatrefoil'
          ? effectiveSize / 2
          : (effectiveSize / 2) / Math.cos(Math.PI / sides);

  const usableV = Math.max(0, domain.vMax - domain.vMin - 2 * margin);
  const maxFitRows = usableV >= 2 * cellHalfV ? Math.floor((usableV - 2 * cellHalfV) / pitchY) + 1 : 0;
  const vPhaseShift =
    !spec.centerOrigin && axisAligned && maxFitRows >= 2 && maxFitRows % 2 === 0 ? pitchY * 0.5 : 0;

  let uPhaseShift = 0;
  if (!spec.centerOrigin && !useSeamlessWrap && axisAligned) {
    const usableU = Math.max(0, domain.uMax - domain.uMin - 2 * margin);
    const cellHalfU =
      spec.shape === 'slot' ? (effectiveSize * Math.max(1.2, spec.slotRatio)) / 2 : cellHalfV;
    const maxFitCols = usableU >= 2 * cellHalfU ? Math.floor((usableU - 2 * cellHalfU) / pitchX) + 1 : 0;
    if (maxFitCols >= 2 && maxFitCols % 2 === 0) {
      uPhaseShift = pitchX * 0.5;
    }
  }

  // Compute grid index ranges in rotated local space
  const diagRadius = Math.hypot(halfU, halfV) + pitchX + pitchY;
  const colSpan = useSeamlessWrap ? Math.ceil(wrapCols / 2) : Math.ceil(diagRadius / pitchX) + 1;
  const rowSpan = Math.ceil(diagRadius / pitchY) + 1;

  // Step vectors in sketch coordinates (after rotation by angleRad)
  const stepCol: Vec2 = rot2([pitchX, 0], angleRad);
  const stepRowDouble: Vec2 = rot2([0, stagger > 0 ? pitchY * 2 : pitchY], angleRad);
  const stepRowSingle: Vec2 = rot2([0, pitchY], angleRad);

  const cells: CellCandidate[] = [];
  const allowPartial = (spec.clip === 'snap' || spec.clip === 'free') && spec.shape !== 'quatrefoil';

  const inDomainApprox = (c: Vec2, outerR: number): boolean => {
    const padR = allowPartial ? -outerR : outerR;
    if (isWrapped && spec.wrapWidth !== null) {
      // For wrapped cylinders: u strictly in [-W/2, W/2) so no duplicate cells across seam,
      // and v inside [vMin + margin, vMax - margin] (expanded when partial clipping is enabled)
      const halfW = spec.wrapWidth / 2;
      if (c[0] < -halfW - 1e-6 || c[0] >= halfW - 1e-6) return false;
      return c[1] - padR >= domain.vMin + margin - 0.5 && c[1] + padR <= domain.vMax - margin + 0.5;
    }
    return (
      c[0] - padR >= domain.uMin + margin - 0.5 &&
      c[0] + padR <= domain.uMax - margin + 0.5 &&
      c[1] - padR >= domain.vMin + margin - 0.5 &&
      c[1] + padR <= domain.vMax - margin + 0.5
    );
  };

  for (let row = -rowSpan; row <= rowSpan; row++) {
    const isOddRow = ((row % 2) + 2) % 2 === 1;
    const parity = stagger > 0 ? (isOddRow ? 1 : 0) : 0;
    const rowShiftX = parity === 1 ? stagger * pitchX : 0;

    const cStart = useSeamlessWrap ? 0 : -colSpan;
    const cEnd = useSeamlessWrap ? wrapCols - 1 : colSpan;

    for (let col = cStart; col <= cEnd; col++) {
      let lx = useSeamlessWrap
        ? -spec.wrapWidth! / 2 + (col + 0.5) * pitchX + rowShiftX
        : col * pitchX + rowShiftX + uPhaseShift;
      if (useSeamlessWrap && spec.wrapWidth !== null) {
        const halfW = spec.wrapWidth / 2;
        if (lx >= halfW - 1e-5) lx -= spec.wrapWidth;
      }
      const ly = row * pitchY + vPhaseShift;

      const originShift: Vec2 = useSeamlessWrap ? [0, vCenter] : [uCenter, vCenter];
      const worldCenter = add2(originShift, rot2([lx, ly], angleRad));

      const latticeRow = stagger > 0 ? Math.floor(row / 2) : row;
      const latticeStepRow = stagger > 0 ? stepRowDouble : stepRowSingle;

      if (spec.shape === 'triangle' || spec.shape === 'kumiko') {
        const rOut = effectiveSize; // for equilateral triangle, circumradius = 2 * inradius = size
        const rEff = useSeamlessWrap ? pitchX / (2 * Math.sqrt(3)) : (effectiveSize + spec.web) / 2;

        const emitTriOrKumiko = (triCenter: Vec2, triAngle: number, tag: 'up' | 'dn') => {
          if (spec.shape === 'triangle') {
            const verts = regularPolyVertices(triCenter, effectiveSize, 3, triAngle);
            if (inDomainApprox(triCenter, rOut)) {
              cells.push({
                kind: 'free_poly',
                center: triCenter,
                diameter: effectiveSize,
                sides: 3,
                angleDeg: triAngle,
                vertices: verts,
                checkPoints: verts,
                outerRadius: rOut,
                lattice: {
                  groupKey: `tri_${tag}_${parity}`,
                  row: latticeRow,
                  col,
                  stepCol,
                  stepRow: latticeStepRow,
                },
              });
            }
            return;
          }

          // Kumiko (Asanoha): subdivide the equilateral triangle into 3 congruent 120-30-30
          // isosceles triangles inset by web/2 on all 3 edges so outer ribs and inner spokes share
          // exact uniform wall thickness = spec.web.
          const dBase = rEff - spec.web * 0.5;
          const dApex = spec.web / Math.sqrt(3);
          const h = dBase - dApex;
          if (h < 0.15) return;
          const halfB = h * Math.sqrt(3);
          const triRad = (triAngle * Math.PI) / 180;
          const cx = triCenter[0];
          const cy = triCenter[1];

          for (let k = 0; k < 3; k++) {
            const alpha = triRad + (k + 0.5) * ((Math.PI * 2) / 3);
            const mx = Math.cos(alpha);
            const my = Math.sin(alpha);
            const tx = -my;
            const ty = mx;
            const vA: Vec2 = [cx + dApex * mx, cy + dApex * my];
            const vB: Vec2 = [cx + dBase * mx - halfB * tx, cy + dBase * my - halfB * ty];
            const vD: Vec2 = [cx + dBase * mx + halfB * tx, cy + dBase * my + halfB * ty];
            const subCenter: Vec2 = [
              (vA[0] + vB[0] + vD[0]) / 3,
              (vA[1] + vB[1] + vD[1]) / 3,
            ];
            const subR = Math.max(
              Math.hypot(vA[0] - subCenter[0], vA[1] - subCenter[1]),
              Math.hypot(vB[0] - subCenter[0], vB[1] - subCenter[1]),
              Math.hypot(vD[0] - subCenter[0], vD[1] - subCenter[1]),
            );
            if (!inDomainApprox(subCenter, subR)) continue;
            const verts: Vec2[] = [vA, vB, vD];
            cells.push({
              kind: 'free_poly',
              center: subCenter,
              diameter: h * 2,
              sides: 3,
              angleDeg: 0,
              vertices: verts,
              checkPoints: verts,
              outerRadius: subR,
              lattice: {
                groupKey: `kumiko_${tag}_${k}_${parity}`,
                row: latticeRow,
                col,
                stepCol,
                stepRow: latticeStepRow,
              },
            });
          }
        };

        // Up triangle
        emitTriOrKumiko(worldCenter, spec.angleDeg + 90, 'up');

        // Down triangle
        let downLx = lx + pitchX / 2;
        if (useSeamlessWrap && spec.wrapWidth !== null && downLx >= spec.wrapWidth / 2) {
          downLx -= spec.wrapWidth;
        }
        const downLy = ly + rEff;
        const downCenter = add2(originShift, rot2([downLx, downLy], angleRad));
        emitTriOrKumiko(downCenter, spec.angleDeg - 90, 'dn');
      } else if (spec.shape === 'circle') {
        const r = effectiveSize / 2;
        if (!inDomainApprox(worldCenter, r)) continue;
        cells.push({
          kind: 'circle',
          center: worldCenter,
          diameter: effectiveSize,
          angleDeg: 0,
          checkPoints: circleCheckPoints(worldCenter, r, 8),
          outerRadius: r,
          lattice: {
            groupKey: `circle_${parity}`,
            row: latticeRow,
            col,
            stepCol,
            stepRow: latticeStepRow,
          },
        });
      } else if (spec.shape === 'slot') {
        const slotLen = effectiveSize * Math.max(1.2, spec.slotRatio);
        const halfSpan = Math.max(0.1, (slotLen - effectiveSize) / 2);
        const outerR = slotLen / 2;
        if (!inDomainApprox(worldCenter, outerR)) continue;
        cells.push({
          kind: 'slot',
          center: worldCenter,
          diameter: effectiveSize,
          angleDeg: spec.angleDeg,
          slotHalfLen: halfSpan,
          checkPoints: slotCheckPoints(worldCenter, effectiveSize, halfSpan, spec.angleDeg),
          outerRadius: outerR,
          lattice: {
            groupKey: `slot_${parity}`,
            row: latticeRow,
            col,
            stepCol,
            stepRow: latticeStepRow,
          },
        });
      } else if (spec.shape === 'quatrefoil') {
        const outerR = effectiveSize / 2;
        if (!inDomainApprox(worldCenter, outerR)) continue;
        cells.push({
          kind: 'quatrefoil',
          center: worldCenter,
          diameter: effectiveSize,
          angleDeg: spec.angleDeg,
          checkPoints: quatrefoilCheckPoints(worldCenter, effectiveSize, spec.angleDeg),
          outerRadius: outerR,
          lattice: {
            groupKey: `quatrefoil_${parity}`,
            row: latticeRow,
            col,
            stepCol,
            stepRow: latticeStepRow,
          },
        });
      } else {
        // hexagon, square, polygon -> exact vertices drawn as closed polygon (zero extra construction circles!)
        const rOut = (effectiveSize / 2) / Math.cos(Math.PI / sides);
        if (!inDomainApprox(worldCenter, rOut)) continue;
        const verts = regularPolyVertices(worldCenter, effectiveSize, sides, subShapeAngleDeg);
        cells.push({
          kind: 'free_poly',
          center: worldCenter,
          diameter: effectiveSize,
          sides,
          angleDeg: subShapeAngleDeg,
          vertices: verts,
          checkPoints: verts,
          outerRadius: rOut,
          lattice: {
            groupKey: `poly${sides}_${parity}`,
            row: latticeRow,
            col,
            stepCol,
            stepRow: latticeStepRow,
          },
        });
      }
    }
  }

  return cells;
}
/**
 * Voronoi cell generator on a jittered hexagonal lattice, with exact half-plane bisector
 * inset by `web / 2` and optional periodic wrap along X for 360-deg cylinders.
 */
function generateVoronoiCells(domain: Domain2D, spec: GridSpec, margin: number): CellCandidate[] {
  const rand = mulberry32(Math.round(spec.seed) * 2654435761 + 17);
  const irr = clamp(spec.irregularity, 0, 1);
  const pitchX = spec.size + spec.web;
  const pitchY = pitchX * (Math.sqrt(3) / 2);
  const maxJitter = 0.42 * pitchX * irr;

  const isWrapped = spec.wrapWidth !== null && spec.wrapWidth > 1e-3;
  const wrapW = isWrapped ? spec.wrapWidth! : 0;

  let colsWrap = 0;
  let adjPitchX = pitchX;
  let adjPitchY = pitchY;
  if (isWrapped) {
    colsWrap = Math.max(4, Math.round(wrapW / pitchX));
    adjPitchX = wrapW / colsWrap;
    adjPitchY = adjPitchX * (Math.sqrt(3) / 2);
  }

  const uLo = isWrapped ? -wrapW / 2 : domain.uMin + margin;
  const uHi = isWrapped ? wrapW / 2 : domain.uMax - margin;
  const vLo = domain.vMin + margin;
  const vHi = domain.vMax - margin;

  if (uHi - uLo < spec.size * 0.6 || vHi - vLo < spec.size * 0.6) {
    return [];
  }

  const pad = adjPitchX * 2.2;
  const rowMin = Math.floor((vLo - pad) / adjPitchY);
  const rowMax = Math.ceil((vHi + pad) / adjPitchY);

  interface Site {
    pos: Vec2;
    primary: boolean;
  }

  const baseSites: Site[] = [];
  if (isWrapped) {
    for (let r = rowMin; r <= rowMax; r++) {
      const shift = (((r % 2) + 2) % 2) * (adjPitchX * 0.5);
      for (let c = 0; c < colsWrap; c++) {
        const bx = -wrapW / 2 + (c + 0.5) * adjPitchX + shift;
        const by = r * adjPitchY;
        const a = rand() * Math.PI * 2;
        const d = Math.sqrt(rand()) * maxJitter;
        let sx = bx + Math.cos(a) * d;
        const sy = by + Math.sin(a) * d;
        while (sx < -wrapW / 2) sx += wrapW;
        while (sx >= wrapW / 2) sx -= wrapW;
        const primary = sy >= vLo && sy <= vHi;
        baseSites.push({ pos: [sx, sy], primary });
      }
    }
  } else {
    const colMin = Math.floor((uLo - pad) / adjPitchX);
    const colMax = Math.ceil((uHi + pad) / adjPitchX);
    for (let r = rowMin; r <= rowMax; r++) {
      const shift = (((r % 2) + 2) % 2) * (adjPitchX * 0.5);
      for (let c = colMin; c <= colMax; c++) {
        const bx = c * adjPitchX + shift;
        const by = r * adjPitchY;
        const a = rand() * Math.PI * 2;
        const d = Math.sqrt(rand()) * maxJitter;
        const sx = bx + Math.cos(a) * d;
        const sy = by + Math.sin(a) * d;
        const primary = sx >= uLo && sx <= uHi && sy >= vLo && sy <= vHi;
        baseSites.push({ pos: [sx, sy], primary });
      }
    }
  }

  // Build neighbor list including periodic ghost copies on wrapped cylinders
  const allSites: Vec2[] = [];
  for (const s of baseSites) {
    allSites.push(s.pos);
    if (isWrapped) {
      if (s.pos[0] < -wrapW / 2 + adjPitchX * 2.5) {
        allSites.push([s.pos[0] + wrapW, s.pos[1]]);
      }
      if (s.pos[0] > wrapW / 2 - adjPitchX * 2.5) {
        allSites.push([s.pos[0] - wrapW, s.pos[1]]);
      }
    }
  }

  const cells: CellCandidate[] = [];
  const halfWeb = spec.web / 2;
  const searchRadius = adjPitchX * 2.6;
  const searchRadiusSq = searchRadius * searchRadius;
  const minArea = 0.12 * spec.size * spec.size;

  // Flat 2D spatial grid (cell size = searchRadius) so each site only checks its 3x3 buckets
  // instead of scanning all O(N) sites (turns O(N^2) into O(N) with zero string/array allocations).
  let gMinX = Infinity;
  let gMaxX = -Infinity;
  let gMinY = Infinity;
  let gMaxY = -Infinity;
  for (let i = 0; i < allSites.length; i++) {
    const sx = allSites[i][0];
    const sy = allSites[i][1];
    if (sx < gMinX) gMinX = sx;
    if (sx > gMaxX) gMaxX = sx;
    if (sy < gMinY) gMinY = sy;
    if (sy > gMaxY) gMaxY = sy;
  }
  const invBucket = 1 / Math.max(1e-3, searchRadius);
  const gCols = Math.max(1, Math.floor((gMaxX - gMinX) * invBucket) + 1);
  const gRows = Math.max(1, Math.floor((gMaxY - gMinY) * invBucket) + 1);
  const buckets: Vec2[][] = new Array(gCols * gRows);
  for (let i = 0; i < allSites.length; i++) {
    const pt = allSites[i];
    const gx = Math.min(gCols - 1, Math.max(0, Math.floor((pt[0] - gMinX) * invBucket)));
    const gy = Math.min(gRows - 1, Math.max(0, Math.floor((pt[1] - gMinY) * invBucket)));
    const idx = gy * gCols + gx;
    let list = buckets[idx];
    if (!list) {
      list = [];
      buckets[idx] = list;
    }
    list.push(pt);
  }

  const clipNormal: Vec2 = [0, 0];
  const minEdgeSq = 0.15 * 0.15;

  for (let si = 0; si < baseSites.length; si++) {
    const s = baseSites[si];
    if (!s.primary) continue;
    const p = s.pos;
    const px = p[0];
    const py = p[1];
    // Start with bounding box around site, clipped to vLo..vHi (and uLo..uHi if not wrapped)
    const boxR = adjPitchX * 1.4;
    const x0 = isWrapped ? px - boxR : Math.max(uLo, px - boxR);
    const x1 = isWrapped ? px + boxR : Math.min(uHi, px + boxR);
    const y0 = Math.max(vLo, py - boxR);
    const y1 = Math.min(vHi, py + boxR);
    if (x1 - x0 < 0.4 || y1 - y0 < 0.4) continue;

    let poly: Vec2[] = [
      [x0, y0],
      [x1, y0],
      [x1, y1],
      [x0, y1],
    ];

    const bx = Math.min(gCols - 1, Math.max(0, Math.floor((px - gMinX) * invBucket)));
    const by = Math.min(gRows - 1, Math.max(0, Math.floor((py - gMinY) * invBucket)));
    const gyLo = by > 0 ? by - 1 : 0;
    const gyHi = by + 1 < gRows ? by + 1 : gRows - 1;
    const gxLo = bx > 0 ? bx - 1 : 0;
    const gxHi = bx + 1 < gCols ? bx + 1 : gCols - 1;

    let clipLimitSq = searchRadiusSq;
    const updateClipLimit = () => {
      let maxR2 = 0;
      for (let vi = 0; vi < poly.length; vi++) {
        const vx = poly[vi][0] - px;
        const vy = poly[vi][1] - py;
        const r2 = vx * vx + vy * vy;
        if (r2 > maxR2) maxR2 = r2;
      }
      const lim = 2 * (Math.sqrt(maxR2) + halfWeb) + 1e-4;
      const limSq = lim * lim;
      if (limSq < clipLimitSq) clipLimitSq = limSq;
    };

    const clipBucket = (list: Vec2[] | undefined): boolean => {
      if (!list) return true;
      for (let k = 0; k < list.length; k++) {
        const q = list[k];
        const dx = q[0] - px;
        const dy = q[1] - py;
        const distSq = dx * dx + dy * dy;
        if (distSq < 1e-12 || distSq > clipLimitSq) continue;
        const dist = Math.sqrt(distSq);
        const nx = dx / dist;
        const ny = dy / dist;
        const rhs = px * nx + py * ny + dist * 0.5 - halfWeb;
        clipNormal[0] = nx;
        clipNormal[1] = ny;
        const nextPoly = clipPolyHalfPlane(poly, clipNormal, rhs);
        if (nextPoly !== poly) {
          poly = nextPoly;
          if (poly.length < 3) return false;
          updateClipLimit();
        }
      }
      return true;
    };

    // Clip against the site's own bucket first so `poly` shrinks immediately and prunes distant buckets
    if (clipBucket(buckets[by * gCols + bx])) {
      outerClip: for (let gy = gyLo; gy <= gyHi; gy++) {
        const rowOff = gy * gCols;
        for (let gx = gxLo; gx <= gxHi; gx++) {
          if (gx === bx && gy === by) continue;
          if (!clipBucket(buckets[rowOff + gx])) break outerClip;
        }
      }
    }

    if (poly.length < 3) continue;
    const area = Math.abs(polyArea2(poly));
    if (area < minArea) continue;

    // Filter out tiny sliver edges that can break sketch/boolean kernels
    const cleaned: Vec2[] = [];
    for (let i = 0; i < poly.length; i++) {
      const pt = poly[i];
      const prev = cleaned.length > 0 ? cleaned[cleaned.length - 1] : null;
      if (!prev) {
        cleaned.push(pt);
      } else {
        const dx = pt[0] - prev[0];
        const dy = pt[1] - prev[1];
        if (dx * dx + dy * dy >= minEdgeSq) {
          cleaned.push(pt);
        }
      }
    }
    if (cleaned.length >= 2) {
      const dx = cleaned[0][0] - cleaned[cleaned.length - 1][0];
      const dy = cleaned[0][1] - cleaned[cleaned.length - 1][1];
      if (dx * dx + dy * dy < minEdgeSq) {
        cleaned.pop();
      }
    }
    if (cleaned.length < 3) continue;

    // Compute centroid & outer radius
    let cx = 0;
    let cy = 0;
    for (let i = 0; i < cleaned.length; i++) {
      cx += cleaned[i][0];
      cy += cleaned[i][1];
    }
    cx /= cleaned.length;
    cy /= cleaned.length;
    let maxRSq = 0;
    for (let i = 0; i < cleaned.length; i++) {
      const dx = cleaned[i][0] - cx;
      const dy = cleaned[i][1] - cy;
      const rSq = dx * dx + dy * dy;
      if (rSq > maxRSq) maxRSq = rSq;
    }

    cells.push({
      kind: 'free_poly',
      center: [cx, cy],
      diameter: spec.size,
      angleDeg: 0,
      vertices: cleaned,
      checkPoints: cleaned,
      outerRadius: Math.sqrt(maxRSq),
    });
  }

  return cells;
}

/**
 * Traditional Chinese Ice Ray lattice: a flat (non-hierarchical) pure T-junction network
 * built from a relaxed Voronoi (see ice_ray.ts), then every cell is inset by `web / 2` so every bar
 * has exact uniform width `web`.
 */
function generateIceRayCells(domain: Domain2D, spec: GridSpec, margin: number): CellCandidate[] {
  const rand = mulberry32(Math.round(spec.seed) * 2654435761 + 1597334677);
  const irr = clamp(spec.irregularity, 0, 1);
  const isWrapped = spec.wrapWidth !== null && spec.wrapWidth > 1e-3;
  const wrapW = isWrapped ? spec.wrapWidth! : 0;
  const angleRad = isWrapped ? 0 : (spec.angleDeg * Math.PI) / 180;
  const uCenter = isWrapped ? 0 : 0.5 * (domain.uMin + domain.uMax);
  const vCenter = 0.5 * (domain.vMin + domain.vMax);

  // Transform domain into local rotated space
  const rawCorners: Vec2[] = [
    [domain.uMin - uCenter, domain.vMin - vCenter],
    [domain.uMax - uCenter, domain.vMin - vCenter],
    [domain.uMax - uCenter, domain.vMax - vCenter],
    [domain.uMin - uCenter, domain.vMax - vCenter],
  ];
  let lxMin = Infinity;
  let lxMax = -Infinity;
  let lyMin = Infinity;
  let lyMax = -Infinity;
  for (const c of rawCorners) {
    const r = rot2(c, -angleRad);
    if (r[0] < lxMin) lxMin = r[0];
    if (r[0] > lxMax) lxMax = r[0];
    if (r[1] < lyMin) lyMin = r[1];
    if (r[1] > lyMax) lyMax = r[1];
  }

  const uLo = isWrapped ? -wrapW / 2 : lxMin + margin;
  const uHi = isWrapped ? wrapW / 2 : lxMax - margin;
  const vLo = lyMin + margin;
  const vHi = lyMax - margin;
  if (uHi - uLo < spec.size * 0.6 || vHi - vLo < spec.size * 0.6) return [];

  const halfWeb = spec.web * 0.5;
  const padOut = isWrapped ? 0 : halfWeb;
  const net = buildIceRayNetwork({
    x0: uLo - padOut,
    x1: uHi + padOut,
    y0: vLo - halfWeb,
    y1: vHi + halfWeb,
    wrapW,
    size: spec.size,
    web: spec.web,
    irr,
    rand,
  });

  // Inset every leaf convex polygon uniformly by web/2 so every lattice bar has exact width `web`
  const cells: CellCandidate[] = [];
  const minOutArea = Math.max(0.12, spec.size * spec.size * 0.1);
  const minOutEdge = Math.min(0.2, Math.max(0.05, spec.size * 0.06));
  const minOutInradius = Math.min(0.4, Math.max(0.12, spec.size * 0.06));

  for (let pi = 0; pi < net.cells.length; pi++) {
    const raw = net.cells[pi];
    let inset: Vec2[] = raw;
    const rn = raw.length;
    for (let i = 0; i < rn; i++) {
      const a = raw[i];
      const b = raw[(i + 1) % rn];
      const ex = b[0] - a[0];
      const ey = b[1] - a[1];
      const el = Math.sqrt(ex * ex + ey * ey);
      if (el < 1e-6) continue;
      const nOut: Vec2 = [ey / el, -ex / el];
      const rhs = a[0] * nOut[0] + a[1] * nOut[1] - halfWeb;
      inset = clipPolyHalfPlane(inset, nOut, rhs);
      if (inset.length < 3) break;
    }
    const cleanedLocal = cleanClippedPoly(inset, minOutArea, minOutEdge, minOutInradius);
    if (!cleanedLocal) continue;

    const verts: Vec2[] =
      Math.abs(angleRad) < 1e-6 && uCenter === 0 && vCenter === 0
        ? cleanedLocal
        : cleanedLocal.map((pt) => {
            const r = Math.abs(angleRad) < 1e-6 ? pt : rot2(pt, angleRad);
            return [r[0] + uCenter, r[1] + vCenter];
          });

    let cx = 0;
    let cy = 0;
    for (let i = 0; i < verts.length; i++) {
      cx += verts[i][0];
      cy += verts[i][1];
    }
    cx /= verts.length;
    cy /= verts.length;
    let maxRSq = 0;
    for (let i = 0; i < verts.length; i++) {
      const dx = verts[i][0] - cx;
      const dy = verts[i][1] - cy;
      const rSq = dx * dx + dy * dy;
      if (rSq > maxRSq) maxRSq = rSq;
    }

    cells.push({
      kind: 'free_poly',
      center: [cx, cy],
      diameter: spec.size,
      angleDeg: 0,
      vertices: verts,
      checkPoints: verts,
      outerRadius: Math.sqrt(maxRSq),
    });
  }

  return cells;
}

/** Convert any cell candidate to a closed convex 2D polygon for exact boundary clipping. */
function cellToConvexPoly(cell: CellCandidate): Vec2[] {
  if (cell.vertices && cell.vertices.length >= 3) {
    return cell.vertices;
  }
  if (cell.kind === 'circle') {
    return circleCheckPoints(cell.center, cell.diameter / 2, 16);
  }
  if (cell.kind === 'slot') {
    const r = cell.diameter / 2;
    const half = cell.slotHalfLen ?? r;
    const rad = (cell.angleDeg * Math.PI) / 180;
    const pts: Vec2[] = [];
    const arcSteps = 7;
    for (let i = 0; i <= arcSteps; i++) {
      const a = -Math.PI / 2 + (i * Math.PI) / arcSteps;
      pts.push(add2(cell.center, rot2([half + r * Math.cos(a), r * Math.sin(a)], rad)));
    }
    for (let i = 0; i <= arcSteps; i++) {
      const a = Math.PI / 2 + (i * Math.PI) / arcSteps;
      pts.push(add2(cell.center, rot2([-half + r * Math.cos(a), r * Math.sin(a)], rad)));
    }
    return pts;
  }
  return regularPolyVertices(cell.center, cell.diameter, cell.sides ?? 6, cell.angleDeg);
}

/** Clean sliver edges and return null if clipped polygon is degenerate or a razor-thin sliver. */
function cleanClippedPoly(
  poly: Vec2[],
  minArea: number,
  minEdge = 0.22,
  minInradius = 0,
): Vec2[] | null {
  if (poly.length < 3) return null;
  const minEdgeSq = minEdge * minEdge;
  const cleaned: Vec2[] = [];
  for (let i = 0; i < poly.length; i++) {
    const p = poly[i];
    const prev = cleaned.length > 0 ? cleaned[cleaned.length - 1] : null;
    if (!prev) {
      cleaned.push(p);
    } else {
      const dx = p[0] - prev[0];
      const dy = p[1] - prev[1];
      if (dx * dx + dy * dy >= minEdgeSq) {
        cleaned.push(p);
      }
    }
  }
  if (cleaned.length >= 2) {
    const dx = cleaned[0][0] - cleaned[cleaned.length - 1][0];
    const dy = cleaned[0][1] - cleaned[cleaned.length - 1][1];
    if (dx * dx + dy * dy < minEdgeSq) {
      cleaned.pop();
    }
  }
  if (cleaned.length < 3) return null;
  const area = Math.abs(polyArea2(cleaned));
  if (area < minArea) return null;
  if (minInradius > 0) {
    let perim = 0;
    const cn = cleaned.length;
    for (let i = 0; i < cn; i++) {
      const a = cleaned[i];
      const b = cleaned[i + 1 < cn ? i + 1 : 0];
      const dx = b[0] - a[0];
      const dy = b[1] - a[1];
      perim += Math.sqrt(dx * dx + dy * dy);
    }
    if (perim <= 1e-6 || (2 * area) / perim < minInradius) return null;
  }
  return cleaned;
}

/**
 * Clips candidate cells to a 2D face boundary polygon (`outerPoly`, CCW) minus any `holePolys`,
 * respecting `spec.clip`:
 *  - `whole`: keep only complete cells strictly inside `outerPoly` by `margin`
 *  - `free`: slice crossing cells cleanly along `outerPoly` inset by `margin`
 *  - `snap`: snap straight boundary edges aligned with the lattice to clean grid cut lines,
 *            and cleanly trim oblique/curved edges at `margin`
 */
export function clipCellsToBoundary(
  candidates: CellCandidate[],
  outerPoly: Vec2[],
  holePolys: Vec2[][],
  spec: GridSpec,
  margin: number,
  skipXClip = false,
): CellCandidate[] {
  if (candidates.length === 0 || outerPoly.length < 3) return candidates;

  // Ensure outerPoly is CCW
  const polyCCW = polyArea2(outerPoly) >= 0 ? outerPoly : outerPoly.slice().reverse();
  const isConvex = isConvexCCW2(polyCCW);

  // Build outward half-planes (dot(p, nOut) <= rhs) for polygon edges (used globally when convex,
  // and locally per nearby edge when concave).
  interface EdgeHalfPlane {
    a: Vec2;
    b: Vec2;
    nOut: Vec2;
    rhs: number;
  }
  const halfPlanes: EdgeHalfPlane[] = [];
  {
    const nominalPitch = latticePitch(spec);
    let pitchX = nominalPitch.pitchX;
    let pitchY = nominalPitch.pitchY;
    // Use the actual generated lattice spacing (which seamless 360-deg wrap may adjust!)
    // so top/bottom and left/right snap lines align symmetrically with the real cell rows.
    const firstLatticeCell = candidates.find((c) => c.lattice);
    if (firstLatticeCell?.lattice) {
      const actX = len2(firstLatticeCell.lattice.stepCol);
      const actY =
        nominalPitch.stagger > 0
          ? len2(firstLatticeCell.lattice.stepRow) * 0.5
          : len2(firstLatticeCell.lattice.stepRow);
      if (actX > 1e-3) pitchX = actX;
      if (actY > 1e-3) pitchY = actY;
    }
    const angleRad = (spec.angleDeg * Math.PI) / 180;
    // Reference lattice origin from first lattice candidate if available
    const refPt: Vec2 = firstLatticeCell?.center ?? candidates[0]?.center ?? [0, 0];

    for (let i = 0; i < polyCCW.length; i++) {
      const a = polyCCW[i];
      const b = polyCCW[(i + 1) % polyCCW.length];
      const ex = b[0] - a[0];
      const ey = b[1] - a[1];
      const el = Math.hypot(ex, ey);
      if (el < 1e-8) continue;
      // Right-hand outward normal for CCW edge a -> b
      const nOut: Vec2 = [ey / el, -ex / el];
      // On full 360-deg wrapped cylinders, skip left/right X-boundary clipping (only clip top/bottom!)
      if (skipXClip && Math.abs(nOut[0]) > 0.9) continue;

      let rhs = a[0] * nOut[0] + a[1] * nOut[1] - margin;

      // In `snap` mode, if this is a long straight boundary edge aligned with a lattice axis
      // (within 10 deg), snap inward to the nearest clean grid cut line. Skip short chord
      // segments from curved/circular boundaries so circles clip smoothly instead of denting!
      const isLongStraightEdge = el >= Math.min(pitchX, pitchY) * 0.55;
      if (spec.clip === 'snap' && spec.shape !== 'voronoi' && spec.shape !== 'ice_ray' && isLongStraightEdge) {
        const localN = rot2(nOut, -angleRad);
        const refProj = refPt[0] * nOut[0] + refPt[1] * nOut[1];
        if (Math.abs(localN[1]) > 0.985 && pitchY > 1e-3) {
          // Horizontal boundary edge: for interlocking hexagons where adjacent rows overlap
          // in Y (0.5 * pitchY < rOut), midpoint lines chop pointy tips off interior full cells,
          // so snap only to row centerlines (step = pitchY). Otherwise snap to 0.5 * pitchY.
          const interlockOverlap =
            spec.shape === 'hexagon' && pitchY * 0.5 < nominalPitch.outerRadius - 1e-4;
          const snapStep = interlockOverlap ? pitchY : pitchY * 0.5;
          const maxPull = pitchY * 0.24;
          const k = Math.floor((rhs - refProj + 1e-6) / snapStep);
          const snapped = refProj + k * snapStep;
          if (rhs - snapped <= maxPull) {
            rhs = snapped;
          }
        } else if (Math.abs(localN[0]) > 0.985 && pitchX > 1e-3) {
          // Vertical boundary edge: snap to nearest 0.5 * pitchX step
          const halfStep = pitchX * 0.5;
          const k = Math.floor((rhs - refProj + 1e-6) / halfStep);
          const snapped = refProj + k * halfStep;
          if (rhs - snapped <= halfStep * 0.48) {
            rhs = snapped;
          }
        }
      }

      halfPlanes.push({ a, b, nOut, rhs });
    }
  }

  const distPointToSegSq2 = (a: Vec2, b: Vec2, p: Vec2): number => {
    const abx = b[0] - a[0];
    const aby = b[1] - a[1];
    const l2 = abx * abx + aby * aby;
    let t = l2 > 1e-12 ? ((p[0] - a[0]) * abx + (p[1] - a[1]) * aby) / l2 : 0;
    if (t < 0) t = 0;
    else if (t > 1) t = 1;
    const dx = p[0] - (a[0] + abx * t);
    const dy = p[1] - (a[1] + aby * t);
    return dx * dx + dy * dy;
  };

  const nominalArea = Math.PI * (spec.size * 0.5) * (spec.size * 0.5);
  const minClippedArea = Math.max(0.1, nominalArea * 0.05);
  const minClippedEdge = Math.min(0.22, Math.max(0.05, spec.size * 0.08));
  const minClippedInradius = Math.min(0.45, Math.max(0.12, spec.size * 0.06));
  const out: CellCandidate[] = [];

  const holeMargin = margin - 1e-3;
  const holeInfos = holePolys.map((rawPoly) => {
    const poly = polyArea2(rawPoly) >= 0 ? rawPoly : rawPoly.slice().reverse();
    let minX = Infinity;
    let maxX = -Infinity;
    let minY = Infinity;
    let maxY = -Infinity;
    for (let i = 0; i < poly.length; i++) {
      const vx = poly[i][0];
      const vy = poly[i][1];
      if (vx < minX) minX = vx;
      if (vx > maxX) maxX = vx;
      if (vy < minY) minY = vy;
      if (vy > maxY) maxY = vy;
    }
    const pad = Math.max(0, margin) + 1e-3;
    return {
      poly,
      minX: minX - pad,
      maxX: maxX + pad,
      minY: minY - pad,
      maxY: maxY + pad,
    };
  });

  const closestPolyEdge = (poly: Vec2[], p: Vec2) => {
    const n = poly.length;
    const px = p[0];
    const py = p[1];
    let bestDSq = Infinity;
    let qx = poly[0][0];
    let qy = poly[0][1];
    let enx = 1;
    let eny = 0;
    for (let i = 0; i < n; i++) {
      const a = poly[i];
      const b = poly[i + 1 < n ? i + 1 : 0];
      const abx = b[0] - a[0];
      const aby = b[1] - a[1];
      const l2 = abx * abx + aby * aby;
      let t = 0;
      if (l2 > 1e-12) {
        t = ((px - a[0]) * abx + (py - a[1]) * aby) / l2;
        if (t < 0) t = 0;
        else if (t > 1) t = 1;
      }
      const cx = a[0] + abx * t;
      const cy = a[1] + aby * t;
      const dx = px - cx;
      const dy = py - cy;
      const dSq = dx * dx + dy * dy;
      if (dSq < bestDSq) {
        bestDSq = dSq;
        qx = cx;
        qy = cy;
        const l = Math.sqrt(l2);
        if (l > 1e-9) {
          // Right-hand outward normal of CCW hole edge (points out of hole into solid face)
          enx = aby / l;
          eny = -abx / l;
        }
      }
    }
    return { qx, qy, enx, eny, distSq: bestDSq };
  };

  const clearOfHoles = (center: Vec2, pts: Vec2[]): boolean => {
    if (holeInfos.length === 0) return true;
    for (let hi = 0; hi < holeInfos.length; hi++) {
      const h = holeInfos[hi];
      if (
        center[0] >= h.minX &&
        center[0] <= h.maxX &&
        center[1] >= h.minY &&
        center[1] <= h.maxY
      ) {
        if (pointInPoly2(h.poly, center) || polyEdgeWithinDist2(h.poly, center, holeMargin)) {
          return false;
        }
      }
      for (let pi = 0; pi < pts.length; pi++) {
        const p = pts[pi];
        if (p[0] < h.minX || p[0] > h.maxX || p[1] < h.minY || p[1] > h.maxY) continue;
        if (pointInPoly2(h.poly, p) || polyEdgeWithinDist2(h.poly, p, holeMargin)) {
          return false;
        }
      }
    }
    return true;
  };

  const crossingPlanes: EdgeHalfPlane[] = [];

  for (let ci = 0; ci < candidates.length; ci++) {
    const c = candidates[ci];
    // Check if ALL checkPoints of the cell are already strictly inside the clipped boundary
    let allInside = true;
    let allOutside = false;
    crossingPlanes.length = 0;

    if (isConvex) {
      const cx0 = c.center[0];
      const cy0 = c.center[1];
      const rOut = c.outerRadius;
      const cp = c.checkPoints;
      for (let hi = 0; hi < halfPlanes.length; hi++) {
        const hp = halfPlanes[hi];
        const dc = cx0 * hp.nOut[0] + cy0 * hp.nOut[1] - hp.rhs;
        if (dc <= -rOut - 1e-4) continue;
        if (dc > rOut + 1e-4) {
          allOutside = true;
          allInside = false;
          break;
        }
        crossingPlanes.push(hp);
        if (allInside) {
          for (let pi = 0; pi < cp.length; pi++) {
            const p = cp[pi];
            if (p[0] * hp.nOut[0] + p[1] * hp.nOut[1] > hp.rhs + 1e-4) {
              allInside = false;
              break;
            }
          }
        }
      }
      if (allOutside) continue;
    } else {
      for (let pi = 0; pi < c.checkPoints.length; pi++) {
        const p = c.checkPoints[pi];
        if (!pointInPoly2(polyCCW, p) || polyEdgeWithinDist2(polyCCW, p, holeMargin)) {
          allInside = false;
          break;
        }
      }
    }

    const holesClear = clearOfHoles(c.center, c.checkPoints);
    if (allInside && holesClear) {
      out.push(c);
      continue;
    }

    // Whole mode (and non-convex quatrefoils) drops every boundary-crossing or hole-crossing cell
    if (spec.clip === 'whole' || c.kind === 'quatrefoil') continue;

    // Fast-reject cells buried deep inside a hole (triangle inequality: no vertex can clear margin)
    if (!holesClear) {
      let buriedInHole = false;
      const reach = c.outerRadius - margin;
      for (let hi = 0; hi < holeInfos.length; hi++) {
        const h = holeInfos[hi];
        if (
          c.center[0] >= h.minX &&
          c.center[0] <= h.maxX &&
          c.center[1] >= h.minY &&
          c.center[1] <= h.maxY &&
          pointInPoly2(h.poly, c.center)
        ) {
          if (reach <= 0) {
            buriedInHole = true;
            break;
          }
          const hit = closestPolyEdge(h.poly, c.center);
          if (hit.distSq >= reach * reach) {
            buriedInHole = true;
            break;
          }
        }
      }
      if (buriedInHole) continue;
    }

    // Partial clip (snap / free): clip convex cell against outer boundary half-planes
    // (only crossing half-planes when outerPoly is convex; nearby edges + containment check when concave),
    // then trim against any overlapped interior holes along their local outward supporting half-plane.
    let poly = cellToConvexPoly(c);
    if (!allInside) {
      if (isConvex) {
        for (let hi = 0; hi < crossingPlanes.length; hi++) {
          const hp = crossingPlanes[hi];
          poly = clipPolyHalfPlane(poly, hp.nOut, hp.rhs);
          if (poly.length < 3) break;
        }
      } else {
        if (!pointInPoly2(polyCCW, c.center) && !polyEdgeWithinDist2(polyCCW, c.center, c.outerRadius)) {
          continue;
        }
        const nearLimit = c.outerRadius + margin + 0.5;
        const nearLimitSq = nearLimit * nearLimit;
        for (let hi = 0; hi < halfPlanes.length; hi++) {
          const hp = halfPlanes[hi];
          if (distPointToSegSq2(hp.a, hp.b, c.center) > nearLimitSq) continue;
          poly = clipPolyHalfPlane(poly, hp.nOut, hp.rhs);
          if (poly.length < 3) break;
        }
      }
      if (poly.length < 3) continue;
    }

    if (!holesClear) {
      for (let hi = 0; hi < holeInfos.length; hi++) {
        const h = holeInfos[hi];
        let pMinX = Infinity;
        let pMaxX = -Infinity;
        let pMinY = Infinity;
        let pMaxY = -Infinity;
        let rx = 0;
        let ry = 0;
        for (let vi = 0; vi < poly.length; vi++) {
          const vx = poly[vi][0];
          const vy = poly[vi][1];
          if (vx < pMinX) pMinX = vx;
          if (vx > pMaxX) pMaxX = vx;
          if (vy < pMinY) pMinY = vy;
          if (vy > pMaxY) pMaxY = vy;
          rx += vx;
          ry += vy;
        }
        if (pMaxX < h.minX || pMinX > h.maxX || pMaxY < h.minY || pMinY > h.maxY) continue;
        const refPt: Vec2 = [rx / poly.length, ry / poly.length];
        const inHole = pointInPoly2(h.poly, refPt);
        const hit = closestPolyEdge(h.poly, refPt);
        let nx = hit.enx;
        let ny = hit.eny;
        if (!inHole && hit.distSq > 1e-12) {
          const d = Math.sqrt(hit.distSq);
          nx = (refPt[0] - hit.qx) / d;
          ny = (refPt[1] - hit.qy) / d;
        }
        poly = clipPolyHalfPlane(poly, [-nx, -ny], -(hit.qx * nx + hit.qy * ny + margin));
        if (poly.length < 3) break;
      }
      if (poly.length < 3) continue;
    }

    const cleaned = cleanClippedPoly(poly, minClippedArea, minClippedEdge, minClippedInradius);
    if (!cleaned) continue;

    // Compute clipped centroid & outer radius
    let cx = 0;
    let cy = 0;
    for (let vi = 0; vi < cleaned.length; vi++) {
      cx += cleaned[vi][0];
      cy += cleaned[vi][1];
    }
    cx /= cleaned.length;
    cy /= cleaned.length;
    if (!isConvex) {
      const marginTol = Math.max(0, margin - 0.15);
      if (!pointInPoly2(polyCCW, [cx, cy]) || polyEdgeWithinDist2(polyCCW, [cx, cy], marginTol)) {
        continue;
      }
      let allCleanInside = true;
      for (let vi = 0; vi < cleaned.length; vi++) {
        const v = cleaned[vi];
        if (!pointInPoly2(polyCCW, v) || polyEdgeWithinDist2(polyCCW, v, marginTol)) {
          allCleanInside = false;
          break;
        }
      }
      if (!allCleanInside) continue;
    }
    if (!clearOfHoles([cx, cy], cleaned)) continue;

    let maxRSq = 0;
    for (let vi = 0; vi < cleaned.length; vi++) {
      const dx = cleaned[vi][0] - cx;
      const dy = cleaned[vi][1] - cy;
      const rSq = dx * dx + dy * dy;
      if (rSq > maxRSq) maxRSq = rSq;
    }
    const maxR = Math.sqrt(maxRSq);

    // Preserve rectangular-pattern compression for identical clipped edge cells along a row!
    let clippedLattice: CellCandidate['lattice'];
    if (c.lattice) {
      const shapeSig = cleaned
        .map((v) => `${Math.round((v[0] - cx) * 100)},${Math.round((v[1] - cy) * 100)}`)
        .join(';');
      clippedLattice = {
        groupKey: `clip_${c.lattice.groupKey}_${shapeSig}`,
        row: c.lattice.row,
        col: c.lattice.col,
        stepCol: c.lattice.stepCol,
        stepRow: c.lattice.stepRow,
      };
    }

    out.push({
      kind: 'free_poly',
      center: [cx, cy],
      diameter: c.diameter,
      angleDeg: 0,
      vertices: cleaned,
      checkPoints: cleaned,
      outerRadius: maxR,
      lattice: clippedLattice,
    });
  }

  return out;
}

