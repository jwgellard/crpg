import { build } from 'esbuild';
import { copyFileSync, mkdirSync, rmSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = dirname(fileURLToPath(import.meta.url));
const dist = join(root, 'dist');

rmSync(dist, { recursive: true, force: true });
mkdirSync(dist, { recursive: true });

await build({
  entryPoints: [join(root, 'src', 'main.jsx')],
  outdir: dist,
  entryNames: 'atlas',
  bundle: true,
  format: 'esm',
  platform: 'browser',
  target: ['es2020'],
  loader: { '.jsx': 'jsx' },
  jsx: 'automatic',
  minify: true,
  legalComments: 'none',
  define: { 'process.env.NODE_ENV': '"production"' },
  logLevel: 'info',
});

copyFileSync(join(root, 'src', 'index.html'), join(dist, 'index.html'));
