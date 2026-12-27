import { describe, expect, it } from 'vitest';
import { buildVersion, precacheList, serviceWorkerScript, withVersionMeta } from '../pwa/precache.js';

const bytes = (text: string) => new TextEncoder().encode(text);

describe('precacheList', () => {
  it('keeps the app shell: HTML, JS, CSS, .woff2, .wasm, .glb, manifest and icons, sorted', () => {
    const files = [
      'sw.js',
      'index.html',
      'assets/index-DnhVw0Hb.js',
      'assets/index-DnhVw0Hb.js.map',
      'assets/index-aVcH3aRa.css',
      'assets/toile_web_bg-CENj3Ex-.wasm',
      'assets/mannequin-Uh-nk9c3.glb',
      'assets/storage-worker-Bm9nQBvV.js',
      'assets/ibm-plex-sans-latin-400-normal-CDDApCn2.woff2',
      'assets/ibm-plex-sans-latin-400-normal-CYLoc0-x.woff',
      'assets/ibm-plex-sans-greek-600-normal-DzTrcv_p.woff2',
      'assets/ibm-plex-sans-greek-600-normal-D-CqTdkO.woff',
      'manifest.webmanifest',
      'icons/icon.svg',
      'icons/icon-192.png',
      'icons/.DS_Store',
    ];
    expect(precacheList(files)).toEqual([
      'assets/ibm-plex-sans-greek-600-normal-DzTrcv_p.woff2',
      'assets/ibm-plex-sans-latin-400-normal-CDDApCn2.woff2',
      'assets/index-DnhVw0Hb.js',
      'assets/index-aVcH3aRa.css',
      'assets/mannequin-Uh-nk9c3.glb',
      'assets/storage-worker-Bm9nQBvV.js',
      'assets/toile_web_bg-CENj3Ex-.wasm',
      'icons/icon-192.png',
      'icons/icon.svg',
      'index.html',
      'manifest.webmanifest',
    ]);
  });

  it('leaves out the host configuration files (_headers, _redirects), which the host does not serve', () => {
    expect(precacheList(['_headers', '_redirects', 'index.html', 'icons/_headers'])).toEqual(['icons/_headers', 'index.html']);
  });

  // v2 ticket 22: the person loads after the first picture, and the app keeps it itself.
  it('leaves out the files of the person', () => {
    expect(precacheList(['index.html', 'assets/person/female-AAAAAAAA.person', 'assets/person/toile_person_web-BBBBBBBB.wasm', 'assets/index-CCCCCCCC.js'])).toEqual([
      'assets/index-CCCCCCCC.js',
      'index.html',
    ]);
  });

  it('leaves out the Cyrillic fonts, which no text of Toile needs, and keeps the Greek ones (Δ)', () => {
    expect(
      precacheList([
        'assets/ibm-plex-sans-cyrillic-600-normal-AAAAAAAA.woff2',
        'assets/ibm-plex-mono-cyrillic-ext-400-normal-BBBBBBBB.woff2',
        'assets/ibm-plex-sans-greek-400-normal-CCCCCCCC.woff2',
        'assets/ibm-plex-sans-latin-400-normal-DDDDDDDD.woff2',
      ]),
    ).toEqual(['assets/ibm-plex-sans-greek-400-normal-CCCCCCCC.woff2', 'assets/ibm-plex-sans-latin-400-normal-DDDDDDDD.woff2']);
  });

  it('keeps a .woff font that has no .woff2 twin', () => {
    expect(precacheList(['assets/a-latin-400-AAAAAAAA.woff', 'assets/b-latin-400-BBBBBBBB.woff2'])).toEqual([
      'assets/a-latin-400-AAAAAAAA.woff',
      'assets/b-latin-400-BBBBBBBB.woff2',
    ]);
  });
});

describe('buildVersion', () => {
  const shell = [
    { name: 'index.html', bytes: bytes('<html>') },
    { name: 'assets/app-AAAAAAAA.js', bytes: bytes('code') },
  ];

  it('is a short hex hash that does not depend on the order of the files', async () => {
    const version = await buildVersion(shell, 'worker');
    expect(version).toMatch(/^[0-9a-f]{16}$/);
    expect(await buildVersion([...shell].reverse(), 'worker')).toBe(version);
  });

  it('changes when a file, a file name or the worker code changes', async () => {
    const version = await buildVersion(shell, 'worker');
    const changed = [
      await buildVersion([shell[0], { name: shell[1].name, bytes: bytes('code 2') }], 'worker'),
      await buildVersion([shell[0], { name: 'assets/app-BBBBBBBB.js', bytes: shell[1].bytes }], 'worker'),
      await buildVersion([{ name: 'index.html', bytes: bytes('<html lang="en">') }, shell[1]], 'worker'),
      await buildVersion(shell, 'worker 2'),
      await buildVersion([...shell, { name: 'icons/icon.svg', bytes: bytes('<svg>') }], 'worker'),
    ];
    expect(new Set([version, ...changed]).size).toBe(changed.length + 1);
  });
});

describe('sw.js and index.html', () => {
  it('sw.js sets the build information before the worker code', () => {
    const script = serviceWorkerScript({ version: 'abc', assets: ['index.html'] }, '(function(){})();');
    expect(script).toBe('self.__TOILE_BUILD__ = {"version":"abc","assets":["index.html"]};\n(function(){})();');
  });

  it('puts <meta name="toile-version"> after <meta charset>', () => {
    const html = '<!doctype html>\n<html>\n  <head>\n    <meta charset="utf-8" />\n    <title>Toile</title>';
    expect(withVersionMeta(html, 'abc')).toBe(
      '<!doctype html>\n<html>\n  <head>\n    <meta charset="utf-8" />\n    <meta name="toile-version" content="abc" />\n    <title>Toile</title>',
    );
    expect(() => withVersionMeta('<html>', 'abc')).toThrow(/charset/);
  });
});
