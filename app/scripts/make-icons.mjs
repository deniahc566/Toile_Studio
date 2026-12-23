// Makes the PNG app icons from the one SVG source, public/icons/icon.svg (ticket 21).
// Run it after a change to the SVG, and commit the PNGs: `npm run make-icons -w @toile/app`.
// Chromium (the Playwright copy on the machine, as in the browser test) draws the SVG at each size,
// and optimize-png.mjs makes each file small (the app keeps them for offline use).
//
// - icon-192.png, icon-512.png: purpose "any" (the rounded square of the SVG, transparent corners).
// - icon-maskable-192.png, icon-maskable-512.png: purpose "maskable" (full bleed: the corners get
//   the color of #ground; the platform cuts its own shape).
// - apple-touch-icon.png: 180 px, full bleed and opaque (iPadOS and iOS round the corners).
import { readFile, writeFile } from 'node:fs/promises';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
import { optimizePng } from './optimize-png.mjs';

const require = createRequire(import.meta.url);
const { chromium } = require('playwright');

const folder = fileURLToPath(new URL('../public/icons/', import.meta.url));
const svg = await readFile(`${folder}icon.svg`, 'utf8');
const ground = /<rect id="ground"[^>]*fill="(#[0-9a-fA-F]{6})"/.exec(svg)?.[1];
if (!ground) throw new Error('icon.svg: no <rect id="ground" fill="#rrggbb">');

const ICONS = [
  { file: 'icon-192.png', size: 192, bleed: false },
  { file: 'icon-512.png', size: 512, bleed: false },
  { file: 'icon-maskable-192.png', size: 192, bleed: true },
  { file: 'icon-maskable-512.png', size: 512, bleed: true },
  { file: 'apple-touch-icon.png', size: 180, bleed: true },
];

const source = `data:image/svg+xml;base64,${Buffer.from(svg).toString('base64')}`;
const browser = await chromium.launch();
try {
  for (const { file, size, bleed } of ICONS) {
    const page = await browser.newPage({ viewport: { width: size, height: size }, deviceScaleFactor: 1 });
    await page.setContent(
      `<body style="margin:0;background:${bleed ? ground : 'transparent'}"><img src="${source}" width="${size}" height="${size}" style="display:block"></body>`,
    );
    await page.locator('img').evaluate((img) => img.decode());
    await writeFile(`${folder}${file}`, optimizePng(await page.screenshot({ omitBackground: !bleed })));
    await page.close();
    console.log(`public/icons/${file} ${size}x${size}${bleed ? ' full bleed' : ''}`);
  }
} finally {
  await browser.close();
}
