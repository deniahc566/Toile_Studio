// The service worker (dist/sw.js): keeps the app shell, so Toile opens without a network.
//
// - install: puts every file of the build (BuildInfo.assets) into a new cache whose name has the
//   build version. Files in assets/ that an older cache has are copied, not downloaded again.
// - activate: deletes the caches of older builds, then controls the open pages (first visit).
// - fetch: shell files from the cache; a page load from the network (newest index.html), else the
//   cached index.html. Everything else (other origins, other paths, POST) is not touched.
// - message: "skip-waiting" (the person selected "Reload to update"), "version" (the page asks).
//
// A new worker waits until the page tells it to take over (updates.svelte.ts), so a page never
// runs with files of two builds. The build plugin bundles this file as a classic script.
import { BUILD_GLOBAL, type BuildInfo, type WorkerMessage } from './build-info.js';
import { cacheName, isImmutable, isOldCache, networkFirst, precachedUrls, route } from './sw-core.js';

// The app's TypeScript has the DOM types, not the worker types: only what this file uses.
interface ExtendableEvent extends Event {
  waitUntil(promise: Promise<unknown>): void;
}
interface FetchEvent extends ExtendableEvent {
  readonly request: Request;
  respondWith(response: Promise<Response>): void;
}
interface MessageEventLike extends ExtendableEvent {
  readonly data: unknown;
  readonly ports: readonly MessagePort[];
}
interface WorkerScope {
  readonly registration: { readonly scope: string };
  readonly clients: { claim(): Promise<void> };
  skipWaiting(): Promise<void>;
  addEventListener(type: 'install' | 'activate', listener: (event: ExtendableEvent) => void): void;
  addEventListener(type: 'fetch', listener: (event: FetchEvent) => void): void;
  addEventListener(type: 'message', listener: (event: MessageEventLike) => void): void;
}

const worker = self as unknown as WorkerScope & { [BUILD_GLOBAL]: BuildInfo };
const build = worker[BUILD_GLOBAL];
const scope = worker.registration.scope;
const cache = cacheName(scope, build.version);
const precached = precachedUrls(build.assets, scope);
const indexUrl = new URL('index.html', scope).href;

worker.addEventListener('install', (event) => event.waitUntil(precache()));

worker.addEventListener('activate', (event) =>
  event.waitUntil(
    (async () => {
      const names = await caches.keys();
      await Promise.all(names.filter((name) => isOldCache(name, scope, build.version)).map((name) => caches.delete(name)));
      await worker.clients.claim();
    })(),
  ),
);

worker.addEventListener('fetch', (event) => {
  const request = event.request;
  switch (route(request, scope, precached)) {
    case 'precache':
      event.respondWith(fromCache(request));
      break;
    case 'navigate':
      event.respondWith(
        networkFirst(
          () => fetch(request),
          () => caches.open(cache).then((c) => c.match(indexUrl)),
        ),
      );
      break;
    case 'network':
      break;
  }
});

worker.addEventListener('message', (event) => {
  const message = event.data as WorkerMessage | null;
  if (message?.type === 'skip-waiting') event.waitUntil(worker.skipWaiting());
  else if (message?.type === 'version') event.ports[0]?.postMessage({ version: build.version });
});

/** Puts the whole shell into the cache of this build. If one file fails, the install fails (and the old worker stays). */
async function precache(): Promise<void> {
  const target = await caches.open(cache);
  const older = (await caches.keys()).filter((name) => isOldCache(name, scope, build.version));
  await Promise.all(
    build.assets.map(async (asset) => {
      const url = new URL(asset, scope).href;
      let response = isImmutable(asset) ? await fromOlder(older, url) : undefined;
      // Shell files without a hash in the name must not come from the HTTP cache of an older build.
      response ??= await fetch(url, { cache: isImmutable(asset) ? 'default' : 'no-cache' });
      if (!response.ok) throw new Error(`${asset}: ${response.status}`);
      await target.put(url, response);
    }),
  );
}

async function fromOlder(names: string[], url: string): Promise<Response | undefined> {
  for (const name of names) {
    const response = await (await caches.open(name)).match(url);
    if (response) return response;
  }
  return undefined;
}

async function fromCache(request: Request): Promise<Response> {
  const response = await (await caches.open(cache)).match(request.url);
  return response ?? fetch(request);
}
