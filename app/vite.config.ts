import { defineConfig } from 'vitest/config';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { svelteTesting } from '@testing-library/svelte/vite';
import { PERSON_DIR } from './src/pwa/precache.js';
import { packedGlb } from './vite/packed-glb-plugin.js';
import { serviceWorker } from './vite/service-worker-plugin.js';

function personAssetNames(asset: { originalFileNames: string[] }): string {
  const person = asset.originalFileNames.some((file) => /assets\/person\/|generated\/person\//.test(file));
  return `${person ? PERSON_DIR : 'assets/'}[name]-[hash][extname]`;
}

export default defineConfig({
  // Relative asset URLs, so dist/ works from any folder on any static file server.
  base: './',
  // The main chunk has the engraved motifs of @toile/ui for the splash and the empty states (about
  // 110 kB of SVG text, 30 kB with gzip), so it is over Vite's 500 kB default. It is cached offline.
  // The person's files (v2 ticket 22: the body, hair, textures and the fit's module) go into a
  // folder of their own, which the service worker does not take into the app shell.
  build: {
    chunkSizeWarningLimit: 700,
    rolldownOptions: { output: { assetFileNames: personAssetNames } },
  },
  worker: { rolldownOptions: { output: { assetFileNames: personAssetNames } } },
  // packedGlb(): the bundled avatar mesh, small to download (v2 ticket 20).
  // serviceWorker(): dist/sw.js for offline use (production builds only, ticket 21).
  plugins: [packedGlb(), svelte(), svelteTesting(), serviceWorker()],
  test: {
    environment: 'jsdom',
    include: ['src/**/*.test.ts'],
    setupFiles: ['src/test-setup.ts'],
  },
});
