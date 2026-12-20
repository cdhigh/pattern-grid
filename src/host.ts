import { run } from 'craft:plugin/commands@0.2.0';
import { log } from 'craft:plugin/log@0.2.0';
import { cancelled, progress } from 'craft:plugin/control@0.2.0';
import type { Vec3 } from './math.ts';

export type PluginErrorPayload =
  | { tag: 'invalid-input'; val: { field: string; reason: string } }
  | { tag: 'unsupported'; val: string }
  | { tag: 'command-failed'; val: { command: string; reason: string } }
  | { tag: 'cancelled' };

export function failPlugin(payload: PluginErrorPayload, message: string): never {
  const err = new Error(message) as Error & { payload: PluginErrorPayload };
  err.payload = payload;
  throw err;
}

export function invalidInput(field: string, reason: string): never {
  failPlugin({ tag: 'invalid-input', val: { field, reason } }, `${field}: ${reason}`);
}

export function unsupported(reason: string): never {
  failPlugin({ tag: 'unsupported', val: reason }, reason);
}

export function checkCancelled(): void {
  if (cancelled()) {
    failPlugin({ tag: 'cancelled' }, 'Cancelled by user');
  }
}

let hostCallCount = 0;

export function resetCallCounter(): void {
  hostCallCount = 0;
}

export function getCallCount(): number {
  return hostCallCount;
}

export function reportProgress(fraction: number, message: string): void {
  // SolidCraft counts `control::progress` against the 256 host_calls budget!
  if (hostCallCount >= 253) return;
  hostCallCount += 1;
  progress(Math.max(0, Math.min(1, fraction)), message);
}

export function logInfo(message: string): void {
  // SolidCraft counts `log::log` against the 256 host_calls budget!
  if (hostCallCount >= 254) return;
  hostCallCount += 1;
  log('info', message);
}

export function logWarn(message: string): void {
  if (hostCallCount >= 254) return;
  hostCallCount += 1;
  log('warn', message);
}

export function runCmd<T = Record<string, unknown>>(command: string, args: Record<string, unknown>): T {
  checkCancelled();
  hostCallCount += 1;
  const raw = run(command, JSON.stringify(args));
  return JSON.parse(raw) as T;
}

export interface SelectionFace {
  type?: string;
  body: string;
  index?: number;
  point?: Vec3;
  name?: string;
}

export interface CylinderInfo {
  origin: Vec3;
  axis: Vec3;
  radius: number;
}

export interface ConeInfo {
  apex: Vec3;
  axis: Vec3;
  half_angle_deg: number;
}

export interface SphereInfo {
  center: Vec3;
  radius: number;
}

export interface TorusInfo {
  center: Vec3;
  axis: Vec3;
  major: number;
  minor: number;
}

export interface ModelFace {
  index: number;
  name: string;
  exact: boolean;
  area: number;
  centroid: Vec3;
  plane_normal: Vec3 | null;
  point: Vec3;
  surface_type: 'plane' | 'cylinder' | 'cone' | 'sphere' | 'torus' | 'spline' | 'other';
  cylinder?: CylinderInfo;
  cone?: ConeInfo;
  sphere?: SphereInfo;
  torus?: TorusInfo;
}

export interface ModelEdge {
  index: number;
  name: string;
  start: Vec3;
  mid: Vec3;
  end: Vec3;
  length: number;
}

export interface ClassifyItem {
  class: 'inside' | 'outside' | 'on';
  face?: string;
  normal?: Vec3;
}

export interface ClassifyResponse {
  body: string;
  results: ClassifyItem[];
}

export function classifyPoints(body: string, points: Vec3[], face?: string): ClassifyItem[] {
  if (points.length === 0) return [];
  const results: ClassifyItem[] = [];
  // inspect.classify_points supports up to 256 points per call
  for (let i = 0; i < points.length; i += 256) {
    const chunk = points.slice(i, i + 256);
    const args: Record<string, unknown> = { body, points: chunk };
    if (face !== undefined) args.face = face;
    const res = runCmd<ClassifyResponse>('inspect.classify_points', args);
    results.push(...res.results);
  }
  return results;
}
