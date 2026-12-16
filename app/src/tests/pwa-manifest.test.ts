/// <reference types="node" />
// The web app manifest, the icons and index.html (the browser test checks them again in Chromium).
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

const app = join(dirname(fileURLToPath(import.meta.url)), '../..');
const read = (path: string) => readFileSync(join(app, path));
const manifest = JSON.parse(read('public/manifest.webmanifest').toString('utf8'));
const html = read('index.html').toString('utf8');
const tokens = read('../build/toile.css').toString('utf8');

/** The value of a primitive token in the dark theme (the first block of toile.css). */
function darkToken(name: string): string {
  const value = new RegExp(`--${name}: (#[0-9a-f]{6});`).exec(tokens)?.[1];
  if (!value) throw new Error(`no --${name} in build/toile.css`);
  return value;
}

/** Width and height of a PNG (IHDR). */
function pngSize(bytes: Buffer): string {
  expect(bytes.subarray(1, 4).toString('ascii')).toBe('PNG');
  return `${bytes.readUInt32BE(16)}x${bytes.readUInt32BE(20)}`;
}

describe('web app manifest', () => {
  it('opens Toile as an app at any orientation, from the folder where it is served', () => {
    expect(manifest).toMatchObject({
      name: 'Toile',
      short_name: 'Toile',
      display: 'standalone',
      orientation: 'any',
      start_url: './',
      scope: './',
      id: './',
    });
  });

  it('has the colors of the dark theme: the menu bar and the app ground', () => {
    // surface-panel and surface-app (dark) are graphite-900 and graphite-1000.
    expect(tokens).toMatch(/--surface-panel: var\(--graphite-900\);/);
    expect(tokens).toMatch(/--surface-app: var\(--graphite-1000\);/);
    expect(manifest.theme_color).toBe(darkToken('graphite-900'));
    expect(manifest.background_color).toBe(darkToken('graphite-1000'));
    expect(html).toContain(`<meta name="theme-color" content="${darkToken('graphite-900')}" />`);
  });

  it('icons: 192 and 512 PNG, maskable, and the SVG, all in public/icons', () => {
    const icons: { src: string; sizes: string; type: string; purpose: string }[] = manifest.icons;
    const pngs = icons.filter((icon) => icon.type === 'image/png');
    expect(pngs.map((icon) => `${icon.purpose} ${icon.sizes}`).sort()).toEqual(['any 192x192', 'any 512x512', 'maskable 192x192', 'maskable 512x512']);
    for (const icon of pngs) expect(pngSize(read(`public/${icon.src}`)), icon.src).toBe(icon.sizes);
    const svg = icons.find((icon) => icon.type === 'image/svg+xml');
    expect(svg).toMatchObject({ src: 'icons/icon.svg', sizes: 'any', purpose: 'any' });
    expect(read(`public/${svg!.src}`).toString('utf8')).toMatch(/^<svg /);
  });

  it('the brand colors of the icon come from the tokens', () => {
    const svg = read('public/icons/icon.svg').toString('utf8');
    const colors = new Set(svg.match(/#[0-9a-f]{6}/g));
    expect([...colors].sort()).toEqual(
      [darkToken('brand-indigo'), darkToken('brand-selvedge'), darkToken('brand-ecru'), darkToken('lime-400')].sort(),
    );
  });
});

describe('index.html', () => {
  it('links the manifest and the icons, and has the iPad Home Screen tags', () => {
    expect(html).toContain('<link rel="manifest" href="/manifest.webmanifest" />');
    expect(html).toContain('<link rel="icon" href="/icons/icon.svg" type="image/svg+xml" />');
    expect(html).toContain('<link rel="apple-touch-icon" href="/icons/apple-touch-icon.png" />');
    expect(pngSize(read('public/icons/apple-touch-icon.png'))).toBe('180x180');
    expect(html).toContain('<meta name="apple-mobile-web-app-capable" content="yes" />');
    expect(html).toContain('<meta name="mobile-web-app-capable" content="yes" />');
    expect(html).toContain('<meta name="apple-mobile-web-app-status-bar-style" content="default" />');
    expect(html).toContain('<meta name="apple-mobile-web-app-title" content="Toile" />');
    expect(html).toMatch(/<meta name="viewport" content="[^"]*viewport-fit=cover[^"]*" \/>/);
  });
});
