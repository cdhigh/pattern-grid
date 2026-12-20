import { type Vec2, add2, len2, round2, roundNum, rot2 } from './math.ts';
import { getCallCount, runCmd } from './host.ts';
import { type CellCandidate, quatrefoilPolyVertices, regularPolyVertices } from './cells.ts';

interface SketchCreatedReply {
  curves?: string[];
  created?: { curves?: string[] };
}

const DXF_HEADER = '0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n';
const DXF_FOOTER = '0\nENDSEC\n0\nEOF\n';
// SolidCraft caps command JSON args at 1 MiB (1,048,576 bytes); \n escapes to 2 bytes in JSON,
// so capping raw DXF chunks at 500 KiB keeps every JSON payload safely under ~650 KiB.
const MAX_DXF_CHUNK_BYTES = 500_000;

function fmtDxfNum(n: number): string {
  if (!Number.isFinite(n) || Math.abs(n) < 1e-6) return '0';
  const r = Math.round(n * 1e6) / 1e6;
  if (r === 0) return '0';
  return r.toFixed(6).replace(/\.?0+$/, '');
}

function appendPolyDxf(parts: string[], verts: Vec2[]): boolean {
  const dedup: Array<[string, string]> = [];
  for (let i = 0; i < verts.length; i++) {
    const sx = fmtDxfNum(verts[i][0]);
    const sy = fmtDxfNum(verts[i][1]);
    const prev = dedup.length > 0 ? dedup[dedup.length - 1] : null;
    if (!prev || prev[0] !== sx || prev[1] !== sy) {
      dedup.push([sx, sy]);
    }
  }
  if (dedup.length >= 2) {
    const first = dedup[0];
    const last = dedup[dedup.length - 1];
    if (first[0] === last[0] && first[1] === last[1]) {
      dedup.pop();
    }
  }
  if (dedup.length < 3) return false;
  parts.push(`0\nLWPOLYLINE\n70\n1\n90\n${dedup.length}\n`);
  for (let i = 0; i < dedup.length; i++) {
    parts.push(`10\n${dedup[i][0]}\n20\n${dedup[i][1]}\n`);
  }
  return true;
}

function cellToDxfEntity(cell: CellCandidate): string | null {
  if (cell.kind === 'circle') {
    const r = cell.diameter * 0.5;
    if (!(r > 1e-4)) return null;
    return `0\nCIRCLE\n10\n${fmtDxfNum(cell.center[0])}\n20\n${fmtDxfNum(cell.center[1])}\n40\n${fmtDxfNum(r)}\n`;
  }

  if (cell.kind === 'slot') {
    const r = cell.diameter * 0.5;
    if (!(r > 1e-4)) return null;
    const half = cell.slotHalfLen ?? r;
    if (half <= 1e-4) {
      return `0\nCIRCLE\n10\n${fmtDxfNum(cell.center[0])}\n20\n${fmtDxfNum(cell.center[1])}\n40\n${fmtDxfNum(r)}\n`;
    }
    const rad = (cell.angleDeg * Math.PI) / 180;
    const v0 = add2(cell.center, rot2([-half, -r], rad));
    const v1 = add2(cell.center, rot2([half, -r], rad));
    const v2 = add2(cell.center, rot2([half, r], rad));
    const v3 = add2(cell.center, rot2([-half, r], rad));
    return (
      `0\nLWPOLYLINE\n70\n1\n90\n4\n` +
      `10\n${fmtDxfNum(v0[0])}\n20\n${fmtDxfNum(v0[1])}\n` +
      `10\n${fmtDxfNum(v1[0])}\n20\n${fmtDxfNum(v1[1])}\n42\n1\n` +
      `10\n${fmtDxfNum(v2[0])}\n20\n${fmtDxfNum(v2[1])}\n` +
      `10\n${fmtDxfNum(v3[0])}\n20\n${fmtDxfNum(v3[1])}\n42\n1\n`
    );
  }

  if (cell.kind === 'quatrefoil') {
    const r = cell.diameter * 0.25;
    if (!(r > 1e-4)) return null;
    const rad = (cell.angleDeg * Math.PI) / 180;
    const v0 = add2(cell.center, rot2([r, -r], rad));
    const v1 = add2(cell.center, rot2([r, r], rad));
    const v2 = add2(cell.center, rot2([-r, r], rad));
    const v3 = add2(cell.center, rot2([-r, -r], rad));
    return (
      `0\nLWPOLYLINE\n70\n1\n90\n4\n` +
      `10\n${fmtDxfNum(v0[0])}\n20\n${fmtDxfNum(v0[1])}\n42\n1\n` +
      `10\n${fmtDxfNum(v1[0])}\n20\n${fmtDxfNum(v1[1])}\n42\n1\n` +
      `10\n${fmtDxfNum(v2[0])}\n20\n${fmtDxfNum(v2[1])}\n42\n1\n` +
      `10\n${fmtDxfNum(v3[0])}\n20\n${fmtDxfNum(v3[1])}\n42\n1\n`
    );
  }

  const verts =
    cell.kind === 'free_poly' && cell.vertices && cell.vertices.length >= 3
      ? cell.vertices
      : regularPolyVertices(cell.center, cell.diameter, cell.sides ?? 6, cell.angleDeg);
  const parts: string[] = [];
  if (!appendPolyDxf(parts, verts)) return null;
  return parts.join('');
}

interface DxfChunk {
  dxf: string;
  cellCount: number;
}

function buildDxfChunks(cells: CellCandidate[]): DxfChunk[] {
  const chunks: DxfChunk[] = [];
  let parts: string[] = [DXF_HEADER];
  let byteLen = DXF_HEADER.length + DXF_FOOTER.length;
  let count = 0;

  for (let i = 0; i < cells.length; i++) {
    const ent = cellToDxfEntity(cells[i]);
    if (!ent) continue;
    if (count > 0 && byteLen + ent.length > MAX_DXF_CHUNK_BYTES) {
      parts.push(DXF_FOOTER);
      chunks.push({ dxf: parts.join(''), cellCount: count });
      parts = [DXF_HEADER];
      byteLen = DXF_HEADER.length + DXF_FOOTER.length;
      count = 0;
    }
    parts.push(ent);
    byteLen += ent.length;
    count += 1;
  }

  if (count > 0) {
    parts.push(DXF_FOOTER);
    chunks.push({ dxf: parts.join(''), cellCount: count });
  }
  return chunks;
}

function drawSingleCell(cell: CellCandidate): string[] {
  if (cell.kind === 'circle') {
    const res = runCmd<SketchCreatedReply>('sketch.circle.center', {
      center: round2(cell.center),
      diameter: roundNum(cell.diameter),
      connect: false,
    });
    return res.created?.curves ?? res.curves ?? [];
  }

  if (cell.kind === 'slot') {
    const half = cell.slotHalfLen ?? cell.diameter * 0.5;
    const rad = (cell.angleDeg * Math.PI) / 180;
    const d = rot2([half, 0], rad);
    const p0 = round2(add2(cell.center, [-d[0], -d[1]]));
    const p1 = round2(add2(cell.center, d));
    const res = runCmd<SketchCreatedReply>('sketch.slot.center_to_center', {
      p0,
      p1,
      width: roundNum(cell.diameter),
      connect: false,
    });
    return res.curves ?? res.created?.curves ?? [];
  }

  if (cell.kind === 'quatrefoil') {
    const verts = quatrefoilPolyVertices(cell.center, cell.diameter, cell.angleDeg, 5);
    const res = runCmd<SketchCreatedReply>('sketch.line', {
      points: verts.map(round2),
      closed: true,
      connect: false,
    });
    return res.curves ?? res.created?.curves ?? [];
  }

  if (cell.kind === 'free_poly' && cell.vertices && cell.vertices.length >= 3) {
    const res = runCmd<SketchCreatedReply>('sketch.line', {
      points: cell.vertices.map(round2),
      closed: true,
      connect: false,
    });
    return res.curves ?? res.created?.curves ?? [];
  }

  const res = runCmd<SketchCreatedReply>('sketch.polygon.circumscribed', {
    center: round2(cell.center),
    diameter: roundNum(cell.diameter),
    sides: cell.sides ?? 6,
    angle: roundNum(cell.angleDeg),
    connect: false,
  });
  return res.curves ?? res.created?.curves ?? [];
}

interface PlannedDrawOp {
  seed: CellCandidate;
  countCol: number;
  countRow: number;
  calls: number;
}

function planDrawOps(cells: CellCandidate[], uniformTol: number): PlannedDrawOp[] {
  if (cells.length === 0) return [];

  const nonLattice: CellCandidate[] = [];
  const groups = new Map<string, CellCandidate[]>();

  for (const c of cells) {
    if (!c.lattice) {
      nonLattice.push(c);
    } else {
      const list = groups.get(c.lattice.groupKey);
      if (list) list.push(c);
      else groups.set(c.lattice.groupKey, [c]);
    }
  }

  const ops: PlannedDrawOp[] = [];
  const orderedGroups = Array.from(groups.values()).sort((a, b) => b.length - a.length);
  for (const groupCells of orderedGroups) {
    const byPos = new Map<string, CellCandidate>();
    let minR = Infinity;
    let maxR = -Infinity;
    let minC = Infinity;
    let maxC = -Infinity;

    for (const c of groupCells) {
      const { row, col } = c.lattice!;
      byPos.set(`${row},${col}`, c);
      if (row < minR) minR = row;
      if (row > maxR) maxR = row;
      if (col < minC) minC = col;
      if (col > maxC) maxC = col;
    }

    const used = new Set<string>();

    for (let r = minR; r <= maxR; r++) {
      for (let c = minC; c <= maxC; c++) {
        const key = `${r},${c}`;
        if (used.has(key)) continue;
        const seed = byPos.get(key);
        if (!seed) continue;

        let cEnd = c;
        while (byPos.has(`${r},${cEnd + 1}`) && !used.has(`${r},${cEnd + 1}`)) {
          cEnd++;
        }

        let rEnd = r;
        while (true) {
          const nextR = rEnd + 1;
          let fullRow = true;
          for (let cc = c; cc <= cEnd; cc++) {
            const k = `${nextR},${cc}`;
            if (!byPos.has(k) || used.has(k)) {
              fullRow = false;
              break;
            }
          }
          if (!fullRow) break;
          rEnd = nextR;
        }

        const { stepCol, stepRow } = seed.lattice!;
        const isBlockUniform = (cHi: number, rHi: number): boolean => {
          for (let rr = r; rr <= rHi; rr++) {
            for (let cc = c; cc <= cHi; cc++) {
              const cell = byPos.get(`${rr},${cc}`)!;
              const expX = seed.center[0] + (cc - c) * stepCol[0] + (rr - r) * stepRow[0];
              const expY = seed.center[1] + (cc - c) * stepCol[1] + (rr - r) * stepRow[1];
              if (Math.hypot(cell.center[0] - expX, cell.center[1] - expY) > uniformTol) {
                return false;
              }
            }
          }
          return true;
        };
        while (cEnd > c && !isBlockUniform(cEnd, rEnd)) cEnd -= 1;
        while (rEnd > r && !isBlockUniform(cEnd, rEnd)) rEnd -= 1;

        const countCol = cEnd - c + 1;
        const countRow = rEnd - r + 1;
        const uniform = isBlockUniform(cEnd, rEnd);

        if (!uniform || countCol * countRow === 1) {
          used.add(key);
          ops.push({ seed, countCol: 1, countRow: 1, calls: 1 });
        } else {
          for (let rr = r; rr <= rEnd; rr++) {
            for (let cc = c; cc <= cEnd; cc++) {
              used.add(`${rr},${cc}`);
            }
          }
          ops.push({ seed, countCol, countRow, calls: 2 });
        }
      }
    }
  }

  for (const c of nonLattice) {
    ops.push({ seed: c, countCol: 1, countRow: 1, calls: 1 });
  }
  return ops;
}

/** Host-call count required by `emitCellsToSketch` for a set of cells. */
export function estimateSketchDrawCalls(
  cells: CellCandidate[],
  uniformTol = 1e-3,
  isPreview = false,
): number {
  if (cells.length === 0) return 0;
  if (!isPreview) {
    return Math.max(1, Math.ceil(cells.length / 2500));
  }
  let total = 0;
  for (const op of planDrawOps(cells, uniformTol)) total += op.calls;
  return total;
}

/**
 * Emits cells into the currently open sketch:
 * - Normal runs (`!isPreview`): inline `sketch.insert_dxf` batching (1 host call for ~2,500+ cells).
 * - Live preview (`isPreview`): SolidCraft strips `command_groups` during dry-run previews, so we
 *   use ordinary sketch commands (`sketch.pattern.rectangular` + single-cell draw). If a dense
 *   Voronoi preview exceeds the preview host-call budget, single-cell ops are evenly stride-sampled
 *   so the preview still covers the whole face.
 */
export function emitCellsToSketch(
  cells: CellCandidate[],
  maxHostCallsRemaining: number,
  uniformTol = 1e-3,
  isPreview = false,
): number {
  if (cells.length === 0 || maxHostCallsRemaining <= 0) return 0;

  const startCalls = getCallCount();
  const canSpend = (n: number) => getCallCount() - startCalls + n <= maxHostCallsRemaining;

  if (!isPreview) {
    const chunks = buildDxfChunks(cells);
    let drawn = 0;
    for (let i = 0; i < chunks.length; i++) {
      if (!canSpend(1)) break;
      runCmd('sketch.insert_dxf', {
        text: chunks[i].dxf,
        align: 'origin',
        at: [0, 0],
        scale: 1,
        tolerance: 1e-4,
        group: false,
        fixed: false,
      });
      drawn += chunks[i].cellCount;
    }
    return drawn;
  }

  const ops = planDrawOps(cells, uniformTol);
  let totalNeed = 0;
  for (const op of ops) totalNeed += op.calls;

  let chosenOps = ops;
  if (totalNeed > maxHostCallsRemaining) {
    const patterns: PlannedDrawOp[] = [];
    const singles: PlannedDrawOp[] = [];
    for (const op of ops) {
      if (op.calls > 1) patterns.push(op);
      else singles.push(op);
    }
    chosenOps = [];
    let budgetLeft = maxHostCallsRemaining;
    for (const op of patterns) {
      if (budgetLeft >= op.calls) {
        chosenOps.push(op);
        budgetLeft -= op.calls;
      }
    }
    if (budgetLeft > 0 && singles.length > 0) {
      if (singles.length <= budgetLeft) {
        for (const op of singles) chosenOps.push(op);
      } else {
        for (let k = 0; k < budgetLeft; k++) {
          const idx = Math.floor((k * singles.length) / budgetLeft);
          chosenOps.push(singles[idx]);
        }
      }
    }
  }

  let drawnCount = 0;
  for (const op of chosenOps) {
    if (!canSpend(op.calls)) break;
    if (op.calls === 1) {
      drawSingleCell(op.seed);
      drawnCount += 1;
      continue;
    }

    const baseCurves = drawSingleCell(op.seed);
    if (baseCurves.length === 0) continue;

    const { stepCol, stepRow } = op.seed.lattice!;
    const spacingCol = len2(stepCol);
    const spacingRow = len2(stepRow);
    const patArgs: Record<string, unknown> = {
      entities: baseCurves,
    };

    if (op.countCol > 1 && op.countRow > 1) {
      patArgs.count = op.countCol;
      patArgs.spacing = roundNum(spacingCol);
      patArgs.dir = round2([stepCol[0] / spacingCol, stepCol[1] / spacingCol]);
      patArgs.count2 = op.countRow;
      patArgs.spacing2 = roundNum(spacingRow);
      patArgs.dir2 = round2([stepRow[0] / spacingRow, stepRow[1] / spacingRow]);
    } else if (op.countCol > 1) {
      patArgs.count = op.countCol;
      patArgs.spacing = roundNum(spacingCol);
      patArgs.dir = round2([stepCol[0] / spacingCol, stepCol[1] / spacingCol]);
    } else {
      patArgs.count = op.countRow;
      patArgs.spacing = roundNum(spacingRow);
      patArgs.dir = round2([stepRow[0] / spacingRow, stepRow[1] / spacingRow]);
    }

    runCmd('sketch.pattern.rectangular', patArgs);
    drawnCount += op.countCol * op.countRow;
  }

  return drawnCount;
}
