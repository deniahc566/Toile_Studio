/// <reference types="node" />
// The web app manifest, the icons and index.html (the browser test checks them again in Chromium).
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { inflateSync } from 'node:zlib';
import { describe, expect, it } from 'vitest';

const app = join(dirname(fileURLToPath(import.meta.url)), '../..');
const read = (path: string) => readFileSync(join(app, path));
const manifest = JSON.parse(read('public/manifest.webmanifest').toString('utf8'));
const html = read('index.html').toString('utf8');
const tokens = read('../build/toile.css').toString('utf8');

/** The tokens of Ecru, the light theme and the default (the first block of toile.css). */
const ecru = tokens.slice(0, tokens.indexOf('[data-theme="dark"]'));

/** The sRGB value of a token in Ecru, through its var() references. */
function ecruToken(name: string): string {
  const value = new RegExp(`--${name}: ([^;]+);`).exec(ecru)?.[1];
  if (!value) throw new Error(`no --${name} in build/toile.css`);
  const reference = /^var\(--([\w-]+)\)$/.exec(value);
  return reference ? ecruToken(reference[1]) : value;
}

/** The color of the top-left pixel of an 8-bit RGB, RGBA or palette PNG (no interlace). */
function pngCorner(bytes: Buffer): string {
  const channels = bytes[25] === 2 ? 3 : bytes[25] === 6 ? 4 : bytes[25] === 3 ? 1 : 0;
  if (bytes[24] !== 8 || bytes[28] !== 0 || !channels) throw new Error('not an 8-bit RGB, RGBA or palette PNG');
  const data: Buffer[] = [];
  let palette: Buffer | undefined;
  for (let offset = 8; offset < bytes.length; ) {
    const length = bytes.readUInt32BE(offset);
    const type = bytes.toString('ascii', offset + 4, offset + 8);
    const chunk = bytes.subarray(offset + 8, offset + 8 + length);
    if (type === 'IDAT') data.push(chunk);
    if (type === 'PLTE') palette = chunk;
    offset += 12 + length;
  }
  // Byte 0 is the filter of the first line; every filter predicts 0 for the first pixel.
  const first = inflateSync(Buffer.concat(data)).subarray(1, 4);
  const pixel = channels === 1 ? palette!.subarray(3 * first[0]!, 3 * first[0]! + 3) : first;
  return `#${[...pixel].map((v) => v.toString(16).padStart(2, '0')).join('')}`;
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

  it('has the colors of Ecru, the default theme: the menu bar and the ground of the splash (brand-ecru)', () => {
    expect(manifest.theme_color).toBe(ecruToken('surface-panel'));
    expect(manifest.background_color).toBe(ecruToken('brand-ecru'));
    expect(ecruToken('brand-ecru')).toBe(ecruToken('surface-panel'));
    expect(html).toContain(`<meta name="theme-color" content="${ecruToken('surface-panel')}" />`);
    // No dark flash: the page starts in Ecru before the app sets the theme.
    expect(html).toMatch(/<html lang="en" data-theme="light">/);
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

  it('the icon is one ink on one paper: brand-indigo on brand-ecru, from the tokens', () => {
    const svg = read('public/icons/icon.svg').toString('utf8');
    const colors = new Set(svg.match(/#[0-9a-fA-F]{6}/g));
    expect([...colors].sort()).toEqual([ecruToken('brand-indigo'), ecruToken('brand-ecru')].sort());
    // The full-bleed icons (maskable, apple-touch-icon) take the paper color of #ground.
    expect(svg).toMatch(new RegExp(`<rect id="ground"[^>]*fill="${ecruToken('brand-ecru')}"`));
  });

  it('the maskable icons are full bleed: the corners have the paper color', () => {
    for (const file of ['icon-maskable-192.png', 'icon-maskable-512.png', 'apple-touch-icon.png']) {
      expect(pngCorner(read(`public/icons/${file}`)), file).toBe(ecruToken('brand-ecru'));
    }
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
