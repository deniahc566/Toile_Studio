import { defineConfig } from 'vitest/config';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { svelteTesting } from '@testing-library/svelte/vite';
import { serviceWorker } from './vite/service-worker-plugin.js';

export default defineConfig({
  // Relative asset URLs, so dist/ works from any folder on any static file server.
  base: './',
  // serviceWorker(): dist/sw.js for offline use (production builds only, ticket 21).
  plugins: [svelte(), svelteTesting(), serviceWorker()],
  test: {
    environment: 'jsdom',
    include: ['src/**/*.test.ts'],
    setupFiles: ['src/test-setup.ts'],
  },
});
