import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { cacheName, isImmutable, isOldCache, networkFirst, precachedUrls, route } from '../pwa/sw-core.js';

const SCOPE = 'https://example.com/toile/';
const precached = precachedUrls(['index.html', 'assets/index-DnhVw0Hb.js', 'assets/toile_web_bg-CENj3Ex-.wasm', 'icons/icon.svg'], SCOPE);
const get = (url: string, mode = 'cors') => ({ url, method: 'GET', mode });

describe('cache names', () => {
  it('have the scope and the build version', () => {
    expect(cacheName(SCOPE, 'abc')).toBe('toile https://example.com/toile/ abc');
  });

  it('old caches: other versions of the same scope only', () => {
    expect(isOldCache(cacheName(SCOPE, 'old'), SCOPE, 'new')).toBe(true);
    expect(isOldCache(cacheName(SCOPE, 'new'), SCOPE, 'new')).toBe(false);
    // Another Toile on the same origin, and other apps' caches, stay.
    expect(isOldCache(cacheName('https://example.com/toile/beta/', 'old'), SCOPE, 'new')).toBe(false);
    expect(isOldCache(cacheName('https://example.com/', 'old'), SCOPE, 'new')).toBe(false);
    expect(isOldCache('workbox-precache-v2', SCOPE, 'new')).toBe(false);
  });

  it('files in assets/ have a content hash in the name', () => {
    expect(isImmutable('assets/index-DnhVw0Hb.js')).toBe(true);
    expect(isImmutable('index.html')).toBe(false);
    expect(isImmutable('manifest.webmanifest')).toBe(false);
    expect(isImmutable('icons/icon-192.png')).toBe(false);
  });
});

describe('route', () => {
  it('shell files come from the cache', () => {
    expect(route(get('https://example.com/toile/assets/index-DnhVw0Hb.js'), SCOPE, precached)).toBe('precache');
    expect(route(get('https://example.com/toile/assets/toile_web_bg-CENj3Ex-.wasm#x'), SCOPE, precached)).toBe('precache');
    expect(route(get('https://example.com/toile/icons/icon.svg', 'no-cors'), SCOPE, precached)).toBe('precache');
  });

  it('page loads in the scope are network first', () => {
    expect(route(get('https://example.com/toile/', 'navigate'), SCOPE, precached)).toBe('navigate');
    expect(route(get('https://example.com/toile/index.html?x=1', 'navigate'), SCOPE, precached)).toBe('navigate');
  });

  it('does not touch other requests: other origins, other paths, POST, files not in the shell', () => {
    expect(route(get('https://cdn.example.org/toile/assets/index-DnhVw0Hb.js'), SCOPE, precached)).toBe('network');
    expect(route(get('https://example.com/other/index.html', 'navigate'), SCOPE, precached)).toBe('network');
    expect(route(get('https://example.com/toile-beta/', 'navigate'), SCOPE, precached)).toBe('network');
    expect(route({ url: 'https://example.com/toile/index.html', method: 'POST', mode: 'cors' }, SCOPE, precached)).toBe('network');
    expect(route(get('https://example.com/toile/assets/index-DnhVw0Hb.js?v=2'), SCOPE, precached)).toBe('network');
    expect(route(get('https://example.com/toile/sw.js'), SCOPE, precached)).toBe('network');
  });
});

describe('networkFirst', () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  const page = (body: string, status = 200) => new Response(body, { status });

  it('uses the network response', async () => {
    const cached = vi.fn(async () => page('cached'));
    const response = await networkFirst(async () => page('network'), cached, 4000);
    expect(await response.text()).toBe('network');
    expect(cached).not.toHaveBeenCalled();
  });

  it('uses the cached page when the network fails or gives a server error', async () => {
    const offline = await networkFirst(() => Promise.reject(new TypeError('Failed to fetch')), async () => page('cached'));
    expect(await offline.text()).toBe('cached');
    const down = await networkFirst(async () => page('Bad gateway', 502), async () => page('cached'));
    expect(await down.text()).toBe('cached');
  });

  it('keeps a 404 of the server (not a network problem)', async () => {
    const response = await networkFirst(async () => page('Not found', 404), async () => page('cached'));
    expect(response.status).toBe(404);
  });

  it('uses the cached page when the network is slow', async () => {
    let answer: (response: Response) => void = () => {};
    const result = networkFirst(() => new Promise<Response>((resolve) => (answer = resolve)), async () => page('cached'), 4000);
    await vi.advanceTimersByTimeAsync(3999);
    let done = false;
    void result.then(() => (done = true));
    await vi.advanceTimersByTimeAsync(0);
    expect(done).toBe(false);
    await vi.advanceTimersByTimeAsync(1);
    expect(await (await result).text()).toBe('cached');
    answer(page('late'));
  });

  it('without a cached page, gives the network result', async () => {
    const error = await networkFirst(() => Promise.reject(new TypeError('Failed to fetch')), async () => undefined).catch((e: unknown) => e);
    expect(error).toBeInstanceOf(TypeError);
    const down = await networkFirst(async () => page('Bad gateway', 502), async () => undefined);
    expect(down.status).toBe(502);
  });
});
