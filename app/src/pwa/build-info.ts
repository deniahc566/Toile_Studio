// What a production build tells the service worker and the page (ticket 21).
//
// The build (vite/service-worker-plugin.ts) writes dist/sw.js as `self.__TOILE_BUILD__ = {...};`
// followed by the worker code (sw.ts), and puts the same version into index.html as
// <meta name="toile-version">. The page compares its version with the version of a waiting worker.

export interface BuildInfo {
  /** Changes when a file of the app shell or the worker code changes (a hash of their bytes). */
  version: string;
  /** The app shell, relative to the worker scope: "index.html", "assets/index-DaKD4LSe.js", … */
  assets: string[];
}

/** The service worker file at the root of dist/. */
export const SW_FILE = 'sw.js';
/** The global that sw.js sets before the worker code runs. */
export const BUILD_GLOBAL = '__TOILE_BUILD__';
/** <meta name="toile-version" content="…"> in the built index.html. */
export const VERSION_META = 'toile-version';

/** A message from the page to a service worker. */
export type WorkerMessage =
  /** The waiting worker takes over now (the person selected "Reload to update"). */
  | { type: 'skip-waiting' }
  /** The worker answers `{ version }` on the port that comes with the message. */
  | { type: 'version' };

export interface VersionAnswer {
  version: string;
}
