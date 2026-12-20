import {
  type SelectionFace,
  checkCancelled,
  getCallCount,
  invalidInput,
  logInfo,
  logWarn,
  reportProgress,
  resetCallCounter,
  runCmd,
} from './host.ts';
import { type CellClip, type CellShape, type DotGrid, type GridSpec, generateCells } from './cells.ts';
import { type RingOp, type SurfacePlan, analyzeSelectedFace, resetSurfaceCaches } from './surface.ts';
import { emitCellsToSketch, estimateSketchDrawCalls } from './sketch_emit.ts';
import { roundNum } from './math.ts';

interface ApplyParams {
  faces: SelectionFace[];
  mode?: 'cut' | 'raised';
  shape?: CellShape;
  clip?: CellClip;
  dot_grid?: DotGrid;
  sides?: number;
  slot_ratio?: number;
  size?: number;
  web?: number;
  depth?: number;
  margin?: number;
  angle?: number;
  seamless_wrap?: boolean;
  projection?: 'conformal' | 'straight';
  seed?: number;
  irregularity?: number;
  max_cells?: number;
  group_timeline?: boolean;
  advanced?: boolean;
}

interface SketchCreateReply {
  sketch: number;
  name: string;
}

interface FeatureReply {
  feature?: number;
  name?: string;
  error?: string | null;
  warning?: string | null;
}

function finiteNum(val: unknown, fallback: number, field: string, min: number, max: number): number {
  const n = val === undefined || val === null ? fallback : Number(val);
  if (!Number.isFinite(n) || n < min || n > max) {
    invalidInput(field, `must be a finite number between ${min} and ${max}`);
  }
  return n;
}

/** Deterministic spatial seed mixing user `seed` with face 3D position & orientation so distinct
 *  faces/objects automatically get unique Ice Ray / Voronoi patterns while Preview & OK stay identical. */
function mixFaceSeed(userSeed: number, plane: SurfacePlan['plane']): number {
  let h = (Math.imul(userSeed | 0, 2654435761) ^ 0x9e3779b9) | 0;
  const mix = (n: number) => {
    h = Math.imul(h ^ (n | 0), 0x85ebca6b) | 0;
    h = (h ^ (h >>> 13)) | 0;
  };
  mix(Math.round(plane.origin[0] * 10));
  mix(Math.round(plane.origin[1] * 10));
  mix(Math.round(plane.origin[2] * 10));
  mix(Math.round(plane.x_dir[0] * 100));
  mix(Math.round(plane.x_dir[1] * 100));
  mix(Math.round(plane.x_dir[2] * 100));
  return h;
}

function handleApply(rawParams: string): string {
  resetCallCounter();
  resetSurfaceCaches();

  let params: ApplyParams;
  try {
    params = JSON.parse(rawParams || '{}') as ApplyParams;
  } catch {
    invalidInput('params', 'invalid JSON parameters');
  }

  if (!Array.isArray(params.faces) || params.faces.length === 0) {
    invalidInput('faces', 'select at least one target face');
  }

  const mode = params.mode ?? 'cut';
  if (mode !== 'cut' && mode !== 'raised') {
    invalidInput('mode', 'must be "cut" or "raised"');
  }

  const shape = params.shape ?? 'hexagon';
  const validShapes: CellShape[] = ['hexagon', 'square', 'triangle', 'circle', 'polygon', 'slot', 'quatrefoil', 'kumiko', 'ice_ray', 'voronoi'];
  if (!validShapes.includes(shape)) {
    invalidInput('shape', `unsupported shape "${String(shape)}"`);
  }

  const dotGrid: DotGrid = params.dot_grid ?? 'hexagonal';
  if (dotGrid !== 'hexagonal' && dotGrid !== 'square') {
    invalidInput('dot_grid', 'must be "hexagonal" or "square"');
  }

  const clip: CellClip = params.clip ?? 'snap';
  if (clip !== 'whole' && clip !== 'snap' && clip !== 'free') {
    invalidInput('clip', 'must be "whole", "snap", or "free"');
  }

  const sides = Math.round(finiteNum(params.sides, 8, 'sides', 3, 16));
  const slotRatio = finiteNum(params.slot_ratio, 2.5, 'slot_ratio', 1.2, 8.0);
  const size = finiteNum(params.size, 6.0, 'size', 0.4, 500);
  const web = finiteNum(params.web, 1.5, 'web', 0.2, 200);
  const depth = finiteNum(params.depth, 2.0, 'depth', 0.05, 500);
  const margin = finiteNum(params.margin, 1.5, 'margin', 0, 200);
  const angleDeg = finiteNum(params.angle, 0, 'angle', -360, 360);
  const seamlessWrap = params.seamless_wrap !== false;
  const projection = params.projection ?? 'conformal';
  if (projection !== 'conformal' && projection !== 'straight') {
    invalidInput('projection', 'must be "conformal" or "straight"');
  }
  const seed = Math.round(finiteNum(params.seed, 0, 'seed', -1000000, 1000000));
  const irregularity = finiteNum(params.irregularity, 0.7, 'irregularity', 0, 1);
  const maxCells = Math.round(finiteNum(params.max_cells, 1000, 'max_cells', 1, 2000));
  const groupTimeline = params.group_timeline !== false;

  const HOST_CALL_CAP = 248;
  const isPreview = Boolean(runCmd<{ preview?: boolean }>('plugin.preview', {}).preview);
  const details: Array<Record<string, unknown>> = [];
  let totalCells = 0;
  const totalFaces = params.faces.length;

  // Phase 1: Analyze all selected faces on the clean, uncut body first (sharing cached body
  // topology & extruded cross-section slices, and avoiding cross-face cut interference!).
  interface PreparedFace {
    plan: SurfacePlan;
    gridSpec: GridSpec;
    ringOps: RingOp[] | null;
  }
  const prepared: PreparedFace[] = [];
  for (let fi = 0; fi < totalFaces; fi++) {
    checkCancelled();
    if (getCallCount() + 18 > HOST_CALL_CAP) {
      logWarn(`Stopped analyzing after ${fi}/${totalFaces} faces to stay within host call budget.`);
      break;
    }
    const sel = params.faces[fi];
    reportProgress((fi * 0.2) / totalFaces, `Analyzing face ${fi + 1}/${totalFaces}...`);
    const plan = analyzeSelectedFace(sel, projection === 'straight');
    const gridSpec: GridSpec = {
      shape,
      clip,
      size,
      web,
      angleDeg,
      dotGrid,
      sides,
      slotRatio,
      seed: mixFaceSeed(seed, plan.plane),
      irregularity,
      wrapWidth: plan.wrapWidth,
      seamlessWrap,
      centerOrigin: plan.centerOrigin,
    };

    let ringOps: RingOp[] | null = null;
    if (plan.buildMultiOps) {
      const effectiveMaxCells =
        plan.kind !== 'freeform' && !params.advanced ? Math.max(maxCells, 600) : maxCells;
      const maxBandsCap =
        totalFaces <= 1 ? 14 : Math.max(4, Math.min(6, Math.floor(13 / totalFaces)));
      ringOps = plan.buildMultiOps(gridSpec, depth, margin, effectiveMaxCells, mode, maxBandsCap);
      if (ringOps.length === 0) {
        invalidInput(
          'size',
          `No ${shape} cells fit on face "${plan.face.name}" (${plan.face.surface_type}) with size=${size}mm, web=${web}mm, margin=${margin}mm. Reduce cell size or margin.`,
        );
      }
    }
    prepared.push({ plan, gridSpec, ringOps });
  }

  // Estimate remaining draw/fixed calls across all prepared faces so multi-face runs share the
  // 256 host-call ceiling fairly without ever tripping the hard limit.
  const estimateFaceFixed = (pf: PreparedFace): number => {
    if (!pf.ringOps) return 5;
    let sum = 3; // progress + visibility + timeline.group/summary
    for (const op of pf.ringOps) sum += op.circularPattern ? 4 : 3;
    return sum;
  };
  const opDrawNeedCache = new Map<RingOp, number>();
  const estimateOpDrawNeed = (op: RingOp): number => {
    const cached = opDrawNeedCache.get(op);
    if (cached !== undefined) return cached;
    const need = estimateSketchDrawCalls(op.cells, op.uniformTol, isPreview);
    opDrawNeedCache.set(op, need);
    return need;
  };

  for (let fi = 0; fi < prepared.length; fi++) {
    checkCancelled();
    const { plan, gridSpec, ringOps } = prepared[fi];

    // Multi-ring / multi-patch path for full spheres, wide/360-deg cones, tori, revolved & extruded splines
    if (ringOps) {
      reportProgress(0.2 + (fi * 0.8) / prepared.length, `Building ${shape} rings on ${plan.face.surface_type} face...`);

      // Compute calls reserved for subsequent faces (so face 1 never starves face 2+)
      let laterFacesFixed = 0;
      let laterFacesDraw = 0;
      for (let fj = fi + 1; fj < prepared.length; fj++) {
        laterFacesFixed += estimateFaceFixed(prepared[fj]);
        const rOps = prepared[fj].ringOps;
        if (rOps) {
          for (const op of rOps) laterFacesDraw += Math.max(1, estimateOpDrawNeed(op));
        } else {
          laterFacesDraw += 16;
        }
      }

      const featureIds: Array<number | string> = [];
      const sketchIds: number[] = [];
      let faceCells = 0;
      let expectedFaceCells = 0;
      for (const op of ringOps) expectedFaceCells += op.cells.length * (op.circularPattern?.count ?? 1);

      for (let oi = 0; oi < ringOps.length; oi++) {
        checkCancelled();
        const op = ringOps[oi];
        const thisFixed = op.circularPattern ? 4 : 3;
        if (getCallCount() + thisFixed + 1 > HOST_CALL_CAP) {
          logWarn(`Reached host call budget after ${oi}/${ringOps.length} rings on ${plan.face.name}.`);
          break;
        }

        let futureFixed = 2 + laterFacesFixed; // visibility + timeline.group + later faces
        let futureNeed = laterFacesDraw;
        for (let j = oi; j < ringOps.length; j++) {
          futureFixed += ringOps[j].circularPattern ? 4 : 3;
          futureNeed += Math.max(1, estimateOpDrawNeed(ringOps[j]));
        }
        const availDraw = Math.max(0, HOST_CALL_CAP - getCallCount() - futureFixed);
        const thisNeed = Math.max(1, estimateOpDrawNeed(op));
        const maxHard = Math.max(0, HOST_CALL_CAP - getCallCount() - thisFixed);
        const rawBudget =
          availDraw >= futureNeed
            ? Math.max(4, op.cells.length)
            : Math.max(1, Math.floor((availDraw * thisNeed) / Math.max(1, futureNeed)));
        const opBudget = Math.min(maxHard, rawBudget);
        if (opBudget <= 0) {
          logWarn(`Reached host call budget after ${oi}/${ringOps.length} rings on ${plan.face.name}.`);
          break;
        }

        const createdSketch = runCmd<SketchCreateReply>('sketch.create', {
          plane: op.plane,
        });
        const drawn = emitCellsToSketch(op.cells, opBudget, op.uniformTol, isPreview);
        runCmd('sketch.finish', {});
        if (drawn === 0) continue;

        sketchIds.push(createdSketch.sketch);
        featureIds.push(createdSketch.sketch);

        const extrudeArgs: Record<string, unknown> = {
          sketch: createdSketch.sketch,
          distance: roundNum(mode === 'cut' ? op.cutDistance : op.raisedDistance),
          direction: 'negative',
          operation: mode === 'cut' ? 'cut' : 'join',
          targets: [plan.body],
        };
        if (mode === 'raised' && op.raisedStartOffset > 0) {
          extrudeArgs.start_offset = roundNum(-op.raisedStartOffset);
        }

        const extRes = runCmd<FeatureReply>('solid.extrude', extrudeArgs);
        if (extRes.feature !== undefined) featureIds.push(extRes.feature);
        if (extRes.error) logWarn(`Ring ${oi + 1}/${ringOps.length} extrude error: ${extRes.error}`);

        let copies = 1;
        if (op.circularPattern && extRes.name && op.circularPattern.count > 1 && getCallCount() + 1 <= 253) {
          const patRes = runCmd<FeatureReply>('solid.pattern.circular', {
            features: [extRes.name],
            axis: {
              origin: op.circularPattern.origin,
              dir: op.circularPattern.dir,
            },
            count: op.circularPattern.count,
            angle: roundNum(op.circularPattern.angleDeg),
            alignment: 'right',
          });
          if (patRes.feature !== undefined) featureIds.push(patRes.feature);
          if (patRes.error) logWarn(`Ring ${oi + 1}/${ringOps.length} pattern error: ${patRes.error}`);
          copies = op.circularPattern.count;
        }
        faceCells += drawn * copies;
      }

      if (sketchIds.length > 0 && getCallCount() + 1 <= 253) {
        try {
          runCmd('browser.visibility', { items: sketchIds, visible: false });
        } catch {
          // Non-fatal
        }
      }

      if (groupTimeline && featureIds.length >= 2 && getCallCount() + 1 <= 254) {
        try {
          runCmd('timeline.group', { name: 'S', features: featureIds });
        } catch {
          // Non-fatal
        }
      }

      totalCells += faceCells;
      logInfo(
        `Multi-op done on ${plan.face.name}: ${ringOps.length} rings, ${faceCells}/${expectedFaceCells} cells, ${getCallCount()} calls`,
      );
      details.push({
        body: plan.body,
        face: plan.face.name,
        surface_type: plan.face.surface_type,
        method: plan.kind === 'freeform' ? 'banded_extrude' : 'multi_ring_extrude',
        rings: ringOps.length,
        cells: faceCells,
        wrapped_360: plan.kind !== 'freeform',
      });
      continue;
    }

    reportProgress((fi + 0.25) / totalFaces, `Generating ${shape} grid on ${plan.face.surface_type} face...`);
    const candidates = generateCells(plan.domain, gridSpec, margin);
    let kept = plan.filterCells(candidates, gridSpec, margin);

    if (kept.length === 0) {
      invalidInput(
        'size',
        `No ${shape} cells fit on face "${plan.face.name}" (${plan.face.surface_type}) with size=${size}mm, web=${web}mm, margin=${margin}mm. Reduce cell size or margin.`,
      );
    }

    // Cap to maxCells, keeping cells nearest the center of the domain for symmetry
    if (kept.length > maxCells) {
      logWarn(
        `Capped ${plan.face.name} from ${kept.length} to ${maxCells} cells (increase Advanced -> Max cells or Cell size to cover the full face).`,
      );
      const uMid = 0.5 * (plan.domain.uMin + plan.domain.uMax);
      const vMid = 0.5 * (plan.domain.vMin + plan.domain.vMax);
      kept = kept
        .slice()
        .sort(
          (a, b) =>
            Math.hypot(a.center[0] - uMid, a.center[1] - vMid) -
            Math.hypot(b.center[0] - uMid, b.center[1] - vMid),
        )
        .slice(0, maxCells);
    }

    const useStraightExtrude = projection === 'straight';

    const reserveCalls = 6;
    const remFaces = prepared.length - fi;
    if (getCallCount() + 5 > HOST_CALL_CAP) {
      logWarn(`Reached host call budget before face ${plan.face.name}.`);
      break;
    }
    const perFaceBudget = Math.max(
      1,
      Math.min(
        HOST_CALL_CAP - getCallCount() - 4,
        Math.floor((HOST_CALL_CAP - getCallCount() - reserveCalls * remFaces) / remFaces),
      ),
    );

    // Omit fixed name so SolidCraft auto-assigns a unique sketch name on repeated runs
    const createdSketch = runCmd<SketchCreateReply>('sketch.create', {
      plane: plan.plane,
    });

    reportProgress((fi + 0.55) / totalFaces, `Drawing ${kept.length} cells...`);
    const drawnCells = emitCellsToSketch(kept, perFaceBudget, 1e-3, isPreview);
    runCmd('sketch.finish', {});

    if (drawnCells === 0) {
      invalidInput('faces', `Could not draw any cells on face "${plan.face.name}".`);
    }

    reportProgress((fi + 0.8) / totalFaces, `Applying ${mode} on ${plan.face.surface_type} face...`);

    const featureIds: Array<number | string> = [createdSketch.sketch];
    const methodUsed = useStraightExtrude ? 'extrude' : 'emboss';

    if (useStraightExtrude) {
      const clearance = plan.planeClearance ?? 2.5;
      const relief = plan.surfaceRelief ?? 0;
      const extrudeDist =
        plan.kind === 'plane' || plan.kind === 'freeform'
          ? clearance + relief + depth
          : Math.max(depth + clearance, plan.extrudeSweepDistance);
      const extrudeArgs: Record<string, unknown> = {
        sketch: createdSketch.sketch,
        distance: roundNum(extrudeDist),
        direction: 'negative',
        operation: mode === 'cut' ? 'cut' : 'join',
        targets: [plan.body],
      };
      if (mode === 'raised') {
        extrudeArgs.start_offset = roundNum(depth - clearance);
        extrudeArgs.distance = roundNum(
          plan.kind === 'plane' || plan.kind === 'freeform'
            ? depth + relief + 1.0
            : depth + Math.max(3.0, plan.extrudeSweepDistance * 0.4),
        );
      }
      const extRes = runCmd<FeatureReply>('solid.extrude', extrudeArgs);
      if (extRes.feature !== undefined) featureIds.push(extRes.feature);
    } else {
      let embossDepth = depth;
      if (plan.maxEmbossDepth !== undefined && embossDepth > plan.maxEmbossDepth) {
        logWarn(
          `Clamping emboss depth from ${depth}mm to ${plan.maxEmbossDepth.toFixed(2)}mm to stay below cylinder radius.`,
        );
        embossDepth = plan.maxEmbossDepth;
      }
      const embRes = runCmd<FeatureReply>('solid.emboss', {
        sketch: createdSketch.sketch,
        depth: roundNum(embossDepth),
        mode: mode === 'cut' ? 'deboss' : 'emboss',
        face: plan.facePickPoint,
        targets: [plan.body],
      });
      if (embRes.feature !== undefined) featureIds.push(embRes.feature);
    }

    // Auto-hide the generated construction sketch so the viewport stays clean
    if (getCallCount() + 1 <= 253) {
      try {
        runCmd('browser.visibility', {
          items: [createdSketch.sketch],
          visible: false,
        });
      } catch {
        // Visibility toggle is non-fatal
      }
    }

    if (groupTimeline && featureIds.length >= 2 && getCallCount() + 1 <= 254) {
      try {
        runCmd('timeline.group', {
          name: 'S',
          features: featureIds,
        });
      } catch {
        // Grouping is cosmetic; ignore if unsupported
      }
    }

    totalCells += drawnCells;
    details.push({
      body: plan.body,
      face: plan.face.name,
      surface_type: plan.face.surface_type,
      method: methodUsed,
      cells: drawnCells,
      wrapped_360: plan.wrapWidth !== null,
    });
  }

  reportProgress(1, `Done (${totalCells} cells)`);
  return JSON.stringify({
    ok: true,
    faces_processed: totalFaces,
    total_cells: totalCells,
    host_calls: getCallCount(),
    details,
  });
}

export const entry = {
  execute(entryName: string, paramsJson: string): string {
    if (entryName === 'apply') {
      return handleApply(paramsJson);
    }
    invalidInput('entry', `unknown entry "${entryName}"`);
  },
};
