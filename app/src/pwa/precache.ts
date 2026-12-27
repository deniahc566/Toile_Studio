// Build time (Node): which files of dist/ the service worker keeps, and the build version.
// No Node imports, so the unit tests run it as it is; vite/service-worker-plugin.ts reads and writes the files.
import { BUILD_GLOBAL, SW_FILE, VERSION_META, type BuildInfo } from './build-info.js';

/**
 * Where the person's files go (vite.config.ts): not in the app shell, the app loads them after the
 * first picture and keeps them itself (v2 ticket 22, src/person/load.ts).
 */
export const PERSON_DIR = 'assets/person/';

/**
 * The app shell from the files of dist/ (paths with "/"): everything except the service worker,
 * source maps, hidden files, the host's configuration files (`_headers`, `_redirects`: Cloudflare
 * Pages and Netlify read them and do not serve them), the .woff fonts (each has a .woff2 twin,
 * which every browser that runs Toile uses), the Cyrillic fonts (CYRILLIC) and the person's files
 * (PERSON_DIR). Sorted, so the same build gives the same list.
 */
/** Files at the top of dist/ that the host reads as its configuration and does not serve. */
const HOST_FILES = new Set(['_headers', '_redirects']);

/**
 * IBM Plex for Cyrillic letters. No text of Toile has them (it is in English and Vietnamese): a
 * browser loads such a font only when a name that the user typed needs it, and offline shows that
 * name in a font of the system. The Greek fonts stay: the seam texts have a "Δ".
 */
const CYRILLIC = /-cyrillic(-ext)?-\d[^/]*\.woff2?$/;

export function precacheList(files: readonly string[]): string[] {
  const woff2 = new Set(files.filter((file) => file.endsWith('.woff2')).map(fontStem));
  return files
    .filter((file) => {
      const name = file.split('/').at(-1) ?? file;
      if (file === SW_FILE || name.startsWith('.') || name.endsWith('.map')) return false;
      if (HOST_FILES.has(file) || file.startsWith(PERSON_DIR) || CYRILLIC.test(file)) return false;
      if (name.endsWith('.woff') && woff2.has(fontStem(file))) return false;
      return true;
    })
    .sort();
}

/** "assets/plex-latin-400-CYLoc0-x.woff" → "assets/plex-latin-400": the name without Vite's 8-character hash and the type. */
function fontStem(file: string): string {
  return /^(.*)-[\w-]{8}\.woff2?$/.exec(file)?.[1] ?? file.replace(/\.woff2?$/, '');
}

/**
 * A short hash of the shell files (names and bytes) and the worker code. A new version means a new
 * cache, so a file whose name has no hash (index.html, the manifest, the icons) is also updated.
 */
export async function buildVersion(files: readonly { name: string; bytes: Uint8Array }[], workerCode: string): Promise<string> {
  const encoder = new TextEncoder();
  const lines: string[] = [];
  for (const file of [...files].sort((a, b) => (a.name < b.name ? -1 : a.name > b.name ? 1 : 0))) {
    lines.push(`${file.name} ${await sha256(file.bytes)}`);
  }
  lines.push(`${SW_FILE} ${await sha256(encoder.encode(workerCode))}`);
  return (await sha256(encoder.encode(lines.join('\n')))).slice(0, 16);
}

/** sw.js: the build information, then the worker code. */
export function serviceWorkerScript(info: BuildInfo, workerCode: string): string {
  return `self.${BUILD_GLOBAL} = ${JSON.stringify(info)};\n${workerCode}`;
}

/** index.html with <meta name="toile-version"> after <meta charset>. */
export function withVersionMeta(html: string, version: string): string {
  const meta = `<meta name="${VERSION_META}" content="${version}" />`;
  const charset = /<meta charset="[^"]*"\s*\/?>/i.exec(html);
  if (!charset) throw new Error('index.html has no <meta charset>.');
  const end = charset.index + charset[0].length;
  return `${html.slice(0, end)}\n    ${meta}${html.slice(end)}`;
}

async function sha256(bytes: Uint8Array): Promise<string> {
  const digest = await crypto.subtle.digest('SHA-256', bytes as Uint8Array<ArrayBuffer>);
  return [...new Uint8Array(digest)].map((b) => b.toString(16).padStart(2, '0')).join('');
}
