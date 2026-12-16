// Prints what the browser test's Chromium gets from WebGPU on this machine: the Vulkan drivers,
// the browser's GPU log (stderr), the adapter, and whether a device survives a few frames.
// It only reports and always exits 0: the browser test is the check.
import { createServer } from 'node:http';
import { readdirSync } from 'node:fs';
import { createRequire } from 'node:module';

// Playwright is not a dependency: like the browser test, use the copy on the machine.
const { chromium } = createRequire(import.meta.url)('playwright');

const WEBGPU_ARGS = ['--enable-unsafe-webgpu', '--use-webgpu-adapter=swiftshader', '--use-angle=vulkan', '--enable-features=Vulkan'];

for (const dir of ['/usr/share/vulkan/icd.d', '/etc/vulkan/icd.d']) {
  let files = [];
  try {
    files = readdirSync(dir);
  } catch {}
  console.log(`vulkan drivers in ${dir}: ${files.join(', ') || '(none)'}`);
}

const PAGE = `<!doctype html><canvas width="64" height="64"></canvas><script type="module">
const log = (line) => { window.lines.push(line); };
window.lines = [];
try {
  const adapter = await navigator.gpu.requestAdapter();
  const info = adapter.info ?? {};
  log('adapter: ' + [info.vendor, info.architecture, info.device, info.description].join(' | '));
  const device = await adapter.requestDevice();
  device.lost.then((lost) => log('device lost (' + lost.reason + '): ' + lost.message));
  device.addEventListener('uncapturederror', (event) => log('uncaptured error: ' + event.error.message));
  const context = document.querySelector('canvas').getContext('webgpu');
  context.configure({ device, format: navigator.gpu.getPreferredCanvasFormat(), alphaMode: 'opaque' });
  for (let frame = 0; frame < 30; frame++) {
    const encoder = device.createCommandEncoder();
    encoder.beginRenderPass({ colorAttachments: [{ view: context.getCurrentTexture().createView(),
      clearValue: { r: 1, g: 0, b: 0, a: 1 }, loadOp: 'clear', storeOp: 'store' }] }).end();
    device.queue.submit([encoder.finish()]);
    await new Promise((done) => requestAnimationFrame(done));
  }
  // Read the canvas in the same task as the draw, before it is presented.
  const encoder = device.createCommandEncoder();
  encoder.beginRenderPass({ colorAttachments: [{ view: context.getCurrentTexture().createView(),
    clearValue: { r: 1, g: 0, b: 0, a: 1 }, loadOp: 'clear', storeOp: 'store' }] }).end();
  device.queue.submit([encoder.finish()]);
  const copy = document.createElement('canvas');
  copy.width = copy.height = 64;
  const ctx = copy.getContext('2d');
  ctx.drawImage(document.querySelector('canvas'), 0, 0);
  log('pixel after 30 frames (expected 255,0,0,255): ' + [...ctx.getImageData(32, 32, 1, 1).data].join(','));
  await new Promise((done) => setTimeout(done, 2000));
  log('device alive after 2 s: ' + !device.destroyed);
} catch (error) {
  log('error: ' + (error?.stack ?? error));
}
window.done = true;
</script>`;

const server = createServer((req, res) => res.writeHead(200, { 'Content-Type': 'text/html' }).end(PAGE));
await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
const browser = await chromium.launch({ args: [...WEBGPU_ARGS, '--enable-logging=stderr', '--v=0'] });
try {
  console.log(`chromium ${browser.version()}`);
  const page = await browser.newPage();
  page.on('console', (message) => console.log(`console ${message.type()}: ${message.text()}`));
  page.on('pageerror', (error) => console.log(`page error: ${error.message}`));
  await page.goto(`http://localhost:${server.address().port}/`);
  await page.waitForFunction(() => window.done === true, null, { timeout: 30_000 }).catch(() => {});
  for (const line of await page.evaluate(() => window.lines ?? [])) console.log(`probe: ${line}`);
} finally {
  await browser.close();
  server.close();
}
