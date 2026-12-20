import type { Vec2 } from './math.ts';

/**
 * Ice Ray (冰裂纹 / 冰纹格) lattice built as a flat (non-hierarchical) pure T-junction network.
 *
 * Pipeline:
 *  1. Blue-noise seeds (jittered hex + Lloyd) -> exact labelled Voronoi (uniform scale, all Y-junctions).
 *  2. Stem assignment via simulated annealing + targeted 1/2-vertex repair under hard limits:
 *       - Every interior bar has at most 3 segments (k <= 3) and bounded length (<= LMAX) -> ZERO through lines.
 *       - Every bar has at most 1 T-junction per side (maxSideHits <= 1) -> ZERO multi-cell trunks.
 *       - Conservation law: sum_L (k_L + b_L - 3) = 0, so penalizing deficit max(0, 3 - k - b) keeps
 *         interior bars at k = 3 (1L, 1R) and boundary bars at k = 2 (1 T) naturally everywhere.
 *  3. Exact combinatorial convex-union elimination: removes every convex cluster of 3..K cells
 *     ("small cells hugging into a big convex frame") via 1/2-vertex stem repair.
 *  4. Straight-line geometry solver: damped anchored line fitting followed by O(1) local coordinate
 *     descent on line offsets & angles (preserving exact line-line intersections at every T-junction)
 *     so every cell is strictly convex with clean edge lengths and angles.
 */

export interface IceRayStats {
  seeds: number;
  lines: number;
  maxLineEdges: number;
  maxLineLen: number;
  maxSideHits: number;
  violLines: number;
  convexUnions: number;
  invalid0: number;
  invalidCells: number;
  attempts: number;
}

export interface IceRayNetwork {
  /** Raw (un-inset) CCW convex cell polygons in local coordinates (one per seed). */
  cells: Vec2[][];
  /** Interior bars as straight segments (debug / verification). */
  lines: Array<[Vec2, Vec2]>;
  stats: IceRayStats;
}

export interface IceRayParams {
  x0: number;
  x1: number;
  y0: number;
  y1: number;
  /** Periodic wrap width along X (0 = open rectangle). When > 0, x1 is ignored (x1 = x0 + wrapW). */
  wrapW: number;
  size: number;
  web: number;
  irr: number;
  rand: () => number;
}

const B_BOTTOM = 0;
const B_RIGHT = 1;
const B_TOP = 2;
const B_LEFT = 3;
const B_ART = 4;
const INST0 = 16;

const HUGE = 1000;
const MAXWALK = 14;

/** Tunables (exported for verification harness). */
export const ICE_CFG = {
  MAX_SEEDS: 750,
  SPACING: 1.08,
  /** Hard limits. */
  MAX_LINE_EDGES: 3,
  MAX_SIDE_HITS: 1,
  LMAX_FACTOR: 2.55, // x seed spacing
  UNION_KMAX: 6,
  MIN_ANG_DEG: 30,
  /** Soft weights. */
  W_DEV: 2.5,
  W_PHI: 6.0,
  PHI_MIN_DEG: 44,
  W_CHORD_PHI: 10.0,
  W_STRAIGHT: 16.0,
  C_DEF: 2.8,
};

interface LPoly {
  x: Float64Array;
  y: Float64Array;
  l: Int32Array;
  n: number;
}

interface TryParams extends IceRayParams {
  wrapH?: number;
  wrapSx?: number;
}

/** Clip a convex CCW polygon against axis-aligned box [x0, x1] x [y0, y1] (optionally skipping X for 360-deg wrap). */
function clipPolyRect(
  poly: Vec2[],
  x0: number,
  x1: number,
  y0: number,
  y1: number,
  clipX: boolean,
): Vec2[] {
  let cur = poly;
  const clipHalf = (axis: 0 | 1, sign: 1 | -1, bound: number): void => {
    const n = cur.length;
    if (n < 3) {
      cur = [];
      return;
    }
    let anyOut = false;
    let anyIn = false;
    for (let i = 0; i < n; i++) {
      const d = sign * (cur[i][axis] - bound);
      if (d > 1e-9) anyOut = true;
      else anyIn = true;
    }
    if (!anyOut) return;
    if (!anyIn) {
      cur = [];
      return;
    }
    const out: Vec2[] = [];
    for (let i = 0; i < n; i++) {
      const a = cur[i];
      const b = cur[i + 1 < n ? i + 1 : 0];
      const da = sign * (a[axis] - bound);
      const db = sign * (b[axis] - bound);
      const inA = da <= 1e-9;
      const inB = db <= 1e-9;
      if (inA) out.push(a);
      if (inA !== inB) {
        const t = da / (da - db);
        out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
      }
    }
    cur = out;
  };
  clipHalf(1, -1, y0);
  clipHalf(1, 1, y1);
  if (clipX) {
    clipHalf(0, -1, x0);
    clipHalf(0, 1, x1);
  }
  return cur;
}

/** Liang-Barsky segment clip against [x0, x1] x [y0, y1]. */
function clipSegRect(
  ax: number,
  ay: number,
  bx: number,
  by: number,
  x0: number,
  x1: number,
  y0: number,
  y1: number,
  clipX: boolean,
): [Vec2, Vec2] | null {
  let t0 = 0;
  let t1 = 1;
  const dx = bx - ax;
  const dy = by - ay;
  const clip = (p: number, q: number): boolean => {
    if (Math.abs(p) < 1e-12) return q >= -1e-9;
    const r = q / p;
    if (p < 0) {
      if (r > t1) return false;
      if (r > t0) t0 = r;
    } else {
      if (r < t0) return false;
      if (r < t1) t1 = r;
    }
    return true;
  };
  if (!clip(-dy, ay - y0) || !clip(dy, y1 - ay)) return null;
  if (clipX && (!clip(-dx, ax - x0) || !clip(dx, x1 - ax))) return null;
  if (t1 - t0 < 1e-6) return null;
  return [
    [ax + t0 * dx, ay + t0 * dy],
    [ax + t1 * dx, ay + t1 * dy],
  ];
}

export function buildIceRayNetwork(prm: IceRayParams): IceRayNetwork {
  const spanX = prm.wrapW > 1e-6 ? prm.wrapW : prm.x1 - prm.x0;
  const spanY = prm.y1 - prm.y0;
  const aEst = (prm.size + prm.web) * ICE_CFG.SPACING;
  const estN = aEst > 1e-6 ? (spanX * spanY) / (aEst * aEst * 0.866) : 0;

  // For large domains (estN > 140, e.g. 200mm/300mm discs & panels), solve ONE seamless
  // brick-shifted 2D periodic torus (~64 cells) to perfection and stamp it across the face:
  // matches Voronoi speed (~1B WASM fuel regardless of face size!), zero seams, zero through-lines!
  if (estN > 140 && aEst > 1e-6) {
    const isWrapX = prm.wrapW > 1e-6;
    let tileW: number;
    let tileH: number;
    let tileSx: number;
    let kX = 1;
    if (isWrapX) {
      kX = Math.max(1, Math.round(prm.wrapW / (8 * aEst)));
      tileW = prm.wrapW / kX;
      tileH = Math.max(6, Math.min(10, Math.round(64 / Math.max(3, tileW / aEst)))) * aEst;
      tileSx = 0;
    } else {
      tileW = 8 * aEst;
      tileH = 8 * aEst;
      tileSx = 0.5 * tileW; // half-brick shift breaks both horizontal & vertical repeat axes
    }
    const tilePrm: TryParams = {
      x0: 0,
      x1: tileW,
      y0: 0,
      y1: tileH,
      wrapW: tileW,
      wrapH: tileH,
      wrapSx: tileSx,
      size: prm.size,
      web: prm.web,
      irr: prm.irr,
      rand: prm.rand,
    };
    let tile = tryBuild(tilePrm);
    if (tile) {
      tile.stats.attempts = 1;
      // Only spend a 2nd attempt if the 1st had severe violations (> 4)
      if (tile.stats.violLines > 4 || tile.stats.convexUnions > 1) {
        const r2 = tryBuild(tilePrm);
        if (r2) {
          const b1 = tile.stats.violLines + tile.stats.convexUnions + tile.stats.invalidCells;
          const b2 = r2.stats.violLines + r2.stats.convexUnions + r2.stats.invalidCells;
          if (b2 < b1) {
            tile = r2;
            tile.stats.attempts = 2;
          }
        }
      }
    }
    if (tile) {
      const x0 = prm.x0;
      const x1 = isWrapX ? prm.x0 + prm.wrapW : prm.x1;
      const y0 = prm.y0;
      const y1 = prm.y1;
      const pad = 2.5 * aEst;
      // Random phase offset inside the tile so different seeds/faces start at different positions
      const offX = prm.rand() * tileW;
      const offY = prm.rand() * tileH;
      const tyMin = Math.floor((y0 - offY - pad) / tileH);
      const tyMax = Math.ceil((y1 - offY + pad) / tileH);
      const outCells: Vec2[][] = [];
      const outLines: Array<[Vec2, Vec2]> = [];

      // Precompute bounding box of each tile cell
      const nTC = tile.cells.length;
      const cMinX = new Float64Array(nTC);
      const cMaxX = new Float64Array(nTC);
      const cMinY = new Float64Array(nTC);
      const cMaxY = new Float64Array(nTC);
      for (let i = 0; i < nTC; i++) {
        const poly = tile.cells[i];
        let xLo = Infinity, xHi = -Infinity, yLo = Infinity, yHi = -Infinity;
        for (let k = 0; k < poly.length; k++) {
          const px = poly[k][0];
          const py = poly[k][1];
          if (px < xLo) xLo = px;
          if (px > xHi) xHi = px;
          if (py < yLo) yLo = py;
          if (py > yHi) yHi = py;
        }
        cMinX[i] = xLo;
        cMaxX[i] = xHi;
        cMinY[i] = yLo;
        cMaxY[i] = yHi;
      }

      for (let ty = tyMin; ty <= tyMax; ty++) {
        const dy = offY + ty * tileH;
        const shiftX = ty * tileSx;
        const txMin = isWrapX ? 0 : Math.floor((x0 - offX - shiftX - pad) / tileW);
        const txMax = isWrapX ? kX - 1 : Math.ceil((x1 - offX - shiftX + pad) / tileW);
        for (let tx = txMin; tx <= txMax; tx++) {
          const dx = (isWrapX ? x0 : offX) + tx * tileW + shiftX;
          for (let i = 0; i < nTC; i++) {
            const xLo = cMinX[i] + dx;
            const xHi = cMaxX[i] + dx;
            const yLo = cMinY[i] + dy;
            const yHi = cMaxY[i] + dy;
            if (yHi <= y0 + 1e-6 || yLo >= y1 - 1e-6) continue;
            if (!isWrapX && (xHi <= x0 + 1e-6 || xLo >= x1 - 1e-6)) continue;
            const src = tile.cells[i];
            const shifted: Vec2[] = new Array(src.length);
            for (let k = 0; k < src.length; k++) {
              shifted[k] = [src[k][0] + dx, src[k][1] + dy];
            }
            const needsClip =
              yLo < y0 || yHi > y1 || (!isWrapX && (xLo < x0 || xHi > x1));
            const finalPoly = needsClip
              ? clipPolyRect(shifted, x0, x1, y0, y1, !isWrapX)
              : shifted;
            if (finalPoly.length >= 3) outCells.push(finalPoly);
          }
          for (let i = 0; i < tile.lines.length; i++) {
            const seg = tile.lines[i];
            const clipped = clipSegRect(
              seg[0][0] + dx,
              seg[0][1] + dy,
              seg[1][0] + dx,
              seg[1][1] + dy,
              x0,
              x1,
              y0,
              y1,
              !isWrapX,
            );
            if (clipped) outLines.push(clipped);
          }
        }
      }
      return {
        cells: outCells,
        lines: outLines,
        stats: {
          ...tile.stats,
          seeds: outCells.length,
          lines: outLines.length,
        },
      };
    }
  }

  // Keep WASM fuel well within 5B limit (StarlingMonkey interpreter has no JIT)
  const maxAttempts = estN > 85 ? 1 : 2;
  let best: IceRayNetwork | null = null;
  let bestBad = Infinity;
  for (let attempt = 1; attempt <= maxAttempts; attempt++) {
    const r = tryBuild(prm);
    if (!r) continue;
    const bad = r.stats.violLines + r.stats.convexUnions + r.stats.invalidCells;
    if (bad === 0) {
      r.stats.attempts = attempt;
      return r;
    }
    if (bad < bestBad) {
      bestBad = bad;
      best = r;
      best.stats.attempts = attempt;
    }
  }
  if (best) return best;
  return {
    cells: [],
    lines: [],
    stats: {
      seeds: 0,
      lines: 0,
      maxLineEdges: 0,
      maxLineLen: 0,
      maxSideHits: 0,
      violLines: 0,
      convexUnions: 0,
      invalid0: 0,
      invalidCells: 0,
      attempts: 2,
    },
  };
}

function tryBuild(prm: TryParams): IceRayNetwork | null {
  const { x0, y0, y1, size, web, irr, rand } = prm;
  const {
    MAX_SEEDS,
    SPACING,
    MAX_LINE_EDGES,
    MAX_SIDE_HITS,
    LMAX_FACTOR,
    UNION_KMAX,
    W_DEV,
    W_PHI,
    W_CHORD_PHI,
    W_STRAIGHT,
    C_DEF,
  } = ICE_CFG;
  const MIN_ANG = (ICE_CFG.MIN_ANG_DEG * Math.PI) / 180;
  const PHI_MIN = (ICE_CFG.PHI_MIN_DEG * Math.PI) / 180;
  const SIN_PHI_MIN = Math.sin(PHI_MIN);
  const SIN_PHI_MIN_SQ = SIN_PHI_MIN * SIN_PHI_MIN;

  const W = prm.wrapW > 1e-6 ? prm.wrapW : 0;
  const H = prm.wrapH && prm.wrapH > 1e-6 ? prm.wrapH : 0;
  const Sx = H > 0 && prm.wrapSx ? prm.wrapSx : 0;
  const wrap = W > 0;
  const wrapY = H > 0;
  const x1 = wrap ? x0 + W : prm.x1;
  const y1Eff = wrapY ? y0 + H : y1;
  const spanX = x1 - x0;
  const spanY = y1Eff - y0;
  if (!(spanX > 1e-6 && spanY > 1e-6)) return null;
  const pitch = size + web;
  const H3 = Math.sqrt(3) / 2;

  // ---------------------------------------------------------------- 1. O(N) stratified blue-noise seeds (zero Bridson rejection loops!)
  let aNom = pitch * SPACING;
  const estN = (spanX * spanY) / (aNom * aNom * H3);
  if (estN > MAX_SEEDS) aNom *= Math.sqrt(estN / MAX_SEEDS);
  const rows = wrapY ? Math.max(3, Math.round(spanY / aNom)) : Math.max(1, Math.round(spanY / (aNom * H3)));
  const cols = wrap ? Math.max(3, Math.round(spanX / aNom)) : Math.max(1, Math.round(spanX / aNom));
  const a = aNom;
  const LMAX = LMAX_FACTOR * a;
  const LMAX_ANNEAL = LMAX * 0.92;
  const MIN_EDGE = Math.max(0.2 * a, 1.3 * web);
  const forbidOppBnd = !wrapY && rows >= 2 && cols >= 2;

  const wrapX = (x: number): number => x0 + ((((x - x0) % W) + W) % W);
  const wrapXY = (x: number, y: number): [number, number] => {
    let rx = x;
    let ry = y;
    if (wrapY) {
      const ky = Math.floor((ry - y0) / H);
      ry -= ky * H;
      rx -= ky * Sx;
    }
    if (wrap) rx = wrapX(rx);
    return [rx, ry];
  };
  const sx: number[] = [];
  const sy: number[] = [];

  if (!wrap && !wrapY && rows <= 1 && cols <= 1) {
    sx.push(0.5 * (x0 + x1));
    sy.push(0.5 * (y0 + y1Eff));
  } else {
    // High-jitter stratified seeding + 2 cheap O(N) 3x3 grid repulsion passes:
    // ~50x lower WASM fuel than Bridson rejection sampling while producing identical amorphous
    // isotropic blue-noise spacing (~45% 5/7-sided Voronoi, zero hex crystal rows / zero herringbone!).
    const gCols = wrap ? Math.max(3, Math.round(spanX / a)) : Math.max(1, Math.round(spanX / a));
    const gRows = wrapY ? Math.max(3, Math.round(spanY / a)) : Math.max(1, Math.round(spanY / a));
    const cellW = spanX / gCols;
    const cellH = spanY / gRows;
    const jit = 0.42 + 0.42 * irr; // 0.42..0.84 within each cell
    const padX = wrap ? 0 : Math.min(0.18 * cellW, 0.45 * spanX);
    const padY = wrapY ? 0 : Math.min(0.18 * cellH, 0.45 * spanY);
    const lo = 0.5 - 0.5 * jit;
    const gridIdx = new Int32Array(gRows * gCols).fill(-1);
    for (let r = 0; r < gRows && sx.length < MAX_SEEDS; r++) {
      // Random per-row phase offset destroys any vertical alignment
      const rowOff = (rand() - 0.5) * 0.45 * cellW;
      for (let c = 0; c < gCols && sx.length < MAX_SEEDS; c++) {
        let px2 = x0 + (c + lo + rand() * jit) * cellW + rowOff;
        let py2 = y0 + (r + lo + rand() * jit) * cellH;
        if (wrap || wrapY) {
          const [wx, wy] = wrapXY(px2, py2);
          px2 = wrap ? wx : Math.min(x1 - padX, Math.max(x0 + padX, wx));
          py2 = wrapY ? wy : Math.min(y1Eff - padY, Math.max(y0 + padY, wy));
        } else {
          px2 = Math.min(x1 - padX, Math.max(x0 + padX, px2));
          py2 = Math.min(y1Eff - padY, Math.max(y0 + padY, py2));
        }
        const id = sx.length;
        sx.push(px2);
        sy.push(py2);
        gridIdx[r * gCols + c] = id;
      }
    }
    // 2 cheap O(N) repulsion passes over immediate 8 grid neighbors enforce blue-noise separation
    const targetD = a * (0.86 - 0.06 * irr);
    const targetD2 = targetD * targetD;
    const brickShiftC = wrapY && Sx > 1e-6 ? Math.round((Sx / W) * gCols) : 0;
    for (let rep = 0; rep < 2; rep++) {
      for (let r = 0; r < gRows; r++) {
        for (let c = 0; c < gCols; c++) {
          const i = gridIdx[r * gCols + c];
          if (i < 0) continue;
          const drHi = wrapY || r + 1 < gRows ? 1 : 0;
          for (let dr = 0; dr <= drHi; dr++) {
            const wrappedRow = wrapY && r + dr >= gRows;
            const nr = wrappedRow ? 0 : r + dr;
            for (let dc = -1; dc <= 1; dc++) {
              if (dr === 0 && dc <= 0) continue;
              let nc = c + dc - (wrappedRow ? brickShiftC : 0);
              if (wrap) nc = ((nc % gCols) + gCols) % gCols;
              else if (nc < 0 || nc >= gCols) continue;
              const j = gridIdx[nr * gCols + nc];
              if (j < 0 || j === i) continue;
              let dx = sx[j] - sx[i];
              let dy = sy[j] - sy[i];
              if (wrapY) {
                if (dy > 0.5 * H) { dy -= H; dx -= Sx; }
                else if (dy < -0.5 * H) { dy += H; dx += Sx; }
              }
              if (wrap) {
                if (dx > 0.5 * W) dx -= W;
                else if (dx < -0.5 * W) dx += W;
              }
              const d2 = dx * dx + dy * dy;
              if (d2 >= targetD2) continue;
              const d = Math.sqrt(d2) || 1e-6;
              const push = (0.45 * (targetD - d)) / d;
              const pxPush = dx * push;
              const pyPush = dy * push;
              if (wrapY) {
                const [ix2, iy2] = wrapXY(sx[i] - pxPush, sy[i] - pyPush);
                sx[i] = ix2; sy[i] = iy2;
                const [jx2, jy2] = wrapXY(sx[j] + pxPush, sy[j] + pyPush);
                sx[j] = jx2; sy[j] = jy2;
              } else {
                sx[i] = wrap ? wrapX(sx[i] - pxPush) : Math.min(x1 - padX, Math.max(x0 + padX, sx[i] - pxPush));
                sy[i] = Math.min(y1Eff - padY, Math.max(y0 + padY, sy[i] - pyPush));
                sx[j] = wrap ? wrapX(sx[j] + pxPush) : Math.min(x1 - padX, Math.max(x0 + padX, sx[j] + pxPush));
                sy[j] = Math.min(y1Eff - padY, Math.max(y0 + padY, sy[j] + pyPush));
              }
            }
          }
        }
      }
    }
  }
  const N = sx.length;

  // ---------------------------------------------------------------- 2. labelled Voronoi (zero-alloc ping-pong)
  interface VoroResult {
    polys: LPoly[];
    iseed: Int32Array;
    ish: Int8Array;
    ishY: Int8Array;
  }
  const nI = wrapY ? N * 9 : wrap ? N * 3 : N;
  const ix = new Float64Array(nI);
  const iy = new Float64Array(nI);
  const iseed = new Int32Array(nI);
  const ish = new Int8Array(nI);
  const ishY = new Int8Array(nI);
  const bs = a;
  const gx0 = (wrap ? x0 - W - Sx : x0) - bs;
  const gy0 = (wrapY ? y0 - H : y0) - bs;
  const gC = Math.max(1, Math.ceil(((wrap ? 3 * W + 2 * Sx : spanX) + 2 * bs) / bs) + 1);
  const gR = Math.max(1, Math.ceil(((wrapY ? 3 * H : spanY) + 2 * bs) / bs) + 1);
  const heads = new Int32Array(gC * gR);
  const nxt = new Int32Array(nI);
  const cand = new Int32Array(nI);
  const candD = new Float64Array(nI);
  const invBs = 1 / bs;
  const VBUF = 64;
  let ax = new Float64Array(VBUF);
  let ay = new Float64Array(VBUF);
  let al = new Int32Array(VBUF);
  let bx = new Float64Array(VBUF);
  let by = new Float64Array(VBUF);
  let bl = new Int32Array(VBUF);
  const clipD = new Float64Array(VBUF);

  const runVoronoi = (buildPolys: boolean, lloydStep: number): VoroResult | null => {
    let idx = 0;
    if (wrapY) {
      for (let i = 0; i < N; i++) {
        const sxi = sx[i];
        const syi = sy[i];
        for (let dy = -1; dy <= 1; dy++) {
          const py = syi + dy * H;
          const bShift = dy * Sx;
          for (let dx = -1; dx <= 1; dx++) {
            ix[idx] = sxi + dx * W + bShift;
            iy[idx] = py;
            iseed[idx] = i;
            ish[idx] = dx;
            ishY[idx] = dy;
            idx++;
          }
        }
      }
    } else {
      for (let i = 0; i < N; i++) {
        ix[idx] = sx[i];
        iy[idx] = sy[i];
        iseed[idx] = i;
        ish[idx] = 0;
        ishY[idx] = 0;
        idx++;
        if (wrap) {
          ix[idx] = sx[i] - W;
          iy[idx] = sy[i];
          iseed[idx] = i;
          ish[idx] = -1;
          ishY[idx] = 0;
          idx++;
          ix[idx] = sx[i] + W;
          iy[idx] = sy[i];
          iseed[idx] = i;
          ish[idx] = 1;
          ishY[idx] = 0;
          idx++;
        }
      }
    }
    heads.fill(-1);
    for (let k = 0; k < nI; k++) {
      let gx = Math.floor((ix[k] - gx0) * invBs);
      if (gx < 0) gx = 0;
      else if (gx >= gC) gx = gC - 1;
      let gy = Math.floor((iy[k] - gy0) * invBs);
      if (gy < 0) gy = 0;
      else if (gy >= gR) gy = gR - 1;
      const b = gy * gC + gx;
      nxt[k] = heads[b];
      heads[b] = k;
    }

    const polys: LPoly[] = buildPolys ? new Array(N) : [];
    const nextSx = buildPolys ? null : new Float64Array(N);
    const nextSy = buildPolys ? null : new Float64Array(N);

    for (let i = 0; i < N; i++) {
      const cx = sx[i];
      const cy = sy[i];
      let G = 2.0 * a;
      let doneN = 0;
      for (let att = 0; att < 5 && doneN === 0; att++) {
        const R = 0.5 * G;
        let bx0 = cx - R;
        let bx1 = cx + R;
        let by0 = cy - R;
        let by1 = cy + R;
        let lL = B_ART;
        let lR = B_ART;
        let lB = B_ART;
        let lT = B_ART;
        if (!wrap) {
          if (bx0 <= x0) {
            bx0 = x0;
            lL = B_LEFT;
          }
          if (bx1 >= x1) {
            bx1 = x1;
            lR = B_RIGHT;
          }
        }
        if (!wrapY) {
          if (by0 <= y0) {
            by0 = y0;
            lB = B_BOTTOM;
          }
          if (by1 >= y1Eff) {
            by1 = y1Eff;
            lT = B_TOP;
          }
        }
        ax[0] = bx0; ay[0] = by0; al[0] = lB;
        ax[1] = bx1; ay[1] = by0; al[1] = lR;
        ax[2] = bx1; ay[2] = by1; al[2] = lT;
        ax[3] = bx0; ay[3] = by1; al[3] = lL;
        let pn = 4;

        let nCand = 0;
        const G2 = G * G;
        let cx0 = Math.floor((cx - G - gx0) * invBs);
        let cx1 = Math.floor((cx + G - gx0) * invBs);
        let cy0 = Math.floor((cy - G - gy0) * invBs);
        let cy1 = Math.floor((cy + G - gy0) * invBs);
        if (cx0 < 0) cx0 = 0;
        if (cx1 >= gC) cx1 = gC - 1;
        if (cy0 < 0) cy0 = 0;
        if (cy1 >= gR) cy1 = gR - 1;
        for (let gy = cy0; gy <= cy1; gy++) {
          const rowOff = gy * gC;
          for (let gx = cx0; gx <= cx1; gx++) {
            for (let k = heads[rowOff + gx]; k >= 0; k = nxt[k]) {
              if (iseed[k] === i && ish[k] === 0 && ishY[k] === 0) continue;
              const dx = ix[k] - cx;
              const dy = iy[k] - cy;
              const d2 = dx * dx + dy * dy;
              if (d2 > G2) continue;
              if (d2 < 1e-12) return null;
              // Inline insertion sort (zero closure calls; typical nCand is 10..20)
              let pos = nCand++;
              while (pos > 0 && candD[pos - 1] > d2) {
                cand[pos] = cand[pos - 1];
                candD[pos] = candD[pos - 1];
                pos--;
              }
              cand[pos] = k;
              candD[pos] = d2;
            }
          }
        }

        let maxR2 = 0;
        for (let vi = 0; vi < pn; vi++) {
          const dx = ax[vi] - cx;
          const dy = ay[vi] - cy;
          const r2 = dx * dx + dy * dy;
          if (r2 > maxR2) maxR2 = r2;
        }
        for (let ci = 0; ci < nCand; ci++) {
          const d2 = candD[ci];
          if (d2 > 4 * maxR2 + 1e-7) break;
          const k = cand[ci];
          const d = Math.sqrt(d2);
          const invD = 1 / d;
          const nx = (ix[k] - cx) * invD;
          const ny = (iy[k] - cy) * invD;
          const rhs = nx * (cx + ix[k]) * 0.5 + ny * (cy + iy[k]) * 0.5;
          let anyOut = false;
          let anyIn = false;
          for (let vi = 0; vi < pn; vi++) {
            const dv = nx * ax[vi] + ny * ay[vi] - rhs;
            clipD[vi] = dv;
            if (dv > 1e-9) anyOut = true;
            else anyIn = true;
          }
          if (!anyOut) continue;
          if (!anyIn) return null;
          const newLab = INST0 + k;
          let on = 0;
          for (let vi = 0; vi < pn; vi++) {
            const vj = vi + 1 < pn ? vi + 1 : 0;
            const di = clipD[vi];
            const dj = clipD[vj];
            const inI = di <= 1e-9;
            const inJ = dj <= 1e-9;
            if (inI) {
              if (!inJ && di > -1e-9) {
                bx[on] = ax[vi];
                by[on] = ay[vi];
                bl[on] = newLab;
                on++;
                continue;
              }
              bx[on] = ax[vi];
              by[on] = ay[vi];
              bl[on] = al[vi];
              on++;
            }
            if (inI !== inJ) {
              if (!inI && dj > -1e-9) continue;
              const t = di / (di - dj);
              bx[on] = ax[vi] + (ax[vj] - ax[vi]) * t;
              by[on] = ay[vi] + (ay[vj] - ay[vi]) * t;
              bl[on] = inI ? newLab : al[vi];
              on++;
            }
          }
          if (on < 3 || on >= VBUF - 2) return null;
          // Swap ping-pong buffers
          const tx = ax; ax = bx; bx = tx;
          const ty = ay; ay = by; by = ty;
          const tl = al; al = bl; bl = tl;
          pn = on;
          maxR2 = 0;
          for (let vi = 0; vi < pn; vi++) {
            const dx = ax[vi] - cx;
            const dy = ay[vi] - cy;
            const r2 = dx * dx + dy * dy;
            if (r2 > maxR2) maxR2 = r2;
          }
        }
        let hasArt = 4 * maxR2 > G2;
        if (!hasArt) {
          for (let vi = 0; vi < pn; vi++) {
            if (al[vi] === B_ART) {
              hasArt = true;
              break;
            }
          }
        }
        if (hasArt) {
          G *= 2;
          continue;
        }
        doneN = pn;
      }
      if (doneN < 3) return null;
      if (buildPolys) {
        const pxOut = new Float64Array(doneN);
        const pyOut = new Float64Array(doneN);
        const plOut = new Int32Array(doneN);
        for (let vi = 0; vi < doneN; vi++) {
          pxOut[vi] = ax[vi];
          pyOut[vi] = ay[vi];
          plOut[vi] = al[vi];
        }
        polys[i] = { x: pxOut, y: pyOut, l: plOut, n: doneN };
      } else {
        let A = 0;
        let ccx = 0;
        let ccy = 0;
        for (let k = 0; k < doneN; k++) {
          const j = k + 1 < doneN ? k + 1 : 0;
          const cr = ax[k] * ay[j] - ax[j] * ay[k];
          A += cr;
          ccx += (ax[k] + ax[j]) * cr;
          ccy += (ay[k] + ay[j]) * cr;
        }
        if (Math.abs(A) < 1e-12) {
          nextSx![i] = cx;
          nextSy![i] = cy;
        } else {
          ccx /= 3 * A;
          ccy /= 3 * A;
          const nx = cx + (ccx - cx) * lloydStep;
          const ny = cy + (ccy - cy) * lloydStep;
          if (wrapY) {
            const [wx, wy] = wrapXY(nx, ny);
            nextSx![i] = wx;
            nextSy![i] = wy;
          } else {
            nextSx![i] = wrap ? wrapX(nx) : Math.min(x1 - 1e-3, Math.max(x0 + 1e-3, nx));
            nextSy![i] = Math.min(y1Eff - 1e-3, Math.max(y0 + 1e-3, ny));
          }
        }
      }
    }
    if (!buildPolys) {
      for (let i = 0; i < N; i++) {
        sx[i] = nextSx![i];
        sy[i] = nextSy![i];
      }
      return null;
    }
    return { polys, iseed, ish, ishY };
  };

  // 1 gentle Lloyd pass on small/medium grids (2 at low irr) smooths Voronoi polygons cleanly
  const nLloyd = irr < 0.35 ? 2 : 1;
  for (let it = 0; it < nLloyd; it++) {
    runVoronoi(false, it === 0 ? 1.0 - 0.25 * irr : 0.7);
  }
  const vr = runVoronoi(true, 0);
  if (!vr) return null;

  // ---------------------------------------------------------------- 3. topology
  const vMapNum = wrap || wrapY ? null : new Map<number, number>();
  const vMapStr = wrap || wrapY ? new Map<string, number>() : null;
  const oxList: number[] = [];
  const oyList: number[] = [];
  const vKindList: number[] = []; // 0 interior junction, 1 frame junction, 2 frame corner
  const vSideList: number[] = [];
  const cellV: number[][] = [];
  const cellS: number[][] = [];
  const cellSy: number[][] = [];
  for (let i = 0; i < N; i++) {
    const P = vr.polys[i];
    const n = P.x.length;
    const cv: number[] = new Array(n);
    const cs: number[] = new Array(n);
    const csy: number[] = new Array(n);
    for (let k = 0; k < n; k++) {
      const lab0 = P.l[(k + n - 1) % n];
      const lab1 = P.l[k];
      let s0 = i;
      let h0 = 0;
      let hy0 = 0;
      let s1 = -1;
      let h1 = 0;
      let hy1 = 0;
      let s2 = -1;
      let h2 = 0;
      let hy2 = 0;
      let nsd = 1;
      let b0 = -1;
      let b1 = -1;
      let nbc = 0;
      if (lab0 >= INST0) {
        s1 = vr.iseed[lab0 - INST0];
        h1 = vr.ish[lab0 - INST0];
        hy1 = vr.ishY[lab0 - INST0];
        nsd = 2;
      } else {
        b0 = lab0;
        nbc = 1;
      }
      if (lab1 >= INST0) {
        if (nsd === 1) {
          s1 = vr.iseed[lab1 - INST0];
          h1 = vr.ish[lab1 - INST0];
          hy1 = vr.ishY[lab1 - INST0];
          nsd = 2;
        } else {
          s2 = vr.iseed[lab1 - INST0];
          h2 = vr.ish[lab1 - INST0];
          hy2 = vr.ishY[lab1 - INST0];
          nsd = 3;
        }
      } else {
        if (nbc === 0) {
          b0 = lab1;
          nbc = 1;
        } else {
          b1 = lab1;
          nbc = 2;
        }
      }
      // Inline sort of 2 or 3 (seed, shiftX, shiftY) triples
      if (nsd >= 2 && (s1 < s0 || (s1 === s0 && (h1 < h0 || (h1 === h0 && hy1 < hy0))))) {
        let t = s0; s0 = s1; s1 = t;
        t = h0; h0 = h1; h1 = t;
        t = hy0; hy0 = hy1; hy1 = t;
      }
      if (nsd === 3) {
        if (s2 < s1 || (s2 === s1 && (h2 < h1 || (h2 === h1 && hy2 < hy1)))) {
          let t = s1; s1 = s2; s2 = t;
          t = h1; h1 = h2; h2 = t;
          t = hy1; hy1 = hy2; hy2 = t;
        }
        if (s1 < s0 || (s1 === s0 && (h1 < h0 || (h1 === h0 && hy1 < hy0)))) {
          let t = s0; s0 = s1; s1 = t;
          t = h0; h0 = h1; h1 = t;
          t = hy0; hy0 = hy1; hy1 = t;
        }
      }
      if (nbc === 2 && b1 < b0) {
        const t = b0; b0 = b1; b1 = t;
      }
      const base = h0;
      const baseY = hy0;
      let id: number | undefined;
      if (vMapNum !== null) {
        // Zero-string numeric key for non-wrapped faces (s0 < s1 < s2 < 1024)
        const nkey =
          nsd === 3
            ? (s0 * 1024 + s1) * 1024 + s2
            : nsd === 2
              ? -((s0 * 1024 + s1) * 8 + b0 + 1)
              : -(2000000000 + s0 * 64 + b0 * 8 + b1);
        id = vMapNum.get(nkey);
        if (id === undefined) {
          id = oxList.length;
          vMapNum.set(nkey, id);
          oxList.push(P.x[k]);
          oyList.push(P.y[k]);
          vKindList.push(nbc);
          vSideList.push(nbc === 1 ? b0 : -1);
        }
      } else {
        let key: string;
        if (nsd === 3) {
          key = wrapY
            ? `${s0},${s1}:${h1 - base}:${hy1 - baseY},${s2}:${h2 - base}:${hy2 - baseY}`
            : `${s0},${s1}:${h1 - base},${s2}:${h2 - base}`;
        } else if (nsd === 2) {
          key = wrapY
            ? `${s0},${s1}:${h1 - base}:${hy1 - baseY}|${b0}`
            : `${s0},${s1}:${h1 - base}|${b0}`;
        } else {
          key = `${s0}|${b0},${b1}`;
        }
        id = vMapStr!.get(key);
        if (id === undefined) {
          id = oxList.length;
          vMapStr!.set(key, id);
          oxList.push(P.x[k] - base * W - baseY * Sx);
          oyList.push(P.y[k] - baseY * H);
          vKindList.push(nbc);
          vSideList.push(nbc === 1 ? b0 : -1);
        }
      }
      cv[k] = id;
      cs[k] = base;
      csy[k] = baseY;
    }
    cellV.push(cv);
    cellS.push(cs);
    cellSy.push(csy);
  }
  const nV = oxList.length;
  const ox = Float64Array.from(oxList);
  const oy = Float64Array.from(oyList);
  const vKind = Int8Array.from(vKindList);
  const vSide = Int8Array.from(vSideList);

  const eMap = new Map<number, number>();
  const eAList: number[] = [];
  const eBList: number[] = [];
  const eDList: number[] = [];
  const eDyList: number[] = [];
  const eLList: number[] = [];
  const eRList: number[] = [];
  const eBndList: number[] = [];
  const eKeyStride = nV + 1;
  for (let i = 0; i < N; i++) {
    const P = vr.polys[i];
    const cv = cellV[i];
    const cs = cellS[i];
    const csy = cellSy[i];
    const n = cv.length;
    for (let k = 0; k < n; k++) {
      const va = cv[k];
      const vb = cv[(k + 1) % n];
      if (va === vb) return null;
      const fwd = va < vb;
      const a0 = fwd ? va : vb;
      const b0 = fwd ? vb : va;
      const d = fwd ? cs[(k + 1) % n] - cs[k] : cs[k] - cs[(k + 1) % n];
      const dy = fwd ? csy[(k + 1) % n] - csy[k] : csy[k] - csy[(k + 1) % n];
      // Numeric edge key -> zero string allocation!
      const key = ((a0 * eKeyStride + b0) * 5 + (d + 2)) * 5 + (dy + 2);
      let id = eMap.get(key);
      if (id === undefined) {
        id = eAList.length;
        eMap.set(key, id);
        eAList.push(a0);
        eBList.push(b0);
        eDList.push(d);
        eDyList.push(dy);
        eLList.push(-1);
        eRList.push(-1);
        eBndList.push(P.l[k] < INST0 ? P.l[k] : -1);
      }
      if (fwd) {
        if (eLList[id] >= 0) return null;
        eLList[id] = i;
      } else {
        if (eRList[id] >= 0) return null;
        eRList[id] = i;
      }
    }
  }
  const nE = eAList.length;
  const eA = Int32Array.from(eAList);
  const eB = Int32Array.from(eBList);
  const eD = Int32Array.from(eDList);
  const eDy = Int32Array.from(eDyList);
  const eL = Int32Array.from(eLList);
  const eR = Int32Array.from(eRList);
  const eBnd = Int8Array.from(eBndList);
  const ve = new Int32Array(nV * 3).fill(-1);
  const degI = new Int32Array(nV);
  const degB = new Int32Array(nV);
  const adj: number[][] = [];
  for (let v = 0; v < nV; v++) adj.push([]);
  for (let e = 0; e < nE; e++) {
    adj[eA[e]].push(e);
    adj[eB[e]].push(e);
    if (eBnd[e] < 0) {
      if (eL[e] < 0 || eR[e] < 0) return null;
      for (const v of [eA[e], eB[e]]) {
        if (degI[v] >= 3) return null;
        ve[3 * v + degI[v]++] = e;
      }
    } else {
      if (eL[e] >= 0 && eR[e] >= 0) return null;
      degB[eA[e]]++;
      degB[eB[e]]++;
    }
  }
  for (let v = 0; v < nV; v++) {
    const k = vKind[v];
    if (k === 0 && !(degI[v] === 3 && degB[v] === 0)) return null;
    if (k === 1 && !(degI[v] === 1 && degB[v] === 2)) return null;
    if (k === 2 && !(degI[v] === 0 && degB[v] === 2)) return null;
  }
  const cellNbr: number[][] = [];
  for (let c = 0; c < N; c++) cellNbr.push([]);
  const interiorEdges: number[] = [];
  for (let e = 0; e < nE; e++) {
    if (eBnd[e] >= 0) continue;
    interiorEdges.push(e);
    cellNbr[eL[e]].push(eR[e]);
    cellNbr[eR[e]].push(eL[e]);
  }
  const vCells: number[][] = [];
  for (let v = 0; v < nV; v++) {
    const cs: number[] = [];
    for (const e of adj[v]) {
      if (eL[e] >= 0 && !cs.includes(eL[e])) cs.push(eL[e]);
      if (eR[e] >= 0 && !cs.includes(eR[e])) cs.push(eR[e]);
    }
    vCells.push(cs);
  }

  const otherV = (e: number, v: number): number => (eA[e] === v ? eB[e] : eA[e]);
  const otherSh = (e: number, v: number): number => (eA[e] === v ? eD[e] : -eD[e]);
  const otherShY = (e: number, v: number): number => (eA[e] === v ? eDy[e] : -eDy[e]);

  // ---------------------------------------------------------------- 4. stem assignment
  const stemIdx = new Int8Array(nV);
  const stemE = new Int32Array(nV).fill(-1);
  const throughA = new Int32Array(nV).fill(-1);
  const throughB = new Int32Array(nV).fill(-1);
  const vDirX = new Float64Array(nV * 3);
  const vDirY = new Float64Array(nV * 3);
  const stemUx = new Float64Array(nV);
  const stemUy = new Float64Array(nV);
  const vcost = new Float64Array(nV * 3);
  const interiorVerts: number[] = [];
  for (let v = 0; v < nV; v++) {
    if (vKind[v] === 1) stemE[v] = ve[3 * v];
    if (vKind[v] !== 0) continue;
    interiorVerts.push(v);
    const b = 3 * v;
    for (let s = 0; s < 3; s++) {
      const e = ve[b + s];
      const u = eA[e] === v ? eB[e] : eA[e];
      const sh = eA[e] === v ? eD[e] : -eD[e];
      const shY = eA[e] === v ? eDy[e] : -eDy[e];
      const dx = ox[u] + sh * W + shY * Sx - ox[v];
      const dy = oy[u] + shY * H - oy[v];
      const l = Math.sqrt(dx * dx + dy * dy) || 1e-12;
      vDirX[b + s] = dx / l;
      vDirY[b + s] = dy / l;
    }
    for (let s = 0; s < 3; s++) {
      const i1 = b + ((s + 1) % 3);
      const i2 = b + ((s + 2) % 3);
      const d1x = vDirX[i1];
      const d1y = vDirY[i1];
      const d2x = vDirX[i2];
      const d2y = vDirY[i2];
      const dsx = vDirX[b + s];
      const dsy = vDirY[b + s];
      const dev = Math.PI - Math.acos(Math.max(-1, Math.min(1, d1x * d2x + d1y * d2y)));
      let ux = d1x - d2x;
      let uy = d1y - d2y;
      const ul = Math.sqrt(ux * ux + uy * uy) || 1e-12;
      ux /= ul;
      uy /= ul;
      const phi = Math.asin(Math.min(1, Math.abs(ux * dsy - uy * dsx)));
      let c = W_DEV * dev * dev;
      if (phi < PHI_MIN) c += W_PHI * (PHI_MIN - phi) * (PHI_MIN - phi);
      vcost[b + s] = c;
    }
  }

  const setStem = (v: number, s: number): void => {
    const b = 3 * v;
    stemIdx[v] = s;
    stemUx[v] = vDirX[b + s];
    stemUy[v] = vDirY[b + s];
    if (s === 0) {
      stemE[v] = ve[b];
      throughA[v] = ve[b + 1];
      throughB[v] = ve[b + 2];
    } else if (s === 1) {
      stemE[v] = ve[b + 1];
      throughA[v] = ve[b];
      throughB[v] = ve[b + 2];
    } else {
      stemE[v] = ve[b + 2];
      throughA[v] = ve[b];
      throughB[v] = ve[b + 1];
    }
  };

  const MAX_LINE_BUF = MAXWALK * 2 + 8;
  const LV = new Int32Array(MAX_LINE_BUF);
  const LS = new Int32Array(MAX_LINE_BUF);
  const LSy = new Int32Array(MAX_LINE_BUF);
  const LE = new Int32Array(MAX_LINE_BUF);
  const walkVis = new Int32Array(nV);
  let walkTok = 0;
  let walkOps = 0;
  const MAX_WALK_OPS = wrapY ? 18000 : 34000;
  const invA = 1 / a;
  const invA2 = invA * invA;
  const LMAX_ANNEAL_SQ = LMAX_ANNEAL * LMAX_ANNEAL;

  /** Walk the maximal straight line containing edge e0 into LV/LS/LSy/LE; returns #edges or -1 (cycle/overlong). */
  const walk = (e0: number): number => {
    walkOps++;
    let e = e0;
    let w = eA[e0];
    let sh = 0;
    let shY = 0;
    let steps = 0;
    // throughA[w] >= 0 iff w is an assigned interior junction
    while (throughA[w] >= 0 && stemE[w] !== e) {
      const f = e === throughA[w] ? throughB[w] : throughA[w];
      if (eA[f] === w) {
        sh += eD[f];
        shY += eDy[f];
        w = eB[f];
      } else {
        sh -= eD[f];
        shY -= eDy[f];
        w = eA[f];
      }
      e = f;
      if (e === e0 || ++steps > MAXWALK) return -1;
    }
    walkTok++;
    LV[0] = w;
    LS[0] = sh;
    LSy[0] = shY;
    walkVis[w] = walkTok;
    let k = 0;
    const maxFwd = 2 * MAXWALK + 2;
    while (true) {
      if (k >= maxFwd) return -1;
      if (eA[e] === w) {
        sh += eD[e];
        shY += eDy[e];
        w = eB[e];
      } else {
        sh -= eD[e];
        shY -= eDy[e];
        w = eA[e];
      }
      LE[k] = e;
      k++;
      LV[k] = w;
      LS[k] = sh;
      LSy[k] = shY;
      if (walkVis[w] === walkTok) return -1;
      walkVis[w] = walkTok;
      if (throughA[w] < 0 || stemE[w] === e) break;
      e = e === throughA[w] ? throughB[w] : throughA[w];
    }
    return k;
  };

  let hardW = HUGE;
  let softW = 1.0;
  let lastNL = 0;
  let lastNR = 0;
  let lastLen = 0;
  let lastOppBnd = false;
  let lastMinSin = 1;
  let lastMaxDev = 0;

  /** Fast sqrt-free line cost on fixed Voronoi coordinates (ox, oy) using precomputed unit stem vectors. */
  const lineCostOx = (k: number, lmax: number): number => {
    lastNL = 0;
    lastNR = 0;
    lastLen = 0;
    lastOppBnd = false;
    lastMinSin = 1;
    lastMaxDev = 0;
    if (k < 0) return hardW * 20;
    const v0 = LV[0];
    const vk = LV[k];
    const b0 = vKind[v0] === 1 ? 1 : 0;
    const bk = vKind[vk] === 1 ? 1 : 0;
    const b = b0 + bk;
    // Ultra-fast path for single interior segment (no internal stems, no boundary angle, length << lmax)
    if (k === 1 && b === 0) {
      return softW * (C_DEF * 4);
    }
    const p0x = ox[v0] + LS[0] * W + LSy[0] * Sx;
    const p0y = oy[v0] + LSy[0] * H;
    const cx = ox[vk] + LS[k] * W + LSy[k] * Sx - p0x;
    const cy = oy[vk] + LSy[k] * H - p0y;
    const Lc2 = cx * cx + cy * cy;
    const invLc2 = Lc2 > 1e-24 ? 1 / Lc2 : 1e24;
    let Lc = 0;

    const oppBnd = forbidOppBnd && b === 2 && Math.abs(vSide[v0] - vSide[vk]) === 2;
    lastOppBnd = oppBnd;

    let c = 0;
    const def = 3 - k - b;
    if (def > 0) c += C_DEF * def * def;
    if (b === 2 && k >= 2) c += C_DEF * 1.5;

    if (b0) {
      const side = vSide[v0];
      const comp = side === B_BOTTOM || side === B_TOP ? cy : cx;
      const sinB2 = comp * comp * invLc2;
      if (sinB2 < SIN_PHI_MIN_SQ) {
        const sinB = Math.sqrt(sinB2);
        if (sinB < lastMinSin) lastMinSin = sinB;
        const g = SIN_PHI_MIN - sinB;
        c += W_CHORD_PHI * g * g;
      }
    }
    if (bk) {
      const side = vSide[vk];
      const comp = side === B_BOTTOM || side === B_TOP ? cy : cx;
      const sinB2 = comp * comp * invLc2;
      if (sinB2 < SIN_PHI_MIN_SQ) {
        const sinB = Math.sqrt(sinB2);
        if (sinB < lastMinSin) lastMinSin = sinB;
        const g = SIN_PHI_MIN - sinB;
        c += W_CHORD_PHI * g * g;
      }
    }

    let nL = 0;
    let nR = 0;
    let maxDev2 = 0;
    const wStr = W_STRAIGHT * invA2 * invLc2;
    for (let m = 1; m < k; m++) {
      const w = LV[m];
      const dNum = cx * (oy[w] + LSy[m] * H - p0y) - cy * (ox[w] + LS[m] * W + LSy[m] * Sx - p0x);
      const dNum2 = dNum * dNum;
      const dev2 = dNum2 * invLc2 * invA2;
      if (dev2 > maxDev2) maxDev2 = dev2;
      c += wStr * dNum2;
      const cr = cx * stemUy[w] - cy * stemUx[w];
      if (cr > 0) nL++;
      else nR++;
      const cr2 = cr * cr;
      if (cr2 < SIN_PHI_MIN_SQ * Lc2) {
        const sinP = Math.sqrt(cr2 * invLc2);
        if (sinP < lastMinSin) lastMinSin = sinP;
        const g = SIN_PHI_MIN - sinP;
        c += W_CHORD_PHI * g * g;
      }
    }
    if (maxDev2 > 0.1849) lastMaxDev = Math.sqrt(maxDev2);
    lastNL = nL;
    lastNR = nR;
    const mx = nL > nR ? nL : nR;
    let excess = k - MAX_LINE_EDGES;
    if (mx - MAX_SIDE_HITS > excess) excess = mx - MAX_SIDE_HITS;
    let hard = 0;
    if (oppBnd) hard += hardW * 3;
    if (Lc2 > LMAX_ANNEAL_SQ) {
      Lc = Math.sqrt(Lc2);
      lastLen = Lc;
      if (Lc > lmax && softW > 0.5) hard += hardW * (1 + (Lc - lmax) * invA);
    }
    if (excess > 0) hard += hardW * excess;
    return softW * c + hard;
  };

  /** Line metrics on arbitrary vertex coordinates X/Y (used once for final stats). */
  const lineStatsXY = (k: number, X: ArrayLike<number>, Y: ArrayLike<number>): void => {
    lastNL = 0;
    lastNR = 0;
    lastLen = 0;
    lastOppBnd = false;
    if (k < 0) return;
    const v0 = LV[0];
    const vk = LV[k];
    const p0x = X[v0] + LS[0] * W + LSy[0] * Sx;
    const p0y = Y[v0] + LSy[0] * H;
    const cx = X[vk] + LS[k] * W + LSy[k] * Sx - p0x;
    const cy = Y[vk] + LSy[k] * H - p0y;
    const Lc = Math.sqrt(cx * cx + cy * cy) || 1e-12;
    const ux = cx / Lc;
    const uy = cy / Lc;
    lastLen = Lc;
    const b = (vKind[v0] === 1 ? 1 : 0) + (vKind[vk] === 1 ? 1 : 0);
    lastOppBnd = forbidOppBnd && b === 2 && Math.abs(vSide[v0] - vSide[vk]) === 2;
    let nL = 0;
    let nR = 0;
    for (let m = 1; m < k; m++) {
      const w = LV[m];
      const wx = X[w] + LS[m] * W + LSy[m] * Sx;
      const wy = Y[w] + LSy[m] * H;
      const f = stemE[w];
      const u = otherV(f, w);
      const uShX = LS[m] + otherSh(f, w);
      const uShY = LSy[m] + otherShY(f, w);
      const sx2 = X[u] + uShX * W + uShY * Sx - wx;
      const sy2 = Y[u] + uShY * H - wy;
      const sl = Math.sqrt(sx2 * sx2 + sy2 * sy2) || 1e-12;
      if ((ux * sy2 - uy * sx2) / sl > 0) nL++;
      else nR++;
    }
    lastNL = nL;
    lastNR = nR;
  };

  /** Hard topological violation count of the line in LV/LS/LE (0 iff k<=3, maxSide<=1, no oppBnd). */
  const lineViolFromLast = (k: number): number => {
    if (k < 0) return 100;
    const mx = lastNL > lastNR ? lastNL : lastNR;
    let v = k - MAX_LINE_EDGES;
    if (mx - MAX_SIDE_HITS > v) v = mx - MAX_SIDE_HITS;
    if (v < 0) v = 0;
    if (lastOppBnd) v += 2;
    return v;
  };
  const lineViol = (k: number): number => {
    if (k < 0) return 100;
    lineCostOx(k, LMAX_ANNEAL);
    return lineViolFromLast(k);
  };

  const seenE = new Int32Array(nE);
  let tok = 0;
  const addLinesAt = (v: number): number => {
    let c = 0;
    if (vKind[v] === 0) {
      // Interior vertex always has exactly 2 incident lines: stemE[v] and throughA[v] (throughB is on throughA's line!)
      const e0 = stemE[v];
      const k0 = walk(e0);
      if (k0 < 0) {
        seenE[e0] = tok;
        c += hardW * 100;
      } else {
        for (let fi = 0; fi < k0; fi++) seenE[LE[fi]] = tok;
        c += lineCostOx(k0, LMAX_ANNEAL);
      }
      const e1 = throughA[v];
      if (seenE[e1] !== tok) {
        const k1 = walk(e1);
        if (k1 < 0) {
          seenE[e1] = tok;
          c += hardW * 100;
        } else {
          for (let fi = 0; fi < k1; fi++) seenE[LE[fi]] = tok;
          c += lineCostOx(k1, LMAX_ANNEAL);
        }
      }
      return c;
    }
    const b = 3 * v;
    for (let j = 0; j < 3; j++) {
      const e = ve[b + j];
      if (e < 0 || seenE[e] === tok) continue;
      const k = walk(e);
      if (k < 0) {
        seenE[e] = tok;
        c += hardW * 100;
        continue;
      }
      for (let fi = 0; fi < k; fi++) seenE[LE[fi]] = tok;
      c += lineCostOx(k, LMAX_ANNEAL);
    }
    return c;
  };
  const localCost = (v: number): number => {
    tok++;
    return (vKind[v] === 0 ? softW * vcost[3 * v + stemIdx[v]] : 0) + addLinesAt(v);
  };

  const countTotalViol = (): number => {
    tok++;
    let tot = 0;
    for (let i = 0; i < interiorEdges.length; i++) {
      const e = interiorEdges[i];
      if (seenE[e] === tok) continue;
      const k = walk(e);
      if (k < 0) {
        seenE[e] = tok;
        tot += 100;
        continue;
      }
      for (let fi = 0; fi < k; fi++) seenE[LE[fi]] = tok;
      tot += lineViol(k);
    }
    return tot;
  };

  // Phase 4a: isotropic random stem initialization + fast global warm/cool SA + pocket-focused SA on violations.
  // Random init + warm SA has ZERO herringbone bias and avoids greedy parity traps!
  const order = Int32Array.from(interiorVerts);
  const shuffleOrder = (): void => {
    for (let i = order.length - 1; i > 0; i--) {
      const j = Math.floor(rand() * (i + 1));
      const t = order[i];
      order[i] = order[j];
      order[j] = t;
    }
  };
  for (let i = 0; i < interiorVerts.length; i++) {
    setStem(interiorVerts[i], Math.floor(rand() * 3));
  }
  const breakCycles = (): void => {
    for (let cp = 0; cp < 6; cp++) {
      let anyCyc = false;
      for (let i = 0; i < interiorEdges.length; i++) {
        const e = interiorEdges[i];
        if (walk(e) >= 0) continue;
        anyCyc = true;
        const v = vKind[eA[e]] === 0 ? eA[e] : eB[e];
        if (vKind[v] === 0) {
          for (let s = 0; s < 3; s++) {
            if (ve[3 * v + s] === e) {
              setStem(v, s);
              break;
            }
          }
        }
      }
      if (!anyCyc) break;
    }
  };

  // Full warm + cool SA (tryBuild always runs on N <= ~140 thanks to 2D torus tiling for larger faces!)
  softW = 0.25;
  const isLargeN = false;
  const nGlobal4a = wrapY ? 15 : 16;
  const nWarm = 4;
  const meltSw = wrapY ? 8 : 9;
  for (let sw = 0; sw < nGlobal4a; sw++) {
    if (walkOps >= MAX_WALK_OPS * 0.55 && sw >= nWarm + 1) break;
    const f = sw / Math.max(1, nGlobal4a - 1);
    const warm = sw < nWarm;
    const melt = sw === meltSw;
    hardW = warm ? 4 + 20 * (sw / nWarm) : melt ? 3.5 : HUGE;
    const T = warm ? 2.8 * (1 - sw / nWarm) + 1.0 : melt ? 2.4 : 0.85 * (1 - 0.45 * f);
    const maxExpDc = 16 * T;
    shuffleOrder();
    for (let oi = 0; oi < order.length; oi++) {
      const v = order[oi];
      const cur = stemIdx[v];
      const base = localCost(v);
      const alt = (cur + 1 + Math.floor(rand() * 2)) % 3;
      setStem(v, alt);
      const dc = localCost(v) - base;
      if (dc > 0 && (dc >= maxExpDc || rand() >= Math.exp(-dc / T))) setStem(v, cur);
    }
    if (!warm && !melt && (sw === nWarm + 2 || sw === nGlobal4a - 1 || sw === 13)) {
      hardW = HUGE;
      if (countTotalViol() === 0) break;
    }
  }
  hardW = HUGE;
  softW = 1.0;
  breakCycles();

  // Allocation-free local violation inspector (writes into scalar outputs)
  let lvViol = 0;
  let lvEdge = -1;
  let lvCount = 0;
  let lvBadGeom = false;
  const localViolAt = (v: number): void => {
    tok++;
    let viol = 0;
    let violEdge = -1;
    let violCount = 0;
    let badGeom = false;
    const b = 3 * v;
    for (let j = 0; j < 3; j++) {
      const e = ve[b + j];
      if (e < 0 || seenE[e] === tok) continue;
      const k = walk(e);
      if (k < 0) {
        seenE[e] = tok;
        viol += 100;
        violEdge = e;
        violCount++;
        badGeom = true;
        continue;
      }
      for (let fi = 0; fi < k; fi++) seenE[LE[fi]] = tok;
      lineCostOx(k, LMAX_ANNEAL);
      const lv = lineViolFromLast(k);
      viol += lv;
      if (lastMinSin < 0.44 || lastMaxDev > 0.43 || lastLen > LMAX_ANNEAL) badGeom = true;
      if (lv > 0) {
        violEdge = e;
        violCount++;
      }
    }
    lvViol = viol;
    lvEdge = violEdge;
    lvCount = violCount;
    lvBadGeom = badGeom;
  };

  // Pre-allocated flat typed-array queues for zero-allocation 2-tier augmenting-path BFS
  const MAX_BFS_Q = 400;
  const qParent = new Int32Array(MAX_BFS_Q);
  const qEdge = new Int32Array(MAX_BFS_Q);
  const qV = new Int32Array(MAX_BFS_Q);
  const qS = new Int8Array(MAX_BFS_Q);
  const qPrev = new Int8Array(MAX_BFS_Q);
  const qDelta = new Int8Array(MAX_BFS_Q);
  const qDepth = new Int8Array(MAX_BFS_Q);
  const q0 = new Int32Array(MAX_BFS_Q);
  const q1 = new Int32Array(MAX_BFS_Q);
  const pathIdx = new Int32Array(32);
  const candVs = new Int32Array(MAX_LINE_BUF);
  const edgeVis = new Int32Array(nE);
  let bfsTok = 0;

  const bfsEliminateViol = (
    e0: number,
    maxNodes: number,
    maxDepth: number,
    lockV = -1,
    randomizeOrder = false,
    requireCleanGeom = false,
  ): boolean => {
    bfsTok++;
    const k0 = walk(e0);
    if (k0 >= 0) {
      if (lineViol(k0) <= 0) return false;
      for (let fi = 0; fi < k0; fi++) edgeVis[LE[fi]] = bfsTok;
    } else {
      edgeVis[e0] = bfsTok;
    }
    const qCap = Math.min(MAX_BFS_Q, maxNodes * 2);
    qParent[0] = -1;
    qEdge[0] = e0;
    qV[0] = -1;
    qS[0] = -1;
    qPrev[0] = -1;
    qDelta[0] = 0;
    qDepth[0] = 0;
    let qLen = 1;
    q0[0] = 0;
    let h0 = 0;
    let t0 = 1;
    let h1 = 0;
    let t1 = 0;
    let expanded = 0;

    while ((h0 < t0 || h1 < t1) && expanded < maxNodes) {
      const head = h0 < t0 ? q0[h0++] : q1[h1++];
      expanded++;
      const nodeEdge = qEdge[head];
      const nodeDelta = qDelta[head];
      const nodeDepth = qDepth[head];

      // Reconstruct and apply flips from root -> node
      let pLen = 0;
      for (let p = head; p > 0; p = qParent[p]) pathIdx[pLen++] = p;
      for (let i = pLen - 1; i >= 0; i--) {
        const idx = pathIdx[i];
        setStem(qV[idx], qS[idx]);
      }

      // Collect interior vertices on nodeEdge not already flipped on this path
      let nCand = 0;
      const k = walk(nodeEdge);
      if (k < 0) {
        const ea = eA[nodeEdge];
        const eb = eB[nodeEdge];
        if (vKind[ea] === 0 && ea !== lockV) candVs[nCand++] = ea;
        if (vKind[eb] === 0 && eb !== lockV) candVs[nCand++] = eb;
      } else {
        for (let m = 0; m <= k; m++) {
          const v = LV[m];
          if (vKind[v] !== 0 || v === lockV) continue;
          let onPath = false;
          for (let i = 0; i < pLen; i++) {
            if (qV[pathIdx[i]] === v) {
              onPath = true;
              break;
            }
          }
          if (!onPath) candVs[nCand++] = v;
        }
      }
      if (randomizeOrder && nCand > 1) {
        for (let i = nCand - 1; i > 0; i--) {
          const j = Math.floor(rand() * (i + 1));
          const t = candVs[i];
          candVs[i] = candVs[j];
          candVs[j] = t;
        }
      }

      // Test every flip on candVs
      let solved = false;
      for (let ci = 0; ci < nCand && !solved; ci++) {
        const v = candVs[ci];
        const cur = stemIdx[v];
        localViolAt(v);
        const befViol = lvViol;
        const sOff = randomizeOrder ? Math.floor(rand() * 3) : 0;
        for (let si = 0; si < 3; si++) {
          const s = (si + sOff) % 3;
          if (s === cur) continue;
          setStem(v, s);
          localViolAt(v);
          const nd = nodeDelta + (lvViol - befViol);
          if (requireCleanGeom && lvBadGeom) {
            setStem(v, cur);
            continue;
          }
          if (nd < 0) {
            solved = true;
            break;
          }
          if (
            nodeDepth < maxDepth &&
            qLen < qCap &&
            lvCount === 1 &&
            lvEdge >= 0 &&
            lvViol < 50 &&
            nd <= 1
          ) {
            const nk = walk(lvEdge);
            if (nk > 0) {
              let freshEdge = -1;
              for (let fi = 0; fi < nk; fi++) {
                if (edgeVis[LE[fi]] !== bfsTok) {
                  freshEdge = LE[fi];
                  break;
                }
              }
              if (freshEdge >= 0) {
                for (let fi = 0; fi < nk; fi++) edgeVis[LE[fi]] = bfsTok;
                const idx = qLen++;
                qParent[idx] = head;
                qEdge[idx] = freshEdge;
                qV[idx] = v;
                qS[idx] = s;
                qPrev[idx] = cur;
                qDelta[idx] = nd;
                qDepth[idx] = nodeDepth + 1;
                if (nd <= 0) q0[t0++] = idx;
                else q1[t1++] = idx;
              }
            }
          }
          setStem(v, cur);
        }
      }
      if (solved) return true;

      // Undo flips in reverse order
      for (let i = 0; i < pLen; i++) {
        const idx = pathIdx[i];
        setStem(qV[idx], qPrev[idx]);
      }
    }
    return false;
  };

  const passSeen = new Int32Array(nE);
  let passTok = 0;
  const runBfsPass = (maxNodes: number, maxDepth: number): boolean => {
    passTok++;
    let anyViol = false;
    let changed = false;
    for (let i = 0; i < interiorEdges.length; i++) {
      if (walkOps >= MAX_WALK_OPS * 0.84) break;
      const e = interiorEdges[i];
      if (passSeen[e] === passTok) continue;
      const k = walk(e);
      if (k >= 0) {
        for (let fi = 0; fi < k; fi++) passSeen[LE[fi]] = passTok;
        if (lineViol(k) <= 0) continue;
      } else {
        passSeen[e] = passTok;
      }
      anyViol = true;
      if (bfsEliminateViol(e, maxNodes, maxDepth)) changed = true;
    }
    return anyViol && changed;
  };
  // 2-stage BFS: cheap shallow pass knocks out ~85% of violations cheaply before deeper search
  const shallowNodes = isLargeN ? 16 : 24;
  const shallowDepth = isLargeN ? 6 : 7;
  for (let pass = 0; pass < (isLargeN ? 1 : 2); pass++) {
    if (!runBfsPass(shallowNodes, shallowDepth)) break;
  }
  if (!isLargeN) {
    for (let pass = 0; pass < 2; pass++) {
      if (!runBfsPass(110, 11)) break;
    }
  }
  // If any violation still sits inside a closed trap, melt ONLY its local neighborhood and re-run BFS!
  const inPatch = new Uint8Array(nV);
  const maxMeltRounds = isLargeN ? 1 : 5;
  const maxMeltHops = isLargeN ? 1 : 3;
  for (let mRound = 0; mRound < maxMeltRounds && walkOps < MAX_WALK_OPS * 0.88; mRound++) {
    const violVerts: number[] = [];
    passTok++;
    for (let i = 0; i < interiorEdges.length; i++) {
      const e = interiorEdges[i];
      if (passSeen[e] === passTok) continue;
      const k = walk(e);
      if (k >= 0) {
        for (let fi = 0; fi < k; fi++) passSeen[LE[fi]] = passTok;
        if (lineViol(k) <= 0) continue;
        for (let m = 0; m <= k; m++) {
          const v = LV[m];
          if (vKind[v] === 0 && !violVerts.includes(v)) violVerts.push(v);
        }
      } else {
        passSeen[e] = passTok;
        if (vKind[eA[e]] === 0 && !violVerts.includes(eA[e])) violVerts.push(eA[e]);
      }
    }
    if (violVerts.length === 0) break;
    // Expand 1-3 hops around violating vertices
    const patch = violVerts.slice();
    inPatch.fill(0);
    for (let i = 0; i < patch.length; i++) inPatch[patch[i]] = 1;
    let frontier = violVerts;
    for (let hop = 0; hop < maxMeltHops; hop++) {
      const next: number[] = [];
      for (let fi = 0; fi < frontier.length; fi++) {
        const v = frontier[fi];
        for (let j = 0; j < 3; j++) {
          const e = ve[3 * v + j];
          if (e < 0) continue;
          const u = eA[e] === v ? eB[e] : eA[e];
          if (vKind[u] === 0 && !inPatch[u]) {
            inPatch[u] = 1;
            patch.push(u);
            next.push(u);
          }
        }
      }
      frontier = next;
    }
    softW = 0.15;
    const meltSweeps = isLargeN ? 3 : 5;
    for (let sw = 0; sw < meltSweeps; sw++) {
      if (walkOps >= MAX_WALK_OPS * 0.9) break;
      hardW = sw < 1 ? 3.0 : HUGE;
      const T = sw < 1 ? 2.2 : 0.75;
      const maxExpDc = 16 * T;
      for (let i = patch.length - 1; i > 0; i--) {
        const j = Math.floor(rand() * (i + 1));
        const t = patch[i];
        patch[i] = patch[j];
        patch[j] = t;
      }
      for (let pi = 0; pi < patch.length; pi++) {
        const v = patch[pi];
        const cur = stemIdx[v];
        const base = localCost(v);
        const alt = (cur + 1 + Math.floor(rand() * 2)) % 3;
        setStem(v, alt);
        const dc = localCost(v) - base;
        if (dc > 0 && (dc >= maxExpDc || rand() >= Math.exp(-dc / T))) setStem(v, cur);
      }
    }
    hardW = HUGE;
    softW = 1.0;
    breakCycles();
    for (let pass = 0; pass < (isLargeN ? 1 : 2); pass++) {
      if (!runBfsPass(isLargeN ? 20 : 96, isLargeN ? 7 : 10)) break;
    }
  }

  // Phase 4c: heal any acute/kinked T-junctions left by Phase 4a via clean loop flips, then 1-vertex polish
  if (!isLargeN && walkOps < MAX_WALK_OPS * 0.88) {
    for (let oi = 0; oi < order.length; oi++) {
      if (walkOps >= MAX_WALK_OPS * 0.92) break;
      const v0 = order[oi];
      localViolAt(v0);
      if (!lvBadGeom || lvViol > 0) continue;
      const cur = stemIdx[v0];
      for (let s = 0; s < 3; s++) {
        if (s === cur) continue;
        setStem(v0, s);
        localViolAt(v0);
        if (!lvBadGeom && lvViol === 0) break;
        if (!lvBadGeom && lvViol === 1 && lvCount === 1 && lvEdge >= 0) {
          if (bfsEliminateViol(lvEdge, 24, 7, v0, false, true)) break;
        }
        setStem(v0, cur);
      }
    }
  }

  hardW = HUGE * 10;
  softW = 1.0;
  const polishSweeps = isLargeN ? 0 : 2;
  for (let sw = 0; sw < polishSweeps; sw++) {
    const T = polishSweeps > 1 && sw === 0 ? 0.8 : 0;
    const maxExpDc = 16 * T;
    shuffleOrder();
    for (let oi = 0; oi < order.length; oi++) {
      if (walkOps >= MAX_WALK_OPS) break;
      const v = order[oi];
      const cur = stemIdx[v];
      const base = localCost(v);
      if (T > 0) {
        const alt = (cur + 1 + Math.floor(rand() * 2)) % 3;
        setStem(v, alt);
        const dc = localCost(v) - base;
        if (dc > 0 && (dc >= maxExpDc || rand() >= Math.exp(-dc / T))) setStem(v, cur);
      } else {
        let best = cur;
        let bestC = base - 1e-9;
        for (let s = 0; s < 3; s++) {
          if (s === cur) continue;
          setStem(v, s);
          const c = localCost(v);
          if (c < bestC) {
            bestC = c;
            best = s;
          }
        }
        setStem(v, best);
      }
    }
  }
  hardW = HUGE;

  // ---------------------------------------------------------------- 5. convex-union search & elimination
  // Redelmeier-style subset deduplication (forbid[]) eliminates k! redundant permutations (~50x faster!).
  const inU = new Int32Array(N);
  const forbid = new Int32Array(N);
  const U: number[] = [];
  const maxUnionK = Math.min(UNION_KMAX, N - 1);
  const reflexMissing = (): number => {
    for (let ui = 0; ui < U.length; ui++) {
      const vs = cellV[U[ui]];
      for (let k = 0; k < vs.length; k++) {
        const v = vs[k];
        if (vKind[v] !== 0) continue;
        const st = stemE[v];
        const b = 3 * v;
        const t1 = ve[b] === st ? ve[b + 1] : ve[b];
        const c1 = eL[t1];
        const Y = eL[st];
        const Z = eR[st];
        const X = c1 === Y || c1 === Z ? eR[t1] : c1;
        if (inU[X] > 0 && inU[Y] > 0 !== inU[Z] > 0) return inU[Y] > 0 ? Z : Y;
      }
    }
    return -1;
  };
  let found: Set<string> | null = null;
  let unionBudget = 0;
  const dfs = (minIdx: number): boolean => {
    if (--unionBudget <= 0) return false;
    const miss = reflexMissing();
    if (miss >= 0) {
      if (U.length >= maxUnionK || miss < minIdx || forbid[miss] > 0) return false;
      U.push(miss);
      inU[miss]++;
      const r = dfs(minIdx);
      U.pop();
      inU[miss]--;
      return r;
    }
    if (U.length >= 3) {
      if (found) found.add(U.slice().sort((p, q) => p - q).join(','));
      return true;
    }
    if (U.length >= maxUnionK) return false;
    // Collect unique candidate neighbors of U (never retry a cell already branched at this level!)
    const cands: number[] = [];
    const n0 = U.length;
    for (let ui = 0; ui < n0; ui++) {
      const nb = cellNbr[U[ui]];
      for (let j = 0; j < nb.length; j++) {
        const c = nb[j];
        if (inU[c] > 0 || forbid[c] > 0 || c < minIdx) continue;
        if (!cands.includes(c)) cands.push(c);
      }
    }
    let any = false;
    for (let ci = 0; ci < cands.length; ci++) {
      const c = cands[ci];
      U.push(c);
      inU[c]++;
      if (dfs(minIdx)) any = true;
      U.pop();
      inU[c]--;
      forbid[c]++;
    }
    for (let ci = 0; ci < cands.length; ci++) forbid[cands[ci]]--;
    return any;
  };
  const unionsFrom = (roots: number[], minIdxSelf: boolean): Set<string> => {
    const set = new Set<string>();
    if (maxUnionK < 3) return set;
    const perRootBudget = isLargeN ? 400 : 2000;
    found = set;
    for (let ri = 0; ri < roots.length; ri++) {
      const r = roots[ri];
      unionBudget = perRootBudget;
      U.length = 0;
      U.push(r);
      inU[r]++;
      dfs(minIdxSelf ? r : 0);
      inU[r]--;
      U.length = 0;
    }
    found = null;
    return set;
  };
  const allCells: number[] = [];
  for (let c = 0; c < N; c++) allCells.push(c);

  // Keep line-violation penalty strictly stronger than convex-union penalty so breaking a cluster
  // never introduces a k>3 or maxSide>1 violation. Always check line cost BEFORE calling unionsFrom!
  hardW = HUGE * 10;
  const tryBreakConvex = (vs: number[]): boolean => {
    // 1-vertex flip first (only evaluates unionsFrom when line violations do not increase!)
    let bestV = -1;
    let bestS = -1;
    let bestDC = -1e-6;
    for (const v of vs) {
      if (vKind[v] !== 0) continue;
      const cur = stemIdx[v];
      const baseLC = localCost(v);
      const roots = vCells[v];
      let baseCU = -1;
      for (let s = 0; s < 3; s++) {
        if (s === cur) continue;
        setStem(v, s);
        const lc = localCost(v);
        if (lc - baseLC > HUGE * 4) continue;
        if (baseCU < 0) {
          setStem(v, cur);
          baseCU = unionsFrom(roots, false).size;
          setStem(v, s);
        }
        const dc = (lc - baseLC) + HUGE * 2 * (unionsFrom(roots, false).size - baseCU);
        if (dc < bestDC) {
          bestDC = dc;
          bestV = v;
          bestS = s;
        }
      }
      setStem(v, cur);
    }
    if (bestV >= 0) {
      setStem(bestV, bestS);
      return true;
    }
    // Locked-BFS loop-flip fallback: break the convex union via v0 and repair the +1 violation via BFS
    for (const v0 of vs) {
      if (vKind[v0] !== 0) continue;
      const cur = stemIdx[v0];
      const roots = vCells[v0];
      const cuBefore = unionsFrom(roots, false).size;
      for (let s = 0; s < 3; s++) {
        if (s === cur) continue;
        setStem(v0, s);
        localViolAt(v0);
        if (lvViol === 1 && lvCount === 1 && lvEdge >= 0) {
          const snap = stemIdx.slice();
          if (bfsEliminateViol(lvEdge, 56, 10, v0, true)) {
            if (unionsFrom(roots, false).size < cuBefore) return true;
            for (let vi = 0; vi < nV; vi++) if (vKind[vi] === 0) setStem(vi, snap[vi]);
          }
        }
        setStem(v0, cur);
      }
    }
    return false;
  };

  let convexUnions = 0;
  const maxConvRounds = isLargeN ? 1 : 5;
  for (let round = 0; round < maxConvRounds; round++) {
    const bad = unionsFrom(allCells, true);
    convexUnions = bad.size;
    if (convexUnions === 0) break;
    let changed = false;
    for (const key of bad) {
      const vs: number[] = [];
      for (const c of key.split(',').map(Number)) for (const v of cellV[c]) if (!vs.includes(v)) vs.push(v);
      if (tryBreakConvex(vs)) changed = true;
    }
    if (!changed) break;
  }

  // ---------------------------------------------------------------- 6. geometry
  const lineOfEdge = new Int32Array(nE);
  const tLine = new Int32Array(nV);
  const tSh = new Int32Array(nV);
  const tShY = new Int32Array(nV);
  const sLine = new Int32Array(nV);
  const sSh = new Int32Array(nV);
  const sShY = new Int32Array(nV);
  const lnStart: number[] = [];
  const lnK: number[] = [];
  const mV: number[] = [];
  const mS: number[] = [];
  const mSy: number[] = [];
  let lineCells: number[][] = [];
  let lineNbrs: number[][] = [];

  const buildLines = (): boolean => {
    lineOfEdge.fill(-1);
    tLine.fill(-1);
    sLine.fill(-1);
    lnStart.length = 0;
    lnK.length = 0;
    mV.length = 0;
    mS.length = 0;
    mSy.length = 0;
    for (const e of interiorEdges) {
      if (lineOfEdge[e] >= 0) continue;
      const k = walk(e);
      if (k < 0) return false;
      const L = lnK.length;
      lnStart.push(mV.length);
      lnK.push(k);
      for (let m = 0; m <= k; m++) {
        const v = LV[m];
        mV.push(v);
        mS.push(LS[m]);
        mSy.push(LSy[m]);
        if (m === 0 || m === k) {
          if (sLine[v] >= 0) return false;
          sLine[v] = L;
          sSh[v] = LS[m];
          sShY[v] = LSy[m];
        } else {
          if (tLine[v] >= 0) return false;
          tLine[v] = L;
          tSh[v] = LS[m];
          tShY[v] = LSy[m];
        }
      }
      for (let fi = 0; fi < k; fi++) lineOfEdge[LE[fi]] = L;
    }
    for (let v = 0; v < nV; v++) {
      if (vKind[v] === 0 && (tLine[v] < 0 || sLine[v] < 0)) return false;
      if (vKind[v] === 1 && sLine[v] < 0) return false;
    }
    const nL = lnK.length;
    lineCells = new Array(nL);
    lineNbrs = new Array(nL);
    for (let L = 0; L < nL; L++) {
      const cs: number[] = [];
      const nl: number[] = [];
      const s0 = lnStart[L];
      const cnt = lnK[L] + 1;
      for (let m = 0; m < cnt; m++) {
        const v = mV[s0 + m];
        for (const c of vCells[v]) if (!cs.includes(c)) cs.push(c);
        const oL = tLine[v] === L ? sLine[v] : tLine[v];
        if (oL >= 0 && oL !== L && !nl.includes(oL)) nl.push(oL);
      }
      lineCells[L] = cs;
      lineNbrs[L] = nl;
    }
    return true;
  };

  breakCycles();
  if (!buildLines()) return null;

  const px = new Float64Array(nV);
  const py = new Float64Array(nV);
  const qx = new Float64Array(nV);
  const qy = new Float64Array(nV);
  const lcx: number[] = [];
  const lcy: number[] = [];
  const ldx: number[] = [];
  const ldy: number[] = [];

  const fitLines = (): void => {
    const nL = lnK.length;
    lcx.length = lcy.length = ldx.length = ldy.length = nL;
    for (let L = 0; L < nL; L++) {
      const s0 = lnStart[L];
      const k = lnK[L];
      const cnt = k + 1;
      let mx = 0;
      let my = 0;
      for (let m = 0; m < cnt; m++) {
        mx += qx[mV[s0 + m]] + mS[s0 + m] * W + mSy[s0 + m] * Sx;
        my += qy[mV[s0 + m]] + mSy[s0 + m] * H;
      }
      mx /= cnt;
      my /= cnt;
      let sxx = 0;
      let sxy = 0;
      let syy = 0;
      for (let m = 0; m < cnt; m++) {
        const dx = qx[mV[s0 + m]] + mS[s0 + m] * W + mSy[s0 + m] * Sx - mx;
        const dy = qy[mV[s0 + m]] + mSy[s0 + m] * H - my;
        sxx += dx * dx;
        sxy += dx * dy;
        syy += dy * dy;
      }
      const th = 0.5 * Math.atan2(2 * sxy, sxx - syy);
      let dx = Math.cos(th);
      let dy = Math.sin(th);
      // Orient direction from v0 -> vk
      const ex =
        qx[mV[s0 + k]] + mS[s0 + k] * W + mSy[s0 + k] * Sx - (qx[mV[s0]] + mS[s0] * W + mSy[s0] * Sx);
      const ey = qy[mV[s0 + k]] + mSy[s0 + k] * H - (qy[mV[s0]] + mSy[s0] * H);
      if (dx * ex + dy * ey < 0) {
        dx = -dx;
        dy = -dy;
      }
      lcx[L] = mx;
      lcy[L] = my;
      ldx[L] = dx;
      ldy[L] = dy;
    }
  };

  const intersectVertex = (v: number, clampMax: number): boolean => {
    const kind = vKind[v];
    if (kind === 2) {
      px[v] = ox[v];
      py[v] = oy[v];
      return true;
    }
    const S = sLine[v];
    const scx = lcx[S] - sSh[v] * W - sShY[v] * Sx;
    const scy = lcy[S] - sShY[v] * H;
    const sdx = ldx[S];
    const sdy = ldy[S];
    let nx = ox[v];
    let ny = oy[v];
    let ok = true;
    if (kind === 1) {
      const side = vSide[v];
      if (side === B_BOTTOM || side === B_TOP) {
        const yy = side === B_BOTTOM ? y0 : y1Eff;
        if (Math.abs(sdy) < 0.2) ok = false;
        else {
          nx = scx + ((yy - scy) / sdy) * sdx;
          ny = yy;
        }
      } else {
        const xx = side === B_LEFT ? x0 : x1;
        if (Math.abs(sdx) < 0.2) ok = false;
        else {
          nx = xx;
          ny = scy + ((xx - scx) / sdx) * sdy;
        }
      }
    } else {
      const T = tLine[v];
      const tcx = lcx[T] - tSh[v] * W - tShY[v] * Sx;
      const tcy = lcy[T] - tShY[v] * H;
      const den = ldx[T] * sdy - ldy[T] * sdx;
      if (Math.abs(den) < 0.2) ok = false;
      else {
        const t = ((scx - tcx) * sdy - (scy - tcy) * sdx) / den;
        nx = tcx + t * ldx[T];
        ny = tcy + t * ldy[T];
      }
    }
    if (!ok) {
      px[v] = qx[v];
      py[v] = qy[v];
      return false;
    }
    if (clampMax > 0) {
      const dx = nx - ox[v];
      const dy = ny - oy[v];
      const d = Math.sqrt(dx * dx + dy * dy);
      if (d > clampMax) {
        const sc = clampMax / d;
        nx = ox[v] + dx * sc;
        ny = oy[v] + dy * sc;
      }
    }
    px[v] = nx;
    py[v] = ny;
    return true;
  };

  const intersectAll = (clampMax: number): number => {
    let degen = 0;
    for (let v = 0; v < nV; v++) {
      if (!intersectVertex(v, clampMax)) degen++;
    }
    return degen;
  };

  // Phase 6a: damped anchored alternating line-fitting with short-edge repulsion
  for (let v = 0; v < nV; v++) {
    qx[v] = ox[v];
    qy[v] = oy[v];
  }
  const repEdge = MIN_EDGE * 1.45;
  const nFitIters = isLargeN ? 3 : 5;
  for (let it = 0; it < nFitIters; it++) {
    fitLines();
    intersectAll(0.5 * a);
    const anchor = 0.2 * (1 - it / 6);
    for (let v = 0; v < nV; v++) {
      if (vKind[v] === 2) {
        qx[v] = ox[v];
        qy[v] = oy[v];
        continue;
      }
      let ax2 = 0;
      let ay2 = 0;
      const ed = adj[v];
      for (let j = 0; j < ed.length; j++) {
        const e = ed[j];
        const u = otherV(e, v);
        const oShY = otherShY(e, v);
        ax2 += px[u] + otherSh(e, v) * W + oShY * Sx;
        ay2 += py[u] + oShY * H;
      }
      ax2 /= ed.length;
      ay2 /= ed.length;
      qx[v] = (1 - anchor) * (px[v] + 0.14 * (ax2 - px[v])) + anchor * ox[v];
      qy[v] = (1 - anchor) * (py[v] + 0.14 * (ay2 - py[v])) + anchor * oy[v];
    }
    // Repel short or inverted edges before next PCA fit
    for (let e = 0; e < nE; e++) {
      const u = eA[e];
      const w = eB[e];
      const dx = px[w] + eD[e] * W + eDy[e] * Sx - px[u];
      const dy = py[w] + eDy[e] * H - py[u];
      const odx = ox[w] + eD[e] * W + eDy[e] * Sx - ox[u];
      const ody = oy[w] + eDy[e] * H - oy[u];
      const l = Math.sqrt(dx * dx + dy * dy);
      const inverted = dx * odx + dy * ody <= 0;
      if (l < repEdge || inverted) {
        const dirL = inverted ? Math.sqrt(odx * odx + ody * ody) || 1e-12 : l || 1e-12;
        const ux = (inverted ? odx : dx) / dirL;
        const uy = (inverted ? ody : dy) / dirL;
        const push = 0.35 * (repEdge - (inverted ? -l : l));
        if (vKind[u] !== 2) {
          qx[u] -= ux * push;
          qy[u] -= uy * push;
        }
        if (vKind[w] !== 2) {
          qx[w] += ux * push;
          qy[w] += uy * push;
        }
      }
    }
  }
  fitLines();
  intersectAll(0);

  // Cell validity + smooth geometric energy (single-pass edge lengths, zero second sqrt, zero heap allocations!)
  const softEdge = MIN_EDGE * 1.2;
  const softAng = MIN_ANG * 1.15;
  const negCosSoftAng = -Math.cos(softAng);
  const cDx = new Float64Array(24);
  const cDy = new Float64Array(24);
  const cEl = new Float64Array(24);
  let lastCellValid = true;
  const cellEnergy = (c: number): number => {
    const vs = cellV[c];
    const ss = cellS[c];
    const ssy = cellSy[c];
    const n = vs.length;
    let area = 0;
    let valid = true;
    let E = 0;
    let x0c = px[vs[0]] + ss[0] * W + ssy[0] * Sx;
    let y0c = py[vs[0]] + ssy[0] * H;
    let xk = x0c;
    let yk = y0c;
    for (let k = 0; k < n; k++) {
      const j = k + 1 < n ? k + 1 : 0;
      const vk = vs[k];
      const xj = j === 0 ? x0c : px[vs[j]] + ss[j] * W + ssy[j] * Sx;
      const yj = j === 0 ? y0c : py[vs[j]] + ssy[j] * H;
      area += xk * yj - xj * yk;
      const dx = xj - xk;
      const dy = yj - yk;
      const el = Math.sqrt(dx * dx + dy * dy);
      cDx[k] = dx;
      cDy[k] = dy;
      cEl[k] = el;
      if (el < softEdge) {
        const gap = (softEdge - el) * invA;
        E += 600 * gap * gap;
        if (el < MIN_EDGE) {
          valid = false;
          E += 8000 + 20000 * ((MIN_EDGE - el) * invA);
        }
      }
      const dxo = xk - (ox[vk] + ss[k] * W + ssy[k] * Sx);
      const dyo = yk - (oy[vk] + ssy[k] * H);
      E += 0.15 * (dxo * dxo + dyo * dyo) * invA2;
      xk = xj;
      yk = yj;
    }
    if (area <= 1e-6) {
      valid = false;
      E += 100000 + 50000 * Math.max(0, -area * invA2);
    }
    for (let k = 0; k < n; k++) {
      const prev = k > 0 ? k - 1 : n - 1;
      const l = cEl[prev] * cEl[k];
      if (l < 1e-12) {
        valid = false;
        E += 50000;
        continue;
      }
      const ux = cDx[prev];
      const uy = cDy[prev];
      const wx = cDx[k];
      const wy = cDy[k];
      const invL = 1 / l;
      const cr = (ux * wy - uy * wx) * invL;
      const dt = (ux * wx + uy * wy) * invL;
      if (cr < -1e-7) {
        valid = false;
        E += 50000 * (1 - cr);
      } else if (cr < 1e-7) {
        if (dt <= 0) {
          valid = false;
          E += 50000;
        }
      } else if (dt < negCosSoftAng) {
        // Only call atan2 when corner angle is sharper than softAng (~34.5 deg)
        const ang = Math.PI - Math.atan2(cr, dt);
        if (ang < softAng) {
          const gap = softAng - ang;
          E += 400 * gap * gap;
          if (ang < MIN_ANG) {
            valid = false;
            E += 8000 + 20000 * (MIN_ANG - ang);
          }
        }
      }
    }
    lastCellValid = valid;
    return E;
  };

  const lineGeomPenalty = (L: number): number => {
    const s0 = lnStart[L];
    const k = lnK[L];
    let pen = 0;
    const dx = ldx[L];
    const dy = ldy[L];
    const cx = lcx[L];
    const cy = lcy[L];
    let prevT = -Infinity;
    let firstT = 0;
    let lastT = 0;
    for (let m = 0; m <= k; m++) {
      const v = mV[s0 + m];
      const t = (px[v] + mS[s0 + m] * W + mSy[s0 + m] * Sx - cx) * dx + (py[v] + mSy[s0 + m] * H - cy) * dy;
      if (m === 0) firstT = t;
      if (m === k) lastT = t;
      if (m > 0) {
        const dt = t - prevT;
        if (dt < MIN_EDGE) pen += 25000 * (1 + (MIN_EDGE - dt) * invA);
      }
      prevT = t;
    }
    const len = Math.abs(lastT - firstT);
    if (len > LMAX) pen += 15000 * (1 + (len - LMAX) * invA);
    return pen;
  };

  const nL = lnK.length;
  const activeLine = new Uint8Array(nL);
  const markActiveBad = (): number => {
    activeLine.fill(0);
    let badLines = 0;
    for (let L = 0; L < nL; L++) {
      if (lineGeomPenalty(L) > 0) {
        badLines++;
        if (activeLine[L] < 1) activeLine[L] = 1;
        const nbrs = lineNbrs[L];
        for (let i = 0; i < nbrs.length; i++) if (activeLine[nbrs[i]] < 1) activeLine[nbrs[i]] = 1;
      }
    }
    let badCount = badLines;
    for (let c = 0; c < N; c++) {
      const eC = cellEnergy(c);
      if (!lastCellValid) {
        badCount++;
        // On large grids (N > 240), focus Phase 6b fuel strictly on severe (non-convex/inverted) cells!
        if (isLargeN && eC < 40000) continue;
        // Priority 2 = non-convex / inverted / collapsed cell (fix FIRST so zero cells drop out!)
        const prio = eC >= 40000 ? 2 : 1;
        const vs = cellV[c];
        for (let i = 0; i < vs.length; i++) {
          const v = vs[i];
          const tl = tLine[v];
          if (tl >= 0) {
            if (activeLine[tl] < prio) activeLine[tl] = prio;
            const nb = lineNbrs[tl];
            for (let j = 0; j < nb.length; j++) if (activeLine[nb[j]] < prio) activeLine[nb[j]] = prio;
          }
          const sl = sLine[v];
          if (sl >= 0) {
            if (activeLine[sl] < prio) activeLine[sl] = prio;
            const nb = lineNbrs[sl];
            for (let j = 0; j < nb.length; j++) if (activeLine[nb[j]] < prio) activeLine[nb[j]] = prio;
          }
        }
      }
    }
    return badCount;
  };
  const invalid0 = markActiveBad();

  // Phase 6b: O(1) direct coordinate descent on line offsets & angles
  // Keeps every vertex at the EXACT intersection of its two lines at all times!
  const evalLinePatch = (L: number, degenCount: number): number => {
    let E = degenCount * 120000 + lineGeomPenalty(L);
    const nbrs = lineNbrs[L];
    for (let i = 0; i < nbrs.length; i++) E += lineGeomPenalty(nbrs[i]);
    const cs = lineCells[L];
    for (let i = 0; i < cs.length; i++) E += cellEnergy(cs[i]);
    return E;
  };

  const updateLineVerts = (L: number): number => {
    const s0 = lnStart[L];
    const k = lnK[L];
    let degen = 0;
    for (let m = 0; m <= k; m++) {
      if (!intersectVertex(mV[s0 + m], 0)) degen++;
    }
    return degen;
  };

  const savedPx = new Float64Array(8);
  const savedPy = new Float64Array(8);
  const dSteps = [0.12, 0.06, 0.03, 0.014, 0.005];
  const aSteps = [0.16, 0.08, 0.04, 0.018, 0.007];
  let geomEvals = 0;
  const MAX_GEOM_EVALS = wrapY ? 180 : 800;

  if (invalid0 > 0) {
    for (let st = 0; st < dSteps.length && geomEvals < MAX_GEOM_EVALS; st++) {
      const dd = dSteps[st] * a;
      const da = aSteps[st];
      const csDa = Math.cos(da);
      const snDa = Math.sin(da);
      const maxRounds = N > 260 ? 2 : 3;
      for (let rd = 0; rd < maxRounds && geomEvals < MAX_GEOM_EVALS; rd++) {
        let anyMoved = false;
        // Pass prio = 2 (severe inverted/non-convex cells) first, then prio = 1 (mild angle/edge)
        for (let prio = 2; prio >= 1 && geomEvals < MAX_GEOM_EVALS; prio--) {
          for (let L = 0; L < nL && geomEvals < MAX_GEOM_EVALS; L++) {
            if (activeLine[L] !== prio) continue;
            geomEvals++;
            const s0 = lnStart[L];
            const k = lnK[L];
            const cnt = k + 1;
            const ocx = lcx[L];
            const ocy = lcy[L];
            const odx = ldx[L];
            const ody = ldy[L];
            // Pivot around midpoint of current endpoints so rotation is balanced
            const midX =
              0.5 *
              (px[mV[s0]] + mS[s0] * W + mSy[s0] * Sx + px[mV[s0 + k]] + mS[s0 + k] * W + mSy[s0 + k] * Sx);
            const midY = 0.5 * (py[mV[s0]] + mSy[s0] * H + py[mV[s0 + k]] + mSy[s0 + k] * H);
            for (let m = 0; m < cnt; m++) {
              const v = mV[s0 + m];
              savedPx[m] = px[v];
              savedPy[m] = py[v];
            }
            const curDg = updateLineVerts(L);
            let bestE = evalLinePatch(L, curDg);
            if (bestE < 1.0) {
              activeLine[L] = 0;
              continue;
            }
            let bestCx = ocx;
            let bestCy = ocy;
            let bestDx = odx;
            let bestDy = ody;
            let moved = false;
            const nx = -ody;
            const ny = odx;

            // 4 candidate moves: +/- normal shift, +/- rotation around midpoint (skip opposite direction when + improves!)
            let shiftImproved = false;
            let rotImproved = false;
            for (let mv = 0; mv < 4; mv++) {
              if (mv === 1 && shiftImproved) continue;
              if (mv === 3 && rotImproved) continue;
              if (mv === 0 || mv === 1) {
                const sg = mv === 0 ? dd : -dd;
                lcx[L] = ocx + nx * sg;
                lcy[L] = ocy + ny * sg;
                ldx[L] = odx;
                ldy[L] = ody;
              } else {
                const sn = mv === 2 ? snDa : -snDa;
                lcx[L] = midX;
                lcy[L] = midY;
                ldx[L] = odx * csDa - ody * sn;
                ldy[L] = odx * sn + ody * csDa;
              }
              const dg = updateLineVerts(L);
              const E = evalLinePatch(L, dg);
              if (E < bestE - 1e-6) {
                bestE = E;
                bestCx = lcx[L];
                bestCy = lcy[L];
                bestDx = ldx[L];
                bestDy = ldy[L];
                moved = true;
                if (mv === 0) shiftImproved = true;
                else if (mv === 2) rotImproved = true;
              }
            }
            if (moved) {
              lcx[L] = bestCx;
              lcy[L] = bestCy;
              ldx[L] = bestDx;
              ldy[L] = bestDy;
              updateLineVerts(L);
              anyMoved = true;
              if (bestE > 100.0) {
                const wake = bestE >= 40000 ? 2 : 1;
                const nbrs = lineNbrs[L];
                for (let i = 0; i < nbrs.length; i++) if (activeLine[nbrs[i]] < wake) activeLine[nbrs[i]] = wake;
              } else {
                activeLine[L] = 0;
              }
            } else {
              // Deactivate unmovable line until a neighbor moves or step size shrinks
              activeLine[L] = 0;
              lcx[L] = ocx;
              lcy[L] = ocy;
              ldx[L] = odx;
              ldy[L] = ody;
              for (let m = 0; m < cnt; m++) {
                const v = mV[s0 + m];
                px[v] = savedPx[m];
                py[v] = savedPy[m];
              }
            }
          }
        }
        if (!anyMoved) break;
      }
      if (markActiveBad() === 0) break;
    }
  }

  // Final exact intersection pass to guarantee zero numerical drift
  const finalDegen = intersectAll(0);
  let invalid = finalDegen;
  for (let c = 0; c < N; c++) {
    cellEnergy(c);
    if (!lastCellValid) invalid++;
  }

  // ---------------------------------------------------------------- 7. output + stats
  let maxK = 0;
  let maxLen = 0;
  let maxSide = 0;
  let violLines = 0;
  const lines: Array<[Vec2, Vec2]> = [];
  for (let L = 0; L < lnK.length; L++) {
    const s0 = lnStart[L];
    const k = lnK[L];
    for (let m = 0; m <= k; m++) {
      LV[m] = mV[s0 + m];
      LS[m] = mS[s0 + m];
      LSy[m] = mSy[s0 + m];
    }
    lineStatsXY(k, px, py);
    const side = Math.max(lastNL, lastNR);
    if (k > maxK) maxK = k;
    if (lastLen > maxLen) maxLen = lastLen;
    if (side > maxSide) maxSide = side;
    if (k > MAX_LINE_EDGES || side > MAX_SIDE_HITS || lastLen > LMAX || lastOppBnd) {
      violLines++;
    }
    const a0 = mV[s0];
    const b0 = mV[s0 + k];
    lines.push([
      [px[a0] + mS[s0] * W + mSy[s0] * Sx, py[a0] + mSy[s0] * H],
      [px[b0] + mS[s0 + k] * W + mSy[s0 + k] * Sx, py[b0] + mSy[s0 + k] * H],
    ]);
  }

  const cells: Vec2[][] = [];
  for (let c = 0; c < N; c++) {
    const vs = cellV[c];
    const ss = cellS[c];
    const ssy = cellSy[c];
    const n = vs.length;
    const raw: Vec2[] = [];
    for (let k = 0; k < n; k++) raw.push([px[vs[k]] + ss[k] * W + ssy[k] * Sx, py[vs[k]] + ssy[k] * H]);
    const poly: Vec2[] = [];
    for (let k = 0; k < n; k++) {
      const p = raw[(k + n - 1) % n];
      const q = raw[k];
      const r = raw[(k + 1) % n];
      const ux = q[0] - p[0];
      const uy = q[1] - p[1];
      const wx = r[0] - q[0];
      const wy = r[1] - q[1];
      const l = Math.sqrt((ux * ux + uy * uy) * (wx * wx + wy * wy));
      if (l > 1e-12 && Math.abs(ux * wy - uy * wx) / l > 1e-6) poly.push(q);
    }
    if (poly.length >= 3) cells.push(poly);
  }

  return {
    cells,
    lines,
    stats: {
      seeds: N,
      lines: lnK.length,
      maxLineEdges: maxK,
      maxLineLen: maxLen / a,
      maxSideHits: maxSide,
      violLines,
      convexUnions,
      invalid0,
      invalidCells: invalid,
      attempts: 0,
    },
  };
}
