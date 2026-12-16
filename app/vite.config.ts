import { defineConfig } from 'vitest/config';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { svelteTesting } from '@testing-library/svelte/vite';
import { serviceWorker } from './vite/service-worker-plugin.js';

export default defineConfig({
  // Relative asset URLs, so dist/ works from any folder on any static file server.
  base: './',
  // The main chunk has the engraved motifs of @toile/ui for the splash and the empty states (about
  // 110 kB of SVG text, 30 kB with gzip), so it is over Vite's 500 kB default. It is cached offline.
  build: { chunkSizeWarningLimit: 700 },
  // serviceWorker(): dist/sw.js for offline use (production builds only, ticket 21).
  plugins: [svelte(), svelteTesting(), serviceWorker()],
  test: {
    environment: 'jsdom',
    include: ['src/**/*.test.ts'],
    setupFiles: ['src/test-setup.ts'],
  },
});
