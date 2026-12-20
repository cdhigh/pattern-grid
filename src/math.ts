export type Vec2 = [number, number];
export type Vec3 = [number, number, number];

export const EPS = 1e-9;
export const TAU = Math.PI * 2;

export function add3(a: Vec3, b: Vec3): Vec3 {
  return [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
}

export function sub3(a: Vec3, b: Vec3): Vec3 {
  return [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
}

export function scale3(v: Vec3, s: number): Vec3 {
  return [v[0] * s, v[1] * s, v[2] * s];
}

export function dot3(a: Vec3, b: Vec3): number {
  return a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
}

export function cross3(a: Vec3, b: Vec3): Vec3 {
  return [
    a[1] * b[2] - a[2] * b[1],
    a[2] * b[0] - a[0] * b[2],
    a[0] * b[1] - a[1] * b[0],
  ];
}

export function len3(v: Vec3): number {
  return Math.sqrt(v[0] * v[0] + v[1] * v[1] + v[2] * v[2]);
}

export function dist3(a: Vec3, b: Vec3): number {
  return len3(sub3(a, b));
}

export function norm3(v: Vec3): Vec3 | null {
  const l = len3(v);
  if (!Number.isFinite(l) || l < 1e-12) return null;
  return [v[0] / l, v[1] / l, v[2] / l];
}

/** Build a right-handed orthonormal basis (x, y, z=normal) aligned cleanly with world Z/X. */
export function orthoBasis(normal: Vec3): { x: Vec3; y: Vec3; z: Vec3 } {
  const z = norm3(normal) ?? [0, 0, 1];
  const worldUp: Vec3 = Math.abs(dot3(z, [0, 0, 1])) < 0.92 ? [0, 0, 1] : [0, 1, 0];
  const x = norm3(cross3(worldUp, z)) ?? norm3(cross3([1, 0, 0], z)) ?? [1, 0, 0];
  const y = norm3(cross3(z, x)) ?? [0, 1, 0];
  return { x, y, z };
}

export function rot2(p: Vec2, rad: number): Vec2 {
  const c = Math.cos(rad);
  const s = Math.sin(rad);
  return [p[0] * c - p[1] * s, p[0] * s + p[1] * c];
}

export function add2(a: Vec2, b: Vec2): Vec2 {
  return [a[0] + b[0], a[1] + b[1]];
}

export function sub2(a: Vec2, b: Vec2): Vec2 {
  return [a[0] - b[0], a[1] - b[1]];
}

export function dot2(a: Vec2, b: Vec2): number {
  return a[0] * b[0] + a[1] * b[1];
}

export function len2(v: Vec2): number {
  return Math.sqrt(v[0] * v[0] + v[1] * v[1]);
}

export function clamp(v: number, lo: number, hi: number): number {
  return Math.max(lo, Math.min(hi, v));
}

export function wrapAngle(rad: number): number {
  let a = rad % TAU;
  if (a <= -Math.PI) a += TAU;
  if (a > Math.PI) a -= TAU;
  return a;
}

/** Signed area of a 2D polygon (>0 for CCW). */
export function polyArea2(pts: Vec2[]): number {
  let s = 0;
  for (let i = 0; i < pts.length; i++) {
    const a = pts[i];
    const b = pts[(i + 1) % pts.length];
    s += a[0] * b[1] - b[0] * a[1];
  }
  return 0.5 * s;
}

/** Clip convex polygon against half-plane dot(p, normal) <= rhs. */
export function clipPolyHalfPlane(poly: Vec2[], normal: Vec2, rhs: number): Vec2[] {
  const n = poly.length;
  if (n < 3) return [];
  const nx = normal[0];
  const ny = normal[1];
  let anyIn = false;
  let anyOut = false;
  for (let i = 0; i < n; i++) {
    const d = poly[i][0] * nx + poly[i][1] * ny - rhs;
    if (d <= 1e-9) anyIn = true;
    else anyOut = true;
  }
  if (!anyIn) return [];
  if (!anyOut) return poly;

  const out: Vec2[] = [];
  for (let i = 0; i < n; i++) {
    const cur = poly[i];
    const nxt = poly[i + 1 < n ? i + 1 : 0];
    const dc = cur[0] * nx + cur[1] * ny - rhs;
    const dn = nxt[0] * nx + nxt[1] * ny - rhs;
    const inCur = dc <= 1e-9;
    const inNxt = dn <= 1e-9;
    if (inCur && inNxt) {
      out.push(nxt);
    } else if (inCur && !inNxt) {
      const t = dc / (dc - dn);
      out.push([cur[0] + (nxt[0] - cur[0]) * t, cur[1] + (nxt[1] - cur[1]) * t]);
    } else if (!inCur && inNxt) {
      const t = dc / (dc - dn);
      out.push([cur[0] + (nxt[0] - cur[0]) * t, cur[1] + (nxt[1] - cur[1]) * t]);
      out.push(nxt);
    }
  }
  // Remove near-duplicate consecutive vertices
  const cleaned: Vec2[] = [];
  for (let i = 0; i < out.length; i++) {
    const p = out[i];
    const prev = cleaned.length > 0 ? cleaned[cleaned.length - 1] : null;
    if (!prev) {
      cleaned.push(p);
    } else {
      const dx = p[0] - prev[0];
      const dy = p[1] - prev[1];
      if (dx * dx + dy * dy > 1e-12) {
        cleaned.push(p);
      }
    }
  }
  if (cleaned.length >= 2) {
    const first = cleaned[0];
    const last = cleaned[cleaned.length - 1];
    const dx = first[0] - last[0];
    const dy = first[1] - last[1];
    if (dx * dx + dy * dy <= 1e-12) {
      cleaned.pop();
    }
  }
  return cleaned.length >= 3 ? cleaned : [];
}

/** Convex hull (Andrew's monotone chain) in CCW order. */
export function convexHull2(points: Vec2[]): Vec2[] {
  if (points.length <= 2) return points.slice();
  const pts = points.slice().sort((a, b) => (a[0] !== b[0] ? a[0] - b[0] : a[1] - b[1]));
  const cross = (o: Vec2, a: Vec2, b: Vec2) =>
    (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
  const lower: Vec2[] = [];
  for (const p of pts) {
    while (lower.length >= 2 && cross(lower[lower.length - 2], lower[lower.length - 1], p) <= 0) {
      lower.pop();
    }
    lower.push(p);
  }
  const upper: Vec2[] = [];
  for (let i = pts.length - 1; i >= 0; i--) {
    const p = pts[i];
    while (upper.length >= 2 && cross(upper[upper.length - 2], upper[upper.length - 1], p) <= 0) {
      upper.pop();
    }
    upper.push(p);
  }
  lower.pop();
  upper.pop();
  return lower.concat(upper);
}

/** Signed distance of a point inside a CCW convex polygon (>0 strictly inside, <0 outside). */
export function convexPolyMargin(poly: Vec2[], p: Vec2): number {
  if (poly.length < 3) return -Infinity;
  let minDist = Infinity;
  for (let i = 0; i < poly.length; i++) {
    const a = poly[i];
    const b = poly[(i + 1) % poly.length];
    const ex = b[0] - a[0];
    const ey = b[1] - a[1];
    const l = Math.hypot(ex, ey);
    if (l < 1e-12) continue;
    // Left-hand inward normal for CCW polygon
    const nx = -ey / l;
    const ny = ex / l;
    const d = (p[0] - a[0]) * nx + (p[1] - a[1]) * ny;
    if (d < minDist) minDist = d;
  }
  return minDist;
}

/** Whether a 2D polygon is simple and CCW-convex. */
export function isConvexCCW2(poly: Vec2[]): boolean {
  if (poly.length < 3) return false;
  if (polyArea2(poly) <= 1e-9) return false;
  for (let i = 0; i < poly.length; i++) {
    const a = poly[i];
    const b = poly[(i + 1) % poly.length];
    const c = poly[(i + 2) % poly.length];
    const cr = (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0]);
    if (cr < -1e-5) return false;
  }
  return true;
}

/** Ray-casting point-in-polygon for any simple 2D polygon (convex or concave). */
export function pointInPoly2(poly: Vec2[], p: Vec2): boolean {
  let inside = false;
  for (let i = 0, j = poly.length - 1; i < poly.length; j = i++) {
    const xi = poly[i][0];
    const yi = poly[i][1];
    const xj = poly[j][0];
    const yj = poly[j][1];
    const intersect =
      yi > p[1] !== yj > p[1] && p[0] < ((xj - xi) * (p[1] - yi)) / (yj - yi + 1e-30) + xi;
    if (intersect) inside = !inside;
  }
  return inside;
}

/** Minimum unsigned distance from point `p` to any edge of `poly`. */
export function distToPolyEdges2(poly: Vec2[], p: Vec2): number {
  const n = poly.length;
  const px = p[0];
  const py = p[1];
  let minDSq = Infinity;
  for (let i = 0; i < n; i++) {
    const a = poly[i];
    const b = poly[i + 1 < n ? i + 1 : 0];
    const abx = b[0] - a[0];
    const aby = b[1] - a[1];
    const len2Sq = abx * abx + aby * aby;
    let t = 0;
    if (len2Sq > 1e-12) {
      t = ((px - a[0]) * abx + (py - a[1]) * aby) / len2Sq;
      if (t < 0) t = 0;
      else if (t > 1) t = 1;
    }
    const dx = px - (a[0] + abx * t);
    const dy = py - (a[1] + aby * t);
    const dSq = dx * dx + dy * dy;
    if (dSq < minDSq) minDSq = dSq;
  }
  return Math.sqrt(minDSq);
}

/** Fast early-out check: whether point `p` is strictly closer than `limit` to any edge of `poly`. */
export function polyEdgeWithinDist2(poly: Vec2[], p: Vec2, limit: number): boolean {
  if (limit <= 0) return false;
  const n = poly.length;
  const px = p[0];
  const py = p[1];
  const limitSq = limit * limit;
  for (let i = 0; i < n; i++) {
    const a = poly[i];
    const b = poly[i + 1 < n ? i + 1 : 0];
    const abx = b[0] - a[0];
    const aby = b[1] - a[1];
    const len2Sq = abx * abx + aby * aby;
    let t = 0;
    if (len2Sq > 1e-12) {
      t = ((px - a[0]) * abx + (py - a[1]) * aby) / len2Sq;
      if (t < 0) t = 0;
      else if (t > 1) t = 1;
    }
    const dx = px - (a[0] + abx * t);
    const dy = py - (a[1] + aby * t);
    if (dx * dx + dy * dy < limitSq) return true;
  }
  return false;
}

/**
 * Sample intermediate points strictly between `a` and `b` along the 3-point circular arc through
 * `(a, m, b)` (subdivided roughly every 12 deg). Falls back to `[m]` if the curve is non-circular.
 */
function sampleArcMidPoints3D(a: Vec3, m: Vec3, b: Vec3, expectedLen?: number): Vec3[] {
  const u = sub3(m, a);
  const v = sub3(b, a);
  const nArc = norm3(cross3(u, v));
  if (!nArc) return [m];

  const e1 = norm3(u);
  if (!e1) return [m];
  const e2 = norm3(cross3(nArc, e1));
  if (!e2) return [m];

  const x1 = dot3(u, e1);
  const x2 = dot3(v, e1);
  const y2 = dot3(v, e2);
  if (Math.abs(y2) < 1e-6 || x1 < 1e-6) return [m];

  const cx = 0.5 * x1;
  const cy = (x2 * x2 + y2 * y2 - x1 * x2) / (2 * y2);
  const radius = Math.hypot(cx, cy);
  const chord = len3(v);
  if (!Number.isFinite(radius) || radius < 1e-4 || radius > Math.max(5000, chord * 80)) {
    return [m];
  }

  const angA = Math.atan2(-cy, -cx);
  const angM = Math.atan2(-cy, x1 - cx);
  const angB = Math.atan2(y2 - cy, x2 - cx);

  const normPos = (d: number) => ((d % TAU) + TAU) % TAU;
  const ccwM = normPos(angM - angA);
  const ccwB = normPos(angB - angA);
  // Pick the sweep direction (CCW vs CW) that passes through `m` before `b`
  const sweep = ccwM < ccwB ? ccwB : ccwB - TAU;
  const arcLen = radius * Math.abs(sweep);
  if (expectedLen !== undefined && expectedLen > 1e-3 && Math.abs(arcLen - expectedLen) > expectedLen * 0.03) {
    return [m];
  }

  const segs = clamp(Math.ceil(Math.abs(sweep) / ((12 * Math.PI) / 180)), 2, 24);
  const center3 = add3(a, add3(scale3(e1, cx), scale3(e2, cy)));
  const pts: Vec3[] = [];
  for (let i = 1; i < segs; i++) {
    const th = angA + (sweep * i) / segs;
    pts.push(add3(center3, add3(scale3(e1, radius * Math.cos(th)), scale3(e2, radius * Math.sin(th)))));
  }
  return pts;
}

/** Chain unordered 3D edge segments (start, mid, end) into closed 3D loops, including full circles and arcs. */
export function chainEdgeLoops3D(
  edges: Array<{ start: Vec3; mid: Vec3; end: Vec3; length?: number }>,
  planeNormal?: Vec3 | null,
  tol = 2e-2,
): Vec3[][] {
  if (edges.length === 0) return [];
  const used = new Array<boolean>(edges.length).fill(false);
  const loops: Vec3[][] = [];

  const isCurvedMid = (a: Vec3, m: Vec3, b: Vec3): boolean => {
    const chord = sub3(b, a);
    const l = len3(chord);
    if (l < 1e-6) return false;
    const toM = sub3(m, a);
    const proj = dot3(toM, chord) / (l * l);
    const foot = add3(a, scale3(chord, proj));
    return dist3(m, foot) > Math.max(5e-3, l * 1e-3);
  };

  // First handle single-edge closed full circles (e.g. cylinder top/bottom caps, circular holes)
  const nPlane = planeNormal ? norm3(planeNormal) : null;
  if (nPlane) {
    for (let i = 0; i < edges.length; i++) {
      const e = edges[i];
      if (dist3(e.start, e.end) <= tol && dist3(e.start, e.mid) > tol) {
        used[i] = true;
        const c = scale3(add3(e.start, e.mid), 0.5);
        const rx = sub3(e.start, c);
        const r = len3(rx);
        if (r > 1e-4) {
          const ry = cross3(nPlane, rx);
          const segs = 36;
          const circlePts: Vec3[] = [];
          for (let k = 0; k < segs; k++) {
            const a = (k * TAU) / segs;
            circlePts.push(add3(c, add3(scale3(rx, Math.cos(a)), scale3(ry, Math.sin(a)))));
          }
          loops.push(circlePts);
        }
      }
    }
  }

  for (let startIdx = 0; startIdx < edges.length; startIdx++) {
    if (used[startIdx]) continue;
    used[startIdx] = true;
    const e0 = edges[startIdx];
    const pts: Vec3[] = [e0.start];
    if (isCurvedMid(e0.start, e0.mid, e0.end)) {
      pts.push(...sampleArcMidPoints3D(e0.start, e0.mid, e0.end, e0.length));
    }
    let cur = e0.end;
    const origin = e0.start;

    for (let step = 0; step < edges.length; step++) {
      if (dist3(cur, origin) <= tol && pts.length >= 2) {
        break;
      }
      pts.push(cur);
      let bestIdx = -1;
      let bestRev = false;
      let bestDist = tol;
      for (let j = 0; j < edges.length; j++) {
        if (used[j]) continue;
        const ds = dist3(cur, edges[j].start);
        if (ds < bestDist) {
          bestDist = ds;
          bestIdx = j;
          bestRev = false;
        }
        const de = dist3(cur, edges[j].end);
        if (de < bestDist) {
          bestDist = de;
          bestIdx = j;
          bestRev = true;
        }
      }
      if (bestIdx < 0) break;
      used[bestIdx] = true;
      const ej = edges[bestIdx];
      const a = bestRev ? ej.end : ej.start;
      const b = bestRev ? ej.start : ej.end;
      if (isCurvedMid(a, ej.mid, b)) {
        pts.push(...sampleArcMidPoints3D(a, ej.mid, b, ej.length));
      }
      cur = b;
    }

    if (pts.length >= 3) {
      loops.push(pts);
    }
  }
  return loops;
}

/** Newell's method best-fit average normal for a 3D polygon loop (even twisted/non-planar). */
export function newellNormal(loop: Vec3[]): Vec3 | null {
  if (loop.length < 3) return null;
  let nx = 0;
  let ny = 0;
  let nz = 0;
  for (let i = 0; i < loop.length; i++) {
    const c = loop[i];
    const n = loop[(i + 1) % loop.length];
    nx += (c[1] - n[1]) * (c[2] + n[2]);
    ny += (c[2] - n[2]) * (c[0] + n[0]);
    nz += (c[0] - n[0]) * (c[1] + n[1]);
  }
  return norm3([nx, ny, nz]);
}

/** Deterministic Mulberry32 PRNG for reproducible Voronoi patterns. */
export function mulberry32(seed: number): () => number {
  let a = (seed | 0) >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

export function roundNum(n: number): number {
  const r = Math.round(n * 1e6) / 1e6;
  return Object.is(r, -0) ? 0 : r;
}

export function round2(p: Vec2): Vec2 {
  return [roundNum(p[0]), roundNum(p[1])];
}

export function round3(p: Vec3): Vec3 {
  return [roundNum(p[0]), roundNum(p[1]), roundNum(p[2])];
}
