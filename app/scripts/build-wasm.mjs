// Builds the engine to WebAssembly and writes the JS glue to src/generated/ (git-ignored):
//   cargo build -p toile-web --target wasm32-unknown-unknown --profile wasm
//   wasm-bindgen --target web --remove-name-section --out-dir app/src/generated target/.../toile_web.wasm
// The person's fit (v2 ticket 22, crates/person-web), a module of its own that the app loads after
// the first picture, has no glue: it is copied to src/generated/person/.
// The wasm-bindgen CLI must have the same version as the wasm-bindgen crate in Cargo.lock.
import { execFileSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, readFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../../', import.meta.url));
const outDir = fileURLToPath(new URL('../src/generated', import.meta.url));
const wasm = join(root, 'target/wasm32-unknown-unknown/wasm/toile_web.wasm');
const personWasm = join(root, 'target/wasm32-unknown-unknown/wasm/toile_person_web.wasm');

function run(command, args) {
  console.log(`$ ${command} ${args.join(' ')}`);
  execFileSync(command, args, { cwd: root, stdio: 'inherit' });
}

function findBindgen() {
  const inCargoHome = join(process.env.CARGO_HOME ?? join(homedir(), '.cargo'), 'bin', 'wasm-bindgen');
  try {
    execFileSync('wasm-bindgen', ['--version'], { stdio: 'ignore' });
    return 'wasm-bindgen';
  } catch {
    if (existsSync(inCargoHome)) return inCargoHome;
  }
  throw new Error('Cannot find the wasm-bindgen CLI. Install it: cargo install wasm-bindgen-cli --locked');
}

// One build for each, so that the features of the engine's dependencies are only its own.
for (const crate of ['toile-web', 'toile-person-web']) run('cargo', ['build', '-p', crate, '--target', 'wasm32-unknown-unknown', '--profile', 'wasm']);

const bindgen = findBindgen();
const locked = /name = "wasm-bindgen"\nversion = "([^"]+)"/.exec(readFileSync(join(root, 'Cargo.lock'), 'utf8'))?.[1];
const cli = execFileSync(bindgen, ['--version'], { encoding: 'utf8' }).trim().split(/\s+/)[1];
if (locked !== cli) {
  console.error(
    `The wasm-bindgen CLI is ${cli}, but Cargo.lock has the crate ${locked}. They must be equal.\n` +
      `Install the CLI: cargo install wasm-bindgen-cli --version ${locked} --locked`,
  );
  process.exit(1);
}

// No function names: they were a third of the file (stack traces show wasm-function[n]; a panic
// message still names its file and line).
run(bindgen, ['--target', 'web', '--remove-name-section', '--out-dir', outDir, wasm]);
mkdirSync(join(outDir, 'person'), { recursive: true });
copyFileSync(personWasm, join(outDir, 'person/toile_person_web.wasm'));
