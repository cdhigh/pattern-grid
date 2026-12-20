import {
  type Vec2,
  type Vec3,
  TAU,
  add3,
  chainEdgeLoops3D,
  clamp,
  clipPolyHalfPlane,
  convexHull2,
  cross3,
  dist3,
  distToPolyEdges2,
  dot3,
  len3,
  newellNormal,
  norm3,
  orthoBasis,
  pointInPoly2,
  polyArea2,
  round3,
  scale3,
  sub3,
  wrapAngle,
} from './math.ts';
import {
  type ModelEdge,
  type ModelFace,
  type SelectionFace,
  classifyPoints,
  invalidInput,
  logInfo,
  logWarn,
  runCmd,
} from './host.ts';
import {
  type CellCandidate,
  type Domain2D,
  type GridSpec,
  buildSingleCell,
  cellExtents,
  clipCellsToBoundary,
  generateCells,
  latticePitch,
  regularPolyVertices,
} from './cells.ts';

export interface SketchPlaneDef {
  origin: Vec3;
  x_dir: Vec3;
  y_dir: Vec3;
}

/** One radial/normal sketch + extrude + optional circular pattern (used by full spheres & tapered cones). */
export interface RingOp {
  plane: SketchPlaneDef;
  cells: CellCandidate[];
  cutDistance: number;
  raisedStartOffset: number;
  raisedDistance: number;
  /** Optional spacing tolerance for rectangular sketch pattern compression on curved patches. */
  uniformTol?: number;
  circularPattern?: {
    origin: Vec3;
    dir: Vec3;
    count: number;
    angleDeg: number;
  };
}

export interface SurfacePlan {
  body: string;
  face: ModelFace;
  facePickPoint: Vec3;
  kind: 'cylinder' | 'cone' | 'sphere' | 'torus' | 'revolved' | 'plane' | 'freeform';
  plane: SketchPlaneDef;
  domain: Domain2D;
  /** Non-null only for full 360-deg cylinders (arc length 2*pi*R). */
  wrapWidth: number | null;
  /** Keep a cell centered at the face center (e.g. circular planar caps for radial symmetry). */
  centerOrigin?: boolean;
  /** Multi-ring / multi-patch radial or height-banded execution plan (used by spheres, 360-deg cones, tori, and freeform spline faces). */
  buildMultiOps?: (
    spec: GridSpec,
    depth: number,
    margin: number,
    maxCells: number,
    mode?: 'cut' | 'raised',
    maxBandsCap?: number,
  ) => RingOp[];
  /** Effective max emboss depth supported by cylinder radius constraint (if any). */
  maxEmbossDepth?: number;
  /** Approximate normal-extrude sweep distance for straight / freeform projection. */
  extrudeSweepDistance: number;
  /** Offset distance from surface max to sketch plane (used for raised extrude on freeform faces). */
  planeClearance?: number;
  /** Normal-direction relief (wMax - wMin) of the target face relative to the sketch plane. */
  surfaceRelief?: number;
  /** Extra 2D/3D cell filter & clipper verifying exact trimmed face containment + margin. */
  filterCells: (candidates: CellCandidate[], spec: GridSpec, margin: number) => CellCandidate[];
}

interface FacesReply {
  body: string;
  faces: ModelFace[];
}

interface EdgesReply {
  body: string;
  edges: ModelEdge[];
}

/**
 * Radial-convergence expansion factor for straight normal-extruded prisms on a curved surface.
 * On a convex cut (or concave raised), prisms converge toward the center of curvature of radius
 * `rCurv`, shrinking the center-to-center arc spacing at depth `dIn` by (rCurv - dIn) / rCurv.
 */
function convergenceFactor(rCurv: number, dIn: number, converging: boolean): number {
  if (!converging || !Number.isFinite(rCurv) || rCurv <= 1e-3 || dIn <= 0) return 1.0;
  const effD = Math.min(dIn, 0.55 * rCurv);
  const rIn = Math.max(0.35 * rCurv, rCurv - effD);
  return Math.min(1.65, rCurv / rIn);
}

interface RingFit {
  count: number;
  cellScale: number;
  actualPitch: number;
}

/**
 * Compute optimal circumferential cell count and optional gentle cell size scale (0.85..1.0 when
 * `seamlessWrap` is enabled) for a ring of radius `rRing` spanning `arcSpanRad` radians, ensuring
 * zero surface overlap AND zero underground prism collision at cut depth `dIn`.
 */
function fitRingCircumference(
  rRing: number,
  arcSpanRad: number,
  isFull360: boolean,
  spec: GridSpec,
  pitchX: number,
  halfU: number,
  dIn: number,
  converging: boolean,
  spacingBoost = 1.0,
): RingFit {
  const floorWall = Math.min(spec.web, 0.45);
  const hConv = convergenceFactor(rRing, dIn, converging);
  const minHorizSurf = 2 * halfU + spec.web;
  const minHorizFloor = (2 * halfU + floorWall) * hConv;
  const safePitchX = Math.max(pitchX, minHorizSurf, minHorizFloor) * Math.max(1.0, spacingBoost);
  const arcLen = rRing * arcSpanRad;

  if (!isFull360) {
    const count = Math.max(1, Math.floor(arcLen / safePitchX) + 1);
    return {
      count,
      cellScale: 1.0,
      actualPitch: count > 1 ? arcLen / (count - 1) : arcLen,
    };
  }

  if (spec.seamlessWrap && spacingBoost <= 1.01) {
    const rounded = Math.max(3, Math.round(arcLen / safePitchX));
    const actPitch = arcLen / rounded;
    if (actPitch >= safePitchX - 1e-6) {
      return { count: rounded, cellScale: 1.0, actualPitch: actPitch };
    }
    // Check whether a gentle size reduction (<= 15%) preserves full `web` on surface and floor
    const maxHalfUSurf = (actPitch - spec.web) * 0.5;
    const maxHalfUFloor = (actPitch / hConv - floorWall) * 0.5;
    const scale = Math.min(1.0, Math.min(maxHalfUSurf, maxHalfUFloor) / halfU);
    if (scale >= 0.85) {
      return { count: rounded, cellScale: scale, actualPitch: actPitch };
    }
  }

  const floored = Math.floor(arcLen / safePitchX);
  return {
    count: floored,
    cellScale: 1.0,
    actualPitch: floored > 0 ? arcLen / floored : arcLen,
  };
}

/**
 * Check if `prevCount` cells can still fit cleanly around a ring of radius `rCand` while staying
 * within `0.86..1.0` cell scale and maintaining surface + cut-floor clearance.
 */
function tryKeepRingCount(
  rCand: number,
  prevCount: number,
  spec: GridSpec,
  pitchX: number,
  halfU: number,
  dIn: number,
  converging: boolean,
  spacingBoost = 1.0,
): number | null {
  if (prevCount < 3 || rCand <= 1e-3) return null;
  const floorWall = Math.min(spec.web, 0.45);
  const hConv = convergenceFactor(rCand, dIn, converging);
  const actPitch = (TAU * rCand) / prevCount;
  const maxAllowedPitch = Math.max(pitchX, 2 * halfU + spec.web) * Math.max(1.0, spacingBoost) * 1.42;
  if (actPitch > maxAllowedPitch) return null;

  const minHorizSurf = 2 * halfU + spec.web;
  const minHorizFloor = (2 * halfU + floorWall) * hConv;
  const safePitchX = Math.max(pitchX, minHorizSurf, minHorizFloor) * Math.max(1.0, spacingBoost);
  if (actPitch >= safePitchX - 1e-6) return 1.0;

  if (!spec.seamlessWrap) return null;
  const maxHalfUSurf = (actPitch - spec.web) * 0.5;
  const maxHalfUFloor = (actPitch / hConv - floorWall) * 0.5;
  const scale = Math.min(1.0, Math.min(maxHalfUSurf, maxHalfUFloor) / halfU);
  return scale >= 0.86 ? scale : null;
}

interface PlannedRing {
  /** Meridional parameter: latitude `lat` (rad) on sphere, minor angle `v` (rad) on torus, or slant `vRow` (mm) on cone. */
  param: number;
  count: number;
  cellScale: number;
  /** Fractional circumferential stagger in [0, 1): 0 or 0.5 when interlocked with previous ring. */
  phase: number;
  flipTri: boolean;
}

/**
 * Universal adaptive meridional ring planner for spheres, tori, and cones:
 * - Interlocks adjacent rings at `interlockStep` ONLY when they share the exact same `count`
 *   with exact 0.5-cell stagger (giving true equal-gap honeycombs / hex dots near the equator).
 * - Automatically steps by `nonInterlockStep` whenever radius shrinkage forces a `count` change,
 *   guaranteeing zero tip-to-tip or underground prism collisions for EVERY cell shape.
 */
function planAdaptiveRings(opts: {
  paramStart: number;
  paramMin: number;
  paramMax: number;
  /** Arc length per unit parameter (`r` for sphere/torus radians, `1` for cone slant mm). */
  arcPerUnit: number;
  ringRadius: (param: number) => number;
  rCurvMeridional: number;
  spec: GridSpec;
  depth: number;
  cellSag: number | ((r: number) => number);
  converging: boolean;
  isFull360: boolean;
  wrapSeamPeriod?: number;
  spacingBoost?: number;
}): PlannedRing[] {
  const {
    paramStart,
    paramMin,
    paramMax,
    arcPerUnit,
    ringRadius,
    rCurvMeridional,
    spec,
    depth,
    cellSag,
    converging,
    isFull360,
    wrapSeamPeriod,
    spacingBoost = 1.0,
  } = opts;

  const { pitchX, pitchY, stagger } = latticePitch(spec);
  const ext = cellExtents(spec, false);
  const floorWall = Math.min(spec.web, 0.45);
  const sagFor = (r: number) => (typeof cellSag === 'function' ? cellSag(r) : cellSag);
  const dInFor = (r: number) => (converging ? depth + sagFor(r) : 0);
  const dInMerid = converging ? depth + sagFor(ringRadius(paramStart)) : 0;
  const meridConv = convergenceFactor(rCurvMeridional, dInMerid, converging);

  const interlockArc = Math.max(pitchY, pitchY * meridConv) * Math.max(1.0, spacingBoost);
  const nonInterlockArc =
    Math.max(ext.extUp + ext.extDown + spec.web, (ext.extUp + ext.extDown + floorWall) * meridConv) *
    Math.max(1.0, spacingBoost);

  const interlockStep = interlockArc / arcPerUnit;
  const nonInterlockStep = nonInterlockArc / arcPerUnit;
  const minRingR = ext.halfU + spec.web * 0.4;
  const canInterlock = stagger > 0 && isFull360 && spec.shape !== 'triangle';

  const r0 = ringRadius(paramStart);
  if (r0 < minRingR || paramStart < paramMin - 1e-6 || paramStart > paramMax + 1e-6) {
    return [];
  }

  const fit0 = fitRingCircumference(r0, TAU, isFull360, spec, pitchX, ext.halfU, dInFor(r0), converging, spacingBoost);
  if (isFull360 && fit0.count < 3) {
    return [];
  }
  const startRing: PlannedRing = {
    param: paramStart,
    count: fit0.count,
    cellScale: fit0.cellScale,
    phase: 0,
    flipTri: false,
  };

  const walkSide = (dir: 1 | -1): PlannedRing[] => {
    const side: PlannedRing[] = [];
    let prev = startRing;
    for (let guard = 0; guard < 120; guard++) {
      let placed: PlannedRing | null = null;

      // 1) Try same-count interlocking step first (true honeycomb / hex-dot packing)
      if (canInterlock) {
        const candP = prev.param + dir * interlockStep;
        if (candP >= paramMin - 1e-6 && candP <= paramMax + 1e-6) {
          const rCand = ringRadius(candP);
          if (rCand >= minRingR) {
            const keepScale = tryKeepRingCount(
              rCand,
              prev.count,
              spec,
              pitchX,
              ext.halfU,
              dInFor(rCand),
              converging,
              spacingBoost,
            );
            if (keepScale !== null) {
              placed = {
                param: candP,
                count: prev.count,
                cellScale: keepScale,
                phase: (prev.phase + 0.5) % 1,
                flipTri: false,
              };
            }
          }
        }
      }

      // 2) Otherwise step by safe non-interlocking clearance and recompute fresh count
      if (!placed) {
        const candP = prev.param + dir * nonInterlockStep;
        if (candP < paramMin - 1e-6 || candP > paramMax + 1e-6) break;
        const rCand = ringRadius(candP);
        if (rCand < minRingR) break;
        const fit = fitRingCircumference(
          rCand,
          TAU,
          isFull360,
          spec,
          pitchX,
          ext.halfU,
          dInFor(rCand),
          converging,
          spacingBoost,
        );
        if (isFull360 && fit.count < 3) break;
        const sameCount = fit.count === prev.count;
        placed = {
          param: candP,
          count: fit.count,
          cellScale: fit.cellScale,
          phase: sameCount && stagger > 0 ? (prev.phase + 0.5) % 1 : 0,
          flipTri: false,
        };
      }

      side.push(placed);
      prev = placed;
    }
    return side;
  };

  const posSide = walkSide(1);
  const negSide = walkSide(-1);

  // If the surface wraps periodically along the meridional parameter (full 360x360 torus at ±PI),
  // ensure the outermost +side and -side rings clear each other across the periodic seam!
  if (wrapSeamPeriod !== undefined) {
    while (posSide.length > 0 && negSide.length > 0) {
      const pTop = posSide[posSide.length - 1];
      const pBot = negSide[negSide.length - 1];
      const seamGap = wrapSeamPeriod - (pTop.param - pBot.param);
      const seamSameCount =
        canInterlock && pTop.count === pBot.count && Math.abs(pTop.phase - pBot.phase) > 0.25;
      const needed = seamSameCount ? interlockStep : nonInterlockStep;
      if (seamGap >= needed - 1e-4) break;
      if (posSide.length >= negSide.length) posSide.pop();
      else negSide.pop();
    }
  }

  // Interleave outward from `paramStart` so maxCells capping always stays symmetric!
  const result: PlannedRing[] = [startRing];
  const maxLen = Math.max(posSide.length, negSide.length);
  for (let i = 0; i < maxLen; i++) {
    if (i < posSide.length) result.push(posSide[i]);
    if (i < negSide.length) result.push(negSide[i]);
  }
  return result;
}

interface BodyTopoCacheEntry {
  faces: ModelFace[];
  edges: ModelEdge[];
}
interface ExtrudedSliceCacheEntry {
  body: string;
  axis: Vec3;
  crossBasis: { x: Vec3; y: Vec3; z: Vec3 };
  hMid: number;
  loops: Array<{ poly: Vec2[]; signedArea: number; absArea: number }>;
}

const bodyTopoCache = new Map<string, BodyTopoCacheEntry>();
const extrudedSliceCache: ExtrudedSliceCacheEntry[] = [];

/** Clear per-run geometry caches at the start of every plugin invocation. */
export function resetSurfaceCaches(): void {
  bodyTopoCache.clear();
  extrudedSliceCache.length = 0;
}

/** Split a SolidCraft edge name (`faceA|faceB` or `faceA|faceB~2`) into its incident face names. */
function edgeFaceNames(name: string): string[] {
  return name.replace(/~\d+$/, '').split('|');
}

function resolveFace(sel: SelectionFace): {
  body: string;
  face: ModelFace;
  pickPoint: Vec3;
  edges: ModelEdge[];
  allFaces: ModelFace[];
  allEdges: ModelEdge[];
} {
  if (!sel || typeof sel.body !== 'string' || !sel.body.trim()) {
    invalidInput('faces', 'Each selected face must belong to a valid body.');
  }
  const body = sel.body;
  let cached = bodyTopoCache.get(body);
  if (!cached) {
    const facesRes = runCmd<FacesReply>('model.faces', { body });
    if (!facesRes.faces || facesRes.faces.length === 0) {
      invalidInput('faces', `Body "${body}" has no inspectable faces.`);
    }
    const edgesRes = runCmd<EdgesReply>('model.edges', { body });
    cached = { faces: facesRes.faces, edges: edgesRes.edges ?? [] };
    bodyTopoCache.set(body, cached);
  }
  const allFaces = cached.faces;
  const allEdges = cached.edges;

  let face: ModelFace | undefined;
  if (typeof sel.name === 'string' && sel.name.length > 0) {
    face = allFaces.find((f) => f.name === sel.name);
  }
  if (!face && typeof sel.index === 'number') {
    face = allFaces.find((f) => f.index === sel.index);
  }
  if (!face && Array.isArray(sel.point) && sel.point.length === 3) {
    // Use inspect.classify_points to identify the exact face at sel.point
    const cls = classifyPoints(body, [sel.point]);
    const hit = cls[0];
    if (hit && hit.class === 'on' && hit.face) {
      face = allFaces.find((f) => f.name === hit.face);
    }
    if (!face) {
      // Nearest face by point distance
      let bestDist = Infinity;
      for (const f of allFaces) {
        const d = dist3(f.point, sel.point);
        if (d < bestDist) {
          bestDist = d;
          face = f;
        }
      }
    }
  }
  if (!face) {
    invalidInput('faces', `Could not resolve selected face on body "${body}".`);
  }

  const pickPoint: Vec3 =
    Array.isArray(sel.point) && sel.point.length === 3 ? sel.point : face.point;

  const faceEdges = allEdges.filter((e) => {
    if (!e.name) return false;
    return edgeFaceNames(e.name).includes(face!.name);
  });

  return { body, face, pickPoint, edges: faceEdges, allFaces, allEdges };
}

function edgeSamplePoints(edges: ModelEdge[]): Vec3[] {
  const pts: Vec3[] = [];
  for (const e of edges) {
    pts.push(e.start, e.mid, e.end);
  }
  return pts;
}

/** Batch-verify candidate cells against the exact trimmed face using inspect.classify_points. */
function filterCellsByClassify(
  body: string,
  faceName: string,
  candidates: CellCandidate[],
  map2Dto3D: (p: Vec2) => Vec3 | null,
  margin: number,
  maxPointsBudget = 1024,
): CellCandidate[] {
  if (candidates.length === 0) return [];

  // First pass: check cell centers + 4-6 expanded perimeter points (capped to keep host calls tiny!)
  // Every inspect.classify_points call handles 256 points, so 1024 pts = max 4 host calls.
  const ptsPerCell = candidates.length <= 120 ? 5 : candidates.length <= 240 ? 3 : 1;

  interface ProbeMap {
    cellIdx: number;
    startIdx: number;
    count: number;
  }

  const probeCoords: Vec3[] = [];
  const mappings: ProbeMap[] = [];

  for (let i = 0; i < candidates.length; i++) {
    const c = candidates[i];
    const startIdx = probeCoords.length;
    const test2D: Vec2[] = [c.center];

    if (ptsPerCell > 1) {
      // Pick evenly spaced checkPoints and push them outward from center by `margin`
      const cp = c.checkPoints;
      const take = Math.min(ptsPerCell - 1, cp.length);
      for (let k = 0; k < take; k++) {
        const idx = Math.floor((k * cp.length) / take);
        const v = cp[idx];
        const dx = v[0] - c.center[0];
        const dy = v[1] - c.center[1];
        const d = Math.hypot(dx, dy);
        if (d > 1e-6 && margin > 0) {
          test2D.push([v[0] + (dx / d) * margin, v[1] + (dy / d) * margin]);
        } else {
          test2D.push(v);
        }
      }
    }

    let validMapping = true;
    const local3D: Vec3[] = [];
    for (const p2 of test2D) {
      const p3 = map2Dto3D(p2);
      if (!p3) {
        validMapping = false;
        break;
      }
      local3D.push(p3);
    }
    if (!validMapping) continue;

    if (probeCoords.length + local3D.length > maxPointsBudget) {
      // Fallback to center-only for remaining cells if budget is tight
      const c3 = map2Dto3D(c.center);
      if (c3 && probeCoords.length + 1 <= maxPointsBudget + 256) {
        probeCoords.push(c3);
        mappings.push({ cellIdx: i, startIdx, count: 1 });
      }
      continue;
    }

    for (const p3 of local3D) probeCoords.push(p3);
    mappings.push({ cellIdx: i, startIdx, count: local3D.length });
  }

  const results = classifyPoints(body, probeCoords, faceName);
  const kept: CellCandidate[] = [];
  for (const m of mappings) {
    let allOn = true;
    for (let k = 0; k < m.count; k++) {
      const r = results[m.startIdx + k];
      if (!r || r.class !== 'on') {
        allOn = false;
        break;
      }
    }
    if (allOn) kept.push(candidates[m.cellIdx]);
  }
  return kept;
}

/**
 * Analyze cylindrical face (full 360-deg or partial arc wall, outer convex or inner concave bore).
 * Sketch frame matches SolidCraft's emboss_project_pieces exact formula:
 *   plane.x = tangent0, plane.y = axis, plane.origin = o + radial0 * (convex ? r + off : r - off)
 *   => laid(u, v) = (theta = u / r, z = v)
 */
function analyzeCylinder(
  body: string,
  face: ModelFace,
  pickPoint: Vec3,
  edges: ModelEdge[],
): SurfacePlan {
  const cyl = face.cylinder!;
  const o = cyl.origin;
  const axis = norm3(cyl.axis) ?? [0, 0, 1];
  const r = cyl.radius;

  // Determine convex (outer) vs concave (inner bore) using exact normal at face.point
  const clsAtPick = classifyPoints(body, [face.point], face.name)[0];
  const relPick = sub3(face.point, o);
  const axialPick = dot3(relPick, axis);
  const radVecPick = norm3(sub3(relPick, scale3(axis, axialPick))) ?? orthoBasis(axis).x;
  const convex =
    clsAtPick && clsAtPick.class === 'on' && clsAtPick.normal
      ? dot3(clsAtPick.normal, radVecPick) >= 0
      : true;

  // Collect axial bounds from edges (fallback to area / 2piR if closed without edges)
  const edgePts = edgeSamplePoints(edges);
  let zMin = Infinity;
  let zMax = -Infinity;
  for (const p of edgePts) {
    const z = dot3(sub3(p, o), axis);
    if (z < zMin) zMin = z;
    if (z > zMax) zMax = z;
  }
  if (!Number.isFinite(zMin) || !Number.isFinite(zMax) || zMax - zMin < 1e-4) {
    const estH = Math.max(1, face.area / (TAU * r));
    zMin = axialPick - estH / 2;
    zMax = axialPick + estH / 2;
  }
  const zMid = 0.5 * (zMin + zMax);

  // Probe 32 evenly spaced angles around zMid to find exact occupied arc (wrap-safe!)
  const refBasis = orthoBasis(axis);
  const probeCount = 32;
  const ringProbes: Vec3[] = [];
  for (let i = 0; i < probeCount; i++) {
    const a = (i * TAU) / probeCount;
    const radial = add3(scale3(refBasis.x, Math.cos(a)), scale3(refBasis.y, Math.sin(a)));
    ringProbes.push(add3(add3(o, scale3(axis, zMid)), scale3(radial, r)));
  }
  const ringRes = classifyPoints(body, ringProbes, face.name);
  const onMask = ringRes.map((it) => it.class === 'on');
  const onCount = onMask.filter(Boolean).length;

  // Also check expected full cylinder area vs face.area
  const fullCylArea = TAU * r * (zMax - zMin);
  const areaRatio = fullCylArea > 1e-6 ? face.area / fullCylArea : 0;
  const isFull360 = onCount >= probeCount - 2 && areaRatio > 0.85;

  let radial0: Vec3;
  let tangent0: Vec3;
  let uMin: number;
  let uMax: number;
  let wrapWidth: number | null = null;

  if (isFull360) {
    radial0 = radVecPick;
    tangent0 = norm3(cross3(axis, radial0)) ?? refBasis.y;
    wrapWidth = TAU * r;
    uMin = -wrapWidth / 2;
    uMax = wrapWidth / 2;
  } else {
    // Find largest contiguous gap of OFF probes (or edge angles) to determine exact arc midpoint
    let bestGapStart = 0;
    let bestGapLen = 0;
    for (let i = 0; i < probeCount; i++) {
      if (onMask[i]) continue;
      let len = 0;
      while (len < probeCount && !onMask[(i + len) % probeCount]) len++;
      if (len > bestGapLen) {
        bestGapLen = len;
        bestGapStart = i;
      }
    }

    let midAngleRef: number;
    if (bestGapLen > 0 && bestGapLen < probeCount) {
      const gapMidIdx = bestGapStart + bestGapLen / 2;
      midAngleRef = ((gapMidIdx / probeCount) * TAU + Math.PI) % TAU;
    } else {
      // Fallback to pick point angle
      midAngleRef = Math.atan2(dot3(radVecPick, refBasis.y), dot3(radVecPick, refBasis.x));
    }

    radial0 = add3(scale3(refBasis.x, Math.cos(midAngleRef)), scale3(refBasis.y, Math.sin(midAngleRef)));
    tangent0 = norm3(cross3(axis, radial0)) ?? refBasis.y;

    // Measure exact angular bounds from incident edge points relative to radial0
    let thetaMin = Infinity;
    let thetaMax = -Infinity;
    for (const p of edgePts) {
      const w = sub3(p, o);
      const ax = dot3(w, axis);
      const rad = sub3(w, scale3(axis, ax));
      const rl = len3(rad);
      if (rl < 1e-6) continue;
      const th = wrapAngle(Math.atan2(dot3(rad, tangent0), dot3(rad, radial0)));
      if (th < thetaMin) thetaMin = th;
      if (th > thetaMax) thetaMax = th;
    }

    // Also include ON probes in case edges were sparse
    for (let i = 0; i < probeCount; i++) {
      if (!onMask[i]) continue;
      const a = (i * TAU) / probeCount;
      const radial = add3(scale3(refBasis.x, Math.cos(a)), scale3(refBasis.y, Math.sin(a)));
      const th = wrapAngle(Math.atan2(dot3(radial, tangent0), dot3(radial, radial0)));
      if (th < thetaMin) thetaMin = th;
      if (th > thetaMax) thetaMax = th;
    }

    if (!Number.isFinite(thetaMin) || !Number.isFinite(thetaMax) || thetaMax - thetaMin < 1e-4) {
      const estSpan = clamp(face.area / (r * Math.max(1, zMax - zMin)), 0.1, TAU - 0.1);
      thetaMin = -estSpan / 2;
      thetaMax = estSpan / 2;
    }

    // Recenter radial0 at exact arc midpoint so sketch X is symmetric around 0
    const shift = 0.5 * (thetaMin + thetaMax);
    const newRad = add3(scale3(radial0, Math.cos(shift)), scale3(tangent0, Math.sin(shift)));
    radial0 = norm3(newRad) ?? radial0;
    tangent0 = norm3(cross3(axis, radial0)) ?? tangent0;

    const halfSpan = 0.5 * (thetaMax - thetaMin);
    uMin = -halfSpan * r;
    uMax = halfSpan * r;
  }

  // Offset the sketch plane slightly off the cylinder wall so SolidCraft uses
  // emboss_project_pieces (radial per-cell prisms + concentric ring slab),
  // which works seamlessly for BOTH shallow AND through-wall cuts on hollow cylinders/arcs!
  const offsetDist = convex ? Math.max(0.5, Math.min(2.0, r * 0.1)) : Math.min(1.0, r * 0.25);
  const planeRadius = convex ? r + offsetDist : Math.max(0.2, r - offsetDist);
  const planeOrigin = round3(add3(o, scale3(radial0, planeRadius)));

  // Pick a point strictly on the cylinder at radial0, zMid if on face, else face.point
  const midSurfacePt = add3(add3(o, scale3(axis, zMid)), scale3(radial0, r));
  const midCheck = classifyPoints(body, [midSurfacePt], face.name)[0];
  const facePickPoint = midCheck && midCheck.class === 'on' ? midSurfacePt : pickPoint;

  const map2Dto3D = (p: Vec2): Vec3 => {
    const theta = p[0] / r;
    const z = p[1];
    const rad = add3(scale3(radial0, Math.cos(theta)), scale3(tangent0, Math.sin(theta)));
    return add3(add3(o, scale3(axis, z)), scale3(rad, r));
  };

  logInfo(
    `Cylinder face ${face.name}: R=${r.toFixed(2)}mm, ${convex ? 'outer' : 'bore'}, ${isFull360 ? '360deg' : `${(((uMax - uMin) / r) * 180 / Math.PI).toFixed(1)}deg`}, H=${(zMax - zMin).toFixed(2)}mm`,
  );

  return {
    body,
    face,
    facePickPoint: round3(facePickPoint),
    kind: 'cylinder',
    plane: {
      origin: planeOrigin,
      x_dir: round3(tangent0),
      y_dir: round3(axis),
    },
    domain: { uMin, uMax, vMin: zMin, vMax: zMax },
    wrapWidth,
    // emboss_project_pieces checks d + clamp(0.2*d, 0.1, 2.0) < r
    maxEmbossDepth: Math.max(0.1, r * 0.8 - 0.15),
    extrudeSweepDistance: r * 2.2,
    filterCells: (candidates, spec, margin) => {
      const rectPoly: Vec2[] = [
        [uMin, zMin],
        [uMax, zMin],
        [uMax, zMax],
        [uMin, zMax],
      ];
      const clipped = clipCellsToBoundary(candidates, rectPoly, [], spec, margin, isFull360);
      // Margin is already enforced by clipCellsToBoundary; verify exact face containment (handles holes/cutouts!)
      return filterCellsByClassify(body, face.name, clipped, map2Dto3D, 0);
    },
  };
}

/**
 * Analyze conical face (full 360-deg frustum or partial arc cone).
 * Uses a cone-normal tangent plane + solid.emboss, and for wide/full 360-deg cones
 * patterns one clean sector around the cone axis with solid.pattern.circular!
 */
function analyzeCone(
  body: string,
  face: ModelFace,
  pickPoint: Vec3,
  edges: ModelEdge[],
  straightProjection: boolean,
): SurfacePlan {
  const cone = face.cone!;
  const apex = cone.apex;
  let axis = norm3(cone.axis) ?? [0, 0, 1];
  if (dot3(sub3(face.point, apex), axis) < 0) {
    axis = scale3(axis, -1);
  }
  const alphaRad = (cone.half_angle_deg * Math.PI) / 180;
  const tanAlpha = Math.tan(alphaRad);
  const cosAlpha = Math.cos(alphaRad);
  const sinAlpha = Math.sin(alphaRad);

  // Axial bounds s = dot(p - apex, axis) > 0
  const edgePts = edgeSamplePoints(edges);
  let sMin = Infinity;
  let sMax = -Infinity;
  for (const p of edgePts) {
    const s = dot3(sub3(p, apex), axis);
    if (s < sMin) sMin = s;
    if (s > sMax) sMax = s;
  }
  if (!Number.isFinite(sMin) || !Number.isFinite(sMax) || sMax - sMin < 1e-4) {
    const sPick = Math.max(1e-3, dot3(sub3(face.point, apex), axis));
    if (Number.isFinite(sMax) && sMax > 1e-3 && sPick < sMax - 1e-3) {
      // Pointed cone with only a single base circular edge at sMax and apex at s = 0
      sMin = 0;
    } else if (Number.isFinite(sMin) && sMin > 1e-3 && sPick > sMin + 1e-3) {
      // Single upper rim edge at sMin extending away from apex
      sMax = Math.max(sPick * 2 - sMin, sMin * 1.5);
    } else {
      sMin = sPick * 0.5;
      sMax = sPick * 1.5;
    }
  }
  const sMid = 0.5 * (sMin + sMax);
  const rMid = Math.max(0.5, sMid * tanAlpha);
  const rMax = Math.max(0.5, sMax * tanAlpha);

  // Determine convex vs concave at face.point
  const clsAtPick = classifyPoints(body, [face.point], face.name)[0];
  const relPick = sub3(face.point, apex);
  const radVecPick =
    norm3(sub3(relPick, scale3(axis, dot3(relPick, axis)))) ?? orthoBasis(axis).x;
  const convex =
    clsAtPick && clsAtPick.class === 'on' && clsAtPick.normal
      ? dot3(clsAtPick.normal, radVecPick) >= 0
      : true;

  // Probe 24 points around mid-height circle to determine angular coverage
  const refBasis = orthoBasis(axis);
  const probeCount = 24;
  const ringProbes: Vec3[] = [];
  for (let i = 0; i < probeCount; i++) {
    const a = (i * TAU) / probeCount;
    const rad = add3(scale3(refBasis.x, Math.cos(a)), scale3(refBasis.y, Math.sin(a)));
    ringProbes.push(add3(add3(apex, scale3(axis, sMid)), scale3(rad, rMid)));
  }
  const ringRes = classifyPoints(body, ringProbes, face.name);
  const onMask = ringRes.map((it) => it.class === 'on');
  const onCount = onMask.filter(Boolean).length;
  const isFull360 = onCount >= probeCount - 2;

  let radial0 = radVecPick;
  let tangent0 = norm3(cross3(axis, radial0)) ?? refBasis.y;
  let spanRad = TAU;

  if (!isFull360) {
    let bestGapStart = 0;
    let bestGapLen = 0;
    for (let i = 0; i < probeCount; i++) {
      if (onMask[i]) continue;
      let len = 0;
      while (len < probeCount && !onMask[(i + len) % probeCount]) len++;
      if (len > bestGapLen) {
        bestGapLen = len;
        bestGapStart = i;
      }
    }
    if (bestGapLen > 0 && bestGapLen < probeCount) {
      const midAngle = (((bestGapStart + bestGapLen / 2) / probeCount) * TAU + Math.PI) % TAU;
      radial0 = add3(scale3(refBasis.x, Math.cos(midAngle)), scale3(refBasis.y, Math.sin(midAngle)));
      tangent0 = norm3(cross3(axis, radial0)) ?? refBasis.y;
    }
    let thMin = Infinity;
    let thMax = -Infinity;
    for (const p of edgePts) {
      const w = sub3(p, apex);
      const rad = sub3(w, scale3(axis, dot3(w, axis)));
      if (len3(rad) < 1e-6) continue;
      const th = wrapAngle(Math.atan2(dot3(rad, tangent0), dot3(rad, radial0)));
      if (th < thMin) thMin = th;
      if (th > thMax) thMax = th;
    }
    if (Number.isFinite(thMin) && Number.isFinite(thMax) && thMax > thMin + 0.05) {
      const shift = 0.5 * (thMin + thMax);
      radial0 = norm3(add3(scale3(radial0, Math.cos(shift)), scale3(tangent0, Math.sin(shift)))) ?? radial0;
      tangent0 = norm3(cross3(axis, radial0)) ?? tangent0;
      spanRad = thMax - thMin;
    } else {
      spanRad = Math.PI / 2;
    }
  }

  const slantDir = norm3(add3(scale3(axis, cosAlpha), scale3(radial0, sinAlpha)))!;
  const normalOutBase = norm3(sub3(scale3(radial0, cosAlpha), scale3(axis, sinAlpha)))!;
  const normalOut = convex ? normalOutBase : scale3(normalOutBase, -1);
  const midSurfPt = add3(add3(apex, scale3(axis, sMid)), scale3(radial0, rMid));
  const slantSpan = (sMax - sMin) / Math.max(0.1, cosAlpha);
  const halfSector = Math.min(spanRad / 2, (55 * Math.PI) / 180);
  const maxHalfU = rMax * Math.sin(halfSector);
  const planeOff = 2.0;
  const planeOrigin = round3(add3(midSurfPt, scale3(normalOut, planeOff)));
  const rMin = Math.max(0.5, sMin * tanAlpha);

  // For wide / 360-deg cones, build adaptive per-row circular-patterned RingOps covering the FULL cone height!
  let buildMultiOps: SurfacePlan['buildMultiOps'];
  if (!straightProjection && spanRad > (110 * Math.PI) / 180) {
    buildMultiOps = (spec, depth, margin, maxCells, mode = 'cut', maxBandsCap = 14) => {
      const ops: RingOp[] = [];

      // Voronoi / Kumiko / Ice Ray on wide/360-deg cone: adaptive sectors clipped to exact trapezoid sector bounds
      if (spec.shape === 'voronoi' || spec.shape === 'kumiko' || spec.shape === 'ice_ray') {
        const secCount = isFull360
          ? Math.max(4, Math.min(8, Math.round((TAU * rMax) / Math.max(12, (spec.size + spec.web) * 3.2))))
          : Math.max(2, Math.ceil((spanRad * 180) / Math.PI / 80));
        const secAng = spanRad / secCount;
        const halfSec = Math.min(secAng / 2, (43 * Math.PI) / 180);
        const converging = (convex && mode === 'cut') || (!convex && mode === 'raised');
        const sectorInset =
          Math.max(spec.web * 0.5, 0.5) +
          (converging ? Math.min(depth * cosAlpha * 0.55, rMax * 0.15) : 0);
        const maxBotSag = rMax * (1 - Math.cos(halfSec)) * cosAlpha;
        const rMinSafe = Math.max(
          rMin,
          (sectorInset + 0.5) / Math.max(0.2, Math.sin(halfSec)),
          converging ? (depth + Math.min(maxBotSag, depth)) * cosAlpha + 0.8 : 1.0,
        );
        const sMinSafe = tanAlpha > 1e-6 ? rMinSafe / tanAlpha : sMin;
        const vMinSafe = (sMinSafe - sMid) / Math.max(0.1, cosAlpha);
        const vTop = Math.max(-slantSpan / 2 + margin, vMinSafe);
        const vBot = slantSpan / 2 - margin;
        if (vBot - vTop < spec.size * 0.35) return [];

        const rAtV = (v: number) => Math.max(0.5, (sMid + v * cosAlpha) * tanAlpha);
        const wTop = Math.max(0.25, rAtV(vTop) * Math.sin(halfSec) - sectorInset);
        const wBot = Math.max(0.25, rAtV(vBot) * Math.sin(halfSec) - sectorInset);
        const sectorPoly: Vec2[] = [
          [-wTop, vTop],
          [wTop, vTop],
          [wBot, vBot],
          [-wBot, vBot],
        ];
        const dom: Domain2D = { uMin: -wBot, uMax: wBot, vMin: vTop, vMax: vBot };
        const rawCells = generateCells(dom, { ...spec, wrapWidth: null }, 0);
        const kept = clipCellsToBoundary(rawCells, sectorPoly, [], { ...spec, clip: 'free' }, 0, false);
        if (kept.length === 0) return [];

        let rMinKept = Infinity;
        let maxSag = 0;
        for (const c of kept) {
          const pts = c.vertices && c.vertices.length >= 3 ? c.vertices : c.checkPoints;
          for (const [u, v] of pts) {
            const r = rAtV(v);
            if (r < rMinKept) rMinKept = r;
            const sagPt = (r - Math.sqrt(Math.max(0, r * r - Math.min(r * r * 0.99, u * u)))) * cosAlpha;
            if (sagPt > maxSag) maxSag = sagPt;
          }
        }
        if (!Number.isFinite(rMinKept)) rMinKept = rMid;

        const effPlaneOff = mode === 'raised' ? Math.max(planeOff, depth + 0.5) : planeOff;
        const vorPlaneOrigin = round3(add3(midSurfPt, scale3(normalOut, effPlaneOff)));
        const vorXDir = convex ? tangent0 : scale3(tangent0, -1);
        const maxSafeCut = effPlaneOff + (rMinKept / Math.max(0.25, cosAlpha)) * 0.92;
        ops.push({
          plane: { origin: vorPlaneOrigin, x_dir: round3(vorXDir), y_dir: round3(slantDir) },
          cells: kept.slice(0, Math.max(1, Math.floor(maxCells / secCount))),
          cutDistance: Math.min(maxSafeCut, effPlaneOff + depth + maxSag + 0.3),
          raisedStartOffset: Math.max(0, effPlaneOff - depth),
          raisedDistance: depth + maxSag + 2.0,
          circularPattern: {
            origin: round3(apex),
            dir: round3(axis),
            count: secCount,
            angleDeg: isFull360 ? 360 : ((spanRad - secAng) * 180) / Math.PI,
          },
        });
        return ops;
      }

      // Regular shapes: adaptive row-by-row radial rings covering the ENTIRE slant height!
      // Interlocks adjacent rows at `pitchY` only when they share the same `count`; otherwise
      // switches to non-interlocking safe spacing so vertices never collide on tapered cones.
      const ext = cellExtents(spec, false);
      const usableSlant = slantSpan - 2 * margin;
      if (usableSlant < 2 * ext.halfV) return [];

      const converging = (convex && mode === 'cut') || (!convex && mode === 'raised');
      const vMinUsable = -slantSpan / 2 + margin + ext.extDown;
      const vMaxUsable = slantSpan / 2 - margin - ext.extUp;
      if (vMaxUsable < vMinUsable - 1e-6) return [];

      const sagAtR = (r: number) =>
        r - Math.sqrt(Math.max(0, r * r - Math.min(r * r * 0.95, ext.outerRadius * ext.outerRadius)));
      const midCellSag = sagAtR(rMid);
      const coneRingOpts = {
        paramMin: vMinUsable,
        paramMax: vMaxUsable,
        arcPerUnit: 1.0,
        ringRadius: (vRow: number) => Math.max(0.5, (sMid + vRow * cosAlpha) * tanAlpha),
        rCurvMeridional: Infinity,
        spec,
        depth,
        cellSag: sagAtR,
        converging,
        isFull360,
      };
      // Pack from the widest base edge upward (optimal for pointed cones & even row counts),
      // and compare against mid-centered packing (optimal for symmetric odd-row frustums).
      const fromBase = planAdaptiveRings({ ...coneRingOpts, paramStart: vMaxUsable });
      const fromMid = planAdaptiveRings({ ...coneRingOpts, paramStart: 0.5 * (vMinUsable + vMaxUsable) });
      const isPointedOrNarrowTop = sMin * tanAlpha < ext.halfU + spec.web;
      const plannedRows =
        fromBase.length > fromMid.length || (isPointedOrNarrowTop && fromBase.length >= fromMid.length)
          ? fromBase
          : fromMid;

      const effPlaneOff = mode === 'raised' ? Math.max(planeOff, depth + 0.5) : planeOff;
      let cellsUsed = 0;
      for (const ring of plannedRows) {
        const vRow = ring.param;
        const sRow = sMid + vRow * cosAlpha;
        const rRow = Math.max(0.5, sRow * tanAlpha);

        let count = ring.count;
        let dTheta = TAU / count;
        let startTheta = ring.phase * dTheta;
        if (!isFull360) {
          const usableArc = Math.max(0, spanRad - (2 * (margin + ext.halfU)) / rRow);
          const { pitchX } = latticePitch(spec);
          const fit = fitRingCircumference(rRow, usableArc, false, spec, pitchX, ext.halfU, converging ? depth + midCellSag : 0, converging);
          count = fit.count;
          dTheta = count > 1 ? usableArc / (count - 1) : 0;
          startTheta = -usableArc / 2;
        }
        if (count < 1) continue;
        if (cellsUsed > 0 && cellsUsed + count > maxCells) break;

        const radRow = norm3(
          add3(scale3(radial0, Math.cos(startTheta)), scale3(tangent0, Math.sin(startTheta))),
        )!;
        const tanRow = norm3(cross3(axis, radRow))!;
        const slantRow = norm3(add3(scale3(axis, cosAlpha), scale3(radRow, sinAlpha)))!;
        const nBase = norm3(sub3(scale3(radRow, cosAlpha), scale3(axis, sinAlpha)))!;
        const nRow = convex ? nBase : scale3(nBase, -1);

        const rowPt = add3(add3(apex, scale3(axis, sRow)), scale3(radRow, rRow));
        const rowOrigin = round3(add3(rowPt, scale3(nRow, effPlaneOff)));
        const rowSpec = ring.cellScale < 0.999 ? { ...spec, size: spec.size * ring.cellScale } : spec;
        const rowOuter = ext.outerRadius * ring.cellScale;
        const cellSag = rRow - Math.sqrt(Math.max(0, rRow * rRow - Math.min(rRow * rRow * 0.95, rowOuter * rowOuter)));

        const xDirRow = convex ? tanRow : scale3(tanRow, -1);
        const singleCell = buildSingleCell([0, 0], rowSpec, ring.flipTri);
        ops.push({
          plane: {
            origin: rowOrigin,
            x_dir: round3(xDirRow),
            y_dir: round3(slantRow),
          },
          cells: [singleCell],
          cutDistance: Math.min(rRow * 1.15, effPlaneOff + depth + cellSag + 0.08),
          raisedStartOffset: Math.max(0, effPlaneOff - depth),
          raisedDistance: depth + cellSag + 1.5,
          circularPattern:
            count > 1
              ? {
                  origin: round3(apex),
                  dir: round3(axis),
                  count,
                  angleDeg: isFull360 ? 360 : (dTheta * (count - 1) * 180) / Math.PI,
                }
              : undefined,
        });
        cellsUsed += count;
      }

      return ops;
    };
  }

  // Exact ray-cone mapping from sketch (u, v) along -normalOut onto the cone surface:
  // Point on tangent plane (at offset 0) is midSurfPt + u*tangent0 + v*slantDir.
  // Ray starts at planeOrigin + u*tangent0 + v*slantDir with direction d = -normalOut.
  const rayDir = scale3(normalOut, -1);
  const map2Dto3D = (p: Vec2): Vec3 | null => {
    const start = add3(add3(planeOrigin, scale3(tangent0, p[0])), scale3(slantDir, p[1]));
    const w = sub3(start, apex);
    const cos2 = cosAlpha * cosAlpha;
    const da = dot3(rayDir, axis);
    const wa = dot3(w, axis);
    const aCoeff = da * da - cos2;
    const bCoeff = 2 * (da * wa - dot3(rayDir, w) * cos2);
    const cCoeff = wa * wa - dot3(w, w) * cos2;
    let tHit = -1;
    if (Math.abs(aCoeff) < 1e-10) {
      if (Math.abs(bCoeff) < 1e-10) return null;
      tHit = -cCoeff / bCoeff;
    } else {
      const disc = bCoeff * bCoeff - 4 * aCoeff * cCoeff;
      if (disc < 0) return null;
      const sq = Math.sqrt(disc);
      const t1 = (-bCoeff - sq) / (2 * aCoeff);
      const t2 = (-bCoeff + sq) / (2 * aCoeff);
      const candidatesT = [t1, t2].filter((t) => t > 0).sort((a, b) => a - b);
      for (const t of candidatesT) {
        const pt = add3(start, scale3(rayDir, t));
        const s = dot3(sub3(pt, apex), axis);
        if (s >= sMin - 0.5 && s <= sMax + 0.5) {
          tHit = t;
          break;
        }
      }
    }
    if (tHit <= 0) return null;
    const hit = add3(start, scale3(rayDir, tHit));
    const s = dot3(sub3(hit, apex), axis);
    if (s < sMin - 1e-3 || s > sMax + 1e-3) return null;
    // Enforce angular sector bounds so circular pattern copies never overlap!
    const rw = sub3(hit, apex);
    const rad = sub3(rw, scale3(axis, s));
    const th = wrapAngle(Math.atan2(dot3(rad, tangent0), dot3(rad, radial0)));
    if (Math.abs(th) > halfSector - 1e-4) return null;
    return hit;
  };

  const midCheck = classifyPoints(body, [midSurfPt], face.name)[0];
  const facePickPoint = midCheck && midCheck.class === 'on' ? midSurfPt : pickPoint;

  logInfo(
    `Cone face ${face.name}: R_min=${rMin.toFixed(1)}mm R_max=${rMax.toFixed(1)}mm, H_slant=${slantSpan.toFixed(1)}mm, ${isFull360 ? '360deg' : `${((spanRad * 180) / Math.PI).toFixed(0)}deg`}`,
  );

  return {
    body,
    face,
    facePickPoint: round3(facePickPoint),
    kind: 'cone',
    plane: {
      origin: planeOrigin,
      x_dir: round3(tangent0),
      y_dir: round3(slantDir),
    },
    domain: {
      uMin: -maxHalfU,
      uMax: maxHalfU,
      vMin: -slantSpan / 2,
      vMax: slantSpan / 2,
    },
    wrapWidth: null,
    buildMultiOps,
    extrudeSweepDistance: rMax * 1.5,
    planeClearance: planeOff,
    filterCells: (candidates, spec, margin) => {
      const rectPoly: Vec2[] = [
        [-maxHalfU, -slantSpan / 2],
        [maxHalfU, -slantSpan / 2],
        [maxHalfU, slantSpan / 2],
        [-maxHalfU, slantSpan / 2],
      ];
      const clipped = clipCellsToBoundary(candidates, rectPoly, [], spec, margin, false);
      const validCone = clipped.filter((c) => {
        const sEst = sMid + c.center[1] * cosAlpha;
        const rEst = Math.max(0.5, sEst * tanAlpha);
        const halfChord = rEst * Math.sin(halfSector);
        return Math.abs(c.center[0]) + c.outerRadius <= halfChord + 1e-3;
      });
      return filterCellsByClassify(body, face.name, validCone, map2Dto3D, 0);
    },
  };
}

/**
 * Analyze spherical face (full sphere, hemisphere, spherical dome, or concave bowl).
 * Covers the ENTIRE spherical surface (from -90° to +90° latitude + both poles) using exact
 * radial latitude-ring arrays (or 6 cube-sphere patches for Voronoi), automatically trimmed
 * to partial spherical faces via batched `inspect.classify_points`.
 */
function analyzeSphere(
  body: string,
  face: ModelFace,
  pickPoint: Vec3,
  edges: ModelEdge[],
  straightProjection: boolean,
): SurfacePlan {
  const sph = face.sphere!;
  const center = sph.center;
  const r = sph.radius;

  // Filter out internal seam edges (whose name has no '|' separating two distinct faces)
  const boundaryEdges = edges.filter((e) => {
    if (!e.name || !e.name.includes('|')) return false;
    const parts = edgeFaceNames(e.name);
    return parts.some((p) => p !== face.name);
  });
  const capEdges = boundaryEdges.length > 0 ? boundaryEdges : edges;
  const edgePts = edgeSamplePoints(capEdges);
  const fullSphereArea = 4 * Math.PI * r * r;
  const isFullSphere = capEdges.length === 0 || face.area >= fullSphereArea * 0.9;

  let poleDir: Vec3;
  if (isFullSphere) {
    poleDir = [0, 0, 1];
  } else {
    let axisFound: Vec3 | null = null;
    // 1) Single-edge closed circular cap (start == end, mid diametrically opposite) — exact revolution axis!
    for (const e of capEdges) {
      if (dist3(e.start, e.end) <= 2e-2 && dist3(e.start, e.mid) > 1e-2) {
        const capCenter = scale3(add3(e.start, e.mid), 0.5);
        const dir = norm3(sub3(capCenter, center));
        if (dir) {
          axisFound = dir;
          break;
        }
      }
    }
    // 2) Multi-edge closed cap loop (e.g. two semicircular arcs)
    if (!axisFound) {
      const loops = chainEdgeLoops3D(capEdges);
      for (const lp of loops) {
        const n = newellNormal(lp);
        if (n) {
          axisFound = n;
          break;
        }
      }
    }
    // 3) Fallback to mean boundary vector
    if (!axisFound && edgePts.length > 0) {
      let sum: Vec3 = [0, 0, 0];
      for (const p of edgePts) sum = add3(sum, sub3(p, center));
      axisFound = norm3(sum);
    }
    poleDir = axisFound ?? norm3(sub3(pickPoint, center)) ?? [0, 0, 1];
    // Canonicalize poleDir upward (+Z) or toward centroid so rings stay consistent
    const relCent = sub3(face.centroid, center);
    if (len3(relCent) > 0.25) {
      if (dot3(poleDir, relCent) < 0) poleDir = scale3(poleDir, -1);
    } else if (poleDir[2] < -0.5) {
      poleDir = scale3(poleDir, -1);
    }
  }

  const polePt = add3(center, scale3(poleDir, r));
  const poleCls = classifyPoints(body, [polePt], face.name)[0];
  const facePickPoint = poleCls && poleCls.class === 'on' ? polePt : pickPoint;

  const clsAtPick = classifyPoints(body, [facePickPoint], face.name)[0];
  const pickDir = norm3(sub3(facePickPoint, center)) ?? poleDir;
  const convex =
    clsAtPick && clsAtPick.class === 'on' && clsAtPick.normal
      ? dot3(clsAtPick.normal, pickDir) >= 0
      : true;

  const basis = orthoBasis(poleDir);
  const safeMaxR = r * Math.sin((55 * Math.PI) / 180);
  const planeOff = 2.0;
  const planeOrigin = round3(add3(center, scale3(poleDir, convex ? r + planeOff : Math.max(0.2, r - planeOff))));

  const mapCap2Dto3D = (p: Vec2): Vec3 | null => {
    const rr = p[0] * p[0] + p[1] * p[1];
    if (rr >= safeMaxR * safeMaxR) return null;
    const h = Math.sqrt(Math.max(0, r * r - rr));
    return add3(center, add3(add3(scale3(basis.x, p[0]), scale3(basis.y, p[1])), scale3(poleDir, h)));
  };

  let buildMultiOps: SurfacePlan['buildMultiOps'];
  if (!straightProjection) {
    buildMultiOps = (spec, depth, margin, maxCells, mode = 'cut', maxBandsCap = 14) => {
      const ops: RingOp[] = [];
      const effMargin = isFullSphere ? 0 : margin;

      // Voronoi / Kumiko / Ice Ray on sphere: 6 cube-face patches covering the entire sphere (±Z, ±X, ±Y)
      if (spec.shape === 'voronoi' || spec.shape === 'kumiko' || spec.shape === 'ice_ray') {
        const dirs: Vec3[] = [
          [0, 0, 1],
          [0, 0, -1],
          [1, 0, 0],
          [-1, 0, 0],
          [0, 1, 0],
          [0, -1, 0],
        ];
        const halfPatch = r * 0.62; // inscribed cube patch (<38 deg tilt, zero patch overlap!)
        const perPatchCap = Math.max(1, Math.floor(maxCells / 6));
        const sag = r * (1 - Math.cos(Math.asin(Math.min(0.95, (halfPatch * Math.SQRT2) / r))));

        for (let di = 0; di < dirs.length; di++) {
          const d = dirs[di];
          const nOut = convex ? d : scale3(d, -1);
          const b = orthoBasis(nOut);
          const pOrig = round3(add3(center, scale3(d, convex ? r + planeOff : Math.max(0.2, r - planeOff))));
          const dom: Domain2D = { uMin: -halfPatch, uMax: halfPatch, vMin: -halfPatch, vMax: halfPatch };
          const raw = generateCells(dom, { ...spec, seed: spec.seed + di * 31, wrapWidth: null }, Math.max(effMargin, spec.web * 0.5));
          const mapPatch = (p: Vec2): Vec3 | null => {
            const rr = p[0] * p[0] + p[1] * p[1];
            if (rr >= r * r * 0.85) return null;
            const h = Math.sqrt(r * r - rr);
            return add3(center, add3(add3(scale3(b.x, p[0]), scale3(b.y, p[1])), scale3(d, h)));
          };
          const kept = isFullSphere
            ? raw.filter((c) => Math.abs(c.center[0]) + c.outerRadius <= halfPatch && Math.abs(c.center[1]) + c.outerRadius <= halfPatch)
            : filterCellsByClassify(body, face.name, raw, mapPatch, effMargin, 256);
          if (kept.length === 0) continue;
          ops.push({
            plane: { origin: pOrig, x_dir: round3(b.x), y_dir: round3(b.y) },
            cells: kept.slice(0, perPatchCap),
            cutDistance: Math.min(r * 0.85, planeOff + depth + sag + 0.5),
            raisedStartOffset: Math.max(0, planeOff - depth),
            raisedDistance: depth + sag + 1.8,
          });
        }
        return ops;
      }

      // Regular shapes: adaptive anti-collision latitude-ring coverage with same-count interlocking
      // near the equator, automatic safe spacing at count transitions, radial convergence clearance,
      // and strict latitude boundary + margin checks on revolved/truncated arcs!
      const ext = cellExtents(spec, false);
      const { pitchX } = latticePitch(spec);
      const converging = (convex && mode === 'cut') || (!convex && mode === 'raised');
      const cellSag = r - Math.sqrt(Math.max(0, r * r - Math.min(r * r * 0.95, ext.outerRadius * ext.outerRadius)));
      const dIn = converging ? depth + cellSag : 0;
      const meridConv = convergenceFactor(r, dIn, converging);
      const floorWall = Math.min(spec.web, 0.45);
      const nonInterlockArc = Math.max(
        ext.extUp + ext.extDown + spec.web,
        (ext.extUp + ext.extDown + floorWall) * meridConv,
      );

      const spherePt = (lat: number, lon: number): Vec3 => {
        const cl = Math.cos(lat);
        const sl = Math.sin(lat);
        const dir = add3(
          add3(scale3(basis.x, cl * Math.cos(lon)), scale3(basis.y, cl * Math.sin(lon))),
          scale3(poleDir, sl),
        );
        return add3(center, scale3(dir, r));
      };

      // Determine exact occupied latitude span [latLoSurf, latHiSurf] on partial spheres
      const poleClearance = nonInterlockArc / r;
      let latLoUsable = -(Math.PI / 2 - poleClearance * 0.65);
      let latHiUsable = Math.PI / 2 - poleClearance * 0.65;
      let northPoleOn = isFullSphere;
      let southPoleOn = isFullSphere;
      const latPad = (ext.halfV + effMargin) / r;

      if (!isFullSphere) {
        // Coarse meridian scan (31 latitudes x 4 longitudes + both poles with perimeter margin = 134 pts = 1 call!)
        const scanN = 31;
        const scanLons = 4;
        const scanProbes: Vec3[] = [];
        for (let si = 0; si < scanN; si++) {
          const lat = -Math.PI / 2 + ((si + 0.5) * Math.PI) / scanN;
          for (let j = 0; j < scanLons; j++) {
            scanProbes.push(spherePt(lat, (j * TAU) / scanLons));
          }
        }
        // North & South poles + 4 perimeter points at (outerRadius + effMargin) from each pole
        const poleRingAng = Math.min(Math.PI * 0.45, (ext.outerRadius + effMargin) / r);
        const nPoleStart = scanProbes.length;
        scanProbes.push(add3(center, scale3(poleDir, r)));
        for (let j = 0; j < 4; j++) scanProbes.push(spherePt(Math.PI / 2 - poleRingAng, (j * TAU) / 4));
        const sPoleStart = scanProbes.length;
        scanProbes.push(add3(center, scale3(poleDir, -r)));
        for (let j = 0; j < 4; j++) scanProbes.push(spherePt(-Math.PI / 2 + poleRingAng, (j * TAU) / 4));

        const scanCls = classifyPoints(body, scanProbes, face.name);
        let minLatHit = Infinity;
        let maxLatHit = -Infinity;
        for (let si = 0; si < scanN; si++) {
          const lat = -Math.PI / 2 + ((si + 0.5) * Math.PI) / scanN;
          for (let j = 0; j < scanLons; j++) {
            if (scanCls[si * scanLons + j]?.class === 'on') {
              if (lat < minLatHit) minLatHit = lat;
              if (lat > maxLatHit) maxLatHit = lat;
              break;
            }
          }
        }

        // Refine bounds using exact incident edge latitudes where available
        for (const p of edgePts) {
          const s = clamp(dot3(sub3(p, center), poleDir) / r, -1, 1);
          const latE = Math.asin(s);
          if (latE < minLatHit) minLatHit = latE;
          if (latE > maxLatHit) maxLatHit = latE;
        }

        northPoleOn = true;
        for (let k = 0; k < 5; k++) {
          if (scanCls[nPoleStart + k]?.class !== 'on') northPoleOn = false;
        }
        southPoleOn = true;
        for (let k = 0; k < 5; k++) {
          if (scanCls[sPoleStart + k]?.class !== 'on') southPoleOn = false;
        }

        if (northPoleOn) maxLatHit = Math.PI / 2;
        if (southPoleOn) minLatHit = -Math.PI / 2;
        if (!Number.isFinite(minLatHit) || !Number.isFinite(maxLatHit)) return [];

        const loLimit = southPoleOn ? -(Math.PI / 2 - poleClearance * 0.65) : minLatHit + latPad;
        const hiLimit = northPoleOn ? Math.PI / 2 - poleClearance * 0.65 : maxLatHit - latPad;
        latLoUsable = loLimit;
        latHiUsable = hiLimit;
      }

      const latStart =
        latLoUsable <= 0 && latHiUsable >= 0 ? 0 : 0.5 * (latLoUsable + latHiUsable);

      const plannedRings =
        latHiUsable >= latLoUsable - 1e-6
          ? planAdaptiveRings({
              paramStart: latStart,
              paramMin: latLoUsable,
              paramMax: latHiUsable,
              arcPerUnit: r,
              ringRadius: (lat) => r * Math.cos(lat),
              rCurvMeridional: r,
              spec,
              depth,
              cellSag,
              converging,
              isFull360: true,
            })
          : [];

      // For partial spheres, batch-probe 3 latitudes per (ring, lon): center, +latPad, -latPad
      // so cells never slice across top/bottom cap edges or face cutouts!
      const probePerRing = 12;
      const ringOnMasks: boolean[][] = [];
      if (!isFullSphere && plannedRings.length > 0) {
        const allProbes: Vec3[] = [];
        for (const ring of plannedRings) {
          const latC = ring.param;
          const ringPad = (ext.halfV * ring.cellScale + effMargin) / r;
          const latHi = Math.min(Math.PI / 2 - 1e-4, latC + ringPad);
          const latLo = Math.max(-Math.PI / 2 + 1e-4, latC - ringPad);
          for (let j = 0; j < probePerRing; j++) {
            const lon = (j * TAU) / probePerRing;
            allProbes.push(spherePt(latC, lon), spherePt(latHi, lon), spherePt(latLo, lon));
          }
        }
        const clsAll = classifyPoints(body, allProbes, face.name);
        for (let ri = 0; ri < plannedRings.length; ri++) {
          const mask: boolean[] = [];
          for (let j = 0; j < probePerRing; j++) {
            const baseIdx = (ri * probePerRing + j) * 3;
            const ok =
              clsAll[baseIdx]?.class === 'on' &&
              clsAll[baseIdx + 1]?.class === 'on' &&
              clsAll[baseIdx + 2]?.class === 'on';
            mask.push(ok);
          }
          ringOnMasks.push(mask);
        }
      }

      const effPlaneOff = mode === 'raised' ? Math.max(planeOff, depth + 0.5) : planeOff;
      const raisedStart = Math.max(0, effPlaneOff - depth);

      let totalPlaced = 0;
      let maxPlacedLat = -Math.PI;
      let minPlacedLat = Math.PI;

      for (let ri = 0; ri < plannedRings.length; ri++) {
        const ring = plannedRings[ri];
        const lat = ring.param;
        const rRing = r * Math.cos(lat);
        if (rRing < ext.halfU * ring.cellScale + spec.web * 0.4) continue;

        let ringFull360 = isFullSphere;
        let count = ring.count;
        let cellScale = ring.cellScale;
        const dLonFull = TAU / count;
        let startLon = ring.phase * dLonFull;
        let patternAngleDeg = 360;

        if (!isFullSphere) {
          const mask = ringOnMasks[ri];
          const onCnt = mask.filter(Boolean).length;
          if (onCnt === 0) continue;
          if (onCnt >= probePerRing - 1) {
            ringFull360 = true;
          } else {
            let bestStart = 0;
            let bestLen = 0;
            for (let j = 0; j < probePerRing; j++) {
              if (!mask[j]) continue;
              let l = 0;
              while (l < probePerRing && mask[(j + l) % probePerRing]) l++;
              if (l > bestLen) {
                bestLen = l;
                bestStart = j;
              }
            }
            const lonPad = (ext.halfU + effMargin) / rRing;
            const arcSpan = (bestLen / probePerRing) * TAU - 2 * lonPad;
            if (arcSpan < (2 * ext.halfU) / rRing) continue;
            const fit = fitRingCircumference(rRing, arcSpan, false, spec, pitchX, ext.halfU, dIn, converging);
            count = fit.count;
            cellScale = 1.0;
            const dLonPart = count > 1 ? arcSpan / (count - 1) : 0;
            const arcMid = (((bestStart + bestLen / 2) / probePerRing) * TAU) % TAU;
            const usedSpan = (count - 1) * dLonPart;
            startLon = arcMid - usedSpan / 2;
            patternAngleDeg = (usedSpan * 180) / Math.PI;
          }
        }

        if (totalPlaced > 0 && totalPlaced + count > maxCells) {
          continue;
        }

        const cl = Math.cos(lat);
        const sl = Math.sin(lat);
        const radDir = norm3(
          add3(
            add3(scale3(basis.x, cl * Math.cos(startLon)), scale3(basis.y, cl * Math.sin(startLon))),
            scale3(poleDir, sl),
          ),
        )!;
        const nOut = convex ? radDir : scale3(radDir, -1);
        const lonTan = norm3(
          add3(scale3(basis.x, -Math.sin(startLon)), scale3(basis.y, Math.cos(startLon))),
        )!;
        const merTan = norm3(cross3(nOut, lonTan)) ?? poleDir;
        const ringOrigin = round3(
          add3(center, scale3(radDir, convex ? r + effPlaneOff : Math.max(0.2, r - effPlaneOff))),
        );

        const ringSpec = cellScale < 0.999 ? { ...spec, size: spec.size * cellScale } : spec;
        const ringOuter = ext.outerRadius * cellScale;
        const ringSag = r - Math.sqrt(Math.max(0, r * r - Math.min(r * r * 0.95, ringOuter * ringOuter)));
        const ringCutDist = Math.min(r * 0.85, effPlaneOff + depth + ringSag + 0.08);
        const ringRaisedDist = depth + ringSag + 1.5;

        const cell = buildSingleCell([0, 0], ringSpec, ring.flipTri);
        ops.push({
          plane: {
            origin: ringOrigin,
            x_dir: round3(lonTan),
            y_dir: round3(merTan),
          },
          cells: [cell],
          cutDistance: ringCutDist,
          raisedStartOffset: raisedStart,
          raisedDistance: ringRaisedDist,
          circularPattern:
            count > 1
              ? {
                  origin: round3(center),
                  dir: round3(poleDir),
                  count,
                  angleDeg: ringFull360 ? 360 : patternAngleDeg,
                }
              : undefined,
        });
        totalPlaced += count;
        if (lat > maxPlacedLat) maxPlacedLat = lat;
        if (lat < minPlacedLat) minPlacedLat = lat;
      }

      // Add North & South pole caps only when they sit cleanly on the face AND clear nearest ring!
      const poleCutDist = Math.min(r * 0.85, effPlaneOff + depth + cellSag + 0.08);
      const poleRaisedDist = depth + cellSag + 1.5;
      const minPoleClearAng = nonInterlockArc / r;
      const tryAddPole = (sign: 1 | -1, onFlag: boolean) => {
        if (!onFlag || totalPlaced + 1 > maxCells) return;
        if (sign > 0 && maxPlacedLat > -Math.PI && Math.PI / 2 - maxPlacedLat < minPoleClearAng * 0.92) {
          return;
        }
        if (sign < 0 && minPlacedLat < Math.PI && minPlacedLat - -Math.PI / 2 < minPoleClearAng * 0.92) {
          return;
        }
        const pDir = scale3(poleDir, sign);
        const pBasis = orthoBasis(convex ? pDir : scale3(pDir, -1));
        const pOrig = round3(
          add3(center, scale3(pDir, convex ? r + effPlaneOff : Math.max(0.2, r - effPlaneOff))),
        );
        const cell = buildSingleCell([0, 0], spec, sign < 0);
        ops.push({
          plane: { origin: pOrig, x_dir: round3(pBasis.x), y_dir: round3(pBasis.y) },
          cells: [cell],
          cutDistance: poleCutDist,
          raisedStartOffset: raisedStart,
          raisedDistance: poleRaisedDist,
        });
        totalPlaced += 1;
      };
      tryAddPole(1, northPoleOn);
      tryAddPole(-1, southPoleOn);

      return ops;
    };
  }

  logInfo(`Sphere face ${face.name}: R=${r.toFixed(2)}mm, ${convex ? 'outer' : 'inner'}, ${isFullSphere ? 'full 360°' : 'partial'}`);

  return {
    body,
    face,
    facePickPoint: round3(facePickPoint),
    kind: 'sphere',
    plane: {
      origin: planeOrigin,
      x_dir: round3(basis.x),
      y_dir: round3(basis.y),
    },
    domain: { uMin: -safeMaxR, uMax: safeMaxR, vMin: -safeMaxR, vMax: safeMaxR },
    wrapWidth: null,
    buildMultiOps,
    extrudeSweepDistance: r * 1.2,
    planeClearance: planeOff,
    filterCells: (candidates, _spec, margin) => {
      const prelim = candidates.filter(
        (c) => Math.hypot(c.center[0], c.center[1]) + c.outerRadius + margin <= safeMaxR,
      );
      return filterCellsByClassify(body, face.name, prelim, mapCap2Dto3D, margin);
    },
  };
}

/**
 * Analyze toroidal face (full 360°x360° torus, pipe elbow, or toroidal fillet).
 * Covers the ENTIRE toroidal surface (outer, top, inner bore, bottom) using exact minor-angle
 * rings patterned around the torus axis, automatically trimmed for partial tori/elbows via
 * batched `inspect.classify_points`.
 */
function analyzeTorus(
  body: string,
  face: ModelFace,
  pickPoint: Vec3,
  edges: ModelEdge[],
  straightProjection: boolean,
): SurfacePlan {
  const tor = face.torus!;
  const center = tor.center;
  const axis = norm3(tor.axis) ?? [0, 0, 1];
  const R = tor.major;
  const r = tor.minor;
  const basis = orthoBasis(axis);

  // Filter out internal seam edges so partial/spindle barrel tori with top/bottom caps are detected cleanly
  const boundaryEdges = edges.filter((e) => {
    if (!e.name || !e.name.includes('|')) return false;
    const parts = edgeFaceNames(e.name);
    return parts.some((p) => p !== face.name);
  });
  const edgePts = edgeSamplePoints(boundaryEdges.length > 0 ? boundaryEdges : edges);
  const fullTorusArea = TAU * TAU * R * r;
  // Spindle tori (R <= r) can have outer lobe area > 4*pi^2*R*r, so they are NEVER full 360x360 tori!
  let isFullTorus = R > r && (boundaryEdges.length === 0 || face.area >= fullTorusArea * 0.9);

  // Determine convex (outer tube) vs concave (inner cavity) at face.point
  const relPick = sub3(face.point, center);
  const pickMajDir =
    norm3(sub3(relPick, scale3(axis, dot3(relPick, axis)))) ?? basis.x;
  const pickTubeCenter = add3(center, scale3(pickMajDir, R));
  const pickTubeRad = norm3(sub3(face.point, pickTubeCenter)) ?? pickMajDir;
  const clsAtPick = classifyPoints(body, [face.point], face.name)[0];
  const convex =
    clsAtPick && clsAtPick.class === 'on' && clsAtPick.normal
      ? dot3(clsAtPick.normal, pickTubeRad) >= 0
      : true;

  const torusPoint = (u: number, v: number): Vec3 => {
    const majDir = add3(scale3(basis.x, Math.cos(u)), scale3(basis.y, Math.sin(u)));
    return add3(
      add3(center, scale3(majDir, R + r * Math.cos(v))),
      scale3(axis, r * Math.sin(v)),
    );
  };

  const torusNormal = (u: number, v: number): Vec3 => {
    const majDir = add3(scale3(basis.x, Math.cos(u)), scale3(basis.y, Math.sin(u)));
    const tubeRad = norm3(add3(scale3(majDir, Math.cos(v)), scale3(axis, Math.sin(v))))!;
    return convex ? tubeRad : scale3(tubeRad, -1);
  };

  if (isFullTorus) {
    const fullCheck = classifyPoints(
      body,
      [torusPoint(0, Math.PI), torusPoint(0, Math.PI / 2), torusPoint(0, -Math.PI / 2)],
      face.name,
    );
    if (!fullCheck.every((c) => c?.class === 'on')) {
      isFullTorus = false;
    }
  }

  let buildMultiOps: SurfacePlan['buildMultiOps'];
  if (!straightProjection) {
    buildMultiOps = (spec, depth, margin, maxCells, mode = 'cut', maxBandsCap = 14) => {
      const ops: RingOp[] = [];
      const effMargin = isFullTorus ? 0 : margin;
      const minorCirc = TAU * r;

      // Voronoi / Kumiko / Ice Ray on torus: minor-angle strips patterned around the major axis
      if (spec.shape === 'voronoi' || spec.shape === 'kumiko' || spec.shape === 'ice_ray') {
        const vStrips = Math.max(4, Math.min(8, Math.round(minorCirc / Math.max(2, (spec.size + spec.web) * 2.5))));
        const uSectors = Math.max(4, Math.min(12, Math.round((TAU * R) / Math.max(4, (spec.size + spec.web) * 3.5))));
        const halfVRad = Math.min((Math.PI / vStrips) * 0.9, (38 * Math.PI) / 180);
        const halfURad = Math.min((Math.PI / uSectors) * 0.9, (35 * Math.PI) / 180);
        const halfVChord = r * Math.sin(halfVRad);
        const perStripCap = Math.max(1, Math.floor(maxCells / (vStrips * uSectors)));

        for (let vi = 0; vi < vStrips; vi++) {
          const v = (vi * TAU) / vStrips;
          const ringR = Math.max(0.5, R + r * Math.cos(v));
          const halfUChord = ringR * Math.sin(halfURad);
          if (halfUChord < spec.size * 0.7 || halfVChord < spec.size * 0.7) continue;

          const pOff = convex
            ? Math.min(2.0, Math.cos(v) < 0 ? Math.max(0.35, (R - r) * 0.35) : Math.max(0.4, r * 0.35))
            : Math.min(1.5, r * 0.35);
          const surfPt = torusPoint(0, v);
          const nOut = torusNormal(0, v);
          const tanU = norm3(cross3(axis, basis.x))!;
          const tanV = norm3(cross3(nOut, tanU))!;
          const pOrig = round3(add3(surfPt, scale3(nOut, pOff)));

          const dom: Domain2D = { uMin: -halfUChord, uMax: halfUChord, vMin: -halfVChord, vMax: halfVChord };
          const raw = generateCells(dom, { ...spec, seed: spec.seed + vi * 29, wrapWidth: null }, Math.max(effMargin, spec.web * 0.4));
          const kept = raw.filter(
            (c) =>
              Math.abs(c.center[0]) + c.outerRadius <= halfUChord &&
              Math.abs(c.center[1]) + c.outerRadius <= halfVChord,
          );
          if (kept.length === 0) continue;

          if (!isFullTorus) {
            const cls = classifyPoints(body, [surfPt], face.name)[0];
            if (!cls || cls.class !== 'on') continue;
          }

          const sag = r * (1 - Math.cos(halfVRad));
          ops.push({
            plane: { origin: pOrig, x_dir: round3(tanU), y_dir: round3(tanV) },
            cells: kept.slice(0, perStripCap),
            cutDistance: Math.min(r * 1.35, pOff + depth + sag + 0.3),
            raisedStartOffset: Math.max(0, pOff - depth),
            raisedDistance: depth + sag + Math.min(1.8, r * 0.45),
            circularPattern: {
              origin: round3(center),
              dir: round3(axis),
              count: uSectors,
              angleDeg: 360,
            },
          });
        }
        return ops;
      }

      // Regular shapes: adaptive anti-collision minor-angle rings around the torus/barrel!
      // Handles full 360x360 donuts, elbows, fillets, AND spindle/barrel revolved arcs (major < minor),
      // with same-count honeycomb interlocking where radius permits, safe non-interlocking step
      // across count transitions, radial convergence clearance, and strict minor-angle margin checks.
      const ext = cellExtents(spec, false);
      const { pitchX } = latticePitch(spec);
      const converging = (convex && mode === 'cut') || (!convex && mode === 'raised');
      const cellSag = r - Math.sqrt(Math.max(0, r * r - Math.min(r * r * 0.95, ext.outerRadius * ext.outerRadius)));
      const dIn = converging ? depth + cellSag : 0;
      const vPad = (ext.halfV + effMargin) / r;

      let vStart = 0;
      let vMinUsable = -Math.PI + 1e-4;
      let vMaxUsable = Math.PI - 1e-4;
      let wrapSeamPeriod: number | undefined = isFullTorus ? TAU : undefined;

      if (!isFullTorus) {
        // Discover exact occupied minor-angle arc on partial/barrel/spindle tori via 1-call scan
        const scanN = 32;
        const scanU = 4;
        const scanProbes: Vec3[] = [];
        const scanVs: number[] = [];
        for (let si = 0; si < scanN; si++) {
          const v = -Math.PI + ((si + 0.5) * TAU) / scanN;
          scanVs.push(v);
          for (let j = 0; j < scanU; j++) {
            scanProbes.push(torusPoint((j * TAU) / scanU, v));
          }
        }
        const scanCls = classifyPoints(body, scanProbes, face.name);
        const vOnMask: boolean[] = [];
        for (let si = 0; si < scanN; si++) {
          let hit = false;
          for (let j = 0; j < scanU; j++) {
            if (scanCls[si * scanU + j]?.class === 'on') {
              hit = true;
              break;
            }
          }
          vOnMask.push(hit);
        }

        const onCountV = vOnMask.filter(Boolean).length;
        if (onCountV === 0) return [];
        if (onCountV >= scanN - 1) {
          // Full 360 deg minor cross-section (e.g. partial pipe elbow)
          vStart = 0;
          vMinUsable = -Math.PI + 1e-4;
          vMaxUsable = Math.PI - 1e-4;
          wrapSeamPeriod = TAU;
        } else {
          // Find largest contiguous ON minor-angle arc (wrap-safe!)
          let bestStart = 0;
          let bestLen = 0;
          for (let i = 0; i < scanN; i++) {
            if (!vOnMask[i]) continue;
            let l = 0;
            while (l < scanN && vOnMask[(i + l) % scanN]) l++;
            if (l > bestLen) {
              bestLen = l;
              bestStart = i;
            }
          }
          const vArcCenter = wrapAngle(
            -Math.PI + (((bestStart + bestLen * 0.5) % scanN) * TAU) / scanN,
          );
          let relMin = -((bestLen * 0.5) / scanN) * TAU;
          let relMax = ((bestLen * 0.5) / scanN) * TAU;

          // Refine with exact incident edge minor angles (e.g., flat top/bottom caps on BarrelArc!)
          let edgeMin = Infinity;
          let edgeMax = -Infinity;
          for (const p of edgePts) {
            const w = sub3(p, center);
            const z = dot3(w, axis);
            const rad = sub3(w, scale3(axis, z));
            const rho = len3(rad);
            const vEdge = Math.atan2(z, rho - R);
            const dv = wrapAngle(vEdge - vArcCenter);
            if (Math.abs(dv) <= Math.PI * 0.95) {
              if (dv < edgeMin) edgeMin = dv;
              if (dv > edgeMax) edgeMax = dv;
            }
          }
          if (Number.isFinite(edgeMin) && Number.isFinite(edgeMax) && edgeMax > edgeMin + 0.05) {
            relMin = Math.min(relMin, edgeMin);
            relMax = Math.max(relMax, edgeMax);
          }

          vMinUsable = vArcCenter + relMin + vPad;
          vMaxUsable = vArcCenter + relMax - vPad;
          if (vMaxUsable < vMinUsable - 1e-6) return [];
          // Start at outer equator v=0 if inside the valid arc, else midpoint of arc
          vStart = vMinUsable <= 0 && vMaxUsable >= 0 ? 0 : 0.5 * (vMinUsable + vMaxUsable);
        }
      }

      const ringRAt = (v: number) => R + r * Math.cos(v);

      let plannedRings = planAdaptiveRings({
        paramStart: vStart,
        paramMin: vMinUsable,
        paramMax: vMaxUsable,
        arcPerUnit: r,
        ringRadius: ringRAt,
        rCurvMeridional: r,
        spec,
        depth,
        cellSag,
        converging,
        isFull360: true,
        wrapSeamPeriod,
      });

      // On full 360x360 tori, if natural total exceeds maxCells, uniformly boost spacing
      // so the ENTIRE torus stays evenly covered with zero bald stripes and zero overlaps!
      if (isFullTorus && plannedRings.length > 0) {
        const estTotal = plannedRings.reduce((acc, rg) => acc + rg.count, 0);
        if (estTotal > maxCells) {
          const boost = Math.sqrt(estTotal / maxCells);
          plannedRings = planAdaptiveRings({
            paramStart: vStart,
            paramMin: vMinUsable,
            paramMax: vMaxUsable,
            arcPerUnit: r,
            ringRadius: ringRAt,
            rCurvMeridional: r,
            spec,
            depth,
            cellSag,
            converging,
            isFull360: true,
            wrapSeamPeriod,
            spacingBoost: boost,
          });
          logInfo(
            `Torus natural count (~${estTotal}) exceeds max_cells (${maxCells}); evenly distributing across ${plannedRings.length} minor rings. Increase Max cells in Advanced for denser packing.`,
          );
        }
      }

      // For partial tori / barrel arcs / pipe elbows, batch-probe 3 minor angles per (ring, u):
      // center, +vPad, -vPad so cells never overhang the top/bottom cap edges!
      const probePerRing = 12;
      const ringOnMasks: boolean[][] = [];
      if (!isFullTorus && plannedRings.length > 0) {
        const probes: Vec3[] = [];
        for (const ring of plannedRings) {
          const vC = ring.param;
          const ringPad = (ext.halfV * ring.cellScale + effMargin) / r;
          for (let j = 0; j < probePerRing; j++) {
            const u = (j * TAU) / probePerRing;
            probes.push(torusPoint(u, vC), torusPoint(u, vC + ringPad), torusPoint(u, vC - ringPad));
          }
        }
        const clsAll = classifyPoints(body, probes, face.name);
        for (let vi = 0; vi < plannedRings.length; vi++) {
          const mask: boolean[] = [];
          for (let j = 0; j < probePerRing; j++) {
            const baseIdx = (vi * probePerRing + j) * 3;
            const ok =
              clsAll[baseIdx]?.class === 'on' &&
              clsAll[baseIdx + 1]?.class === 'on' &&
              clsAll[baseIdx + 2]?.class === 'on';
            mask.push(ok);
          }
          ringOnMasks.push(mask);
        }
      }

      let placedTotal = 0;

      for (let vi = 0; vi < plannedRings.length; vi++) {
        const ring = plannedRings[vi];
        const v = ring.param;
        const ringR = ringRAt(v);
        if (ringR < ext.halfU * ring.cellScale + spec.web * 0.4) continue;

        let ringFull360 = isFullTorus;
        let count = ring.count;
        let cellScale = ring.cellScale;
        const dUFull = TAU / count;
        let startU = ring.phase * dUFull;
        let patternAngleDeg = 360;

        if (!isFullTorus) {
          const mask = ringOnMasks[vi];
          const onCnt = mask.filter(Boolean).length;
          if (onCnt === 0) continue;
          if (onCnt >= probePerRing - 1) {
            ringFull360 = true;
          } else {
            let bestStart = 0;
            let bestLen = 0;
            for (let j = 0; j < probePerRing; j++) {
              if (!mask[j]) continue;
              let l = 0;
              while (l < probePerRing && mask[(j + l) % probePerRing]) l++;
              if (l > bestLen) {
                bestLen = l;
                bestStart = j;
              }
            }
            const uPad = (ext.halfU + effMargin) / ringR;
            const arcSpan = (bestLen / probePerRing) * TAU - 2 * uPad;
            if (arcSpan < (2 * ext.halfU) / ringR) continue;
            const fit = fitRingCircumference(ringR, arcSpan, false, spec, pitchX, ext.halfU, dIn, converging);
            count = fit.count;
            cellScale = 1.0;
            const dUPart = count > 1 ? arcSpan / (count - 1) : 0;
            const arcMid = (((bestStart + bestLen / 2) / probePerRing) * TAU) % TAU;
            const usedSpan = (count - 1) * dUPart;
            startU = arcMid - usedSpan / 2;
            patternAngleDeg = (usedSpan * 180) / Math.PI;
          }
        }

        if (!isFullTorus && placedTotal > 0 && placedTotal + count > maxCells) {
          continue;
        }

        // Keep plane offset safe inside narrow inner donut holes (never cross axis R=0!)
        const innerClearance = Math.max(0.35, Math.max(0.5, R - r) * 0.35);
        const basePOff = convex
          ? Math.min(2.0, Math.cos(v) < 0 && R > r ? innerClearance : Math.max(0.4, r * 0.35))
          : Math.min(1.5, r * 0.35);
        const pOff = mode === 'raised' ? Math.max(basePOff, depth + 0.5) : basePOff;

        const majDir = add3(scale3(basis.x, Math.cos(startU)), scale3(basis.y, Math.sin(startU)));
        const surfPt = torusPoint(startU, v);
        const nOut = torusNormal(startU, v);
        const tanU = norm3(cross3(axis, majDir))!;
        const tanV = norm3(cross3(nOut, tanU))!;
        const pOrig = round3(add3(surfPt, scale3(nOut, pOff)));

        const ringSpec = cellScale < 0.999 ? { ...spec, size: spec.size * cellScale } : spec;
        const ringOuter = ext.outerRadius * cellScale;
        const ringSag = r - Math.sqrt(Math.max(0, r * r - Math.min(r * r * 0.95, ringOuter * ringOuter)));
        const maxSafeCut = Math.min(r * 1.15, ringR * 0.95);
        const cell = buildSingleCell([0, 0], ringSpec, ring.flipTri);
        ops.push({
          plane: { origin: pOrig, x_dir: round3(tanU), y_dir: round3(tanV) },
          cells: [cell],
          cutDistance: Math.min(maxSafeCut, pOff + depth + ringSag + 0.08),
          raisedStartOffset: Math.max(0, pOff - depth),
          raisedDistance: depth + ringSag + Math.min(1.5, r * 0.45),
          circularPattern:
            count > 1
              ? {
                  origin: round3(center),
                  dir: round3(axis),
                  count,
                  angleDeg: ringFull360 ? 360 : patternAngleDeg,
                }
              : undefined,
        });
        placedTotal += count;
      }

      return ops;
    };
  }

  logInfo(
    `Torus face ${face.name}: major=${R.toFixed(1)}mm minor=${r.toFixed(1)}mm, ${convex ? 'outer' : 'inner'}, ${isFullTorus ? 'full 360°x360°' : 'partial'}`,
  );

  // Straight-projection fallback plane (only used when projection === 'straight')
  const pOff = 2.0;
  const fallbackOrig = round3(add3(center, scale3(axis, r + pOff)));
  const outerR = R + r;

  return {
    body,
    face,
    facePickPoint: round3(pickPoint),
    kind: 'torus',
    plane: { origin: fallbackOrig, x_dir: round3(basis.x), y_dir: round3(basis.y) },
    domain: { uMin: -outerR, uMax: outerR, vMin: -outerR, vMax: outerR },
    wrapWidth: null,
    buildMultiOps,
    extrudeSweepDistance: r * 2.5 + pOff,
    planeClearance: pOff,
    filterCells: (candidates, _spec, margin) =>
      candidates.filter((c) => {
        const d = Math.hypot(c.center[0], c.center[1]);
        return d - c.outerRadius >= R - r + margin && d + c.outerRadius <= R + r - margin;
      }),
  };
}

interface RevolvedProfilePt {
  r: number;
  z: number;
  outR: number;
  outZ: number;
}

/**
 * Detect whether a non-analytic spline/freeform face is a 360-deg surface of revolution
 * (e.g. revolved spline bell/bottle/vase/cap), trace its exact 2D meridian profile via
 * Marching Squares + parallel binary search, and build surface-normal 360-deg RingOps.
 * Returns `null` if the face is not rotationally symmetric.
 */
function tryAnalyzeRevolvedFreeform(
  body: string,
  face: ModelFace,
  pickPoint: Vec3,
  edges: ModelEdge[],
  allFaces: ModelFace[],
): SurfacePlan | null {
  const faceByName = new Map<string, ModelFace>();
  for (const f of allFaces) faceByName.set(f.name, f);

  // 1. Collect closed circular rim edges on this face
  interface CircleRim {
    center: Vec3;
    radius: number;
    sampleDir: Vec3;
    adjNormal: Vec3 | null;
  }
  const circleRims: CircleRim[] = [];
  for (const e of edges) {
    if (dist3(e.start, e.end) <= 0.05 && dist3(e.start, e.mid) > 0.1) {
      const center = scale3(add3(e.start, e.mid), 0.5);
      const radius = 0.5 * dist3(e.start, e.mid);
      // Verify circumference roughly matches a circle
      if (e.length > 0 && Math.abs(e.length - TAU * radius) > Math.max(0.6, 0.12 * e.length)) {
        continue;
      }
      const sampleDir = norm3(sub3(e.start, center)) ?? [1, 0, 0];
      let adjNormal: Vec3 | null = null;
      if (e.name) {
        for (const part of edgeFaceNames(e.name)) {
          if (part === face.name) continue;
          const adj = faceByName.get(part);
          if (!adj) continue;
          if (adj.plane_normal) {
            adjNormal = norm3(adj.plane_normal);
            break;
          }
          const ax = adj.cylinder?.axis ?? adj.cone?.axis ?? adj.torus?.axis;
          if (ax) {
            adjNormal = norm3(ax);
            break;
          }
        }
      }
      circleRims.push({ center, radius, sampleDir, adjNormal });
    }
  }

  // Zero-call early exit for non-revolved open surface patches (e.g. 4-edge loft/sweep faces):
  // a 360-deg revolved surface has either closed circular rim(s), <=3 edges, >=2 disjoint rim
  // loops, or a single circular rim split into 4+ arcs.
  if (circleRims.length === 0 && edges.length >= 4) {
    const loops = chainEdgeLoops3D(edges);
    if (loops.length <= 1) {
      const pts = edgeSamplePoints(edges);
      let mean: Vec3 = [0, 0, 0];
      for (const p of pts) mean = add3(mean, p);
      mean = scale3(mean, 1 / Math.max(1, pts.length));
      let rMin = Infinity;
      let rMax = 0;
      for (const p of pts) {
        const r = dist3(p, mean);
        if (r < rMin) rMin = r;
        if (r > rMax) rMax = r;
      }
      if (!(rMax > 0.5 && (rMax - rMin) / rMax < 0.12)) {
        return null;
      }
    }
  }

  // 2. Build deduplicated candidate revolution axes (origin, unit dir)
  const candidates: Array<{ origin: Vec3; dir: Vec3 }> = [];
  const pushAxis = (origin: Vec3, rawDir: Vec3 | null) => {
    if (!rawDir) return;
    const dir = norm3(rawDir);
    if (!dir) return;
    for (const ex of candidates) {
      if (Math.abs(dot3(ex.dir, dir)) > 0.998) {
        const diff = sub3(origin, ex.origin);
        const perp = sub3(diff, scale3(ex.dir, dot3(diff, ex.dir)));
        if (len3(perp) < 0.25) return;
      }
    }
    candidates.push({ origin, dir });
  };

  for (const rim of circleRims) {
    if (rim.adjNormal) pushAxis(rim.center, rim.adjNormal);
  }
  for (let i = 0; i < circleRims.length; i++) {
    for (let j = i + 1; j < circleRims.length; j++) {
      const d = sub3(circleRims[j].center, circleRims[i].center);
      if (len3(d) > 0.2) pushAxis(circleRims[i].center, d);
    }
  }
  for (const f of allFaces) {
    if (f.cylinder) pushAxis(f.cylinder.origin, f.cylinder.axis);
    if (f.cone) pushAxis(f.cone.apex, f.cone.axis);
    if (f.torus) pushAxis(f.torus.center, f.torus.axis);
  }
  for (const rim of circleRims) {
    for (const wAx of [
      [0, 0, 1] as Vec3,
      [0, 1, 0] as Vec3,
      [1, 0, 0] as Vec3,
    ]) {
      if (Math.abs(dot3(rim.sampleDir, wAx)) < 0.05) {
        pushAxis(rim.center, wAx);
      }
    }
    const toCent = sub3(face.centroid, rim.center);
    if (len3(toCent) > 0.2) pushAxis(rim.center, toCent);
  }
  // Always include world axes through origin [0,0,0] (standard CAD revolve axes) and through face.centroid
  pushAxis([0, 0, 0], [0, 0, 1]);
  pushAxis([0, 0, 0], [0, 1, 0]);
  pushAxis([0, 0, 0], [1, 0, 0]);
  for (const f of allFaces) {
    if (f.plane_normal) pushAxis(face.centroid, f.plane_normal);
  }
  pushAxis(face.centroid, [0, 0, 1]);
  pushAxis(face.centroid, [0, 1, 0]);
  pushAxis(face.centroid, [1, 0, 0]);

  // 3. Verify 360-deg rotational symmetry around a candidate axis (1 classifyPoints call per candidate)
  const initCls = classifyPoints(body, [face.point, pickPoint], face.name);
  const facePtNormal = initCls[0]?.class === 'on' && initCls[0].normal ? norm3(initCls[0].normal) : null;
  const pickPtNormal = initCls[1]?.class === 'on' && initCls[1].normal ? norm3(initCls[1].normal) : null;

  let refPt = face.point;
  let pickNormal3 = facePtNormal;
  let axisOrigin: Vec3 | null = null;
  let axisDir: Vec3 | null = null;
  let rad0: Vec3 = [1, 0, 0];

  for (const cand of candidates.slice(0, 12)) {
    // If candidate origin is rough (face.centroid), refine it along the surface-normal diameter ray
    // (every surface normal of a surface of revolution intersects the exact revolution axis!)
    const radDistOf = (pt: Vec3, orig: Vec3) => {
      const rel = sub3(pt, orig);
      const z = dot3(rel, cand.dir);
      return len3(sub3(rel, scale3(cand.dir, z)));
    };
    const rFace = radDistOf(face.point, cand.origin);
    const rUser = radDistOf(pickPoint, cand.origin);
    const useUser = rUser > rFace && rFace < 1.0;
    const probeRef = useUser ? pickPoint : face.point;
    const probeNorm = useUser ? (pickPtNormal ?? facePtNormal) : (facePtNormal ?? pickPtNormal);

    let testOrig = cand.origin;
    if (dist3(cand.origin, face.centroid) < 1e-4) {
      const roughRel = sub3(probeRef, cand.origin);
      const roughRad = sub3(roughRel, scale3(cand.dir, dot3(roughRel, cand.dir)));
      const nPerpRaw = probeNorm
        ? sub3(probeNorm, scale3(cand.dir, dot3(probeNorm, cand.dir)))
        : roughRad;
      const nPerpU = norm3(nPerpRaw) ?? norm3(roughRad);
      if (nPerpU) {
        const diff = sub3(cand.origin, probeRef);
        const alongN = dot3(diff, nPerpU);
        const alongAx = dot3(diff, cand.dir);
        testOrig = add3(probeRef, add3(scale3(nPerpU, alongN), scale3(cand.dir, alongAx)));

        // Refine exact center along the diameter ray using a 2-pass coarse+fine scan (2 host calls)
        const inwardDir = alongN >= 0 ? nPerpU : scale3(nPerpU, -1);
        const rEst = Math.max(2, Math.abs(alongN));
        const tLo = Math.max(0.4, rEst * 0.4);
        const tHi = rEst * 3.4 + 4;
        const nRay = 48;
        const rayPts: Vec3[] = [add3(probeRef, scale3(inwardDir, 0.35))];
        for (let k = 0; k < nRay; k++) {
          const t = tLo + ((tHi - tLo) * k) / (nRay - 1);
          rayPts.push(add3(probeRef, scale3(inwardDir, t)));
        }
        const rayCls = classifyPoints(body, rayPts);
        const isOuterWall = probeNorm
          ? dot3(probeNorm, inwardDir) < 0
          : rayCls[0]?.class === 'inside' || rayCls[0]?.class === 'on';
        let oppIdx = -1;
        for (let k = 0; k < nRay - 1; k++) {
          const inA = rayCls[k + 1]?.class === 'inside' || rayCls[k + 1]?.class === 'on';
          const inB = rayCls[k + 2]?.class === 'inside' || rayCls[k + 2]?.class === 'on';
          if (isOuterWall && inA && !inB) {
            oppIdx = k; // keep the LAST inside->outside exit (far outer wall)
          } else if (!isOuterWall && !inA && inB && oppIdx < 0) {
            oppIdx = k; // keep the FIRST outside->inside hit (far inner wall)
          }
        }
        if (oppIdx >= 0) {
          const ta = tLo + ((tHi - tLo) * oppIdx) / (nRay - 1);
          const tb = tLo + ((tHi - tLo) * (oppIdx + 1)) / (nRay - 1);
          const nFine = 16;
          const finePts: Vec3[] = [];
          for (let k = 0; k < nFine; k++) {
            const t = ta + ((tb - ta) * k) / (nFine - 1);
            finePts.push(add3(probeRef, scale3(inwardDir, t)));
          }
          const fineCls = classifyPoints(body, finePts);
          let tOpp = 0.5 * (ta + tb);
          for (let k = 0; k < nFine - 1; k++) {
            const inA = fineCls[k]?.class === 'inside' || fineCls[k]?.class === 'on';
            const inB = fineCls[k + 1]?.class === 'inside' || fineCls[k + 1]?.class === 'on';
            if ((isOuterWall && inA && !inB) || (!isOuterWall && !inA && inB)) {
              tOpp = ta + ((tb - ta) * (k + 0.5)) / (nFine - 1);
              break;
            }
          }
          testOrig = add3(probeRef, scale3(inwardDir, 0.5 * tOpp));
        }
      }
    }

    const rel = sub3(probeRef, testOrig);
    const z0 = dot3(rel, cand.dir);
    const radVec = sub3(rel, scale3(cand.dir, z0));
    const r0 = len3(radVec);
    if (r0 < 0.5) continue;
    const u0 = scale3(radVec, 1 / r0);
    const v0 = norm3(cross3(cand.dir, u0));
    if (!v0) continue;

    // 12-point circle symmetry test using 4-way (±r, ±z) bracket probes around (r0, z0).
    // Note: SolidCraft's `face.point` on non-analytic spline faces lies on a display triangle
    // (up to ~0.12mm off the exact B-spline), so exact `class === 'on'` fails on splines!
    // Testing ±eps along radial and axial directions requires ZERO exact `on` hits and works
    // for vertical, horizontal, slanted, convex, and concave revolved splines alike.
    const nSym = 12;
    const eps = Math.max(0.25, Math.min(0.45, r0 * 0.015));
    const probePts: Vec3[] = [];
    for (let k = 0; k < nSym; k++) {
      const th = (k * TAU) / nSym;
      const rDir = add3(scale3(u0, Math.cos(th)), scale3(v0, Math.sin(th)));
      const pRing = add3(add3(testOrig, scale3(cand.dir, z0)), scale3(rDir, r0));
      probePts.push(
        add3(pRing, scale3(rDir, eps)),
        add3(pRing, scale3(rDir, -eps)),
        add3(pRing, scale3(cand.dir, eps)),
        add3(pRing, scale3(cand.dir, -eps)),
      );
    }
    const res = classifyPoints(body, probePts);
    const isIn = (idx: number) => res[idx]?.class === 'inside' || res[idx]?.class === 'on';
    let rOutHits = 0; // r+ outside, r- inside (convex outer wall)
    let rInHits = 0; // r+ inside, r- outside (concave inner wall)
    let zOutHits = 0; // z+ outside, z- inside (top-facing ledge)
    let zInHits = 0; // z+ inside, z- outside (bottom-facing ledge)
    for (let k = 0; k < nSym; k++) {
      const rp = isIn(k * 4);
      const rm = isIn(k * 4 + 1);
      const zp = isIn(k * 4 + 2);
      const zm = isIn(k * 4 + 3);
      if (!rp && rm) rOutHits++;
      if (rp && !rm) rInHits++;
      if (!zp && zm) zOutHits++;
      if (zp && !zm) zInHits++;
    }
    const bestSym = Math.max(rOutHits, rInHits, zOutHits, zInHits);
    if (bestSym >= nSym - 1) {
      refPt = probeRef;
      if (!probeNorm) {
        // Synthesize approximate outward normal at probeRef from the 4-way bracket
        const nrApprox = (rOutHits >= nSym - 1 ? 1 : 0) - (rInHits >= nSym - 1 ? 1 : 0);
        const nzApprox = (zOutHits >= nSym - 1 ? 1 : 0) - (zInHits >= nSym - 1 ? 1 : 0);
        pickNormal3 = norm3(add3(scale3(u0, nrApprox), scale3(cand.dir, nzApprox)));
      } else {
        pickNormal3 = probeNorm;
      }
      axisOrigin = testOrig;
      axisDir = cand.dir;
      rad0 = u0;
      break;
    }
  }

  if (!axisOrigin || !axisDir) {
    return null;
  }

  // Canonicalize axis direction so centroid lies toward +axisDir from first rim (or +Z)
  if (circleRims.length > 0) {
    const rimZ = dot3(sub3(circleRims[0].center, axisOrigin), axisDir);
    const centZ = dot3(sub3(face.centroid, axisOrigin), axisDir);
    if (centZ < rimZ - 0.1) {
      axisDir = scale3(axisDir, -1);
    }
  } else if (axisDir[2] < -0.5) {
    axisDir = scale3(axisDir, -1);
  }

  const origin = axisOrigin;
  const axis = axisDir;
  const toRZ = (p: Vec3): [number, number] => {
    const rel = sub3(p, origin);
    const z = dot3(rel, axis);
    const rad = sub3(rel, scale3(axis, z));
    return [len3(rad), z];
  };
  const ptRZ = (r: number, z: number): Vec3 =>
    add3(origin, add3(scale3(rad0, r), scale3(axis, z)));

  // 4. Discover exact (r, z) bounding box of the revolved solid (1 classifyPoints call)
  let rSeedMax = 1;
  let zSeedMin = Infinity;
  let zSeedMax = -Infinity;
  const seedPts: Vec3[] = [face.point, face.centroid, pickPoint];
  for (const f of allFaces) seedPts.push(f.point, f.centroid);
  for (const e of edges) seedPts.push(e.start, e.mid, e.end);
  for (const p of seedPts) {
    const [r, z] = toRZ(p);
    if (r > rSeedMax) rSeedMax = r;
    if (z < zSeedMin) zSeedMin = z;
    if (z > zSeedMax) zSeedMax = z;
  }
  const areaScale = Math.max(8, Math.sqrt(Math.max(1, face.area) / Math.PI));
  const zSpanSeed = Math.max(areaScale, zSeedMax - zSeedMin);
  const hasTwoRims = circleRims.length >= 2 && zSeedMax - zSeedMin > 1.0;
  const rProbeMax = hasTwoRims
    ? Math.max(rSeedMax * 1.7 + 4, areaScale * 1.1)
    : Math.max(rSeedMax * 2.0 + 4, areaScale * 1.5);
  const zProbeMin = hasTwoRims ? zSeedMin - zSpanSeed * 0.45 : zSeedMin - zSpanSeed * 1.5;
  const zProbeMax = hasTwoRims ? zSeedMax + zSpanSeed * 0.45 : zSeedMax + zSpanSeed * 1.8;

  const boxProbes: Array<{ r: number; z: number }> = [];
  const pNr = 14;
  const pNz = 18;
  for (let ir = 0; ir < pNr; ir++) {
    const r = (ir / (pNr - 1)) * rProbeMax;
    for (let iz = 0; iz < pNz; iz++) {
      const z = zProbeMin + (iz / (pNz - 1)) * (zProbeMax - zProbeMin);
      boxProbes.push({ r, z });
    }
  }
  const boxCls = classifyPoints(
    body,
    boxProbes.map((q) => ptRZ(q.r, q.z)),
  );
  let rBoxMax = rSeedMax;
  let zBoxMin = zSeedMin;
  let zBoxMax = zSeedMax;
  const drProbe = rProbeMax / (pNr - 1);
  const dzProbe = (zProbeMax - zProbeMin) / (pNz - 1);
  for (let i = 0; i < boxProbes.length; i++) {
    const cls = boxCls[i]?.class;
    if (cls === 'inside' || cls === 'on') {
      const { r, z } = boxProbes[i];
      if (r + drProbe > rBoxMax) rBoxMax = r + drProbe;
      if (z - dzProbe < zBoxMin) zBoxMin = z - dzProbe;
      if (z + dzProbe > zBoxMax) zBoxMax = z + dzProbe;
    }
  }

  // 5. 2D Meridian Marching Squares on 32x32 grid (4 classifyPoints calls = 1024 pts, captures thin walls cleanly)
  const gNr = 32;
  const gNz = 32;
  const zPad = Math.max(1.5, (zBoxMax - zBoxMin) * 0.1);
  const rPad = Math.max(1.5, rBoxMax * 0.1);
  const rHi = rBoxMax + rPad;
  const zLo = zBoxMin - zPad;
  const zHi = zBoxMax + zPad;
  const rAt = (i: number) => (i / (gNr - 1)) * rHi;
  const zAt = (j: number) => zLo + (j / (gNz - 1)) * (zHi - zLo);
  const gridStep = Math.hypot(rHi / (gNr - 1), (zHi - zLo) / (gNz - 1));

  const gridPts: Vec3[] = [];
  for (let i = 0; i < gNr; i++) {
    for (let j = 0; j < gNz; j++) {
      gridPts.push(ptRZ(rAt(i), zAt(j)));
    }
  }
  const gridCls = classifyPoints(body, gridPts);
  const occ: boolean[][] = Array.from({ length: gNr }, (_, i) =>
    Array.from({ length: gNz }, (_, j) => {
      const c = gridCls[i * gNz + j]?.class;
      return c === 'inside' || c === 'on';
    }),
  );

  // Collect all unique sign-change grid edges for parallel binary search refinement
  interface EdgeRef {
    aR: number;
    aZ: number;
    bR: number;
    bZ: number;
    pt: RevolvedProfilePt;
  }
  const edgeMap = new Map<string, EdgeRef>();
  const getEdge = (key: string, r0: number, z0: number, in0: boolean, r1: number, z1: number): RevolvedProfilePt => {
    const existing = edgeMap.get(key);
    if (existing) return existing.pt;
    const aR = in0 ? r0 : r1;
    const aZ = in0 ? z0 : z1;
    const bR = in0 ? r1 : r0;
    const bZ = in0 ? z1 : z0;
    const pt: RevolvedProfilePt = { r: 0.5 * (aR + bR), z: 0.5 * (aZ + bZ), outR: bR - aR, outZ: bZ - aZ };
    edgeMap.set(key, { aR, aZ, bR, bZ, pt });
    return pt;
  };

  const msTable: Record<number, Array<[number, number]>> = {
    1: [[3, 0]],
    2: [[0, 1]],
    3: [[3, 1]],
    4: [[1, 2]],
    5: [[3, 2], [1, 0]],
    6: [[0, 2]],
    7: [[3, 2]],
    8: [[2, 3]],
    9: [[2, 0]],
    10: [[0, 3], [2, 1]],
    11: [[2, 1]],
    12: [[1, 3]],
    13: [[1, 0]],
    14: [[0, 3]],
  };

  const rawSegs: Array<[RevolvedProfilePt, RevolvedProfilePt]> = [];
  for (let i = 0; i < gNr - 1; i++) {
    for (let j = 0; j < gNz - 1; j++) {
      const mask =
        (occ[i][j] ? 1 : 0) |
        (occ[i + 1][j] ? 2 : 0) |
        (occ[i + 1][j + 1] ? 4 : 0) |
        (occ[i][j + 1] ? 8 : 0);
      if (mask === 0 || mask === 15) continue;
      const edgeByCode = (code: number) =>
        code === 0
          ? getEdge(`h:${i},${j}`, rAt(i), zAt(j), occ[i][j], rAt(i + 1), zAt(j))
          : code === 1
            ? getEdge(`v:${i + 1},${j}`, rAt(i + 1), zAt(j), occ[i + 1][j], rAt(i + 1), zAt(j + 1))
            : code === 2
              ? getEdge(`h:${i},${j + 1}`, rAt(i), zAt(j + 1), occ[i][j + 1], rAt(i + 1), zAt(j + 1))
              : getEdge(`v:${i},${j}`, rAt(i), zAt(j), occ[i][j], rAt(i), zAt(j + 1));
      for (const [ca, cb] of msTable[mask]) {
        rawSegs.push([edgeByCode(ca), edgeByCode(cb)]);
      }
    }
  }
  if (rawSegs.length < 2) {
    logInfo(`Revolved check skipped on ${face.name}: meridian grid found ${rawSegs.length} segs`);
    return null;
  }

  // 6. Parallel binary search refinement on all crossing edges (5 calls => ~gridStep/32 accuracy)
  const edgeRefs = Array.from(edgeMap.values());
  for (let iter = 0; iter < 5; iter++) {
    const midPts = edgeRefs.map((e) => ptRZ(0.5 * (e.aR + e.bR), 0.5 * (e.aZ + e.bZ)));
    const midCls = classifyPoints(body, midPts);
    for (let k = 0; k < edgeRefs.length; k++) {
      const e = edgeRefs[k];
      const mR = 0.5 * (e.aR + e.bR);
      const mZ = 0.5 * (e.aZ + e.bZ);
      const cls = midCls[k]?.class;
      if (cls === 'inside' || cls === 'on') {
        e.aR = mR;
        e.aZ = mZ;
      } else {
        e.bR = mR;
        e.bZ = mZ;
      }
      e.pt.r = 0.5 * (e.aR + e.bR);
      e.pt.z = 0.5 * (e.aZ + e.bZ);
    }
  }

  // 7. Chain directed segments into open chains and closed loops
  const nextMap = new Map<RevolvedProfilePt, RevolvedProfilePt>();
  const inDeg = new Map<RevolvedProfilePt, number>();
  for (const [a, b] of rawSegs) {
    nextMap.set(a, b);
    inDeg.set(b, (inDeg.get(b) ?? 0) + 1);
  }
  const visited = new Set<RevolvedProfilePt>();
  const chains: Array<{ pts: RevolvedProfilePt[]; closed: boolean }> = [];
  for (const [a] of rawSegs) {
    if ((inDeg.get(a) ?? 0) === 0 && !visited.has(a)) {
      const pts: RevolvedProfilePt[] = [];
      let cur: RevolvedProfilePt | undefined = a;
      while (cur && !visited.has(cur)) {
        visited.add(cur);
        pts.push(cur);
        cur = nextMap.get(cur);
      }
      if (pts.length >= 2) chains.push({ pts, closed: false });
    }
  }
  for (const [a] of rawSegs) {
    if (!visited.has(a)) {
      const pts: RevolvedProfilePt[] = [];
      let cur: RevolvedProfilePt | undefined = a;
      while (cur && !visited.has(cur)) {
        visited.add(cur);
        pts.push(cur);
        cur = nextMap.get(cur);
      }
      if (pts.length >= 3) chains.push({ pts, closed: true });
    }
  }
  if (chains.length === 0) return null;

  // 8. Split chains at exact circular rim edge points (rRim, zRim) and pick the sub-arc of `face`
  const rimRZs: Array<[number, number]> = circleRims.map((rim) => {
    const [, rz] = toRZ(rim.center);
    return [rim.radius, rz];
  });
  const subArcs: Array<{ pts: RevolvedProfilePt[]; startRim: boolean; endRim: boolean }> = [];

  for (const ch of chains) {
    const splitSet = new Set<number>();
    const rimAtIdx = new Map<number, [number, number]>();
    for (const [rRim, zRim] of rimRZs) {
      let bestI = -1;
      let bestD = gridStep * 1.5;
      for (let i = 0; i < ch.pts.length; i++) {
        const d = Math.hypot(ch.pts[i].r - rRim, ch.pts[i].z - zRim);
        if (d < bestD) {
          bestD = d;
          bestI = i;
        }
      }
      if (bestI >= 0) {
        splitSet.add(bestI);
        rimAtIdx.set(bestI, [rRim, zRim]);
      }
    }
    const splits = Array.from(splitSet).sort((a, b) => a - b);

    const makeSnapPt = (ref: RevolvedProfilePt, rz: [number, number]): RevolvedProfilePt => ({
      r: rz[0],
      z: rz[1],
      outR: ref.outR,
      outZ: ref.outZ,
    });

    if (ch.closed && splits.length >= 2) {
      for (let k = 0; k < splits.length; k++) {
        const i0 = splits[k];
        const i1 = splits[(k + 1) % splits.length];
        const arc: RevolvedProfilePt[] = [];
        let idx = i0;
        while (true) {
          arc.push(ch.pts[idx]);
          if (idx === i1) break;
          idx = (idx + 1) % ch.pts.length;
        }
        const r0 = rimAtIdx.get(i0);
        const r1 = rimAtIdx.get(i1);
        if (r0 && Math.hypot(arc[0].r - r0[0], arc[0].z - r0[1]) > 0.05) arc.unshift(makeSnapPt(arc[0], r0));
        if (r1 && Math.hypot(arc[arc.length - 1].r - r1[0], arc[arc.length - 1].z - r1[1]) > 0.05) {
          arc.push(makeSnapPt(arc[arc.length - 1], r1));
        }
        if (arc.length >= 2) subArcs.push({ pts: arc, startRim: true, endRim: true });
      }
    } else if (!ch.closed && splits.length >= 1) {
      const bounds = [0, ...splits, ch.pts.length - 1];
      for (let k = 0; k < bounds.length - 1; k++) {
        const i0 = bounds[k];
        const i1 = bounds[k + 1];
        if (i1 <= i0) continue;
        const arc = ch.pts.slice(i0, i1 + 1);
        const sRim = rimAtIdx.has(i0);
        const eRim = rimAtIdx.has(i1);
        const r0 = rimAtIdx.get(i0);
        const r1 = rimAtIdx.get(i1);
        if (r0 && Math.hypot(arc[0].r - r0[0], arc[0].z - r0[1]) > 0.05) arc.unshift(makeSnapPt(arc[0], r0));
        if (r1 && Math.hypot(arc[arc.length - 1].r - r1[0], arc[arc.length - 1].z - r1[1]) > 0.05) {
          arc.push(makeSnapPt(arc[arc.length - 1], r1));
        }
        if (arc.length >= 2) subArcs.push({ pts: arc, startRim: sRim, endRim: eRim });
      }
    } else {
      subArcs.push({ pts: ch.pts, startRim: false, endRim: false });
    }
  }

  const [rPick, zPick] = toRZ(refPt);
  const nPickR = pickNormal3 ? dot3(pickNormal3, rad0) : 0;
  const nPickZ = pickNormal3 ? dot3(pickNormal3, axis) : 0;
  let chosenArc = subArcs[0];
  let bestArcScore = Infinity;

  for (const sa of subArcs) {
    let minD = Infinity;
    let bestI = 0;
    for (let i = 0; i < sa.pts.length; i++) {
      const p = sa.pts[i];
      const d = Math.hypot(p.r - rPick, p.z - zPick);
      if (d < minD) {
        minD = d;
        bestI = i;
      }
    }
    let penalty = 0;
    if (pickNormal3 && sa.pts.length >= 2) {
      // Compare pickNormal against the actual polyline outward normal (NOT raw axis-aligned grid edge outR/outZ!)
      const pPrev = sa.pts[Math.max(0, bestI - 1)];
      const pNext = sa.pts[Math.min(sa.pts.length - 1, bestI + 1)];
      const pCur = sa.pts[bestI];
      const tr = pNext.r - pPrev.r;
      const tz = pNext.z - pPrev.z;
      const tl = Math.hypot(tr, tz) || 1;
      let nrP = -tz / tl;
      let nzP = tr / tl;
      if (nrP * pCur.outR + nzP * pCur.outZ < 0) {
        nrP = -nrP;
        nzP = -nzP;
      }
      const dotN = nrP * nPickR + nzP * nPickZ;
      if (dotN < 0.0) penalty += 100;
    }
    if (minD + penalty < bestArcScore) {
      bestArcScore = minD + penalty;
      chosenArc = sa;
    }
  }
  if (!chosenArc || chosenArc.pts.length < 3 || bestArcScore > gridStep * 3.0) {
    logInfo(`Revolved check skipped on ${face.name}: arc match failed (arcs=${subArcs.length}, score=${bestArcScore.toFixed(2)}, step=${gridStep.toFixed(2)})`);
    return null;
  }

  // Deduplicate very close vertices and build arc-length parameterization + smooth outward normals
  const profile: RevolvedProfilePt[] = [];
  for (const p of chosenArc.pts) {
    const prev = profile[profile.length - 1];
    if (!prev || Math.hypot(p.r - prev.r, p.z - prev.z) > 0.05) {
      profile.push(p);
    }
  }
  if (profile.length < 3) return null;

  const arcS: number[] = [0];
  for (let i = 1; i < profile.length; i++) {
    arcS.push(arcS[i - 1] + Math.hypot(profile[i].r - profile[i - 1].r, profile[i].z - profile[i - 1].z));
  }
  const totalS = arcS[arcS.length - 1];
  if (totalS < 1.0) return null;

  // Compute consistent global outward orientation along the entire continuous meridian polyline
  // (avoids any single grid-edge crossing flipping a normal 180 deg inward near vertical/horizontal tangencies!)
  const rawTangents: Vec2[] = profile.map((_, i) => {
    const prev = profile[Math.max(0, i - 1)];
    const next = profile[Math.min(profile.length - 1, i + 1)];
    const tr = next.r - prev.r;
    const tz = next.z - prev.z;
    const tl = Math.hypot(tr, tz) || 1;
    return [tr / tl, tz / tl];
  });
  let orientVote = 0;
  for (let i = 0; i < profile.length; i++) {
    const [tr, tz] = rawTangents[i];
    orientVote += -tz * profile[i].outR + tr * profile[i].outZ;
  }
  const normalSign = orientVote >= 0 ? 1 : -1;
  const profNormals: Vec2[] = rawTangents.map(([tr, tz]) => [normalSign * -tz, normalSign * tr]);
  // Light 3-tap normal smoothing to reduce grid-staircase jitter
  const smoothNormals: Vec2[] = profNormals.map((n, i) => {
    if (i === 0 || i === profNormals.length - 1) return n;
    const a = profNormals[i - 1];
    const b = profNormals[i + 1];
    const sx = a[0] + 2 * n[0] + b[0];
    const sy = a[1] + 2 * n[1] + b[1];
    const sl = Math.hypot(sx, sy) || 1;
    return [sx / sl, sy / sl];
  });

  const sampleProfile = (s: number): { r: number; z: number; nr: number; nz: number; tr: number; tz: number } => {
    const sc = clamp(s, 0, totalS);
    let lo = 0;
    let hi = arcS.length - 1;
    while (lo + 1 < hi) {
      const m = (lo + hi) >> 1;
      if (arcS[m] <= sc) lo = m;
      else hi = m;
    }
    const span = Math.max(1e-9, arcS[hi] - arcS[lo]);
    const t = (sc - arcS[lo]) / span;
    const r = profile[lo].r + (profile[hi].r - profile[lo].r) * t;
    const z = profile[lo].z + (profile[hi].z - profile[lo].z) * t;
    const nrRaw = smoothNormals[lo][0] + (smoothNormals[hi][0] - smoothNormals[lo][0]) * t;
    const nzRaw = smoothNormals[lo][1] + (smoothNormals[hi][1] - smoothNormals[lo][1]) * t;
    const nl = Math.hypot(nrRaw, nzRaw) || 1;
    const nr = nrRaw / nl;
    const nz = nzRaw / nl;
    const dr = profile[hi].r - profile[lo].r;
    const dz = profile[hi].z - profile[lo].z;
    const tl = Math.hypot(dr, dz) || 1;
    return { r, z, nr, nz, tr: dr / tl, tz: dz / tl };
  };

  let profRMin = Infinity;
  let profRMax = 0;
  for (const p of profile) {
    if (p.r < profRMin) profRMin = p.r;
    if (p.r > profRMax) profRMax = p.r;
  }

  // 9. Build adaptive 360-deg surface-normal RingOps along the traced meridian
  const startIsRim = chosenArc.startRim || profile[0].r > 0.8;
  const endIsRim = chosenArc.endRim || profile[profile.length - 1].r > 0.8;

  const buildMultiOps: SurfacePlan['buildMultiOps'] = (spec, depth, margin, maxCells, mode = 'cut') => {
    const ops: RingOp[] = [];
    const planeOff = 2.0;
    const effPlaneOff = mode === 'raised' ? Math.max(planeOff, depth + 0.5) : planeOff;

    // Voronoi / Kumiko / Ice Ray on 360-deg revolved spline: partition meridian into smooth latitude bands
    if (spec.shape === 'voronoi' || spec.shape === 'kumiko' || spec.shape === 'ice_ray') {
      const sLo = startIsRim ? margin : 0;
      const sHi = endIsRim ? totalS - margin : totalS;
      if (sHi - sLo < spec.size * 0.5) return [];

      // Split [sLo, sHi] into bands with <= 45 deg normal turn and reasonable arc length
      const bandEdges: number[] = [sLo];
      let bandStart = sLo;
      let nStart = sampleProfile(sLo);
      const maxBandLen = Math.max(12, (spec.size + spec.web) * 2.4);
      const nSteps = Math.max(8, Math.ceil((sHi - sLo) / 1.5));
      for (let k = 1; k <= nSteps; k++) {
        const s = sLo + ((sHi - sLo) * k) / nSteps;
        const p = sampleProfile(s);
        const turn = Math.acos(clamp(nStart.nr * p.nr + nStart.nz * p.nz, -1, 1));
        if (k === nSteps || s - bandStart >= maxBandLen || turn >= (45 * Math.PI) / 180) {
          if (s - bandStart >= spec.size * 0.5) {
            bandEdges.push(s);
            bandStart = s;
            nStart = p;
          } else if (k === nSteps) {
            bandEdges[bandEdges.length - 1] = s;
          }
        }
      }

      let cellsUsed = 0;
      for (let bi = 0; bi < bandEdges.length - 1; bi++) {
        const b0 = bandEdges[bi];
        const b1 = bandEdges[bi + 1];
        const bLen = b1 - b0;
        if (bLen < spec.size * 0.45) continue;
        const bMid = 0.5 * (b0 + b1);
        const p0 = sampleProfile(b0);
        const pM = sampleProfile(bMid);
        const p1 = sampleProfile(b1);
        const rMaxB = Math.max(p0.r, pM.r, p1.r);
        if (rMaxB < spec.size * 0.6) continue;

        const secCount = Math.max(4, Math.min(8, Math.round((TAU * rMaxB) / Math.max(12, (spec.size + spec.web) * 3.2))));
        const secAng = TAU / secCount;
        const halfSec = Math.min(secAng / 2, (42 * Math.PI) / 180);
        const converging = (pM.nr > 0.05 && mode === 'cut') || (pM.nr < -0.05 && mode === 'raised');
        const inset = Math.max(spec.web * 0.5, 0.5) + (converging ? Math.min(depth * Math.abs(pM.nr) * 0.5, rMaxB * 0.15) : 0);
        const w0 = Math.max(0.25, p0.r * Math.sin(halfSec) - inset);
        const w1 = Math.max(0.25, p1.r * Math.sin(halfSec) - inset);
        const wMax = Math.max(w0, w1);
        if (wMax < spec.size * 0.35) continue;

        const n3 = norm3(add3(scale3(rad0, pM.nr), scale3(axis, pM.nz)))!;
        const tan3 = norm3(cross3(axis, rad0))!;
        const merid3 = norm3(cross3(n3, tan3))!;
        // Align trapezoid wide/narrow ends with merid3 (+Y of sketch plane)
        const meridR = dot3(merid3, rad0);
        const meridZ = dot3(merid3, axis);
        const sameDir = (p1.r - p0.r) * meridR + (p1.z - p0.z) * meridZ >= 0;
        const wLoB = sameDir ? w0 : w1;
        const wHiB = sameDir ? w1 : w0;
        const vInsetLo = sameDir ? (bi > 0 ? spec.web * 0.5 : 0) : (bi < bandEdges.length - 2 ? spec.web * 0.5 : 0);
        const vInsetHi = sameDir ? (bi < bandEdges.length - 2 ? spec.web * 0.5 : 0) : (bi > 0 ? spec.web * 0.5 : 0);
        const vLoB = -bLen / 2 + vInsetLo;
        const vHiB = bLen / 2 - vInsetHi;
        if (vHiB - vLoB < spec.size * 0.35) continue;

        const poly: Vec2[] = [
          [-wLoB, vLoB],
          [wLoB, vLoB],
          [wHiB, vHiB],
          [-wHiB, vHiB],
        ];
        const dom: Domain2D = { uMin: -wMax, uMax: wMax, vMin: vLoB, vMax: vHiB };
        const raw = generateCells(dom, { ...spec, wrapWidth: null }, 0);
        const kept = clipCellsToBoundary(raw, poly, [], { ...spec, clip: 'free' }, 0, false);
        if (kept.length === 0) continue;

        const cap = Math.max(1, Math.floor((maxCells - cellsUsed) / secCount));
        if (cellsUsed > 0 && cap < 1) break;
        const bandCells = kept.slice(0, cap);

        const bandPt = ptRZ(pM.r, pM.z);
        const bandOff = pM.nr < -0.1 ? Math.min(effPlaneOff, Math.max(0.3, pM.r * 0.65)) : effPlaneOff;
        const bandOrig = round3(add3(bandPt, scale3(n3, bandOff)));
        const sag = rMaxB * (1 - Math.cos(halfSec)) * Math.max(0.2, Math.abs(pM.nr)) + bLen * 0.12;
        const rMinB = Math.max(1.5, Math.min(p0.r, pM.r, p1.r));
        const maxSafeCut = bandOff + rMinB * 0.95;

        ops.push({
          plane: { origin: bandOrig, x_dir: round3(tan3), y_dir: round3(merid3) },
          cells: bandCells,
          cutDistance: Math.min(maxSafeCut, bandOff + depth + sag + 0.3),
          raisedStartOffset: Math.max(0, bandOff - depth),
          raisedDistance: depth + sag + 2.0,
          circularPattern: {
            origin: round3(origin),
            dir: round3(axis),
            count: secCount,
            angleDeg: 360,
          },
        });
        cellsUsed += bandCells.length * secCount;
      }
      return ops;
    }

    // Regular shapes: adaptive meridian rings using exact Meusnier circumferential + local meridional curvature
    const { pitchX, pitchY, stagger } = latticePitch(spec);
    const ext = cellExtents(spec, false);
    const floorWall = Math.min(spec.web, 0.45);
    const minRingR = ext.halfU + spec.web * 0.4;
    const nonInterlockArc = ext.extUp + ext.extDown + spec.web;
    const canInterlock = stagger > 0 && spec.shape !== 'triangle';

    const sLo = startIsRim ? margin + ext.extDown : 0;
    const sHi = endIsRim ? totalS - margin - ext.extUp : totalS;
    if (sHi < sLo - 1e-6) return [];

    // Helper: fit circumferential cell count at meridian arc length `s` using Meusnier's curvature R_c = r / |nr|
    const fitAtS = (s: number) => {
      const p = sampleProfile(s);
      if (p.r < minRingR) return null;
      const absNr = Math.abs(p.nr);
      const rCurvCirc = absNr > 0.05 ? p.r / absNr : Infinity;
      const convergingC = (p.nr > 0.05 && mode === 'cut') || (p.nr < -0.05 && mode === 'raised');
      const circSag = Number.isFinite(rCurvCirc)
        ? rCurvCirc - Math.sqrt(Math.max(0, rCurvCirc * rCurvCirc - Math.min(rCurvCirc * rCurvCirc * 0.95, ext.outerRadius * ext.outerRadius)))
        : 0;
      const dInC = convergingC ? depth + circSag : 0;
      const hConv = convergenceFactor(rCurvCirc, dInC, convergingC);
      const minSurf = 2 * ext.halfU + spec.web;
      const minFloor = (2 * ext.halfU + floorWall) * hConv;
      const safePitch = Math.max(pitchX, minSurf, minFloor);
      const circ = TAU * p.r;

      if (spec.seamlessWrap) {
        const rounded = Math.max(3, Math.round(circ / safePitch));
        const actPitch = circ / rounded;
        if (actPitch >= safePitch - 1e-6) {
          return { s, ...p, count: rounded, cellScale: 1.0, circSag };
        }
        const maxHalfSurf = (actPitch - spec.web) * 0.5;
        const maxHalfFloor = (actPitch / hConv - floorWall) * 0.5;
        const sc = Math.min(1.0, Math.min(maxHalfSurf, maxHalfFloor) / ext.halfU);
        if (sc >= 0.85) {
          return { s, ...p, count: rounded, cellScale: sc, circSag };
        }
      }
      const floored = Math.floor(circ / safePitch);
      if (floored < 3) return null;
      return { s, ...p, count: floored, cellScale: 1.0, circSag };
    };

    const tryKeepAtS = (s: number, prevCount: number) => {
      const p = sampleProfile(s);
      if (p.r < minRingR || prevCount < 3) return null;
      const absNr = Math.abs(p.nr);
      const rCurvCirc = absNr > 0.05 ? p.r / absNr : Infinity;
      const convergingC = (p.nr > 0.05 && mode === 'cut') || (p.nr < -0.05 && mode === 'raised');
      const circSag = Number.isFinite(rCurvCirc)
        ? rCurvCirc - Math.sqrt(Math.max(0, rCurvCirc * rCurvCirc - Math.min(rCurvCirc * rCurvCirc * 0.95, ext.outerRadius * ext.outerRadius)))
        : 0;
      const dInC = convergingC ? depth + circSag : 0;
      const hConv = convergenceFactor(rCurvCirc, dInC, convergingC);
      const actPitch = (TAU * p.r) / prevCount;
      const maxAllowed = Math.max(pitchX, 2 * ext.halfU + spec.web) * 1.42;
      if (actPitch > maxAllowed) return null;
      const safePitch = Math.max(pitchX, 2 * ext.halfU + spec.web, (2 * ext.halfU + floorWall) * hConv);
      if (actPitch >= safePitch - 1e-6) {
        return { s, ...p, count: prevCount, cellScale: 1.0, circSag };
      }
      if (!spec.seamlessWrap) return null;
      const maxHalfSurf = (actPitch - spec.web) * 0.5;
      const maxHalfFloor = (actPitch / hConv - floorWall) * 0.5;
      const sc = Math.min(1.0, Math.min(maxHalfSurf, maxHalfFloor) / ext.halfU);
      return sc >= 0.86 ? { s, ...p, count: prevCount, cellScale: sc, circSag } : null;
    };

    // Start from the widest valid radius along the meridian
    let sStart = 0.5 * (sLo + sHi);
    let bestStartR = -1;
    const scanN = Math.max(16, Math.ceil((sHi - sLo) / 0.75));
    for (let k = 0; k <= scanN; k++) {
      const s = sLo + ((sHi - sLo) * k) / scanN;
      const p = sampleProfile(s);
      if (p.r > bestStartR) {
        bestStartR = p.r;
        sStart = s;
      }
    }

    const startFit = fitAtS(sStart);
    if (!startFit) return [];
    const startRing = { ...startFit, phase: 0 };

    const walkMeridian = (dir: 1 | -1) => {
      const side: Array<typeof startRing> = [];
      let prev = startRing;
      let cursorS = startRing.s;
      const minNonInterlockChord = ext.extUp + ext.extDown + spec.web * 0.85;
      const minInterlockChord = pitchY * 0.92;

      for (let guard = 0; guard < 120; guard++) {
        const probeS = clamp(cursorS + dir * nonInterlockArc, sLo, sHi);
        const spanCheck = Math.abs(probeS - cursorS);
        let meridConv = 1.0;
        if (spanCheck > 0.5) {
          const pAhead = sampleProfile(probeS);
          const dAng = Math.acos(clamp(prev.nr * pAhead.nr + prev.nz * pAhead.nz, -1, 1));
          const rCurvM = dAng > 0.02 ? spanCheck / dAng : Infinity;
          // Signed turn: >0 when curving convexly (toward interior), <0 when concave fillet
          const dnR = pAhead.nr - prev.nr;
          const dnZ = pAhead.nz - prev.nz;
          const dirTR = dir > 0 ? prev.tr : -prev.tr;
          const dirTZ = dir > 0 ? prev.tz : -prev.tz;
          const isConvexTurn = dnR * dirTR + dnZ * dirTZ >= 0;
          const convM = (isConvexTurn && mode === 'cut') || (!isConvexTurn && mode === 'raised');
          meridConv = convergenceFactor(rCurvM, depth + prev.circSag, convM);
        }

        let placed: typeof startRing | null = null;
        if (canInterlock && Math.abs(cursorS - prev.s) < 1e-4) {
          const candI = prev.s + dir * (pitchY * meridConv);
          if (candI >= sLo - 1e-6 && candI <= sHi + 1e-6) {
            const kept = tryKeepAtS(candI, prev.count);
            if (kept && Math.hypot(kept.r - prev.r, kept.z - prev.z) >= minInterlockChord) {
              placed = { ...kept, phase: (prev.phase + 0.5) % 1 };
            }
          }
        }
        if (!placed) {
          let candN = cursorS + dir * (nonInterlockArc * meridConv);
          if (candN < sLo - 1e-6 || candN > sHi + 1e-6) break;
          // Advance slightly if a tight bend makes Euclidean chord distance shorter than arc length
          for (let adj = 0; adj < 6; adj++) {
            const pCheck = sampleProfile(candN);
            if (Math.hypot(pCheck.r - prev.r, pCheck.z - prev.z) >= minNonInterlockChord) break;
            candN += dir * (nonInterlockArc * 0.25);
            if (candN < sLo - 1e-6 || candN > sHi + 1e-6) break;
          }
          if (candN < sLo - 1e-6 || candN > sHi + 1e-6) break;
          const fit = fitAtS(candN);
          if (!fit) {
            // Narrow waist/neck: advance cursor past the pinched region instead of aborting the lower body!
            cursorS = candN;
            continue;
          }
          placed = { ...fit, phase: stagger > 0 ? (prev.phase + 0.5) % 1 : 0 };
        }
        side.push(placed);
        prev = placed;
        cursorS = placed.s;
      }
      return side;
    };

    const posSide = walkMeridian(1);
    const negSide = walkMeridian(-1);
    const ordered: Array<typeof startRing> = [startRing];
    const maxLen = Math.max(posSide.length, negSide.length);
    for (let i = 0; i < maxLen; i++) {
      if (i < posSide.length) ordered.push(posSide[i]);
      if (i < negSide.length) ordered.push(negSide[i]);
    }

    let cellsUsed = 0;
    for (const ring of ordered) {
      if (cellsUsed > 0 && cellsUsed + ring.count > maxCells) {
        logWarn(
          `Stopped revolved pattern on ${face.name} at ${cellsUsed} cells (${ops.length}/${ordered.length} rings, cap=${maxCells}); enable Advanced -> Max cells or increase Cell size to cover more.`,
        );
        break;
      }
      const dTheta = TAU / ring.count;
      const startTheta = ring.phase * dTheta;
      const radRow = norm3(
        add3(scale3(rad0, Math.cos(startTheta)), scale3(cross3(axis, rad0), Math.sin(startTheta))),
      )!;
      const tanRow = norm3(cross3(axis, radRow))!;
      const nRow = norm3(add3(scale3(radRow, ring.nr), scale3(axis, ring.nz)))!;
      const meridRow = norm3(cross3(nRow, tanRow))!;

      const rowPt = add3(origin, add3(scale3(radRow, ring.r), scale3(axis, ring.z)));
      const rowOff = ring.nr < -0.1 ? Math.min(effPlaneOff, Math.max(0.3, ring.r * 0.65)) : effPlaneOff;
      const rowOrig = round3(add3(rowPt, scale3(nRow, rowOff)));
      const rowSpec = ring.cellScale < 0.999 ? { ...spec, size: spec.size * ring.cellScale } : spec;
      const singleCell = buildSingleCell([0, 0], rowSpec, false);

      // Estimate local meridional sag across cell height (clamped on sharp ridges so lip cuts don't gouge)
      const pPrevM = sampleProfile(ring.s - ext.extDown * ring.cellScale);
      const pNextM = sampleProfile(ring.s + ext.extUp * ring.cellScale);
      const dPrev = (pPrevM.r - ring.r) * ring.nr + (pPrevM.z - ring.z) * ring.nz;
      const dNext = (pNextM.r - ring.r) * ring.nr + (pNextM.z - ring.z) * ring.nz;
      const meridSag = Math.min(Math.max(0, -dPrev, -dNext), depth * 0.75 + 0.8);
      const circCutSag = ring.nr > 0.05 ? ring.circSag : 0;
      const totalSag = circCutSag + meridSag;

      const maxSafeCut =
        ring.nr > 0.15
          ? rowOff + (ring.r / ring.nr) * 0.85
          : rowOff + depth + totalSag + 0.5;

      ops.push({
        plane: {
          origin: rowOrig,
          x_dir: round3(tanRow),
          y_dir: round3(meridRow),
        },
        cells: [singleCell],
        cutDistance: Math.min(maxSafeCut, rowOff + depth + totalSag + 0.08),
        raisedStartOffset: Math.max(0, rowOff - depth),
        raisedDistance: depth + totalSag + 1.5,
        circularPattern: {
          origin: round3(origin),
          dir: round3(axis),
          count: ring.count,
          angleDeg: 360,
        },
      });
      cellsUsed += ring.count;
    }

    logInfo(`Revolved ${face.surface_type} face ${face.name}: placed ${ops.length}/${ordered.length} rings (${cellsUsed} cells)`);
    return ops;
  };

  logInfo(
    `Revolved ${face.surface_type} face ${face.name}: R=${profRMin.toFixed(1)}..${profRMax.toFixed(1)}mm, arc=${totalS.toFixed(1)}mm, 360deg`,
  );

  const fallbackBasis = orthoBasis(axis);
  const fallbackOrig = round3(add3(face.point, scale3(rad0, 2.0)));

  return {
    body,
    face,
    facePickPoint: round3(face.point),
    kind: 'revolved',
    plane: { origin: fallbackOrig, x_dir: round3(fallbackBasis.x), y_dir: round3(fallbackBasis.y) },
    domain: { uMin: -profRMax, uMax: profRMax, vMin: -totalS / 2, vMax: totalS / 2 },
    wrapWidth: null,
    buildMultiOps,
    extrudeSweepDistance: profRMax * 1.5,
    planeClearance: 2.0,
    filterCells: (candidates) => candidates,
  };
}

/** Simplify a closed 2D polygon using Ramer-Douglas-Peucker while preserving sharp corners. */
function simplifyClosedPoly2D(pts: Vec2[], eps: number): Vec2[] {
  const n = pts.length;
  if (n <= 4 || eps <= 0) return pts;

  const rdp = (arr: Vec2[], i0: number, i1: number, out: Vec2[]) => {
    const a = arr[i0];
    const b = arr[i1];
    const abx = b[0] - a[0];
    const aby = b[1] - a[1];
    const len = Math.hypot(abx, aby);
    let bestIdx = -1;
    let bestDist = 0;
    for (let i = i0 + 1; i < i1; i++) {
      const p = arr[i];
      const d =
        len > 1e-9
          ? Math.abs((p[0] - a[0]) * aby - (p[1] - a[1]) * abx) / len
          : Math.hypot(p[0] - a[0], p[1] - a[1]);
      if (d > bestDist) {
        bestDist = d;
        bestIdx = i;
      }
    }
    if (bestIdx >= 0 && bestDist > eps) {
      rdp(arr, i0, bestIdx, out);
      out.push(arr[bestIdx]);
      rdp(arr, bestIdx, i1, out);
    }
  };

  // Split at the vertex farthest from pts[0] so closed loops never collapse at an arbitrary seam
  let farIdx = Math.floor(n / 2);
  let farD2 = -1;
  for (let i = 1; i < n; i++) {
    const dx = pts[i][0] - pts[0][0];
    const dy = pts[i][1] - pts[0][1];
    const d2 = dx * dx + dy * dy;
    if (d2 > farD2) {
      farD2 = d2;
      farIdx = i;
    }
  }

  const out: Vec2[] = [pts[0]];
  rdp(pts, 0, farIdx, out);
  out.push(pts[farIdx]);
  const secondHalf: Vec2[] = [];
  for (let i = farIdx; i < n; i++) secondHalf.push(pts[i]);
  secondHalf.push(pts[0]);
  rdp(secondHalf, 0, secondHalf.length - 1, out);
  return out.length >= 3 ? out : pts;
}

/**
 * Generic 2-pass adaptive Marching Squares + 4-iteration parallel binary search contour tracer.
 * Returns closed boundary loops oriented with SOLID ON THE LEFT (CCW for outer solid walls, CW for
 * interior air holes), so the right-hand edge normal `[dy / l, -dx / l]` ALWAYS points OUTWARD from
 * solid into air.
 */
function traceMaskBoundary2D(
  classifyMask: (pts2: Vec2[]) => boolean[],
  suMin: number,
  suMax: number,
  svMin: number,
  svMax: number,
  simpEps = 0.22,
): Array<{ poly: Vec2[]; signedArea: number; absArea: number }> {
  // Pass 1: Coarse 22x22 scan (484 pts = 2 classify_points calls) to locate tight hit bounding box
  const cN = 22;
  const cPts: Vec2[] = [];
  for (let iy = 0; iy < cN; iy++) {
    const v = svMin + ((svMax - svMin) * iy) / (cN - 1);
    for (let ix = 0; ix < cN; ix++) {
      const u = suMin + ((suMax - suMin) * ix) / (cN - 1);
      cPts.push([u, v]);
    }
  }
  const cMask = classifyMask(cPts);
  let huMin = Infinity;
  let huMax = -Infinity;
  let hvMin = Infinity;
  let hvMax = -Infinity;
  let hitCount = 0;
  for (let i = 0; i < cPts.length; i++) {
    if (!cMask[i]) continue;
    hitCount++;
    const [u, v] = cPts[i];
    if (u < huMin) huMin = u;
    if (u > huMax) huMax = u;
    if (v < hvMin) hvMin = v;
    if (v > hvMax) hvMax = v;
  }
  if (hitCount < 3 || !Number.isFinite(huMin)) return [];

  const cStepU = (suMax - suMin) / (cN - 1);
  const cStepV = (svMax - svMin) / (cN - 1);
  const fuMin = huMin - Math.max(cStepU * 1.6, 2.5);
  const fuMax = huMax + Math.max(cStepU * 1.6, 2.5);
  const fvMin = hvMin - Math.max(cStepV * 1.6, 2.5);
  const fvMax = hvMax + Math.max(cStepV * 1.6, 2.5);

  // Pass 2: Fine 27x27 scan (729 pts = 3 classify_points calls) tightly fitted around the region
  const nx = 27;
  const ny = 27;
  const du = (fuMax - fuMin) / (nx - 1);
  const dv = (fvMax - fvMin) / (ny - 1);
  const fPts: Vec2[] = [];
  for (let iy = 0; iy < ny; iy++) {
    const v = fvMin + dv * iy;
    for (let ix = 0; ix < nx; ix++) {
      const u = fuMin + du * ix;
      fPts.push([u, v]);
    }
  }
  const fMask = classifyMask(fPts);
  for (let ix = 0; ix < nx; ix++) {
    fMask[ix] = false;
    fMask[(ny - 1) * nx + ix] = false;
  }
  for (let iy = 0; iy < ny; iy++) {
    fMask[iy * nx] = false;
    fMask[iy * nx + (nx - 1)] = false;
  }

  // Marching Squares with exact grid-edge key stitching (solid strictly on LEFT of directed edge)
  const edgeMap = new Map<string, { aIn: Vec2; bOut: Vec2 }>();
  const nextEdge = new Map<string, string>();
  const hKey = (ix: number, iy: number) => `H_${ix}_${iy}`;
  const vKey = (ix: number, iy: number) => `V_${ix}_${iy}`;
  const gp = (ix: number, iy: number): Vec2 => [fuMin + du * ix, fvMin + dv * iy];

  // Directed pairs (from -> to) with inside (solid) on the LEFT:
  // Corners: c0=(ix,iy), c1=(ix+1,iy), c2=(ix+1,iy+1), c3=(ix,iy+1)
  // Edges:   B=c0-c1, R=c1-c2, T=c2-c3, L=c3-c0
  const msTable: Record<number, Array<[string, string]>> = {
    1: [['B', 'L']],
    2: [['R', 'B']],
    3: [['R', 'L']],
    4: [['T', 'R']],
    5: [
      ['B', 'L'],
      ['T', 'R'],
    ],
    6: [['T', 'B']],
    7: [['T', 'L']],
    8: [['L', 'T']],
    9: [['B', 'T']],
    10: [
      ['R', 'B'],
      ['L', 'T'],
    ],
    11: [['R', 'T']],
    12: [['L', 'R']],
    13: [['B', 'R']],
    14: [['L', 'B']],
  };

  for (let iy = 0; iy < ny - 1; iy++) {
    for (let ix = 0; ix < nx - 1; ix++) {
      const c0 = fMask[iy * nx + ix];
      const c1 = fMask[iy * nx + ix + 1];
      const c2 = fMask[(iy + 1) * nx + ix + 1];
      const c3 = fMask[(iy + 1) * nx + ix];
      const code = (c0 ? 1 : 0) | (c1 ? 2 : 0) | (c2 ? 4 : 0) | (c3 ? 8 : 0);
      const pairs = msTable[code];
      if (!pairs) continue;
      const eInfo: Record<string, [string, Vec2, Vec2]> = {
        B: [hKey(ix, iy), c0 ? gp(ix, iy) : gp(ix + 1, iy), c0 ? gp(ix + 1, iy) : gp(ix, iy)],
        R: [
          vKey(ix + 1, iy),
          c1 ? gp(ix + 1, iy) : gp(ix + 1, iy + 1),
          c1 ? gp(ix + 1, iy + 1) : gp(ix + 1, iy),
        ],
        T: [
          hKey(ix, iy + 1),
          c2 ? gp(ix + 1, iy + 1) : gp(ix, iy + 1),
          c2 ? gp(ix, iy + 1) : gp(ix + 1, iy + 1),
        ],
        L: [vKey(ix, iy), c3 ? gp(ix, iy + 1) : gp(ix, iy), c3 ? gp(ix, iy) : gp(ix, iy + 1)],
      };
      for (const [fromSide, toSide] of pairs) {
        const [k1, a1, b1] = eInfo[fromSide];
        const [k2, a2, b2] = eInfo[toSide];
        if (!edgeMap.has(k1)) edgeMap.set(k1, { aIn: a1, bOut: b1 });
        if (!edgeMap.has(k2)) edgeMap.set(k2, { aIn: a2, bOut: b2 });
        nextEdge.set(k1, k2);
      }
    }
  }
  if (edgeMap.size < 4) return [];

  // 4 iterations of parallel binary search on every crossing edge (~0.12mm accuracy)
  const edgeKeys = Array.from(edgeMap.keys());
  const loPts: Vec2[] = edgeKeys.map((k) => edgeMap.get(k)!.aIn);
  const hiPts: Vec2[] = edgeKeys.map((k) => edgeMap.get(k)!.bOut);
  for (let iter = 0; iter < 4; iter++) {
    const mids: Vec2[] = loPts.map((a, i) => [0.5 * (a[0] + hiPts[i][0]), 0.5 * (a[1] + hiPts[i][1])]);
    const midMask = classifyMask(mids);
    for (let i = 0; i < mids.length; i++) {
      if (midMask[i]) loPts[i] = mids[i];
      else hiPts[i] = mids[i];
    }
  }
  const refinedPos = new Map<string, Vec2>();
  for (let i = 0; i < edgeKeys.length; i++) {
    refinedPos.set(edgeKeys[i], [0.5 * (loPts[i][0] + hiPts[i][0]), 0.5 * (loPts[i][1] + hiPts[i][1])]);
  }

  const visited = new Set<string>();
  const loops: Array<{ poly: Vec2[]; signedArea: number; absArea: number }> = [];
  for (const startKey of nextEdge.keys()) {
    if (visited.has(startKey)) continue;
    const loop: Vec2[] = [];
    let cur: string | undefined = startKey;
    while (cur && !visited.has(cur)) {
      visited.add(cur);
      const p = refinedPos.get(cur);
      if (p) loop.push(p);
      cur = nextEdge.get(cur);
    }
    if (loop.length < 3) continue;
    const simp = simpEps > 0 ? simplifyClosedPoly2D(loop, simpEps) : loop;
    const signedArea = polyArea2(simp);
    const absArea = Math.abs(signedArea);
    if (simp.length >= 3 && absArea >= 1.0) {
      loops.push({ poly: simp, signedArea, absArea });
    }
  }
  loops.sort((a, b) => b.absArea - a.absArea);
  return loops;
}

/**
 * Reconstruct exact 2D boundary loop(s) of a flat (or planar-swept spline) face whose boundary
 * contains non-circular spline edges (e.g. S-curves) that SolidCraft's 3-point `model.edges`
 * (`start`, `mid`, `end`) severely under-samples.
 */
function reconstructFlatBoundary2D(
  body: string,
  face: ModelFace,
  isPlane: boolean,
  anchor: Vec3,
  basis: { x: Vec3; y: Vec3; z: Vec3 },
  wFace: number,
  edges: ModelEdge[],
  uMinInit: number,
  uMaxInit: number,
  vMinInit: number,
  vMaxInit: number,
): { outer: Vec2[]; holes: Vec2[][] } | null {
  const ptAt = (u: number, v: number, w: number): Vec3 =>
    add3(anchor, add3(add3(scale3(basis.x, u), scale3(basis.y, v)), scale3(basis.z, w)));
  const proj2 = (p: Vec3): Vec2 => {
    const rel = sub3(p, anchor);
    return [dot3(rel, basis.x), dot3(rel, basis.y)];
  };

  // Compute guaranteed-containing 2D search box using triangle-inequality arc-length bulge bounds
  let suMin = uMinInit;
  let suMax = uMaxInit;
  let svMin = vMinInit;
  let svMax = vMaxInit;
  for (const e of edges) {
    if (!e.length || e.length <= 1e-3) continue;
    const chord = dist3(e.start, e.end);
    if (e.length <= chord * 1.03) continue;
    const bulge = Math.min(
      e.length * 0.45,
      0.5 * Math.sqrt(Math.max(0, e.length * e.length - chord * chord)),
    );
    for (const p3 of [e.start, e.mid, e.end]) {
      const [pu, pv] = proj2(p3);
      if (pu - bulge < suMin) suMin = pu - bulge;
      if (pu + bulge > suMax) suMax = pu + bulge;
      if (pv - bulge < svMin) svMin = pv - bulge;
      if (pv + bulge > svMax) svMax = pv + bulge;
    }
  }
  suMin -= 2.5;
  suMax += 2.5;
  svMin -= 2.5;
  svMax += 2.5;

  // Decide fast face-name probe vs body +/-eps slab probe (1 call)
  let useFaceNameProbe = isPlane;
  if (!useFaceNameProbe) {
    const [fu, fv] = proj2(face.point);
    const probePts: Vec3[] = [ptAt(fu, fv, wFace)];
    if (edges.length > 0) {
      const [mu, mv] = proj2(edges[0].mid);
      probePts.push(ptAt(mu, mv, wFace));
    }
    const probeRes = classifyPoints(body, probePts, face.name);
    if (probeRes.length === probePts.length && probeRes.every((r) => r?.class === 'on')) {
      useFaceNameProbe = true;
    }
  }

  const classifyMask = (pts2: Vec2[]): boolean[] => {
    if (pts2.length === 0) return [];
    if (useFaceNameProbe) {
      const coords = pts2.map(([u, v]) => ptAt(u, v, wFace));
      const res = classifyPoints(body, coords, face.name);
      return res.map((r) => r?.class === 'on');
    }
    const inCoords = pts2.map(([u, v]) => ptAt(u, v, wFace - 0.12));
    const inRes = classifyPoints(body, inCoords);
    const hitIdx: number[] = [];
    const outCoords: Vec3[] = [];
    for (let i = 0; i < pts2.length; i++) {
      const cls = inRes[i]?.class;
      if (cls === 'inside' || cls === 'on') {
        hitIdx.push(i);
        outCoords.push(ptAt(pts2[i][0], pts2[i][1], wFace + 0.12));
      }
    }
    const mask = new Array<boolean>(pts2.length).fill(false);
    if (outCoords.length > 0) {
      const outRes = classifyPoints(body, outCoords);
      for (let k = 0; k < hitIdx.length; k++) {
        if (outRes[k]?.class === 'outside') {
          mask[hitIdx[k]] = true;
        }
      }
    }
    return mask;
  };

  const rawLoops = traceMaskBoundary2D(classifyMask, suMin, suMax, svMin, svMax, 0.22);
  if (rawLoops.length === 0) return null;

  const outerRaw = rawLoops[0];
  const outer = outerRaw.signedArea >= 0 ? outerRaw.poly : outerRaw.poly.slice().reverse();
  const outerArea = outerRaw.absArea;
  const holes: Vec2[][] = [];
  for (let i = 1; i < rawLoops.length; i++) {
    if (rawLoops[i].absArea < Math.max(1.5, outerArea * 0.005)) continue;
    const h = rawLoops[i].signedArea >= 0 ? rawLoops[i].poly : rawLoops[i].poly.slice().reverse();
    let cx = 0;
    let cy = 0;
    for (const v of h) {
      cx += v[0];
      cy += v[1];
    }
    cx /= h.length;
    cy /= h.length;
    if (pointInPoly2(outer, [cx, cy])) {
      holes.push(h);
    }
  }

  return { outer, holes };
}

/**
 * Detect and analyze an extruded / planar-swept prismatic spline wall (generalized cylinder):
 * a 2D curve `C(s)` in a cross-section plane extruded straight along `axis` from `hMin` to `hMax`
 * (e.g. S-curve swept side walls, extruded spline profiles, elliptical cylinders).
 * Traces the exact mid-height 2D cross-section via Marching Squares + parallel binary search,
 * unfolds the wall into arc-length `(s, h)` space, lays out uniform cells across the entire curve,
 * and groups cells into locally-normal tangent patches (`<= 18 deg` turn) so every cell cuts/raises
 * cleanly perpendicular to the local curved wall without overhang collisions.
 */
function tryAnalyzeExtrudedWall(
  body: string,
  face: ModelFace,
  edges: ModelEdge[],
  allFaces: ModelFace[],
  allEdges: ModelEdge[] = [],
): SurfacePlan | null {
  if (edges.length < 2) return null;

  const isStraightEdge = (e: ModelEdge): boolean => {
    const chord = sub3(e.end, e.start);
    const l = len3(chord);
    if (l < 0.5) return false;
    const toM = sub3(e.mid, e.start);
    const proj = dot3(toM, chord) / (l * l);
    const foot = add3(e.start, scale3(chord, proj));
    if (dist3(e.mid, foot) > Math.max(0.05, l * 0.006)) return false;
    if (e.length && e.length > 0 && Math.abs(e.length - l) > Math.max(0.08, l * 0.02)) return false;
    return true;
  };

  // Collect candidate extrusion axes from parallel straight ruling edges and adjacent planar caps
  const candAxes: Vec3[] = [];
  const addAxis = (v: Vec3 | null) => {
    if (!v) return;
    let u = norm3(v);
    if (!u) return;
    // Canonicalize sign (+Z / +Y / +X)
    if (u[2] < -0.5 || (Math.abs(u[2]) <= 0.5 && (u[1] < -0.5 || (Math.abs(u[1]) <= 0.5 && u[0] < 0)))) {
      u = scale3(u, -1);
    }
    if (!candAxes.some((a) => Math.abs(dot3(a, u!)) > 0.995)) {
      candAxes.push(u);
    }
  };

  const straightDirs: Array<{ dir: Vec3; edge: ModelEdge }> = [];
  for (const e of edges) {
    if (isStraightEdge(e)) {
      const d = norm3(sub3(e.end, e.start));
      if (d) straightDirs.push({ dir: d, edge: e });
    } else {
      // Planar curved cap edges (e.g. swept spline seam curves) define the exact sweep-plane normal
      const nCap = cross3(sub3(e.mid, e.start), sub3(e.end, e.start));
      if (len3(nCap) > 0.5) addAxis(nCap);
    }
  }
  for (let i = 0; i < straightDirs.length; i++) {
    for (let j = i + 1; j < straightDirs.length; j++) {
      const dp = dot3(straightDirs[i].dir, straightDirs[j].dir);
      if (Math.abs(dp) > 0.99) {
        const avg = add3(straightDirs[i].dir, dp >= 0 ? straightDirs[j].dir : scale3(straightDirs[j].dir, -1));
        addAxis(avg);
        addAxis(straightDirs[i].dir);
      }
    }
  }
  const adjFaceNames = new Set<string>();
  for (const e of edges) {
    if (!e.name) continue;
    for (const part of edgeFaceNames(e.name)) {
      if (part !== face.name) adjFaceNames.add(part);
    }
  }
  for (const f of allFaces) {
    if (f.name !== face.name && f.plane_normal && adjFaceNames.has(f.name)) {
      addAxis(f.plane_normal);
    }
  }
  if (candAxes.length === 0) return null;

  const edgePts = edgeSamplePoints(edges);
  let matchedAxis: Vec3 | null = null;
  let matchedRulingDrift = 0;
  let hMin = 0;
  let hMax = 0;
  let rulingEdges: ModelEdge[] = [];
  let capEdges: ModelEdge[] = [];

  for (const axis of candAxes) {
    let mn = Infinity;
    let mx = -Infinity;
    for (const p of edgePts) {
      const h = dot3(p, axis);
      if (h < mn) mn = h;
      if (h > mx) mx = h;
    }
    const H = mx - mn;
    if (!Number.isFinite(H) || H < 1.5) continue;

    // Every edge must be either a straight ruling near-parallel to `axis` (allowing slight draft
    // <= 8 deg) or a planar cap curve ⊥ `axis`
    const rulings: ModelEdge[] = [];
    const caps: ModelEdge[] = [];
    let validTopo = true;
    let maxRulingDrift = 0;
    for (const e of edges) {
      const chord = sub3(e.end, e.start);
      const l = len3(chord);
      if (isStraightEdge(e) && l > 0.5 && Math.abs(dot3(chord, axis)) / l > 0.99) {
        rulings.push(e);
        const perp = sub3(chord, scale3(axis, dot3(chord, axis)));
        const drift = len3(perp);
        if (drift > maxRulingDrift) maxRulingDrift = drift;
      } else {
        const hs = dot3(e.start, axis);
        const hm = dot3(e.mid, axis);
        const he = dot3(e.end, axis);
        const nearBot =
          Math.abs(hs - mn) <= 0.25 && Math.abs(hm - mn) <= 0.25 && Math.abs(he - mn) <= 0.25;
        const nearTop =
          Math.abs(hs - mx) <= 0.25 && Math.abs(hm - mx) <= 0.25 && Math.abs(he - mx) <= 0.25;
        if (nearBot || nearTop) {
          caps.push(e);
        } else {
          validTopo = false;
          break;
        }
      }
    }
    if (!validTopo || caps.length === 0 || maxRulingDrift > Math.min(2.5, H * 0.12)) continue;

    // Ensure the wall is actually curved (non-planar); flat rectangles are handled directly by analyzeGeneralFace
    let hasCurvedCap = false;
    for (const e of caps) {
      const l = dist3(e.start, e.end);
      const closed = l <= 0.05 && dist3(e.start, e.mid) > 0.1;
      const chord2 = dist3(e.start, e.mid) + dist3(e.mid, e.end);
      if (closed || (e.length && e.length > l * 1.03) || chord2 > l * 1.02) {
        hasCurvedCap = true;
        break;
      }
    }
    if (!hasCurvedCap) continue;

    // Verify translational invariance along `axis` at 3 heights in 1 single classifyPoints call.
    // Use 8 compass directions around the mid-height wall point so diagonal wall tangents never
    // graze a slight draft (`maxRulingDrift`), and check both `h1`, `h2`, `h3` match consistently.
    const fb = orthoBasis(axis);
    const ref2List: Vec2[] = [[dot3(face.point, fb.x), dot3(face.point, fb.y)]];
    if (caps.length >= 2) {
      const botCaps = caps.filter((c) => Math.abs(dot3(c.mid, axis) - mn) <= 0.3);
      const topCaps = caps.filter((c) => Math.abs(dot3(c.mid, axis) - mx) <= 0.3);
      if (botCaps.length > 0 && topCaps.length > 0) {
        // Average of top & bottom cap midpoints lies right at hMid, cancelling slight ruling drift
        const m3 = scale3(add3(botCaps[0].mid, topCaps[0].mid), 0.5);
        const mu = dot3(m3, fb.x);
        const mv = dot3(m3, fb.y);
        if (Math.hypot(mu - ref2List[0][0], mv - ref2List[0][1]) >= 2.0) {
          ref2List.push([mu, mv]);
        }
      }
    }

    const hs = [mn + 0.18 * H, 0.5 * (mn + mx), mx - 0.18 * H];
    const pDelta = Math.max(0.55, Math.min(3.0, maxRulingDrift * 1.6 + 0.55));
    const dDiag = pDelta * Math.SQRT1_2;
    const deltas: Vec2[] = [
      [pDelta, 0],
      [-pDelta, 0],
      [0, pDelta],
      [0, -pDelta],
      [dDiag, dDiag],
      [-dDiag, dDiag],
      [dDiag, -dDiag],
      [-dDiag, -dDiag],
    ];
    const invCoords: Vec3[] = [];
    for (const [ru, rv] of ref2List) {
      for (const [du, dv] of deltas) {
        for (const h of hs) {
          invCoords.push(
            add3(add3(scale3(fb.x, ru + du), scale3(fb.y, rv + dv)), scale3(axis, h)),
          );
        }
      }
    }
    const invRes = classifyPoints(body, invCoords);
    let midIn = 0;
    let midOut = 0;
    let matches = 0;
    const totalOffsets = ref2List.length * deltas.length;
    for (let k = 0; k < totalOffsets; k++) {
      const b0 = invRes[k * 3]?.class === 'inside' || invRes[k * 3]?.class === 'on';
      const b1 = invRes[k * 3 + 1]?.class === 'inside' || invRes[k * 3 + 1]?.class === 'on';
      const b2 = invRes[k * 3 + 2]?.class === 'inside' || invRes[k * 3 + 2]?.class === 'on';
      if (b1) midIn++;
      else midOut++;
      if (b0 === b1 && b1 === b2) matches++;
    }
    if (midIn >= 2 && midOut >= 2 && matches >= Math.ceil(totalOffsets * 0.75)) {
      matchedAxis = axis;
      matchedRulingDrift = maxRulingDrift;
      hMin = mn;
      hMax = mx;
      rulingEdges = rulings;
      capEdges = caps;
      break;
    }
    logInfo(
      `Extruded wall check rejected axis on ${face.name}: midIn=${midIn}, midOut=${midOut}, matches=${matches}/${totalOffsets}, drift=${maxRulingDrift.toFixed(2)}mm`,
    );
  }

  if (!matchedAxis) return null;

  const axis = matchedAxis;
  const H = hMax - hMin;
  const hMid = 0.5 * (hMin + hMax);
  const crossBasis = orthoBasis(axis);
  const projCross = (p: Vec3): Vec2 => [dot3(p, crossBasis.x), dot3(p, crossBasis.y)];
  const pt3At = (u: number, v: number, h: number): Vec3 =>
    add3(add3(scale3(crossBasis.x, u), scale3(crossBasis.y, v)), scale3(axis, h));

  // Build guaranteed search box in cross-section plane from face's edges + arc-length bulge bounds
  // (plus nearby body edges at [hMin, hMax] so tracing once captures the full cross-section for
  // multi-face slice cache reuse regardless of face selection order).
  let suMin = Infinity;
  let suMax = -Infinity;
  let svMin = Infinity;
  let svMax = -Infinity;
  const expandBox = (p: Vec3) => {
    const [u, v] = projCross(p);
    if (u < suMin) suMin = u;
    if (u > suMax) suMax = u;
    if (v < svMin) svMin = v;
    if (v > svMax) svMax = v;
  };
  for (const p of [...edgePts, face.point]) expandBox(p);
  for (const e of allEdges) {
    const hm = dot3(e.mid, axis);
    if (hm >= hMin - 1.0 && hm <= hMax + 1.0) {
      expandBox(e.start);
      expandBox(e.mid);
      expandBox(e.end);
    }
  }
  for (const e of capEdges) {
    if (!e.length || e.length <= 1e-3) continue;
    const chord = dist3(e.start, e.end);
    const bulge =
      e.length > chord * 1.03
        ? Math.min(e.length * 0.45, 0.5 * Math.sqrt(Math.max(0, e.length * e.length - chord * chord)))
        : 0;
    if (bulge > 0) {
      for (const p of [e.start, e.mid, e.end]) {
        const [u, v] = projCross(p);
        if (u - bulge < suMin) suMin = u - bulge;
        if (u + bulge > suMax) suMax = u + bulge;
        if (v - bulge < svMin) svMin = v - bulge;
        if (v + bulge > svMax) svMax = v + bulge;
      }
    }
  }
  suMin -= 4.0;
  suMax += 4.0;
  svMin -= 4.0;
  svMax += 4.0;

  // Deduplicate vertical ruling positions in cross-section plane to distinguish open vs closed wall
  const endPts2: Vec2[] = [];
  for (const re of rulingEdges) {
    const p2 = projCross(re.mid);
    if (!endPts2.some((q) => Math.hypot(q[0] - p2[0], q[1] - p2[1]) < 0.5)) {
      endPts2.push(p2);
    }
  }
  const guides2: Vec2[] = [projCross(face.point)];
  for (const ce of capEdges) guides2.push(projCross(ce.mid));

  // Check per-run cross-section slice cache before running Marching Squares (saves 11 calls when
  // selecting multiple extruded walls on the same body, e.g. inner + outer walls of a sweep!)
  let sliceLoops: Array<{ poly: Vec2[]; signedArea: number; absArea: number }> | null = null;
  for (const entry of extrudedSliceCache) {
    if (entry.body !== body) continue;
    if (Math.abs(dot3(entry.axis, axis)) < 0.998) continue;
    if (Math.abs(entry.hMid - hMid) > Math.min(2.5, H * 0.15)) continue;
    // Remap cached loops into our `crossBasis` if basis axes differ
    const sameBasis =
      dot3(entry.crossBasis.x, crossBasis.x) > 0.9999 && dot3(entry.crossBasis.y, crossBasis.y) > 0.9999;
    const remapped = sameBasis
      ? entry.loops
      : entry.loops.map((lp) => {
          const poly = lp.poly.map(([u, v]) => {
            const p3 = add3(scale3(entry.crossBasis.x, u), scale3(entry.crossBasis.y, v));
            return [dot3(p3, crossBasis.x), dot3(p3, crossBasis.y)] as Vec2;
          });
          const signedArea = polyArea2(poly);
          return { poly, signedArea, absArea: Math.abs(signedArea) };
        });
    // Verify our ruling endpoints / guide lie near the cached cross-section loops
    const checkPts = endPts2.length >= 2 ? endPts2 : [guides2[0]];
    const allNear = checkPts.every((pt) =>
      remapped.some((lp) => lp.poly.some((v) => Math.hypot(v[0] - pt[0], v[1] - pt[1]) <= 3.0)),
    );
    if (allNear) {
      sliceLoops = remapped;
      break;
    }
  }

  if (!sliceLoops) {
    // Trace exact mid-height cross-section solid boundary via Marching Squares + parallel binary search
    const sliceMask = (pts2: Vec2[]): boolean[] => {
      if (pts2.length === 0) return [];
      const coords = pts2.map(([u, v]) => pt3At(u, v, hMid));
      const res = classifyPoints(body, coords);
      return res.map((r) => r?.class === 'inside' || r?.class === 'on');
    };
    sliceLoops = traceMaskBoundary2D(sliceMask, suMin, suMax, svMin, svMax, 0.18);
    if (sliceLoops.length > 0) {
      extrudedSliceCache.push({ body, axis, crossBasis, hMid, loops: sliceLoops });
    }
  }
  if (sliceLoops.length === 0) return null;

  // Estimate expected wall arc length from top/bottom cap edges
  let topCapLen = 0;
  let botCapLen = 0;
  for (const ce of capEdges) {
    const l = ce.length && ce.length > 0 ? ce.length : dist3(ce.start, ce.mid) + dist3(ce.mid, ce.end);
    if (Math.abs(dot3(ce.mid, axis) - hMax) < Math.abs(dot3(ce.mid, axis) - hMin)) topCapLen += l;
    else botCapLen += l;
  }
  const expectedArcLen =
    topCapLen > 0 && botCapLen > 0 ? 0.5 * (topCapLen + botCapLen) : Math.max(topCapLen, botCapLen);

  const distPointToPolyline = (pl: Vec2[], p: Vec2, closed: boolean): number => {
    let md = Infinity;
    const count = closed ? pl.length : pl.length - 1;
    for (let i = 0; i < count; i++) {
      const a = pl[i];
      const b = pl[(i + 1) % pl.length];
      const ax = b[0] - a[0];
      const ay = b[1] - a[1];
      const l2 = ax * ax + ay * ay;
      const t = l2 > 1e-12 ? clamp(((p[0] - a[0]) * ax + (p[1] - a[1]) * ay) / l2, 0, 1) : 0;
      const d = Math.hypot(p[0] - (a[0] + ax * t), p[1] - (a[1] + ay * t));
      if (d < md) md = d;
    }
    return md;
  };
  const polylineLength = (pl: Vec2[], closed: boolean): number => {
    let sum = 0;
    const count = closed ? pl.length : pl.length - 1;
    for (let i = 0; i < count; i++) {
      const a = pl[i];
      const b = pl[(i + 1) % pl.length];
      sum += Math.hypot(b[0] - a[0], b[1] - a[1]);
    }
    return sum;
  };

  let wallPts: Vec2[] = [];
  let isClosedWall = false;

  if (endPts2.length >= 2) {
    // Open extruded wall between 2 vertical end edges: split the matching cross-section loop
    const pA = endPts2[0];
    const pB = endPts2[1];
    let bestArc: Vec2[] | null = null;
    let bestScore = Infinity;

    for (const lp of sliceLoops) {
      const pts = lp.poly;
      let iA = 0;
      let dA = Infinity;
      let iB = 0;
      let dB = Infinity;
      for (let i = 0; i < pts.length; i++) {
        const da = Math.hypot(pts[i][0] - pA[0], pts[i][1] - pA[1]);
        if (da < dA) {
          dA = da;
          iA = i;
        }
        const db = Math.hypot(pts[i][0] - pB[0], pts[i][1] - pB[1]);
        if (db < dB) {
          dB = db;
          iB = i;
        }
      }
      if (dA > 3.0 || dB > 3.0 || iA === iB) continue;

      const buildArc = (startIdx: number, endIdx: number, snapStart: Vec2, snapEnd: Vec2): Vec2[] => {
        const arc: Vec2[] = [];
        let idx = startIdx;
        for (let step = 0; step <= pts.length; step++) {
          arc.push(pts[idx]);
          if (idx === endIdx) break;
          idx = (idx + 1) % pts.length;
        }
        if (arc.length >= 2) {
          if (Math.hypot(arc[0][0] - snapStart[0], arc[0][1] - snapStart[1]) <= 2.5) arc[0] = snapStart;
          if (
            Math.hypot(arc[arc.length - 1][0] - snapEnd[0], arc[arc.length - 1][1] - snapEnd[1]) <= 2.5
          ) {
            arc[arc.length - 1] = snapEnd;
          }
        }
        return arc;
      };

      const candidatesArc = [buildArc(iA, iB, pA, pB), buildArc(iB, iA, pB, pA)];
      for (const arc of candidatesArc) {
        if (arc.length < 2) continue;
        let guideErr = 0;
        for (const g of guides2) guideErr += distPointToPolyline(arc, g, false);
        guideErr /= guides2.length;
        const arcL = polylineLength(arc, false);
        const lenErr = expectedArcLen > 1 ? Math.abs(arcL - expectedArcLen) / expectedArcLen : 0;
        const score = guideErr * 4.0 + lenErr * 10.0;
        if (score < bestScore) {
          bestScore = score;
          bestArc = arc;
        }
      }
    }
    if (!bestArc || bestArc.length < 2) return null;
    wallPts = bestArc;
    isClosedWall = false;
  } else {
    // Closed extruded spline wall (0 or 1 seam edge): pick the loop closest to face.point
    let bestLoop: Vec2[] | null = null;
    let bestDist = Infinity;
    for (const lp of sliceLoops) {
      const d = distPointToPolyline(lp.poly, guides2[0], true);
      if (d < bestDist) {
        bestDist = d;
        bestLoop = lp.poly;
      }
    }
    if (!bestLoop || bestDist > 3.0) return null;
    wallPts = bestLoop;
    isClosedWall = true;
  }

  // Resample wall polyline gently so segments are <= 3.0 mm for smooth tangent/normal interpolation
  const densePts: Vec2[] = [];
  const segCountRaw = isClosedWall ? wallPts.length : wallPts.length - 1;
  for (let i = 0; i < segCountRaw; i++) {
    const a = wallPts[i];
    const b = wallPts[(i + 1) % wallPts.length];
    const l = Math.hypot(b[0] - a[0], b[1] - a[1]);
    if (l < 1e-4) continue;
    const divs = Math.max(1, Math.ceil(l / 2.5));
    for (let k = 0; k < divs; k++) {
      const t = k / divs;
      densePts.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
    }
  }
  if (!isClosedWall) densePts.push(wallPts[wallPts.length - 1]);
  if (densePts.length < 3) return null;

  const M = densePts.length;
  const segCount = isClosedWall ? M : M - 1;
  const cumS: number[] = [0];
  const segT: Vec2[] = [];
  const segN: Vec2[] = [];
  const segL: number[] = [];
  for (let i = 0; i < segCount; i++) {
    const a = densePts[i];
    const b = densePts[(i + 1) % M];
    const dx = b[0] - a[0];
    const dy = b[1] - a[1];
    const l = Math.hypot(dx, dy);
    const tx = l > 1e-9 ? dx / l : 1;
    const ty = l > 1e-9 ? dy / l : 0;
    segT.push([tx, ty]);
    // Solid is strictly on the LEFT of densePts, so right-hand normal [ty, -tx] points OUTWARD!
    segN.push([ty, -tx]);
    segL.push(l);
    cumS.push(cumS[i] + l);
  }
  const totalS = cumS[segCount];
  if (totalS < 2.0) return null;

  // Smooth vertex normals and signed curvature (+ = convex outward, - = concave inward)
  const vNorm: Vec2[] = [];
  const vCurv: number[] = [];
  for (let i = 0; i < M; i++) {
    let nx = 0;
    let ny = 0;
    if (isClosedWall || i > 0) {
      const prev = (i - 1 + segCount) % segCount;
      nx += segN[prev][0] * segL[prev];
      ny += segN[prev][1] * segL[prev];
    }
    if (isClosedWall || i < segCount) {
      const cur = i % segCount;
      nx += segN[cur][0] * segL[cur];
      ny += segN[cur][1] * segL[cur];
    }
    const nl = Math.hypot(nx, ny);
    vNorm.push(nl > 1e-9 ? [nx / nl, ny / nl] : [1, 0]);

    if (isClosedWall || (i > 0 && i < M - 1)) {
      const prev = (i - 1 + segCount) % segCount;
      const cur = i % segCount;
      const crossZ = segT[prev][0] * segT[cur][1] - segT[prev][1] * segT[cur][0];
      const dotT = clamp(segT[prev][0] * segT[cur][0] + segT[prev][1] * segT[cur][1], -1, 1);
      const turn = Math.atan2(crossZ, dotT); // > 0 when turning left (CCW convex around solid)
      const ds = 0.5 * (segL[prev] + segL[cur]);
      vCurv.push(ds > 1e-4 ? turn / ds : 0);
    } else {
      vCurv.push(0);
    }
  }

  // Smooth normals lightly over a 3-point window to suppress Marching Squares micro-jitter
  const smoothNorm: Vec2[] = vNorm.map((n, i) => {
    if (!isClosedWall && (i === 0 || i === M - 1)) return n;
    const p = vNorm[(i - 1 + M) % M];
    const q = vNorm[(i + 1) % M];
    const sx = p[0] + 2 * n[0] + q[0];
    const sy = p[1] + 2 * n[1] + q[1];
    const sl = Math.hypot(sx, sy);
    return sl > 1e-9 ? [sx / sl, sy / sl] : n;
  });

  const sampleWall = (sRaw: number): { pt2: Vec2; n2: Vec2; n3: Vec3; curv: number } => {
    let s = sRaw;
    if (isClosedWall) {
      s = ((s % totalS) + totalS) % totalS;
    } else {
      s = clamp(s, 0, totalS);
    }
    // Binary search cumS
    let lo = 0;
    let hi = segCount - 1;
    while (lo < hi) {
      const mid = (lo + hi + 1) >> 1;
      if (cumS[mid] <= s) lo = mid;
      else hi = mid - 1;
    }
    const segLen = segL[lo];
    const t = segLen > 1e-9 ? clamp((s - cumS[lo]) / segLen, 0, 1) : 0;
    const i0 = lo;
    const i1 = (lo + 1) % M;
    const pt2: Vec2 = [
      densePts[i0][0] + (densePts[i1][0] - densePts[i0][0]) * t,
      densePts[i0][1] + (densePts[i1][1] - densePts[i0][1]) * t,
    ];
    let nx = smoothNorm[i0][0] + (smoothNorm[i1][0] - smoothNorm[i0][0]) * t;
    let ny = smoothNorm[i0][1] + (smoothNorm[i1][1] - smoothNorm[i0][1]) * t;
    const nl = Math.hypot(nx, ny);
    if (nl > 1e-9) {
      nx /= nl;
      ny /= nl;
    }
    const n3 = norm3(add3(scale3(crossBasis.x, nx), scale3(crossBasis.y, ny))) ?? crossBasis.x;
    const curv = vCurv[i0] + (vCurv[i1] - vCurv[i0]) * t;
    return { pt2, n2: [nx, ny], n3, curv };
  };

  const wallPt3D = (s: number, hLocal: number): Vec3 => {
    const sw = sampleWall(s);
    return pt3At(sw.pt2[0], sw.pt2[1], hMid + hLocal);
  };

  const buildMultiOps: SurfacePlan['buildMultiOps'] = (spec, depth, margin, maxCells, mode = 'cut') => {
    const wallDomain: Domain2D = { uMin: 0, uMax: totalS, vMin: -H / 2, vMax: H / 2 };
    const wallSpec: GridSpec = {
      ...spec,
      wrapWidth: isClosedWall ? totalS : null,
    };
    const candidates = generateCells(wallDomain, wallSpec, margin);
    const rectPoly: Vec2[] = [
      [0, -H / 2],
      [totalS, -H / 2],
      [totalS, H / 2],
      [0, H / 2],
    ];
    let kept = clipCellsToBoundary(candidates, rectPoly, [], wallSpec, margin, isClosedWall);
    if (kept.length === 0) return [];
    if (kept.length > maxCells) {
      kept = kept.slice(0, maxCells);
    }

    // Batched per-cell validation along local wall normal:
    // 1) above (`wHigh + cellClear`): must be outside (prevents tight U-bend opposite-wall collision)
    // 2) entry (`-0.45mm` inward): must be inside/on (rejects self-intersecting pinch cusps)
    // 3) floor (`-(depth + 0.15)mm` inward): reject partial knife-edge breakthroughs
    interface ValidWallCell {
      cell: CellCandidate;
      sCenter: number;
      pCenter3: Vec3;
      n3: Vec3;
      curv: number;
      cellClear: number;
      pts3?: Vec3[];
    }

    const halfDrift = 0.5 * matchedRulingDrift;
    const meta = kept.map((cell) => {
      const sw = sampleWall(cell.center[0]);
      const pCenter3 = pt3At(sw.pt2[0], sw.pt2[1], hMid + cell.center[1]);
      const baseClear = sw.curv < -0.015 ? Math.min(0.8, Math.max(0.35, 0.25 / Math.abs(sw.curv))) : 0.9;
      const cellClear = baseClear + halfDrift;
      return { cell, sCenter: cell.center[0], pCenter3, n3: sw.n3, curv: sw.curv, cellClear };
    });

    const stride = mode === 'cut' ? 3 : 2;
    const maxCorners = meta.length <= 45 ? 4 : meta.length <= 85 ? 3 : 2;
    const checkCoords: Vec3[] = [];
    const checkSpans: Array<{ start: number; count: number }> = [];
    const entryInDepth = 0.45 + halfDrift;
    const floorInDepth = depth + 0.15 + halfDrift;
    for (const m of meta) {
      const cp = m.cell.checkPoints;
      const take = Math.min(cp.length, maxCorners);
      const pts3: Vec3[] = [];
      let wHigh = 0;
      for (let k = 0; k < take; k++) {
        const p2 = cp[Math.floor((k * cp.length) / take)];
        const p3 = wallPt3D(p2[0], p2[1]);
        pts3.push(p3);
        const w = dot3(sub3(p3, m.pCenter3), m.n3);
        if (w > wHigh) wHigh = w;
      }
      const start = checkCoords.length;
      for (const p3 of pts3) {
        const w = dot3(sub3(p3, m.pCenter3), m.n3);
        const aboveOff = Math.max(m.cellClear, wHigh - w + m.cellClear);
        checkCoords.push(add3(p3, scale3(m.n3, aboveOff)));
        checkCoords.push(add3(p3, scale3(m.n3, -entryInDepth)));
        if (mode === 'cut') {
          checkCoords.push(add3(p3, scale3(m.n3, -floorInDepth)));
        }
      }
      checkSpans.push({ start, count: take });
    }

    const clsRes = classifyPoints(body, checkCoords);
    const valid: ValidWallCell[] = [];
    let aboveDrop = 0;
    let missDrop = 0;
    let thruDrop = 0;
    for (let i = 0; i < meta.length; i++) {
      const { start, count } = checkSpans[i];
      let allAboveOut = true;
      let allEntryIn = true;
      let floorInCount = 0;
      let floorExitedCount = 0;
      for (let k = 0; k < count; k++) {
        const base = start + k * stride;
        if (clsRes[base]?.class === 'inside') allAboveOut = false;
        const entryCls = clsRes[base + 1]?.class;
        const entryIn = entryCls === 'inside' || entryCls === 'on';
        if (!entryIn) allEntryIn = false;
        if (mode === 'cut') {
          const flCls = clsRes[base + 2]?.class;
          const flIn = flCls === 'inside' || flCls === 'on';
          if (flIn) floorInCount++;
          else if (entryIn) floorExitedCount++;
        }
      }
      const partialBreak = mode === 'cut' && floorInCount > 0 && floorExitedCount > 0;
      if (allAboveOut && allEntryIn && !partialBreak) {
        valid.push(meta[i]);
      } else {
        if (!allAboveOut) aboveDrop++;
        else if (!allEntryIn) missDrop++;
        else thruDrop++;
      }
    }

    logInfo(
      `Extruded wall ${face.name}: S=${totalS.toFixed(1)}mm, H=${H.toFixed(1)}mm, kept=${kept.length}, drop=(a=${aboveDrop},m=${missDrop},t=${thruDrop}) -> ${valid.length}`,
    );
    if (valid.length === 0) return [];

    // Group surviving cells along `s` into locally-normal tangent patches (`<= 21 deg`, tighter on concave bends).
    // Precompute each cell's 3D sample points ONCE so patch merging uses O(1) dot products instead
    // of repeated binary searches into `wallPt3D` (prevents WASM fuel spikes on large multi-face runs).
    valid.sort((a, b) => a.sCenter - b.sCenter);
    for (const it of valid) {
      const p3List: Vec3[] = [it.pCenter3];
      for (const p2 of it.cell.checkPoints) p3List.push(wallPt3D(p2[0], p2[1]));
      it.pts3 = p3List;
    }

    const maxPatches = clamp(Math.floor((200 - valid.length) / 4), 6, 26);
    const patches: ValidWallCell[][] = [];
    let curPatch: ValidWallCell[] = [valid[0]];

    const patchStats = (items: ValidWallCell[]) => {
      let nSum: Vec3 = [0, 0, 0];
      let pSum: Vec3 = [0, 0, 0];
      let minClear = 1.0;
      let hasConcave = false;
      for (const it of items) {
        nSum = add3(nSum, it.n3);
        pSum = add3(pSum, it.pCenter3);
        if (it.cellClear < minClear) minClear = it.cellClear;
        if (it.curv < -0.015) hasConcave = true;
      }
      const nPatch = norm3(nSum) ?? items[0].n3;
      const pRef = scale3(pSum, 1 / items.length);
      let wLow = Infinity;
      let wHigh = -Infinity;
      let minDot = 1;
      for (const it of items) {
        const d = dot3(it.n3, nPatch);
        if (d < minDot) minDot = d;
        const pts3 = it.pts3!;
        for (let k = 0; k < pts3.length; k++) {
          const p3 = pts3[k];
          const w =
            (p3[0] - pRef[0]) * nPatch[0] +
            (p3[1] - pRef[1]) * nPatch[1] +
            (p3[2] - pRef[2]) * nPatch[2];
          if (w < wLow) wLow = w;
          if (w > wHigh) wHigh = w;
        }
      }
      return { nPatch, pRef, wLow, wHigh, minDot, minClear, hasConcave };
    };

    let curSt = patchStats(curPatch);
    for (let i = 1; i < valid.length; i++) {
      const next = valid[i];
      if (Math.abs(next.sCenter - curPatch[0].sCenter) <= 0.5) {
        curPatch.push(next);
        curSt = patchStats(curPatch);
        continue;
      }
      const sGap = next.sCenter - curPatch[curPatch.length - 1].sCenter;
      if (sGap > Math.max(spec.size * 4.5, 24) && patches.length + 1 < maxPatches) {
        patches.push(curPatch);
        curPatch = [next];
        curSt = patchStats(curPatch);
        continue;
      }
      curPatch.push(next);
      const st = patchStats(curPatch);
      const maxAngleCos = st.hasConcave ? Math.cos((15 * Math.PI) / 180) : Math.cos((21 * Math.PI) / 180);
      const maxRelief = Math.max(st.hasConcave ? 1.35 : 2.3, curSt.wHigh - curSt.wLow + 0.15);
      if (
        (st.minDot >= maxAngleCos && st.wHigh - st.wLow <= maxRelief) ||
        patches.length + 1 >= maxPatches
      ) {
        curSt = st;
      } else {
        curPatch.pop();
        patches.push(curPatch);
        curPatch = [next];
        curSt = patchStats(curPatch);
      }
    }
    patches.push(curPatch);

    const ops: RingOp[] = [];
    for (const patch of patches) {
      const st = patchStats(patch);
      const nPatch = st.nPatch;
      // x_dir = cross(axis, nPatch), y_dir = axis => cross(x_dir, y_dir) = +nPatch (extrude negative = -nPatch into solid)
      const xDir = norm3(cross3(axis, nPatch));
      if (!xDir) continue;
      const yDir = axis;

      const planeW = st.wHigh + st.minClear;
      const origin = round3(add3(st.pRef, scale3(nPatch, planeW)));
      const projPatch = (s: number, hLocal: number): Vec2 => {
        const p3 = wallPt3D(s, hLocal);
        const rel = sub3(p3, origin);
        return [dot3(rel, xDir), dot3(rel, yDir)];
      };

      // Measure average projected horizontal lattice step within this patch so patches up to
      // 21 deg half-turn can compress full 2D blocks via `sketch.pattern.rectangular` (3x fewer
      // host calls!) while `emitCellsToSketch` shrinks any drifting curved block automatically.
      const allow2DPattern = st.minDot >= Math.cos((21 * Math.PI) / 180);
      const projEntries = patch.map((it) => ({
        it,
        projCenter: projPatch(it.cell.center[0], it.cell.center[1]),
      }));
      const byLatticePos = new Map<string, Vec2>();
      for (const pe of projEntries) {
        const lat = pe.it.cell.lattice;
        if (lat) byLatticePos.set(`${lat.groupKey}|${lat.row}|${lat.col}`, pe.projCenter);
      }
      const groupStepCol = new Map<string, Vec2>();
      const groupStepRow = new Map<string, Vec2>();
      if (allow2DPattern) {
        const colAcc = new Map<string, { sx: number; sy: number; n: number }>();
        const rowAcc = new Map<string, { sx: number; sy: number; n: number }>();
        for (const pe of projEntries) {
          const lat = pe.it.cell.lattice;
          if (!lat) continue;
          const nextC = byLatticePos.get(`${lat.groupKey}|${lat.row}|${lat.col + 1}`);
          if (nextC) {
            const acc = colAcc.get(lat.groupKey) ?? { sx: 0, sy: 0, n: 0 };
            acc.sx += nextC[0] - pe.projCenter[0];
            acc.sy += nextC[1] - pe.projCenter[1];
            acc.n += 1;
            colAcc.set(lat.groupKey, acc);
          }
          const nextR = byLatticePos.get(`${lat.groupKey}|${lat.row + 1}|${lat.col}`);
          if (nextR) {
            const acc = rowAcc.get(lat.groupKey) ?? { sx: 0, sy: 0, n: 0 };
            acc.sx += nextR[0] - pe.projCenter[0];
            acc.sy += nextR[1] - pe.projCenter[1];
            acc.n += 1;
            rowAcc.set(lat.groupKey, acc);
          }
        }
        for (const [k, acc] of colAcc) groupStepCol.set(k, [acc.sx / acc.n, acc.sy / acc.n]);
        for (const [k, acc] of rowAcc) groupStepRow.set(k, [acc.sx / acc.n, acc.sy / acc.n]);
      }

      const projectedCells: CellCandidate[] = [];
      for (const { it, projCenter } of projEntries) {
        const c = it.cell;
        let projLattice: CellCandidate['lattice'];
        if (c.lattice) {
          const isVerticalRow = Math.abs(c.lattice.stepRow[0]) < 1e-4;
          const isVerticalCol = Math.abs(c.lattice.stepCol[0]) < 1e-4;
          if (allow2DPattern) {
            projLattice = {
              groupKey: c.lattice.groupKey,
              row: c.lattice.row,
              col: c.lattice.col,
              stepCol: groupStepCol.get(c.lattice.groupKey) ?? c.lattice.stepCol,
              stepRow: groupStepRow.get(c.lattice.groupKey) ?? c.lattice.stepRow,
            };
          } else if (isVerticalRow) {
            // Curved bend: still compress vertical columns along the straight extrusion axis!
            projLattice = {
              groupKey: `${c.lattice.groupKey}_c${c.lattice.col}`,
              row: c.lattice.row,
              col: 0,
              stepCol: c.lattice.stepCol,
              stepRow: [0, c.lattice.stepRow[1]],
            };
          } else if (isVerticalCol) {
            projLattice = {
              groupKey: `${c.lattice.groupKey}_r${c.lattice.row}`,
              row: 0,
              col: c.lattice.col,
              stepCol: [0, c.lattice.stepCol[1]],
              stepRow: c.lattice.stepRow,
            };
          }
        }

        if (c.kind === 'circle' || c.kind === 'slot' || c.kind === 'quatrefoil') {
          projectedCells.push({
            ...c,
            center: projCenter,
            checkPoints: c.checkPoints.map((p) => projPatch(p[0], p[1])),
            lattice: projLattice,
          });
        } else {
          const srcVerts =
            c.vertices && c.vertices.length >= 3
              ? c.vertices
              : regularPolyVertices(c.center, c.diameter, c.sides ?? 6, c.angleDeg);
          const projVerts = srcVerts.map((v) => projPatch(v[0], v[1]));
          projectedCells.push({
            kind: 'free_poly',
            center: projCenter,
            diameter: c.diameter,
            sides: projVerts.length,
            angleDeg: 0,
            vertices: projVerts,
            checkPoints: projVerts,
            outerRadius: c.outerRadius,
            lattice: projLattice,
          });
        }
      }

      const cutDist = Math.max(0.3, planeW - (st.wLow - halfDrift - depth));
      const raisedTopW = st.wHigh + halfDrift + depth;
      const raisedBaseW = st.wLow - halfDrift - Math.max(1.2, Math.min(2.2, depth));
      const raisedPlaneW = Math.max(planeW, raisedTopW + 0.8);
      const finalOrigin =
        mode === 'raised' ? round3(add3(st.pRef, scale3(nPatch, raisedPlaneW))) : origin;

      ops.push({
        plane: {
          origin: finalOrigin,
          x_dir: round3(xDir),
          y_dir: round3(yDir),
        },
        cells: projectedCells,
        cutDistance: cutDist,
        raisedStartOffset: Math.max(0.2, raisedPlaneW - raisedTopW),
        raisedDistance: Math.max(0.3, raisedTopW - raisedBaseW),
        uniformTol: allow2DPattern ? 0.75 : 1e-3,
      });
    }
    return ops;
  };

  const midSw = sampleWall(totalS * 0.5);
  const midPt3 = pt3At(midSw.pt2[0], midSw.pt2[1], hMid);
  const fallbackX = norm3(cross3(axis, midSw.n3)) ?? crossBasis.x;

  logInfo(
    `Extruded ${face.surface_type} wall ${face.name}: S=${totalS.toFixed(1)}mm, H=${H.toFixed(1)}mm, ${isClosedWall ? 'closed' : 'open'}, verts=${M}`,
  );

  return {
    body,
    face,
    facePickPoint: round3(face.point),
    kind: 'freeform',
    plane: {
      origin: round3(add3(midPt3, scale3(midSw.n3, 1.5))),
      x_dir: round3(fallbackX),
      y_dir: round3(axis),
    },
    domain: { uMin: 0, uMax: totalS, vMin: -H / 2, vMax: H / 2 },
    wrapWidth: isClosedWall ? totalS : null,
    buildMultiOps,
    extrudeSweepDistance: 6.0,
    planeClearance: 1.5,
    filterCells: (candidates) => candidates,
  };
}

/**
 * Analyze planar, lofted/ruled spline, or arbitrary freeform curved face.
 * - Reconstructs exact ordered 2D boundary loop(s) by chaining incident edges.
 * - Uses Newell's area-weighted average normal on twisted/ruled spline faces so hexagons
 *   are not squished by a tilted corner normal.
 * - Aligns sketch X with the face's longest edge for tidy grid rows.
 * - Clips cells cleanly to the exact face boundary according to `clip: snap | free | whole`.
 */
function analyzeGeneralFace(
  body: string,
  face: ModelFace,
  pickPoint: Vec3,
  edges: ModelEdge[],
  straightProjection: boolean,
  allFaces: ModelFace[] = [],
  allEdges: ModelEdge[] = [],
): SurfacePlan {
  const isPlane = face.surface_type === 'plane' && face.plane_normal !== null;

  let pickNormal: Vec3 = isPlane && face.plane_normal ? (norm3(face.plane_normal) ?? [0, 0, 1]) : [0, 0, 1];
  let hasValidPickNormal = isPlane && face.plane_normal !== null;

  let circleNormal: Vec3 | null = isPlane ? pickNormal : null;
  if (!circleNormal) {
    for (const e of edges) {
      if (dist3(e.start, e.end) <= 0.05 && dist3(e.start, e.mid) > 0.1 && e.name) {
        for (const part of edgeFaceNames(e.name)) {
          if (part === face.name) continue;
          const adj = allFaces.find((f) => f.name === part);
          const ax = adj?.plane_normal ?? adj?.cylinder?.axis ?? adj?.cone?.axis ?? adj?.torus?.axis ?? null;
          if (ax) {
            circleNormal = norm3(ax);
            break;
          }
        }
        if (circleNormal) break;
      }
    }
  }
  const loops3D = chainEdgeLoops3D(edges, circleNormal);

  // Pick the largest chained loop as the outer boundary (others are interior holes)
  let outerLoop3D: Vec3[] = [];
  let holeLoops3D: Vec3[][] = [];
  if (loops3D.length > 0) {
    const scored = loops3D.map((lp) => {
      const n = newellNormal(lp);
      // Estimate loop span via perimeter
      let perim = 0;
      for (let i = 0; i < lp.length; i++) {
        perim += dist3(lp[i], lp[(i + 1) % lp.length]);
      }
      return { lp, n, perim };
    });
    scored.sort((a, b) => b.perim - a.perim);
    outerLoop3D = scored[0].lp;
    holeLoops3D = scored.slice(1).map((s) => s.lp);
  }

  // On twisted/ruled spline/loft faces, batch pickNormal + ±eps Newell orientation probes into
  // a single classifyPoints call so we never spend 2 calls or fall back to an arbitrary sign.
  const avgN = !isPlane && outerLoop3D.length >= 3 ? newellNormal(outerLoop3D) : null;
  let normal: Vec3 = pickNormal;
  if (!isPlane) {
    const initCoords: Vec3[] = [face.point, pickPoint];
    const sideStart = initCoords.length;
    if (avgN) {
      for (const eps of [0.15, 0.6, 2.0]) {
        initCoords.push(add3(face.point, scale3(avgN, eps)));
        initCoords.push(add3(face.point, scale3(avgN, -eps)));
      }
      for (const eps of [0.5, 2.0]) {
        initCoords.push(add3(face.centroid, scale3(avgN, eps)));
        initCoords.push(add3(face.centroid, scale3(avgN, -eps)));
      }
    }
    const cls = classifyPoints(body, initCoords, face.name);
    const nHit = cls.slice(0, 2).find((c) => c.class === 'on' && c.normal)?.normal;
    if (nHit) {
      const nNorm = norm3(nHit);
      if (nNorm) {
        pickNormal = nNorm;
        hasValidPickNormal = true;
      }
    }
    normal = pickNormal;
    if (avgN) {
      if (hasValidPickNormal && Math.abs(dot3(avgN, pickNormal)) > 0.15) {
        normal = dot3(avgN, pickNormal) >= 0 ? avgN : scale3(avgN, -1);
      } else {
        let oriented: Vec3 | null = null;
        for (let k = sideStart; k + 1 < initCoords.length; k += 2) {
          const plusCls = cls[k]?.class;
          const minusCls = cls[k + 1]?.class;
          if (plusCls === 'outside' && minusCls === 'inside') {
            oriented = avgN;
            break;
          }
          if (plusCls === 'inside' && minusCls === 'outside') {
            oriented = scale3(avgN, -1);
            break;
          }
        }
        normal = oriented ?? avgN;
      }
    }
  }

  const buildBasisForNormal = (n: Vec3): { x: Vec3; y: Vec3; z: Vec3 } => {
    let b = orthoBasis(n);
    if (edges.length > 0) {
      let bestDir: Vec3 | null = null;
      let bestLen = 0;
      for (const e of edges) {
        const chord = sub3(e.end, e.start);
        const tang = sub3(chord, scale3(n, dot3(chord, n)));
        const l = len3(tang);
        if (l > bestLen) {
          bestLen = l;
          bestDir = norm3(tang);
        }
      }
      if (bestDir && bestLen > 1e-3) {
        if (bestDir[0] < -0.5 || (Math.abs(bestDir[0]) <= 0.5 && bestDir[1] < -0.5)) {
          bestDir = scale3(bestDir, -1);
        }
        const yDir = norm3(cross3(n, bestDir));
        if (yDir) {
          b = { x: bestDir, y: yDir, z: n };
        }
      }
    }
    return b;
  };
  let basis = buildBasisForNormal(normal);

  const edgePts = edgeSamplePoints(edges);
  const refPts = outerLoop3D.length >= 3 ? outerLoop3D : edgePts.length > 0 ? edgePts : [face.point, face.centroid];

  // Anchor at mean of boundary points so (0, 0) is near the true visual center of the face
  let anchor: Vec3 = [0, 0, 0];
  for (const p of refPts) anchor = add3(anchor, p);
  anchor = scale3(anchor, 1 / refPts.length);

  const proj2 = (p: Vec3): Vec2 => {
    const rel = sub3(p, anchor);
    return [dot3(rel, basis.x), dot3(rel, basis.y)];
  };

  let uMin = Infinity;
  let uMax = -Infinity;
  let vMin = Infinity;
  let vMax = -Infinity;
  let wMin = Infinity;
  let wMax = -Infinity;
  const allPtsForBounds = [...refPts, ...edgePts, face.point];

  for (const p of allPtsForBounds) {
    const rel = sub3(p, anchor);
    const u = dot3(rel, basis.x);
    const v = dot3(rel, basis.y);
    const w = dot3(rel, basis.z);
    if (u < uMin) uMin = u;
    if (u > uMax) uMax = u;
    if (v < vMin) vMin = v;
    if (v > vMax) vMax = v;
    if (w < wMin) wMin = w;
    if (w > wMax) wMax = w;
  }

  if (!Number.isFinite(uMin) || uMax - uMin < 0.5 || vMax - vMin < 0.5) {
    const side = Math.sqrt(Math.max(1, face.area));
    uMin = -side / 2;
    uMax = side / 2;
    vMin = -side / 2;
    vMax = side / 2;
    wMin = -1;
    wMax = 1;
  }

  // Exact 2D outer boundary polygon (from chained loop if available, else convex hull)
  let outerPoly2D: Vec2[] =
    outerLoop3D.length >= 3 ? outerLoop3D.map(proj2) : convexHull2(refPts.map(proj2));
  if (outerPoly2D.length >= 3 && polyArea2(outerPoly2D) < 0) {
    outerPoly2D = outerPoly2D.slice().reverse();
  }
  let holePolys2D: Vec2[][] = holeLoops3D
    .map((lp) => {
      const p2 = lp.map(proj2);
      return polyArea2(p2) < 0 ? p2.slice().reverse() : p2;
    })
    .filter((lp) => lp.length >= 3);

  let surfaceRelief = isPlane ? 0 : Math.max(0, wMax - wMin);
  let reconstructedSeamW: number | null = null;

  // If this flat/planar-swept face has non-circular spline boundary edges (e.g. S-curve sweep),
  // SolidCraft's 3-point `model.edges` (`start, mid, end`) collapses the curve into a coarse chord
  // polygon that misses most of the face. Detect via edge-length vs perimeter / area mismatch and
  // reconstruct the exact 2D boundary via adaptive Marching Squares + parallel binary search.
  if ((isPlane || surfaceRelief <= 0.5) && edges.length > 0) {
    let totalEdgeLen = 0;
    let hasClosedCircleEdge = false;
    for (const e of edges) {
      if (e.length && e.length > 0) totalEdgeLen += e.length;
      if (dist3(e.start, e.end) <= 0.05 && dist3(e.start, e.mid) > 0.1) hasClosedCircleEdge = true;
    }
    let loopPerim3D = 0;
    for (const lp of [outerLoop3D, ...holeLoops3D]) {
      for (let i = 0; i < lp.length; i++) {
        loopPerim3D += dist3(lp[i], lp[(i + 1) % lp.length]);
      }
    }
    const polyAreaEst = Math.abs(polyArea2(outerPoly2D));
    const needsFlatBoundaryTrace =
      (totalEdgeLen > 1 && totalEdgeLen > loopPerim3D * 1.08) ||
      (face.area > 1 && polyAreaEst < face.area * 0.8 && !hasClosedCircleEdge);

    if (needsFlatBoundaryTrace) {
      let wFace = dot3(sub3(face.point, anchor), basis.z);
      if (edgePts.length > 0) {
        let wSum = 0;
        for (const p of edgePts) wSum += dot3(sub3(p, anchor), basis.z);
        wFace = wSum / edgePts.length;
      }
      const traced = reconstructFlatBoundary2D(
        body,
        face,
        isPlane,
        anchor,
        basis,
        wFace,
        edges,
        uMin,
        uMax,
        vMin,
        vMax,
      );
      if (traced && traced.outer.length >= 3) {
        outerPoly2D = traced.outer;
        holePolys2D = traced.holes;
        uMin = Infinity;
        uMax = -Infinity;
        vMin = Infinity;
        vMax = -Infinity;
        for (const [u, v] of outerPoly2D) {
          if (u < uMin) uMin = u;
          if (u > uMax) uMax = u;
          if (v < vMin) vMin = v;
          if (v > vMax) vMax = v;
        }
      }
    }
  } else if (!isPlane && surfaceRelief > 0.5 && edges.length >= 2) {
    // Curved 3D spline face (e.g. swept slot rounded half-tube / convex arch along a planar U/S
    // spline): if boundary edges are strongly curved/under-sampled and base seams lie near a
    // common plane below the arch, snap normal to the exact base-seam plane and trace the true
    // 2D projected silhouette via Marching Squares at `maxSeamW + sliceEps`.
    let totalEdgeLen = 0;
    let hasStronglyCurvedEdge = false;
    for (const e of edges) {
      if (e.length && e.length > 0) {
        totalEdgeLen += e.length;
        const chord = dist3(e.start, e.end);
        if (e.length > 10 && chord > 1 && e.length > chord * 1.18) {
          hasStronglyCurvedEdge = true;
        }
      }
    }
    let loopPerim3D = 0;
    for (const lp of [outerLoop3D, ...holeLoops3D]) {
      for (let i = 0; i < lp.length; i++) {
        loopPerim3D += dist3(lp[i], lp[(i + 1) % lp.length]);
      }
    }
    if (hasStronglyCurvedEdge && totalEdgeLen > loopPerim3D * 1.08) {
      const seamPts: Vec3[] = [];
      const addSeamPt = (p: Vec3) => {
        if (!seamPts.some((q) => dist3(q, p) < 0.25)) seamPts.push(p);
      };
      for (const e of edges) {
        addSeamPt(e.start);
        addSeamPt(e.end);
        const endMid = scale3(add3(e.start, e.end), 0.5);
        // Include edge midpoints that lie along the base seam rather than arching upward
        if (dot3(sub3(e.mid, endMid), basis.z) <= Math.max(0.5, surfaceRelief * 0.25)) {
          addSeamPt(e.mid);
        }
      }
      if (seamPts.length >= 3) {
        let meanP: Vec3 = [0, 0, 0];
        for (const p of seamPts) meanP = add3(meanP, p);
        meanP = scale3(meanP, 1 / seamPts.length);

        let sUU = 0;
        let sUV = 0;
        let sVV = 0;
        let sUW = 0;
        let sVW = 0;
        for (const p of seamPts) {
          const rel = sub3(p, meanP);
          const u = dot3(rel, basis.x);
          const v = dot3(rel, basis.y);
          const w = dot3(rel, basis.z);
          sUU += u * u;
          sUV += u * v;
          sVV += v * v;
          sUW += u * w;
          sVW += v * w;
        }
        const det = sUU * sVV - sUV * sUV;
        if (det > 1e-6) {
          const a1 = (sVV * sUW - sUV * sVW) / det;
          const a2 = (sUU * sVW - sUV * sUW) / det;
          const seamN = norm3(sub3(basis.z, add3(scale3(basis.x, a1), scale3(basis.y, a2))));
          if (seamN && dot3(seamN, basis.z) > 0.85) {
            let maxResid = 0;
            for (const p of seamPts) {
              const r = Math.abs(dot3(sub3(p, meanP), seamN));
              if (r > maxResid) maxResid = r;
            }
            const faceAbove = dot3(sub3(face.point, meanP), seamN);
            if (maxResid <= Math.max(1.0, surfaceRelief * 0.12) && faceAbove >= Math.max(1.5, maxResid + 0.8)) {
              // Re-align basis to exact base-seam normal and recompute bounds
              normal = seamN;
              basis = buildBasisForNormal(normal);
              uMin = Infinity;
              uMax = -Infinity;
              vMin = Infinity;
              vMax = -Infinity;
              wMin = Infinity;
              wMax = -Infinity;
              for (const p of allPtsForBounds) {
                const rel = sub3(p, anchor);
                const u = dot3(rel, basis.x);
                const v = dot3(rel, basis.y);
                const w = dot3(rel, basis.z);
                if (u < uMin) uMin = u;
                if (u > uMax) uMax = u;
                if (v < vMin) vMin = v;
                if (v > vMax) vMax = v;
                if (w < wMin) wMin = w;
                if (w > wMax) wMax = w;
              }
              surfaceRelief = Math.max(0, wMax - wMin);

              let maxSeamW = -Infinity;
              for (const p of seamPts) {
                const w = dot3(sub3(p, anchor), basis.z);
                if (w > maxSeamW) maxSeamW = w;
              }
              const wSlice = maxSeamW + Math.min(0.45, Math.max(0.25, (faceAbove - maxResid) * 0.08));

              let suMin = uMin;
              let suMax = uMax;
              let svMin = vMin;
              let svMax = vMax;
              for (const e of edges) {
                if (!e.length || e.length <= 1e-3) continue;
                const chord = dist3(e.start, e.end);
                if (e.length <= chord * 1.03) continue;
                const bulge = Math.min(
                  e.length * 0.45,
                  0.5 * Math.sqrt(Math.max(0, e.length * e.length - chord * chord)),
                );
                for (const p3 of [e.start, e.mid, e.end]) {
                  const [pu, pv] = proj2(p3);
                  if (pu - bulge < suMin) suMin = pu - bulge;
                  if (pu + bulge > suMax) suMax = pu + bulge;
                  if (pv - bulge < svMin) svMin = pv - bulge;
                  if (pv + bulge > svMax) svMax = pv + bulge;
                }
              }
              suMin -= 2.5;
              suMax += 2.5;
              svMin -= 2.5;
              svMax += 2.5;

              const sliceMask = (pts2: Vec2[]): boolean[] => {
                if (pts2.length === 0) return [];
                const coords = pts2.map(([u, v]) =>
                  add3(anchor, add3(add3(scale3(basis.x, u), scale3(basis.y, v)), scale3(basis.z, wSlice))),
                );
                const res = classifyPoints(body, coords);
                return res.map((r) => r?.class === 'inside' || r?.class === 'on');
              };
              const tracedLoops = traceMaskBoundary2D(sliceMask, suMin, suMax, svMin, svMax, 0.22);
              if (tracedLoops.length > 0) {
                const fp2 = proj2(face.point);
                let chosen = tracedLoops[0];
                for (const lp of tracedLoops) {
                  const ccw = lp.signedArea >= 0 ? lp.poly : lp.poly.slice().reverse();
                  if (pointInPoly2(ccw, fp2)) {
                    chosen = lp;
                    break;
                  }
                }
                const newOuter = chosen.signedArea >= 0 ? chosen.poly : chosen.poly.slice().reverse();
                const newHoles: Vec2[][] = [];
                for (const lp of tracedLoops) {
                  if (lp === chosen || lp.absArea < Math.max(1.5, chosen.absArea * 0.005)) continue;
                  const h = lp.signedArea >= 0 ? lp.poly : lp.poly.slice().reverse();
                  let cx = 0;
                  let cy = 0;
                  for (const v of h) {
                    cx += v[0];
                    cy += v[1];
                  }
                  cx /= h.length;
                  cy /= h.length;
                  if (pointInPoly2(newOuter, [cx, cy])) newHoles.push(h);
                }
                outerPoly2D = newOuter;
                holePolys2D = newHoles;
                reconstructedSeamW = wSlice;
                uMin = Infinity;
                uMax = -Infinity;
                vMin = Infinity;
                vMax = -Infinity;
                for (const [u, v] of outerPoly2D) {
                  if (u < uMin) uMin = u;
                  if (u > uMax) uMax = u;
                  if (v < vMin) vMin = v;
                  if (v > vMax) vMax = v;
                }
              }
            }
          }
        }
      }
    }
  }

  // Detect circular outer boundary (all outerPoly2D vertices at nearly constant radius from center)
  // so the lattice stays concentrically centered instead of shifting off-center by 0.5*pitch.
  let isCircularOuter = false;
  if (isPlane && outerPoly2D.length >= 16) {
    const uC = 0.5 * (uMin + uMax);
    const vC = 0.5 * (vMin + vMax);
    let rMin2 = Infinity;
    let rMax2 = 0;
    for (const p of outerPoly2D) {
      const r = Math.hypot(p[0] - uC, p[1] - vC);
      if (r < rMin2) rMin2 = r;
      if (r > rMax2) rMax2 = r;
    }
    if (rMax2 > 1e-3 && (rMax2 - rMin2) / rMax2 < 0.04) {
      isCircularOuter = true;
    }
  }

  const planeClearance = isPlane ? 0.5 : 2.5;
  const planeOrigin = round3(add3(anchor, scale3(basis.z, wMax + planeClearance)));
  const sweepDist = planeClearance + surfaceRelief;

  const filterCellsFn = (candidates: CellCandidate[], spec: GridSpec, margin: number): CellCandidate[] => {
    const clipped = clipCellsToBoundary(candidates, outerPoly2D, holePolys2D, spec, margin, false);
    if (isPlane) {
      const wPlane = dot3(sub3(face.point, anchor), basis.z);
      const mapPlane = (p: Vec2): Vec3 =>
        add3(anchor, add3(add3(scale3(basis.x, p[0]), scale3(basis.y, p[1])), scale3(basis.z, wPlane)));
      return filterCellsByClassify(body, face.name, clipped, mapPlane, 0);
    }
    // For ruled/lofted/spline faces, the exact chained boundary polygon is already accurate
    // and avoids false negatives on thin twisted walls!
    return clipped;
  };

  // For freeform/spline/loft faces in conformal mode, probe exact local surface height along
  // basis.z via parallel `inspect.classify_points` binary search and group cells into compact
  // height bands. This respects `depth` everywhere (never blowing through the opposite face),
  // works on pinched/high-curvature corners where SMLib/solidcore offset_faces would refuse,
  // and runs ~15x faster than per-cell spline emboss booleans.
  let buildMultiOps: SurfacePlan['buildMultiOps'];
  if (!isPlane && !straightProjection) {
    // Known 3D surface reference points projected into (u, v, w) for IDW initial height estimates
    const surfRefs: Array<{ u: number; v: number; w: number }> = [];
    for (const p of allPtsForBounds) {
      const rel = sub3(p, anchor);
      surfRefs.push({
        u: dot3(rel, basis.x),
        v: dot3(rel, basis.y),
        w: dot3(rel, basis.z),
      });
    }
    if (surfaceRelief <= 0.5) {
      const wFlat = 0.5 * (wMin + wMax);
      for (const [u, v] of outerPoly2D) {
        surfRefs.push({ u, v, w: wFlat });
      }
    } else if (reconstructedSeamW !== null) {
      for (const [u, v] of outerPoly2D) {
        surfRefs.push({ u, v, w: reconstructedSeamW });
      }
    }

    const estimateW = (u: number, v: number): number => {
      let wSum = 0;
      let weightSum = 0;
      for (const r of surfRefs) {
        const d2 = (u - r.u) * (u - r.u) + (v - r.v) * (v - r.v);
        if (d2 < 1e-6) return r.w;
        const wt = 1 / d2;
        wSum += wt * r.w;
        weightSum += wt;
      }
      return weightSum > 0 ? wSum / weightSum : 0.5 * (wMin + wMax);
    };

    const pointAt = (u: number, v: number, w: number): Vec3 =>
      add3(anchor, add3(add3(scale3(basis.x, u), scale3(basis.y, v)), scale3(basis.z, w)));

    buildMultiOps = (spec, depth, margin, maxCells, mode = 'cut', maxBandsCap = 14) => {
      const domain: Domain2D = { uMin, uMax, vMin, vMax };
      const candidates = generateCells(domain, spec, margin);
      let kept = filterCellsFn(candidates, spec, margin);
      if (kept.length === 0) return [];

      if (kept.length > maxCells) {
        const uMid = 0.5 * (uMin + uMax);
        const vMid = 0.5 * (vMin + vMax);
        kept = kept
          .slice()
          .sort(
            (a, b) =>
              Math.hypot(a.center[0] - uMid, a.center[1] - vMid) -
              Math.hypot(b.center[0] - uMid, b.center[1] - vMid),
          )
          .slice(0, maxCells);
      }

      const wTop = wMax + 0.5;
      const wBot = wMin - 0.5;
      const spanW = Math.max(0.5, wTop - wBot);

      // Step 1: Coarse downward scan (budgeted to <= 2 classify_points calls = 512 points)
      // plus IDW-guided probes so even thin curved shells get bracketed cleanly.
      const maxPerCell = Math.max(4, Math.min(7, Math.floor(512 / Math.max(1, kept.length))));
      const gridLevels = Math.max(3, maxPerCell - 2);
      const cellSampleW: number[][] = [];
      const coarseCoords: Vec3[] = [];
      const coarseRanges: Array<{ start: number; count: number }> = [];

      for (let i = 0; i < kept.length; i++) {
        const [u, v] = kept[i].center;
        const wEst = clamp(estimateW(u, v), wBot, wTop);
        const ws: number[] = [];
        for (let k = 0; k < gridLevels; k++) {
          ws.push(wTop - (spanW * k) / Math.max(1, gridLevels - 1));
        }
        ws.push(clamp(wEst - 0.2, wBot, wTop));
        ws.push(clamp(wEst - 0.9, wBot, wTop));
        // Sort descending (highest w = outermost first) and deduplicate close heights
        ws.sort((a, b) => b - a);
        const uniqueW: number[] = [];
        for (const w of ws) {
          if (uniqueW.length === 0 || uniqueW[uniqueW.length - 1] - w > 0.05) {
            uniqueW.push(w);
          }
        }
        const start = coarseCoords.length;
        for (const w of uniqueW) {
          coarseCoords.push(pointAt(u, v, w));
        }
        cellSampleW.push(uniqueW);
        coarseRanges.push({ start, count: uniqueW.length });
      }

      const coarseRes = classifyPoints(body, coarseCoords);

      interface ProbedCell {
        cell: CellCandidate;
        lo: number;
        hi: number;
        topInside?: boolean;
        wCenter: number;
        gradU: number;
        gradV: number;
        wLow: number;
        wHigh: number;
        wFloor: number;
        wRaisedTop: number;
        wRaisedBase: number;
      }

      const initUpStep = Math.max(2.0, spanW * 0.25);
      const probed: ProbedCell[] = [];
      for (let i = 0; i < kept.length; i++) {
        const ws = cellSampleW[i];
        const { start, count } = coarseRanges[i];
        let hitIdx = -1;
        for (let k = 0; k < count; k++) {
          const cls = coarseRes[start + k]?.class;
          if (cls === 'inside' || cls === 'on') {
            hitIdx = k;
            break;
          }
        }
        if (hitIdx < 0) continue; // Cell center missed solid (e.g., outside curved trim)
        const lo = ws[hitIdx];
        const topInside = hitIdx === 0;
        const hi = topInside ? ws[0] + initUpStep : ws[hitIdx - 1];
        probed.push({
          cell: kept[i],
          lo,
          hi,
          topInside,
          wCenter: 0.5 * (lo + hi),
          gradU: 0,
          gradV: 0,
          wLow: lo,
          wHigh: hi,
          wFloor: lo - depth,
          wRaisedTop: hi + depth,
          wRaisedBase: lo - 1.5,
        });
      }

      // Fallback if coarse scan missed everything (very thin shell): use IDW estimates directly
      if (probed.length === 0) {
        for (const cell of kept) {
          const wEst = clamp(estimateW(cell.center[0], cell.center[1]), wMin, wMax);
          probed.push({
            cell,
            lo: wEst,
            hi: wEst,
            wCenter: wEst,
            gradU: 0,
            gradV: 0,
            wLow: wEst,
            wHigh: wEst,
            wFloor: wEst - depth,
            wRaisedTop: wEst + depth,
            wRaisedBase: wEst - 1.5,
          });
        }
      } else {
        // Step 1b: If any cells were already `inside` at `wTop` (e.g. convex dome, pillow, or
        // curved swept tube bulging above its boundary edges), march `hi` upward exponentially
        // in parallel batches until every bracket clears the true outer surface.
        let hadUpwardBulge = false;
        let stepUp = initUpStep * 2;
        for (let upIter = 0; upIter < 5; upIter++) {
          const needUp: ProbedCell[] = [];
          const upCoords: Vec3[] = [];
          for (const pc of probed) {
            if (pc.topInside) {
              needUp.push(pc);
              upCoords.push(pointAt(pc.cell.center[0], pc.cell.center[1], pc.hi));
            }
          }
          if (needUp.length === 0) break;
          hadUpwardBulge = true;
          const upRes = classifyPoints(body, upCoords);
          for (let i = 0; i < needUp.length; i++) {
            const cls = upRes[i]?.class;
            if (cls === 'inside' || cls === 'on') {
              needUp[i].lo = needUp[i].hi;
              needUp[i].hi += stepUp;
            } else {
              needUp[i].topInside = false;
            }
          }
          stepUp *= 2;
        }

        // Step 2: 5-6 iterations of parallel binary search (<= 6 host calls for up to 256 cells)
        const binIters = hadUpwardBulge ? 6 : 5;
        for (let iter = 0; iter < binIters; iter++) {
          const midCoords: Vec3[] = [];
          for (const pc of probed) {
            const m = 0.5 * (pc.lo + pc.hi);
            midCoords.push(pointAt(pc.cell.center[0], pc.cell.center[1], m));
          }
          const midRes = classifyPoints(body, midCoords);
          for (let i = 0; i < probed.length; i++) {
            const pc = probed[i];
            const m = 0.5 * (pc.lo + pc.hi);
            const cls = midRes[i]?.class;
            if (cls === 'inside' || cls === 'on') {
              pc.lo = m;
            } else {
              pc.hi = m;
            }
          }
        }
        for (const pc of probed) {
          pc.wCenter = 0.5 * (pc.lo + pc.hi);
        }
      }

      // Update effective height bounds to include measured interior dome/tube bulges
      let wMinEff = wMin;
      let wMaxEff = wMax;
      for (const pc of probed) {
        if (pc.wCenter < wMinEff) wMinEff = pc.wCenter;
        if (pc.wCenter > wMaxEff) wMaxEff = pc.wCenter;
      }
      wMinEff -= 1.5;
      wMaxEff += 1.5;

      // Step 3: Fit local surface gradient (dw/du, dw/dv) at each cell from neighboring probed
      // cells + boundary reference points (zero extra host calls) to compute cell-local wLow/wHigh.
      const allMeasured: Array<{ u: number; v: number; w: number }> = [
        ...surfRefs,
        ...probed.map((pc) => ({ u: pc.cell.center[0], v: pc.cell.center[1], w: pc.wCenter })),
      ];

      for (const pc of probed) {
        const [u0, v0] = pc.cell.center;
        const w0 = pc.wCenter;

        // Weighted least-squares slope: minimize sum wt * (b*du + c*dv - dw)^2
        let sUU = 0;
        let sUV = 0;
        let sVV = 0;
        let sUW = 0;
        let sVW = 0;
        const radiusSq = Math.pow(Math.max(spec.size + spec.web, 4) * 2.5, 2);

        for (const ref of allMeasured) {
          const du = ref.u - u0;
          const dv = ref.v - v0;
          const d2 = du * du + dv * dv;
          if (d2 < 1e-4 || d2 > radiusSq) continue;
          const wt = 1 / (d2 + 1.0);
          const dw = ref.w - w0;
          sUU += wt * du * du;
          sUV += wt * du * dv;
          sVV += wt * dv * dv;
          sUW += wt * du * dw;
          sVW += wt * dv * dw;
        }

        let b = 0;
        let c = 0;
        const det = sUU * sVV - sUV * sUV;
        if (det > 1e-8) {
          b = (sVV * sUW - sUV * sVW) / det;
          c = (sUU * sVW - sUV * sUW) / det;
          // Clamp extreme gradients to avoid overshoot near sharp corners while still
          // accurately following steep curved flanks (~65 deg)
          const gLen = Math.hypot(b, c);
          if (gLen > 2.2) {
            b = (b / gLen) * 2.2;
            c = (c / gLen) * 2.2;
          }
        }
        pc.gradU = b;
        pc.gradV = c;

        let wLow = w0;
        let wHigh = w0;
        for (const cp of pc.cell.checkPoints) {
          const wp = clamp(w0 + b * (cp[0] - u0) + c * (cp[1] - v0), wMinEff, wMaxEff);
          if (wp < wLow) wLow = wp;
          if (wp > wHigh) wHigh = wp;
        }
        pc.wLow = wLow;
        pc.wHigh = wHigh;

        // Cut floor: exact `depth` at cell center, only extending slightly past `wLow` when a
        // steep cell would otherwise leave its low corner uncut.
        const minTipCut = Math.min(depth * 0.25, 0.2);
        pc.wFloor = Math.min(w0 - depth, wLow - minTipCut);
        pc.wRaisedTop = Math.max(w0 + depth, wHigh + minTipCut);
        pc.wRaisedBase = wLow - Math.max(1.2, Math.min(2.5, depth));
      }

      // Step 3b: Verify every cell's full perimeter stays cleanly inside the target face and solid
      // (catches finite adjacent-cap grazing/piercing, overhangs above surface, curved-edge
      // overhang, and partial knife-edge breakthroughs that trigger SMLib boolean failures).
      let capDropped = 0;
      let cornerDropped = 0;
      let aboveDrop = 0;
      let missDrop = 0;
      let thruDrop = 0;
      if (probed.length > 0) {
        // Adjacent finite planar faces (e.g. loft end caps like XZ / YZ planes) that cuts must
        // not cross or graze. We check against each cap's FINITE 2D polygon/bounds (not its
        // infinite half-space!) so curved faces wrapping past a cap's infinite plane stay covered.
        interface AdjCap {
          pt: Vec3;
          n: Vec3;
          fx: Vec3;
          fy: Vec3;
          uMin: number;
          uMax: number;
          vMin: number;
          vMax: number;
          poly: Vec2[] | null;
          isHalfSpace: boolean;
        }
        const adjCaps: AdjCap[] = [];
        const adjFaceNames = new Set<string>();
        for (const e of edges) {
          if (!e.name) continue;
          for (const part of edgeFaceNames(e.name)) {
            if (part !== face.name) adjFaceNames.add(part);
          }
        }
        for (const f of allFaces) {
          if (f.name === face.name || !f.plane_normal || !adjFaceNames.has(f.name)) continue;
          const n = norm3(f.plane_normal);
          if (!n) continue;
          const fEdges = allEdges.filter((e) => e.name && edgeFaceNames(e.name).includes(f.name));
          const fPts = edgeSamplePoints(fEdges);
          if (fPts.length < 3) continue;

          const fb = orthoBasis(n);
          let fuMin = Infinity;
          let fuMax = -Infinity;
          let fvMin = Infinity;
          let fvMax = -Infinity;
          for (const p of fPts) {
            const rel = sub3(p, f.point);
            const fu = dot3(rel, fb.x);
            const fv = dot3(rel, fb.y);
            if (fu < fuMin) fuMin = fu;
            if (fu > fuMax) fuMax = fu;
            if (fv < fvMin) fvMin = fv;
            if (fv > fvMax) fvMax = fv;
          }

          let poly: Vec2[] | null = null;
          const fLoops = chainEdgeLoops3D(fEdges, n);
          if (fLoops.length > 0) {
            let bestLoop = fLoops[0];
            for (let li = 1; li < fLoops.length; li++) {
              if (fLoops[li].length > bestLoop.length) bestLoop = fLoops[li];
            }
            if (bestLoop.length >= 3) {
              poly = bestLoop.map((p) => {
                const rel = sub3(p, f.point);
                return [dot3(rel, fb.x), dot3(rel, fb.y)] as Vec2;
              });
            }
          }

          let maxRefD = -Infinity;
          let minRefD = Infinity;
          for (const p of refPts) {
            const d = dot3(sub3(p, f.point), n);
            if (d > maxRefD) maxRefD = d;
            if (d < minRefD) minRefD = d;
          }
          const isHalfSpace = maxRefD <= 0.25 && minRefD < -0.5;

          adjCaps.push({
            pt: f.point,
            n,
            fx: fb.x,
            fy: fb.y,
            uMin: fuMin,
            uMax: fuMax,
            vMin: fvMin,
            vMax: fvMax,
            poly,
            isHalfSpace,
          });
        }

        const capClear = Math.max(0.45, Math.min(margin * 0.45, 0.85));
        const bandBotSlack = mode === 'cut' ? Math.min(0.8, depth * 0.35) : 0;
        const planeSafe: ProbedCell[] = [];
        for (const pc of probed) {
          let ok = true;
          if (adjCaps.length > 0) {
            const [u0, v0] = pc.cell.center;
            const ptsToCheck = [pc.cell.center, ...pc.cell.checkPoints];
            for (const ap of adjCaps) {
              for (const p2 of ptsToCheck) {
                const wCorner = clamp(
                  pc.wCenter + pc.gradU * (p2[0] - u0) + pc.gradV * (p2[1] - v0),
                  wMinEff,
                  wMaxEff,
                );
                const pTop = pointAt(p2[0], p2[1], wCorner);
                const pBot = pointAt(
                  p2[0],
                  p2[1],
                  mode === 'cut' ? pc.wFloor - bandBotSlack : pc.wRaisedBase,
                );
                const dTop = dot3(sub3(pTop, ap.pt), ap.n);
                const dBot = dot3(sub3(pBot, ap.pt), ap.n);
                const touchesPlane = ap.isHalfSpace
                  ? dTop > -capClear || dBot > -capClear
                  : Math.min(dTop, dBot) < capClear && Math.max(dTop, dBot) > -capClear;
                if (!touchesPlane) continue;

                // Find point on [pTop, pBot] closest to the cap plane and test against cap's FINITE area
                let pHit: Vec3;
                if ((dTop >= 0 && dBot <= 0) || (dTop <= 0 && dBot >= 0)) {
                  const denom = dTop - dBot;
                  const t = Math.abs(denom) > 1e-9 ? clamp(dTop / denom, 0, 1) : 0.5;
                  pHit = add3(pTop, scale3(sub3(pBot, pTop), t));
                } else {
                  pHit = Math.abs(dTop) <= Math.abs(dBot) ? pTop : pBot;
                }
                const relHit = sub3(pHit, ap.pt);
                const hu = dot3(relHit, ap.fx);
                const hv = dot3(relHit, ap.fy);
                if (
                  hu < ap.uMin - capClear ||
                  hu > ap.uMax + capClear ||
                  hv < ap.vMin - capClear ||
                  hv > ap.vMax + capClear
                ) {
                  continue;
                }
                if (ap.poly) {
                  const insideOrNear =
                    pointInPoly2(ap.poly, [hu, hv]) || distToPolyEdges2(ap.poly, [hu, hv]) <= capClear;
                  if (!insideOrNear) continue;
                }
                ok = false;
                break;
              }
              if (!ok) break;
            }
          }
          if (ok) planeSafe.push(pc);
        }
        capDropped = probed.length - planeSafe.length;
        if (planeSafe.length > 0) {
          probed.length = 0;
          probed.push(...planeSafe);
        }

        // Batched corner-local classifyPoints check:
        // 1) above surface (`max(wHigh, wCorner) + 1.2`): must not be inside (overhang collision)
        // 2) corner entry (`wCorner - entryDepth`) & cut floor (`wFloor - 0.25`):
        //    - at least one must be inside/on (allows steep convex sag while rejecting edge overhang)
        //    - reject partial wedge breakthroughs where some corners enter & exit back wall while
        //      other corners of the same cell stay inside at the cut floor.
        if (probed.length > 0 && probed.length <= 160) {
          const entryDepth = Math.max(0.5, Math.min(depth * 0.35, 0.8));
          const deepFloorMin = Math.max(depth, 1.5);
          const checkCoords: Vec3[] = [];
          const checkSpans: Array<{ start: number; count: number }> = [];
          const stride = mode === 'cut' ? 3 : 2;
          const maxCorners = probed.length <= 42 ? 6 : probed.length <= 80 ? 4 : 3;
          for (const pc of probed) {
            const [u0, v0] = pc.cell.center;
            const cp = pc.cell.checkPoints;
            const take = Math.min(cp.length, maxCorners);
            const start = checkCoords.length;
            for (let k = 0; k < take; k++) {
              const p = cp[Math.floor((k * cp.length) / take)];
              const wCorner = clamp(
                pc.wCenter + pc.gradU * (p[0] - u0) + pc.gradV * (p[1] - v0),
                wMinEff,
                wMaxEff,
              );
              const abovePad = surfaceRelief > 5 ? 2.0 : 1.2;
              checkCoords.push(pointAt(p[0], p[1], Math.max(pc.wHigh, wCorner) + abovePad));
              checkCoords.push(pointAt(p[0], p[1], wCorner - entryDepth));
              if (mode === 'cut') {
                const wDeep = Math.min(pc.wFloor - 0.25, wCorner - deepFloorMin);
                checkCoords.push(pointAt(p[0], p[1], wDeep));
              }
            }
            checkSpans.push({ start, count: take });
          }
          const checkCls = classifyPoints(body, checkCoords);
          const safeProbed: ProbedCell[] = [];
          interface MissedCellEntry {
            pc: ProbedCell;
            missedCorners: Array<{ p: Vec2; wDeep: number }>;
          }
          const missedCandidates: MissedCellEntry[] = [];
          for (let i = 0; i < probed.length; i++) {
            const pc = probed[i];
            const [u0, v0] = pc.cell.center;
            const cp = pc.cell.checkPoints;
            const { start, count } = checkSpans[i];
            let allAboveOut = true;
            let allCornerHit = true;
            let floorInCount = 0;
            let floorExitedCount = 0;
            const missedCorners: Array<{ p: Vec2; wDeep: number }> = [];
            for (let k = 0; k < count; k++) {
              const base = start + k * stride;
              const aboveCls = checkCls[base]?.class;
              const entryCls = checkCls[base + 1]?.class;
              if (aboveCls === 'inside') allAboveOut = false;
              const entryIn = entryCls === 'inside' || entryCls === 'on';
              const floorIn =
                mode === 'cut'
                  ? checkCls[base + 2]?.class === 'inside' || checkCls[base + 2]?.class === 'on'
                  : entryIn;
              if (!entryIn && !floorIn) {
                allCornerHit = false;
                const p = cp[Math.floor((k * cp.length) / count)];
                const wCorner = clamp(
                  pc.wCenter + pc.gradU * (p[0] - u0) + pc.gradV * (p[1] - v0),
                  wMinEff,
                  wMaxEff,
                );
                const wDeep =
                  mode === 'cut'
                    ? Math.min(pc.wFloor - 0.25, wCorner - deepFloorMin)
                    : wCorner - entryDepth;
                missedCorners.push({ p, wDeep });
              }
              if (mode === 'cut') {
                if (floorIn) floorInCount++;
                else if (entryIn) floorExitedCount++;
              }
            }
            const partialBreakthrough = mode === 'cut' && floorInCount > 0 && floorExitedCount > 0;
            if (allAboveOut && allCornerHit && !partialBreakthrough) {
              safeProbed.push(pc);
            } else if (!allAboveOut) {
              aboveDrop++;
            } else if (partialBreakthrough) {
              thruDrop++;
            } else if (surfaceRelief > 3.0 && missedCorners.length > 0 && missedCandidates.length < 40) {
              missedCandidates.push({ pc, missedCorners });
            } else {
              missDrop++;
            }
          }

          // Steep convex-arch recovery (1 batched call): on plunging arches (e.g. 180-deg swept
          // half-tubes), linear slope estimates at cell centers can sit 1.5-3.5mm above the true
          // downhill corner surface. Probe missed corners lower down to distinguish valid steep
          // arch cells from genuine empty-air edge overhangs, and lower their cut floor to match.
          if (missedCandidates.length > 0) {
            const recCoords: Vec3[] = [];
            const recSpans: Array<{ start: number; levels: number[][] }> = [];
            for (const entry of missedCandidates) {
              const start = recCoords.length;
              const levels: number[][] = [];
              for (const mc of entry.missedCorners) {
                const ws = [
                  mc.wDeep - 1.5,
                  mc.wDeep - 3.5,
                  Math.min(mc.wDeep - 6.0, wMinEff + 1.5),
                ];
                levels.push(ws);
                for (const w of ws) recCoords.push(pointAt(mc.p[0], mc.p[1], w));
              }
              recSpans.push({ start, levels });
            }
            const recCls = classifyPoints(body, recCoords);
            const minTipCut = Math.min(depth * 0.25, 0.2);
            for (let i = 0; i < missedCandidates.length; i++) {
              const { pc } = missedCandidates[i];
              const { start, levels } = recSpans[i];
              let allRecovered = true;
              let lowestHit = pc.wLow;
              for (let cIdx = 0; cIdx < levels.length; cIdx++) {
                let hitW: number | null = null;
                for (let li = 0; li < levels[cIdx].length; li++) {
                  const cls = recCls[start + cIdx * 3 + li]?.class;
                  if (cls === 'inside' || cls === 'on') {
                    hitW = levels[cIdx][li];
                    break;
                  }
                }
                if (hitW === null) {
                  allRecovered = false;
                  break;
                }
                if (hitW < lowestHit) lowestHit = hitW;
              }
              if (allRecovered) {
                pc.wLow = Math.min(pc.wLow, lowestHit);
                pc.wFloor = Math.min(
                  pc.wFloor,
                  Math.max(pc.wCenter - depth - 3.0, lowestHit - minTipCut),
                );
                pc.wRaisedBase = Math.min(pc.wRaisedBase, lowestHit - 1.2);
                safeProbed.push(pc);
              } else {
                missDrop++;
              }
            }
          }
          cornerDropped = probed.length - safeProbed.length;
          if (safeProbed.length > 0) {
            probed.length = 0;
            probed.push(...safeProbed);
          }
        }
      }

      // Step 4: Group cells into compact height bands so every cell cuts/raises to its own
      // local surface height while keeping total sketches/extrudes small and fast.
      const bandKey = (pc: ProbedCell) => (mode === 'raised' ? pc.wRaisedTop : pc.wFloor);
      probed.sort((a, b) => bandKey(a) - bandKey(b));

      const minKey = bandKey(probed[0]);
      const maxKey = bandKey(probed[probed.length - 1]);
      const keySpan = maxKey - minKey;
      const bandHi = clamp(maxBandsCap, 4, 14);
      const maxBands = clamp(Math.floor((150 - probed.length) / 5), 4, bandHi);
      const baseTol = Math.max(0.25, Math.min(0.8, depth * 0.25));
      const bandTol = keySpan > baseTol * maxBands ? keySpan / maxBands + 1e-6 : baseTol;

      const bands: ProbedCell[][] = [];
      let curBand: ProbedCell[] = [probed[0]];
      let curMin = bandKey(probed[0]);
      for (let i = 1; i < probed.length; i++) {
        const k = bandKey(probed[i]);
        if (k - curMin <= bandTol || bands.length + 1 >= maxBands) {
          curBand.push(probed[i]);
        } else {
          bands.push(curBand);
          curBand = [probed[i]];
          curMin = k;
        }
      }
      bands.push(curBand);

      const ops: RingOp[] = [];
      const cutClearance = surfaceRelief > 5 ? 2.0 : 1.5;
      const minBandTipCut = Math.min(depth * 0.25, 0.2);
      for (const band of bands) {
        let bandHigh = -Infinity;
        let bandLowMin = Infinity;
        let floorSum = 0;
        let raisedTopSum = 0;
        let bandRaisedBase = Infinity;
        for (const pc of band) {
          if (pc.wHigh > bandHigh) bandHigh = pc.wHigh;
          if (pc.wLow < bandLowMin) bandLowMin = pc.wLow;
          floorSum += pc.wFloor;
          raisedTopSum += pc.wRaisedTop;
          if (pc.wRaisedBase < bandRaisedBase) bandRaisedBase = pc.wRaisedBase;
        }

        // Use band-average floor/top (bounded by lowest/highest cell corners) so upper cells
        // in a band don't overshoot `depth` by a full `bandTol` on thin acute edges.
        const bandFloor = Math.min(floorSum / band.length, bandLowMin - minBandTipCut);
        const bandRaisedTop = Math.max(raisedTopSum / band.length, bandHigh + minBandTipCut);

        const planeW = Math.max(bandHigh + cutClearance, bandRaisedTop + 1.0);
        const bandOrigin = round3(add3(anchor, scale3(basis.z, planeW)));
        ops.push({
          plane: {
            origin: bandOrigin,
            x_dir: round3(basis.x),
            y_dir: round3(basis.y),
          },
          cells: band.map((pc) => pc.cell),
          cutDistance: Math.max(0.2, planeW - bandFloor),
          raisedStartOffset: Math.max(0.2, planeW - bandRaisedTop),
          raisedDistance: Math.max(0.2, bandRaisedTop - bandRaisedBase),
        });
      }

      logInfo(
        `${face.surface_type} ${face.name}: ${(uMax - uMin).toFixed(1)}x${(vMax - vMin).toFixed(1)}mm, r=${surfaceRelief.toFixed(1)}mm, v=${outerPoly2D.length}, kept=${kept.length}->${probed.length} (cap=${capDropped},c=${cornerDropped}[a=${aboveDrop},m=${missDrop},t=${thruDrop}]), ${ops.length} bands`,
      );

      return ops;
    };
  }

  if (!buildMultiOps) {
    logInfo(
      `${face.surface_type} face ${face.name}: span ${(uMax - uMin).toFixed(1)}x${(vMax - vMin).toFixed(1)}mm, relief ${(wMax - wMin).toFixed(1)}mm, verts=${outerPoly2D.length}`,
    );
  }

  return {
    body,
    face,
    facePickPoint: round3(pickPoint),
    kind: isPlane ? 'plane' : 'freeform',
    plane: {
      origin: planeOrigin,
      x_dir: round3(basis.x),
      y_dir: round3(basis.y),
    },
    domain: { uMin, uMax, vMin, vMax },
    wrapWidth: null,
    centerOrigin: isCircularOuter,
    buildMultiOps,
    extrudeSweepDistance: sweepDist,
    planeClearance,
    surfaceRelief,
    filterCells: filterCellsFn,
  };
}

/**
 * Detect and plan a 360-deg closed non-coaxial / tilted tubular loft or sweep surface
 * (e.g. a loft between two circles on 45-deg tilted planes, or two shifted/skewed closed planar loops).
 * Partitions the circumference into local tangent-plane sectors that follow the exact tilted end rims
 * and never cut into the end cap planes.
 */
function tryAnalyzeTubularLoft(
  body: string,
  face: ModelFace,
  pickPoint: Vec3,
  edges: ModelEdge[],
  allFaces: ModelFace[],
): SurfacePlan | null {
  if (edges.length < 2) return null;

  const faceByName = new Map<string, ModelFace>();
  for (const f of allFaces) faceByName.set(f.name, f);

  interface TubeRim {
    center: Vec3;
    normal: Vec3;
    rAvg: number;
    rMin: number;
    rMax: number;
    capFace: string | null;
    edgeSet: Set<ModelEdge>;
    isCircle: boolean;
    circleRadius: number;
    loopPts: Vec3[];
  }

  const rims: TubeRim[] = [];
  const usedEdges = new Set<ModelEdge>();

  // 1. Detect single-edge closed circular rims (most common for circle-to-circle lofts)
  for (const e of edges) {
    if (dist3(e.start, e.end) <= 0.05 && dist3(e.start, e.mid) > 0.1) {
      const center = scale3(add3(e.start, e.mid), 0.5);
      const radius = 0.5 * dist3(e.start, e.mid);
      if (e.length > 0 && Math.abs(e.length - TAU * radius) > Math.max(0.6, 0.12 * e.length)) {
        continue;
      }
      let adjNormal: Vec3 | null = null;
      let capFace: string | null = null;
      if (e.name) {
        for (const part of edgeFaceNames(e.name)) {
          if (part === face.name) continue;
          const adj = faceByName.get(part);
          if (!adj) continue;
          if (adj.plane_normal) {
            adjNormal = norm3(adj.plane_normal);
            capFace = adj.name;
            break;
          }
          const ax = adj.cylinder?.axis ?? adj.cone?.axis ?? adj.torus?.axis;
          if (ax) {
            adjNormal = norm3(ax);
            capFace = adj.name;
            break;
          }
        }
      }
      if (!adjNormal) continue;
      usedEdges.add(e);
      rims.push({
        center,
        normal: adjNormal,
        rAvg: radius,
        rMin: radius,
        rMax: radius,
        capFace,
        edgeSet: new Set([e]),
        isCircle: true,
        circleRadius: radius,
        loopPts: [],
      });
    }
  }

  // 2. Also detect closed multi-edge planar end loops (e.g. split arcs, ellipses, rounded rects on tilted planes)
  if (rims.length < 2) {
    const byAdjPlane = new Map<string, ModelEdge[]>();
    for (const e of edges) {
      if (usedEdges.has(e) || !e.name) continue;
      for (const part of edgeFaceNames(e.name)) {
        if (part === face.name) continue;
        const adj = faceByName.get(part);
        if (adj && adj.surface_type === 'plane' && adj.plane_normal) {
          const list = byAdjPlane.get(adj.name);
          if (list) list.push(e);
          else byAdjPlane.set(adj.name, [e]);
          break;
        }
      }
    }
    for (const [capName, grp] of byAdjPlane.entries()) {
      const adj = faceByName.get(capName)!;
      const nPlane = norm3(adj.plane_normal!);
      if (!nPlane) continue;
      const loops = chainEdgeLoops3D(grp, nPlane);
      for (const lp of loops) {
        if (lp.length < 3) continue;
        // Verify loop is truly closed (last-to-first segment is reasonable)
        let avgStep = 0;
        for (let i = 0; i < lp.length - 1; i++) avgStep += dist3(lp[i], lp[i + 1]);
        avgStep /= Math.max(1, lp.length - 1);
        const closeGap = dist3(lp[0], lp[lp.length - 1]);
        if (closeGap > Math.max(1.0, avgStep * 4.0) && grp.length > 1) {
          // Check endpoint degrees to make sure the chained edges actually form a closed loop
          let openEnds = 0;
          for (const ge of grp) {
            let ds = 0;
            let de = 0;
            for (const oe of grp) {
              if (oe === ge) continue;
              if (dist3(ge.start, oe.start) <= 0.08 || dist3(ge.start, oe.end) <= 0.08) ds++;
              if (dist3(ge.end, oe.start) <= 0.08 || dist3(ge.end, oe.end) <= 0.08) de++;
            }
            if (ds === 0) openEnds++;
            if (de === 0) openEnds++;
          }
          if (openEnds > 0) continue;
        }
        let cx = 0;
        let cy = 0;
        let cz = 0;
        for (const p of lp) {
          cx += p[0];
          cy += p[1];
          cz += p[2];
        }
        const center: Vec3 = [cx / lp.length, cy / lp.length, cz / lp.length];
        let rSum = 0;
        let rMin = Infinity;
        let rMax = 0;
        for (const p of lp) {
          const r = dist3(p, center);
          rSum += r;
          if (r < rMin) rMin = r;
          if (r > rMax) rMax = r;
        }
        if (rMax < 0.5) continue;
        for (const ge of grp) usedEdges.add(ge);
        rims.push({
          center,
          normal: nPlane,
          rAvg: rSum / lp.length,
          rMin,
          rMax,
          capFace: capName,
          edgeSet: new Set(grp),
          isCircle: false,
          circleRadius: 0,
          loopPts: lp,
        });
      }
    }
  }

  // Must have exactly 2 separated closed end rims and NO open side-wall boundary edges to other faces
  if (rims.length !== 2) return null;
  for (const e of edges) {
    if (usedEdges.has(e)) continue;
    // Allow internal self-seam edges of this face, reject edges bordering other side faces
    if (e.name) {
      const others = edgeFaceNames(e.name).filter((part) => part !== face.name);
      if (others.length > 0) return null;
    }
  }

  const rim0 = rims[0];
  const rim1 = rims[1];
  const spineVec = sub3(rim1.center, rim0.center);
  const spineLen = len3(spineVec);
  if (spineLen < 0.5) return null;
  const spineDir = norm3(spineVec)!;

  // Orient both rim normals along spineDir (pointing from rim0 toward rim1)
  const n0 = dot3(rim0.normal, spineDir) >= 0 ? rim0.normal : scale3(rim0.normal, -1);
  const n1 = dot3(rim1.normal, spineDir) >= 0 ? rim1.normal : scale3(rim1.normal, -1);
  // Reject two coplanar concentric circles (those belong to planar/annular faces, never tubes)
  if (Math.abs(dot3(n0, n1)) > 0.999 && Math.abs(dot3(spineVec, n0)) < 0.25) return null;

  // Twist-free angular frame on both rims using the plane-intersection hinge when tilted
  const hinge = norm3(cross3(n0, n1));
  const u0 = hinge ?? orthoBasis(n0).x;
  const u1 = hinge ?? orthoBasis(n1).x;
  const v0 = norm3(cross3(n0, u0))!;
  let v1 = norm3(cross3(n1, u1))!;
  if (dot3(v0, v1) < 0) v1 = scale3(v1, -1);

  const makeRimSampler = (rim: TubeRim, uAxis: Vec3, vAxis: Vec3): ((theta: number) => Vec3) => {
    if (rim.isCircle) {
      const r = rim.circleRadius;
      return (theta: number): Vec3 =>
        add3(
          rim.center,
          add3(scale3(uAxis, r * Math.cos(theta)), scale3(vAxis, r * Math.sin(theta))),
        );
    }
    // Pre-project polygon loop into rim's (uAxis, vAxis) 2D coordinates for ray intersection
    const pts2: Vec2[] = rim.loopPts.map((p) => {
      const rel = sub3(p, rim.center);
      return [dot3(rel, uAxis), dot3(rel, vAxis)];
    });
    return (theta: number): Vec3 => {
      const dx = Math.cos(theta);
      const dy = Math.sin(theta);
      let bestT = rim.rAvg;
      let found = false;
      for (let i = 0; i < pts2.length; i++) {
        const a = pts2[i];
        const b = pts2[(i + 1) % pts2.length];
        const ex = b[0] - a[0];
        const ey = b[1] - a[1];
        const denom = dx * ey - dy * ex;
        if (Math.abs(denom) < 1e-10) continue;
        const tRay = (a[0] * ey - a[1] * ex) / denom;
        const sSeg = (a[0] * dy - a[1] * dx) / denom;
        if (tRay > 1e-4 && sSeg >= -1e-4 && sSeg <= 1 + 1e-4) {
          if (!found || tRay < bestT) {
            bestT = tRay;
            found = true;
          }
        }
      }
      return add3(rim.center, add3(scale3(uAxis, bestT * dx), scale3(vAxis, bestT * dy)));
    };
  };

  const sampleR0 = makeRimSampler(rim0, u0, v0);
  const sampleR1 = makeRimSampler(rim1, u1, v1);

  const rAvg = 0.5 * (rim0.rAvg + rim1.rAvg);
  const rMaxAll = Math.max(rim0.rMax, rim1.rMax);
  const rMinAll = Math.max(0.5, Math.min(rim0.rMin, rim1.rMin));

  // Verify convex (outer wall) vs concave (inner bore) using 8 radial probes in 1 classifyPoints call
  const probeCoords: Vec3[] = [];
  const probeEps = Math.max(0.35, Math.min(2.0, rMinAll * 0.15));
  const cMid = scale3(add3(rim0.center, rim1.center), 0.5);
  for (let k = 0; k < 8; k++) {
    const th = (k * TAU) / 8;
    const p0 = sampleR0(th);
    const p1 = sampleR1(th);
    const pm = scale3(add3(p0, p1), 0.5);
    const gDir = norm3(sub3(p1, p0)) ?? spineDir;
    const pA = sampleR0(th - 0.1);
    const pB = sampleR0(th + 0.1);
    const tRaw = sub3(pB, pA);
    const tDir = norm3(sub3(tRaw, scale3(gDir, dot3(tRaw, gDir)))) ?? u0;
    let nOut = norm3(cross3(tDir, gDir)) ?? norm3(sub3(pm, cMid)) ?? [1, 0, 0];
    if (dot3(nOut, sub3(pm, cMid)) < 0) nOut = scale3(nOut, -1);
    probeCoords.push(add3(pm, scale3(nOut, probeEps)));
    probeCoords.push(add3(pm, scale3(nOut, -probeEps)));
  }
  const sideCls = classifyPoints(body, probeCoords);
  let convexVotes = 0;
  let concaveVotes = 0;
  for (let k = 0; k < 8; k++) {
    const outC = sideCls[2 * k]?.class;
    const inC = sideCls[2 * k + 1]?.class;
    if (outC === 'outside' && inC === 'inside') convexVotes++;
    else if (outC === 'inside' && inC === 'outside') concaveVotes++;
  }
  const convex = concaveVotes <= convexVotes;
  const outwardSign = convex ? 1 : -1;

  // Outward normals of the two end caps (pointing OUT of the tube solid, away from the lofted wall)
  const n0CapOut = scale3(n0, -1);
  const n1CapOut = n1;

  // Representative single plane (used only for metadata / straight fallback)
  const rep0 = sampleR0(0);
  const rep1 = sampleR1(0);
  const repMid = scale3(add3(rep0, rep1), 0.5);
  const repGen = norm3(sub3(rep1, rep0)) ?? spineDir;
  let repNorm = norm3(sub3(repMid, cMid)) ?? u0;
  repNorm = norm3(sub3(repNorm, scale3(repGen, dot3(repNorm, repGen)))) ?? repNorm;
  if (outwardSign < 0) repNorm = scale3(repNorm, -1);
  const repX = norm3(cross3(repGen, repNorm)) ?? v0;

  const buildMultiOps: SurfacePlan['buildMultiOps'] = (
    spec,
    depth,
    margin,
    maxCells,
    mode = 'cut',
    maxBandsCap = 14,
  ) => {
    const secCount = clamp(
      Math.round((TAU * rAvg) / Math.max(10, (spec.size + spec.web) * 2.2)),
      6,
      Math.min(12, Math.max(6, maxBandsCap)),
    );
    const dTheta = TAU / secCount;
    const halfSec = dTheta * 0.5;

    interface SectorGeo {
      thetaA: number;
      thetaB: number;
      thetaMid: number;
      pEst: Vec3;
      p25Est: Vec3;
      p75Est: Vec3;
      xDir: Vec3;
      yDir: Vec3;
      nDir: Vec3;
      rim0Pts: Vec3[];
      rim1Pts: Vec3[];
      rMid: number;
      rMin: number;
      rMax: number;
    }

    const sectors: SectorGeo[] = [];
    for (let si = 0; si < secCount; si++) {
      const thetaA = si * dTheta;
      const thetaB = (si + 1) * dTheta;
      const thetaMid = thetaA + halfSec;
      const m0 = sampleR0(thetaMid);
      const m1 = sampleR1(thetaMid);
      const genVec = sub3(m1, m0);
      if (len3(genVec) < 0.5) continue;
      const genDir = norm3(genVec)!;

      const rim0Pts: Vec3[] = [];
      const rim1Pts: Vec3[] = [];
      for (let k = 0; k <= 4; k++) {
        const th = thetaA + (dTheta * k) / 4;
        rim0Pts.push(sampleR0(th));
        rim1Pts.push(sampleR1(th));
      }

      const tanRaw = sub3(add3(rim0Pts[4], rim1Pts[4]), add3(rim0Pts[0], rim1Pts[0]));
      const tanProj = sub3(tanRaw, scale3(genDir, dot3(tanRaw, genDir)));
      const tanBase = norm3(tanProj);
      if (!tanBase) continue;

      const pEst = scale3(add3(m0, m1), 0.5);
      let nDir = norm3(cross3(tanBase, genDir))!;
      if (dot3(nDir, sub3(pEst, cMid)) * outwardSign < 0) {
        nDir = scale3(nDir, -1);
      }
      const xDir = norm3(cross3(genDir, nDir))!;
      const yDir = norm3(cross3(nDir, xDir))!;

      const r0Loc = dist3(m0, rim0.center);
      const r1Loc = dist3(m1, rim1.center);
      sectors.push({
        thetaA,
        thetaB,
        thetaMid,
        pEst,
        p25Est: add3(scale3(m0, 0.75), scale3(m1, 0.25)),
        p75Est: add3(scale3(m0, 0.25), scale3(m1, 0.75)),
        xDir,
        yDir,
        nDir,
        rim0Pts,
        rim1Pts,
        rMid: 0.5 * (r0Loc + r1Loc),
        rMin: Math.max(0.5, Math.min(r0Loc, r1Loc)),
        rMax: Math.max(r0Loc, r1Loc),
      });
    }
    if (sectors.length === 0) return [];

    // Probe actual lofted surface height & exact normal at each sector's midpoint, 25%, 75%
    // (1 coarse batch + 1 refinement batch = only 2 classifyPoints calls total!)
    const scanSpan = Math.min(rMaxAll * 0.45, Math.max(3.0, spineLen * 0.18));
    const coarseLevels = [-1, -0.55, -0.2, 0, 0.2, 0.55, 1];
    const coarsePts: Vec3[] = [];
    for (const s of sectors) {
      for (const anchorPt of [s.pEst, s.p25Est, s.p75Est]) {
        for (const f of coarseLevels) {
          coarsePts.push(add3(anchorPt, scale3(s.nDir, f * scanSpan)));
        }
      }
    }
    const coarseCls = classifyPoints(body, coarsePts);

    interface Bracket {
      lo: number;
      hi: number;
      found: boolean;
    }
    const brackets: Bracket[] = [];
    const stride = coarseLevels.length;
    for (let bi = 0; bi < sectors.length * 3; bi++) {
      const base = bi * stride;
      let lo = -scanSpan;
      let hi = scanSpan;
      let found = false;
      for (let k = 0; k + 1 < stride; k++) {
        const cA = coarseCls[base + k]?.class;
        const cB = coarseCls[base + k + 1]?.class;
        const inA = cA === 'inside' || cA === 'on';
        const outB = cB === 'outside';
        if (inA && outB) {
          lo = coarseLevels[k] * scanSpan;
          hi = coarseLevels[k + 1] * scanSpan;
          found = true;
          break;
        }
      }
      brackets.push({ lo, hi, found });
    }

    const finePts: Vec3[] = [];
    const fineSteps = 5;
    for (let si = 0; si < sectors.length; si++) {
      const s = sectors[si];
      const anchors = [s.pEst, s.p25Est, s.p75Est];
      for (let ai = 0; ai < 3; ai++) {
        const br = brackets[si * 3 + ai];
        for (let k = 0; k < fineSteps; k++) {
          const d = br.found
            ? br.lo + ((br.hi - br.lo) * (k + 0.5)) / fineSteps
            : 0;
          finePts.push(add3(anchors[ai], scale3(s.nDir, d)));
        }
      }
    }
    const fineCls = classifyPoints(body, finePts, face.name);

    const sectorSurfOffsets: Array<[number, number, number]> = [];
    const sectorSurfNormals: Array<Vec3 | null> = [];
    for (let si = 0; si < sectors.length; si++) {
      const offs: [number, number, number] = [0, 0, 0];
      let midNorm: Vec3 | null = null;
      for (let ai = 0; ai < 3; ai++) {
        const br = brackets[si * 3 + ai];
        if (!br.found) continue;
        const base = (si * 3 + ai) * fineSteps;
        let lastIn = br.lo;
        let firstOut = br.hi;
        for (let k = 0; k < fineSteps; k++) {
          const d = br.lo + ((br.hi - br.lo) * (k + 0.5)) / fineSteps;
          const r = fineCls[base + k];
          if (ai === 0 && r?.class === 'on' && r.normal && !midNorm) {
            const nn = norm3(r.normal);
            if (nn && dot3(nn, sectors[si].nDir) > 0.7) midNorm = nn;
          }
          if (r?.class === 'inside' || r?.class === 'on') {
            lastIn = d;
          } else if (r?.class === 'outside') {
            firstOut = d;
            break;
          }
        }
        offs[ai] = 0.5 * (lastIn + firstOut);
      }
      sectorSurfOffsets.push(offs);
      sectorSurfNormals.push(midNorm);
    }

    const ops: RingOp[] = [];
    const converging = (convex && mode === 'cut') || (!convex && mode === 'raised');
    const effPlaneOff = mode === 'raised' ? Math.max(2.0, depth + 0.5) : 1.5;
    const perSectorCap = Math.max(4, Math.floor(maxCells / sectors.length));
    let totalUsed = 0;

    for (let si = 0; si < sectors.length; si++) {
      const s = sectors[si];
      const [offMid, off25, off75] = sectorSurfOffsets[si];
      const pMidSurf = add3(s.pEst, scale3(s.nDir, offMid));
      const p25Surf = add3(s.p25Est, scale3(s.nDir, off25));
      const p75Surf = add3(s.p75Est, scale3(s.nDir, off75));

      // Refine tangent frame with exact probed surface normal when available
      let nSec = sectorSurfNormals[si] ?? s.nDir;
      let ySec = norm3(sub3(s.yDir, scale3(nSec, dot3(s.yDir, nSec)))) ?? s.yDir;
      const xSec = norm3(cross3(ySec, nSec)) ?? s.xDir;
      ySec = norm3(cross3(nSec, xSec)) ?? ySec;

      const proj2 = (p: Vec3): Vec2 => {
        const rel = sub3(p, pMidSurf);
        return [dot3(rel, xSec), dot3(rel, ySec)];
      };

      // Build 10-vertex sector boundary in (u, v): Rim 0 (0..4) + Rim 1 reversed (5..9)
      const rawVerts3D: Vec3[] = [...s.rim0Pts, ...s.rim1Pts.slice().reverse()];
      let poly2D: Vec2[] = rawVerts3D.map(proj2);
      // Edge tags: 'rim0' (edges 0..3), 'seam' (edge 4), 'rim1' (edges 5..8), 'seam' (edge 9)
      let edgeKind: Array<'rim0' | 'rim1' | 'seam'> = [
        'rim0', 'rim0', 'rim0', 'rim0', 'seam',
        'rim1', 'rim1', 'rim1', 'rim1', 'seam',
      ];
      if (polyArea2(poly2D) < 0) {
        poly2D = poly2D.slice().reverse();
        // Reversing vertices reverses edge order too: edge i now corresponds to old edge (n - 2 - i) mod n
        const n = edgeKind.length;
        const revKind: Array<'rim0' | 'rim1' | 'seam'> = new Array(n);
        for (let i = 0; i < n; i++) {
          revKind[i] = edgeKind[(n - 2 - i + n) % n];
        }
        edgeKind = revKind;
      }

      // Compute acute-angle end-cap safety inset so inward cuts never breach tilted 45-deg end caps
      const c0Toward = Math.max(0, dot3(scale3(nSec, -1), n0CapOut));
      const c0Ax = Math.max(0.3, Math.abs(dot3(ySec, n0CapOut)));
      const extraRim0 = mode === 'cut' ? Math.min(depth * 1.4, depth * (c0Toward / c0Ax)) : 0;

      const c1Toward = Math.max(0, dot3(scale3(nSec, -1), n1CapOut));
      const c1Ax = Math.max(0.3, Math.abs(dot3(ySec, n1CapOut)));
      const extraRim1 = mode === 'cut' ? Math.min(depth * 1.4, depth * (c1Toward / c1Ax)) : 0;

      const rim0Inset = margin + extraRim0;
      const rim1Inset = margin + extraRim1;
      const seamInset =
        Math.max(spec.web * 0.5, 0.5) +
        (converging ? Math.min(depth * Math.tan(halfSec) * 0.85, s.rMin * 0.16) : 0);

      // Build exact inset convex polygon by clipping bounding box against the 10 inset edge half-planes
      let uMin = Infinity;
      let uMax = -Infinity;
      let vMin = Infinity;
      let vMax = -Infinity;
      for (const [u, v] of poly2D) {
        if (u < uMin) uMin = u;
        if (u > uMax) uMax = u;
        if (v < vMin) vMin = v;
        if (v > vMax) vMax = v;
      }
      let safePoly: Vec2[] = [
        [uMin - 1, vMin - 1],
        [uMax + 1, vMin - 1],
        [uMax + 1, vMax + 1],
        [uMin - 1, vMax + 1],
      ];
      for (let i = 0; i < poly2D.length; i++) {
        const a = poly2D[i];
        const b = poly2D[(i + 1) % poly2D.length];
        const ex = b[0] - a[0];
        const ey = b[1] - a[1];
        const el = Math.sqrt(ex * ex + ey * ey);
        if (el < 1e-6) continue;
        // Outward normal for CCW edge a -> b
        const nOut: Vec2 = [ey / el, -ex / el];
        const inset =
          edgeKind[i] === 'rim0' ? rim0Inset : edgeKind[i] === 'rim1' ? rim1Inset : seamInset;
        const rhs = a[0] * nOut[0] + a[1] * nOut[1] - inset;
        safePoly = clipPolyHalfPlane(safePoly, nOut, rhs);
        if (safePoly.length < 3) break;
      }
      if (safePoly.length < 3 || Math.abs(polyArea2(safePoly)) < spec.size * spec.size * 0.25) {
        continue;
      }

      let suMin = Infinity;
      let suMax = -Infinity;
      let svMin = Infinity;
      let svMax = -Infinity;
      for (const [u, v] of safePoly) {
        if (u < suMin) suMin = u;
        if (u > suMax) suMax = u;
        if (v < svMin) svMin = v;
        if (v > svMax) svMax = v;
      }
      const dom: Domain2D = { uMin: suMin, uMax: suMax, vMin: svMin, vMax: svMax };
      const raw = generateCells(dom, { ...spec, wrapWidth: null, centerOrigin: false }, 0);
      let kept = clipCellsToBoundary(raw, safePoly, [], spec, 0, false);
      if (kept.length === 0) continue;

      const remBudget = maxCells - totalUsed;
      if (remBudget <= 0) break;
      const cap = Math.min(remBudget, perSectorCap);
      if (kept.length > cap) {
        const uM = 0.5 * (suMin + suMax);
        const vM = 0.5 * (svMin + svMax);
        kept = kept
          .slice()
          .sort(
            (a, b) =>
              (a.center[0] - uM) * (a.center[0] - uM) +
              (a.center[1] - vM) * (a.center[1] - vM) -
              ((b.center[0] - uM) * (b.center[0] - uM) + (b.center[1] - vM) * (b.center[1] - vM)),
          )
          .slice(0, cap);
      }

      // Compute exact surface normal-height envelope (wLow..wHigh) for this sector
      let wLow = 0;
      let wHigh = 0;
      for (const p3 of [...rawVerts3D, p25Surf, p75Surf]) {
        const w = dot3(sub3(p3, pMidSurf), nSec);
        if (w < wLow) wLow = w;
        if (w > wHigh) wHigh = w;
      }
      const sag = s.rMax * (1 - Math.cos(halfSec));
      const wEffLow = wLow - sag;
      const planeW = wHigh + effPlaneOff;
      const planeOrig = round3(add3(pMidSurf, scale3(nSec, planeW)));
      const maxSafeCut = planeW + s.rMin * 0.9;

      ops.push({
        plane: {
          origin: planeOrig,
          x_dir: round3(xSec),
          y_dir: round3(ySec),
        },
        cells: kept,
        cutDistance: Math.min(maxSafeCut, Math.max(0.3, planeW - wEffLow + depth + 0.25)),
        raisedStartOffset: Math.max(0, planeW - (wHigh + depth)),
        raisedDistance: Math.max(0.5, wHigh + depth - wEffLow + 2.0),
      });
      totalUsed += kept.length;
    }

    logInfo(
      `tubular loft ${face.name}: ${sectors.length} sectors, spine=${spineLen.toFixed(1)}mm, r=${rAvg.toFixed(1)}mm, ${totalUsed} cells`,
    );
    return ops;
  };

  return {
    body,
    face,
    facePickPoint: round3(pickPoint),
    kind: 'revolved',
    plane: {
      origin: round3(add3(repMid, scale3(repNorm, 2.0))),
      x_dir: round3(repX),
      y_dir: round3(repGen),
    },
    domain: {
      uMin: -rAvg,
      uMax: rAvg,
      vMin: -spineLen * 0.5,
      vMax: spineLen * 0.5,
    },
    wrapWidth: null,
    buildMultiOps,
    extrudeSweepDistance: rAvg * 0.5 + 4.0,
    filterCells: (candidates) => candidates,
  };
}

export function analyzeSelectedFace(sel: SelectionFace, straightProjection: boolean): SurfacePlan {
  const { body, face, pickPoint, edges, allFaces, allEdges } = resolveFace(sel);

  if (face.surface_type === 'cylinder' && face.cylinder && !straightProjection) {
    return analyzeCylinder(body, face, pickPoint, edges);
  }
  if (face.surface_type === 'cone' && face.cone) {
    return analyzeCone(body, face, pickPoint, edges, straightProjection);
  }
  if (face.surface_type === 'sphere' && face.sphere) {
    return analyzeSphere(body, face, pickPoint, edges, straightProjection);
  }
  if (face.surface_type === 'torus' && face.torus) {
    return analyzeTorus(body, face, pickPoint, edges, straightProjection);
  }
  if (face.surface_type !== 'plane' && !straightProjection) {
    const revolvedPlan = tryAnalyzeRevolvedFreeform(body, face, pickPoint, edges, allFaces);
    if (revolvedPlan) return revolvedPlan;
    const tubularPlan = tryAnalyzeTubularLoft(body, face, pickPoint, edges, allFaces);
    if (tubularPlan) return tubularPlan;
    const extrudedPlan = tryAnalyzeExtrudedWall(body, face, edges, allFaces, allEdges);
    if (extrudedPlan) return extrudedPlan;
  }
  return analyzeGeneralFace(body, face, pickPoint, edges, straightProjection, allFaces, allEdges);
}
