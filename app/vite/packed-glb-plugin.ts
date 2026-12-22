// Vite plugin: `import url from '…/mesh.glb?packed'` gives the URL of the mesh, packed
// (src/viewport/mesh-pack.ts) and then gzip -9. The gzip is in the file, so the download is small
// on any host (a host may not compress this type). In the build it is a file in assets/; in the dev
// server and the unit tests it is a data: URL.
import { readFile } from 'node:fs/promises';
import { basename } from 'node:path';
import { gzipSync } from 'node:zlib';
import type { Plugin } from 'vite';
import { packGlb } from '../src/viewport/mesh-pack.js';

const QUERY = '?packed';

export function packedGlb(): Plugin {
  let build = false;
  return {
    name: 'toile:packed-glb',
    enforce: 'pre',
    configResolved(config) {
      build = config.command === 'build';
    },
    async load(id) {
      if (!id.endsWith(`.glb${QUERY}`)) return;
      const file = id.slice(0, -QUERY.length);
      this.addWatchFile(file);
      const bytes = gzipSync(packGlb(await readFile(file)), { level: 9 });
      if (!build) return `export default "data:application/octet-stream;base64,${bytes.toString('base64')}";`;
      const ref = this.emitFile({ type: 'asset', name: basename(file, '.glb') + '.bin', source: bytes });
      return `export default import.meta.ROLLUP_FILE_URL_${ref};`;
    },
  };
}
