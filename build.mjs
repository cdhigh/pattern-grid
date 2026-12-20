import { build } from 'esbuild';
import { componentize } from '@bytecodealliance/componentize-js';
import { readFile, writeFile, mkdir } from 'node:fs/promises';
import { resolve, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = dirname(fileURLToPath(import.meta.url));
const outDir = resolve(root, 'dist');
const wasmOut = resolve(root, 'pattern-grid.wasm');
const witPath = resolve(root, 'wit', 'command.wit');

await mkdir(outDir, { recursive: true });

await build({
  entryPoints: [resolve(root, 'src', 'index.ts')],
  bundle: true,
  format: 'esm',
  platform: 'neutral',
  target: 'es2022',
  outfile: resolve(outDir, 'plugin.js'),
  external: [
    'craft:plugin/commands@0.2.0',
    'craft:plugin/types@0.2.0',
    'craft:plugin/log@0.2.0',
    'craft:plugin/control@0.2.0',
    'craft:plugin/clock@0.2.0',
    'craft:plugin/files@0.2.0',
  ],
});

const jsSource = await readFile(resolve(outDir, 'plugin.js'), 'utf8');
const witSource = await readFile(witPath, 'utf8');

const { component } = await componentize(jsSource, {
  witWorld: witSource,
  worldName: 'command-plugin',
  disableFeatures: ['stdio', 'random', 'clocks', 'http', 'fetch-event'],
});

await writeFile(wasmOut, component);
console.log(`Built ${wasmOut} (${(component.byteLength / 1024).toFixed(1)} KiB)`);
