// The decisions of the service worker (sw.ts), without the worker APIs, so they have unit tests.

/** All Toile caches start with this. Caches are per origin, so the name also has the scope. */
const PREFIX = 'toile';

/** The cache of one build: "toile https://example.com/app/ 3f2a…". */
export function cacheName(scope: string, version: string): string {
  return `${PREFIX} ${scope} ${version}`;
}

/**
 * True for a cache of another build of this Toile (same scope). A Toile at another path of the
 * same origin, and the caches of other apps, are not touched.
 */
export function isOldCache(name: string, scope: string, version: string): boolean {
  const own = `${PREFIX} ${scope} `;
  return name.startsWith(own) && name !== cacheName(scope, version);
}

/**
 * True if the file never changes under the same name: Vite puts a hash of the content into the
 * names of the files in assets/. An update copies these from the old cache instead of downloading them.
 */
export function isImmutable(asset: string): boolean {
  return asset.startsWith('assets/');
}

/** How the worker answers a request. */
export type Route =
  /** A file of the app shell: from the cache (the network only if the cache does not have it). */
  | 'precache'
  /** A page load: from the network, else index.html from the cache (offline). */
  | 'navigate'
  /** Not for the worker: the browser does the request as if there were no worker. */
  | 'network';

export interface RequestFacts {
  url: string;
  method: string;
  mode: string;
}

/**
 * Only GET requests to the worker's own scope. Requests to other origins, and the project files
 * (OPFS, not requests at all), are never cached.
 */
export function route(request: RequestFacts, scope: string, precached: ReadonlySet<string>): Route {
  if (request.method !== 'GET') return 'network';
  const url = new URL(request.url);
  const base = new URL(scope);
  if (url.origin !== base.origin || !url.pathname.startsWith(base.pathname)) return 'network';
  if (request.mode === 'navigate') return 'navigate';
  url.hash = '';
  return precached.has(url.href) ? 'precache' : 'network';
}

/** The absolute URLs of the app shell. */
export function precachedUrls(assets: readonly string[], scope: string): Set<string> {
  return new Set(assets.map((asset) => new URL(asset, scope).href));
}

/** How long a page load waits for the network before it uses the cached page (a weak connection). */
export const NAVIGATION_TIMEOUT = 4000;

/**
 * The network response, or the cached one if the network fails, gives a server error, or takes
 * longer than `timeout` ms. Without a cached response, the network response (or its error).
 */
export async function networkFirst(
  network: () => Promise<Response>,
  cached: () => Promise<Response | undefined>,
  timeout = NAVIGATION_TIMEOUT,
): Promise<Response> {
  const fromNetwork = network();
  let timer: ReturnType<typeof setTimeout> | undefined;
  const slow = new Promise<'slow'>((resolve) => (timer = setTimeout(() => resolve('slow'), timeout)));
  try {
    const first = await Promise.race([fromNetwork.then((response) => ({ response }), (error: unknown) => ({ error })), slow]);
    if (first !== 'slow' && 'response' in first && first.response.status < 500) return first.response;
    const fallback = await cached();
    if (fallback) return fallback;
    return await fromNetwork;
  } finally {
    clearTimeout(timer);
  }
}
