// The size of the first load (v2 ticket 20): every file of dist/ that the service worker keeps (a
// first visit downloads all of them), each with gzip -9 and brotli 11. Fails when the gzip total
// passes LIMIT. Run `npm run build` first. CI runs it after the production build.
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { brotliCompressSync, constants, gzipSync } from 'node:zlib';

/**
 * The largest first load, bytes after gzip: the one place where it is written. Raise it only for a
 * change that is worth its bytes, and say in the ticket why. It was 2 787 238 bytes when it was set
 * (2 860 000, v2 ticket 20); raised for the tech pack and the details of v2 tickets 13 and 18
 * (2 877 935 bytes); then for the collars worn round the neck and the folds of v2 tickets 21 and 23
 * together (2 946 182 bytes; most of it the engine's .wasm); then for the person of v2 ticket 22
 * (2 962 397 bytes: its renderer and shader in the engine, its view and tab; its files and its fit
 * are not in the first load); then for cut, join, duplicate, rotate and mirror of v2 ticket 28
 * (3 008 577 bytes; nearly all of it the engine's .wasm); then for move a dart, slash and spread
 * and the princess seam of v2 ticket 29, merged with the DXF export of v2 ticket 31 (3 046 131
 * bytes; most of it the engine's .wasm); then for trace a new piece and round a corner of v2
 * ticket 30, merged with ticket 19 (3 092 251 bytes; nearly all of it the engine's .wasm); then
 * for sizes for your own pattern (v2 ticket 33: the steps of each point through every edit, the
 * nest view and the Sizes panel; 3 137 464 bytes, about 30 000 of them the engine's .wasm); then
 * for the final pictures of v2 ticket 32 (about 26 000 bytes more; most of it their draws and the
 * finer cloth in the engine's .wasm: the service worker keeps every file, so loading a part later
 * does not help); then for sewing onto a line inside a piece and the pockets as cloth (v2 ticket
 * 26: 3 181 805 bytes; nearly all of it the engine's .wasm); then for leather and thick fabrics
 * (v2 ticket 36: 3 197 106 bytes; their shader stages, presets and texts); then for the box pleats
 * of v2 ticket 24 (about 27 000: the folded start, the columns of the mesh and the drawn layers in
 * the engine's .wasm, their flats, their texts and the shade along a pressed fold; 3 223 658 bytes together);
 * then for interfacing and lining (v2 ticket 27: 3 250 593 bytes; nearly all of the 27 000 more is
 * the engine's .wasm: the strips and what edits do to them, the drafted linings, the exports); then with
 * stretch knits, elastic and the leggings (v2 ticket 37: 3 268 632 bytes; the engine, the template, its
 * flat and the texts).
 * then the outfit, one garment over another (v2 ticket 34: 3 288 247 bytes, about 20 000 more: the
 * held garment in the body's field, pressed and drawn under the outer one, in the engine's .wasm, the
 * command, the export with it and the texts; the collection's part loads on demand).
 * then turned hems and the fold angle of a seam (v2 ticket 25: 3 293 979 bytes, about 6 000 more:
 * the two detail files, their flats and texts).
 * Then the jacket (v2 ticket 35), and the Cyrillic fonts left the first load (about 112 500
 * bytes less: 3 198 000).
 */
const LIMIT = 3_309_000;

const dist = fileURLToPath(new URL('../dist/', import.meta.url));
const worker = readFileSync(`${dist}sw.js`, 'utf8');
const { assets } = JSON.parse(/^self\.__TOILE_BUILD__ = (.*);$/m.exec(worker)[1]);

const files = assets.map((name) => {
  const bytes = readFileSync(dist + name);
  const gzip = gzipSync(bytes, { level: 9 }).length;
  const brotli = brotliCompressSync(bytes, { params: { [constants.BROTLI_PARAM_QUALITY]: 11 } }).length;
  return { name, raw: bytes.length, gzip, brotli };
});
const total = (list, key) => list.reduce((sum, file) => sum + file[key], 0);
const KINDS = [
  ['engine (.wasm)', /\.wasm$/],
  ['JavaScript', /\.js$/],
  ['CSS', /\.css$/],
  ['fonts', /\.(woff2?|ttf)$/],
  ['avatar, icons, other', /./],
];
const left = [...files];
const count = (bytes) => bytes.toLocaleString('en-US').replaceAll(',', ' ').padStart(10);
console.log(`${'First load'.padEnd(22)}${'raw'.padStart(10)}${'gzip'.padStart(10)}${'brotli'.padStart(10)}`);
for (const [kind, pattern] of KINDS) {
  const of = left.filter((file) => pattern.test(file.name));
  for (const file of of) left.splice(left.indexOf(file), 1);
  console.log(`${kind.padEnd(22)}${count(total(of, 'raw'))}${count(total(of, 'gzip'))}${count(total(of, 'brotli'))}`);
}
const gzip = total(files, 'gzip');
console.log(`${'total'.padEnd(22)}${count(total(files, 'raw'))}${count(gzip)}${count(total(files, 'brotli'))}`);

if (gzip > LIMIT) {
  console.error(
    `\nThe first load is too large: ${count(gzip).trim()} bytes after gzip, the limit is ${count(LIMIT).trim()} ` +
      `(${count(gzip - LIMIT).trim()} over). The largest files after gzip:\n` +
      [...files].sort((a, b) => b.gzip - a.gzip).slice(0, 8).map((file) => `  ${count(file.gzip)}  ${file.name}`).join('\n') +
      '\nMake it smaller, or raise LIMIT in app/scripts/check-size.mjs and say why.',
  );
  process.exit(1);
}
console.log(`Within the limit of ${count(LIMIT).trim()} bytes after gzip (${count(LIMIT - gzip).trim()} left).`);
