// Keeps the three copies of the Toile styles in step.
//   ../build/toile.css                  (from scripts/build_tokens.py)  -> src/lib/styles/tokens.css
//   src/lib/styles/components.css       (the source of the component CSS) -> ../design-system/project/components/bundle.css
import { readFileSync, writeFileSync } from 'node:fs';

const at = (p) => new URL(p, import.meta.url);
const tokens = readFileSync(at('../../build/toile.css'), 'utf8');
writeFileSync(at('../src/lib/styles/tokens.css'), tokens);

const components = readFileSync(at('../src/lib/styles/components.css'), 'utf8');
writeFileSync(at('../../design-system/project/components/bundle.css'), components);

console.log('sync: tokens.css and bundle.css are up to date');
