// Vite plugin (production builds only): makes dist/sw.js, the service worker of ticket 21.
//
// After Vite wrote dist/, it lists the app shell (src/pwa/precache.ts: HTML, JS, CSS, fonts,
// the .wasm, the avatar mesh, the manifest and icons from public/), bundles src/pwa/sw.ts as a
// classic script, computes the build version (a hash of the shell files and the worker code) and
// writes sw.js = the build information + the worker code. index.html gets the same version in
// <meta name="toile-version">, so the page can tell whether a waiting worker is its own build.
// The plugin is our own (about 60 lines) instead of a PWA plugin package: see README.md.
import { readdir, readFile, writeFile } from 'node:fs/promises';
import { join, relative, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { build, type Plugin, type ResolvedConfig } from 'vite';
import { SW_FILE } from '../src/pwa/build-info.js';
import { buildVersion, precacheList, serviceWorkerScript, withVersionMeta } from '../src/pwa/precache.js';

const WORKER_ENTRY = fileURLToPath(new URL('../src/pwa/sw.ts', import.meta.url));

export function serviceWorker(): Plugin {
  let config: ResolvedConfig;
  return {
    name: 'toile:service-worker',
    apply: 'build',
    configResolved(resolved) {
      config = resolved;
    },
    async writeBundle() {
      const outDir = resolve(config.root, config.build.outDir);
      const assets = precacheList(await listFiles(outDir));
      if (!assets.includes('index.html')) throw new Error('service worker: dist/ has no index.html');
      const files = await Promise.all(assets.map(async (name) => ({ name, bytes: await readFile(join(outDir, name)) })));
      const code = await bundleWorker(config);
      const version = await buildVersion(files, code);
      await writeFile(join(outDir, SW_FILE), serviceWorkerScript({ version, assets }, code));
      const html = await readFile(join(outDir, 'index.html'), 'utf8');
      await writeFile(join(outDir, 'index.html'), withVersionMeta(html, version));
      config.logger.info(`service worker: ${SW_FILE}, version ${version}, ${assets.length} files in the app shell`);
    },
  };
}

/** sw.ts and its imports as one classic script (no `import`: Safari and Firefox load it as a classic worker). */
async function bundleWorker(config: ResolvedConfig): Promise<string> {
  const output = await build({
    configFile: false,
    envFile: false,
    publicDir: false,
    root: config.root,
    logLevel: 'warn',
    mode: config.mode,
    build: {
      write: false,
      emptyOutDir: false,
      minify: true,
      target: 'es2022',
      lib: { entry: WORKER_ENTRY, formats: ['iife'], name: 'toileServiceWorker', fileName: () => SW_FILE },
    },
  });
  const results = Array.isArray(output) ? output : [output];
  for (const result of results) {
    if (!('output' in result)) continue;
    const chunk = result.output.find((item) => item.type === 'chunk');
    if (chunk && chunk.type === 'chunk') return chunk.code;
  }
  throw new Error('service worker: the worker bundle is empty');
}

/** All files under `dir`, as paths with "/". */
async function listFiles(dir: string): Promise<string[]> {
  const entries = await readdir(dir, { recursive: true, withFileTypes: true });
  return entries
    .filter((entry) => entry.isFile())
    .map((entry) => relative(dir, join(entry.parentPath, entry.name)).split(sep).join('/'));
}
